//! The snapshots of a book of NEO.
//!
//! A snapshot there holds only the pages that changed; the text of the others is in
//! the newest one before it that has their file.

use super::book::{listed_pages, source_words, text_of, titled, without_controls, Source};
use super::files::{string, Folder};
use super::identity::Identities;
use super::prose::{self, Reminders, SourceSketch};
use super::ImportOptions;
use crate::calendar::{parse_day, parse_utc, utc_text, Moment};
use crate::markdown::parse_body;
use crate::page_kind::ChapterKind;
use crate::storage::{
    chapter_file, Book, Chapter, ImportedSnapshot, Manifest, OriginalFile, SnapshotKind,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The snapshots as read.
#[derive(Default)]
pub(super) struct Read {
    /// How many finished snapshots there are.
    pub(super) found: usize,
    /// The oldest first.
    pub(super) snapshots: Vec<ImportedSnapshot>,
    /// How many lack a text, or cannot be read at all.
    pub(super) incomplete: usize,
    /// The page files that did not arrive whole.
    pub(super) originals: Vec<OriginalFile>,
}

/// One snapshot of NEO.
struct Past {
    name: String,
    /// Milliseconds since the epoch.
    at: i64,
    meta: Option<Value>,
    files: BTreeSet<String>,
    folder: Folder,
}

/// A page of a snapshot after it was read once.
#[derive(Clone)]
struct PastPage {
    title: Option<String>,
    text: String,
    words: usize,
}

/// Reads the snapshots of `source`, which is `book` here.
pub(super) fn read(
    source: &Source,
    book: &Book,
    ids: &Identities,
    reminders: &Reminders,
    options: &ImportOptions,
) -> Read {
    let mut result = Read::default();
    let Some(folder) = source.folder.child("snapshots") else {
        return result;
    };
    let pasts = pasts(&folder);
    result.found = pasts.len();
    // Every page file is in one snapshot and is read once, by the first that needs it.
    let mut pages: BTreeMap<(usize, String, &str), Option<PastPage>> = BTreeMap::new();
    for (index, past) in pasts.iter().enumerate() {
        let Some(meta) = &past.meta else {
            result.incomplete += 1;
            continue;
        };
        let mut chapters = Vec::new();
        let mut texts = Vec::new();
        let mut words = 0;
        for (name, kind, stored_title) in listed_pages(meta) {
            let file = format!("{name}.html");
            // The newest at or before this one that holds the file.
            let holder = (0..=index)
                .rev()
                .find(|at| pasts[*at].files.contains(&file));
            let page = holder.and_then(|at| {
                let key = (at, name.clone(), kind.key());
                pages
                    .entry(key)
                    .or_insert_with(|| {
                        page(
                            &pasts[at],
                            &file,
                            kind,
                            ids,
                            reminders,
                            &mut result.originals,
                        )
                    })
                    .clone()
            });
            let id = ids.of("chapter", &name);
            let of_part = page.as_ref().and_then(|page| page.title.clone());
            chapters.push(Chapter {
                id,
                kind,
                title: if kind.tells_story() {
                    stored_title
                } else {
                    of_part
                },
                file: chapter_file(ChapterKind::Chapter, id),
            });
            words += page.as_ref().map_or(0, |page| page.words);
            texts.push(page.map(|page| page.text));
        }
        if chapters.is_empty() {
            result.incomplete += 1;
            continue;
        }
        result.incomplete += usize::from(texts.contains(&None));
        let title = without_controls(string(meta, "title").unwrap_or_default());
        let seconds = past.at.div_euclid(1000);
        let Some(day) = (options.writing_day_of)(seconds).or_else(|| utc_day(seconds)) else {
            result.incomplete += 1;
            continue;
        };
        result.snapshots.push(ImportedSnapshot {
            // The history here thins the ones it takes by itself; those of NEO all stay.
            kind: SnapshotKind::Manual,
            moment: Moment { seconds, day },
            words,
            manifest: Manifest {
                schema_version: 2,
                book: Book {
                    title: if title.is_empty() {
                        book.title.clone()
                    } else {
                        title
                    },
                    ..book.clone()
                },
                chapters,
            },
            texts,
        });
    }
    result
}

fn utc_day(seconds: i64) -> Option<crate::document::CutDate> {
    parse_day(utc_text(seconds).get(..10)?)
}

/// The finished snapshots in `folder`, the oldest first.
fn pasts(folder: &Folder) -> Vec<Past> {
    let mut pasts = Vec::new();
    for name in folder.folders().unwrap_or_default() {
        let Some(stamp) = parsed_name(&name) else {
            continue;
        };
        let Some(folder) = folder.child(&name) else {
            continue;
        };
        let files: BTreeSet<String> = folder.files().unwrap_or_default().into_iter().collect();
        // NEO writes this file last: without it the snapshot was never finished.
        if !files.contains("snapshot.json") {
            continue;
        }
        let meta = folder.json("snapshot.json").whole();
        // The name has the second; the file tells two of one second apart.
        let at = meta
            .as_ref()
            .and_then(|meta| milliseconds(string(meta, "at")?));
        let at = at.filter(|at| at.div_euclid(1000) == stamp);
        pasts.push(Past {
            at: at.unwrap_or(stamp.saturating_mul(1000)),
            name,
            meta,
            files,
            folder,
        });
    }
    pasts.sort_by(|a, b| (a.at, &a.name).cmp(&(b.at, &b.name)));
    pasts
}

/// The second in the name of a snapshot, such as `20261009T121400Z-k-3-84210-x7q2`.
fn parsed_name(name: &str) -> Option<i64> {
    let (stamp, rest) = name.split_once('-')?;
    if !stamp.is_ascii() || stamp.len() != 16 {
        return None;
    }
    if !["k", "r", "d"].contains(&rest.split('-').next()?) {
        return None;
    }
    let (date, time) = (&stamp[..8], &stamp[8..]);
    parse_utc(&format!(
        "{}-{}-{}{}:{}:{}",
        &date[..4],
        &date[4..6],
        &date[6..],
        &time[..3],
        &time[3..5],
        &time[5..]
    ))
}

/// The milliseconds of a time such as `2026-10-09T12:14:00.123Z`.
fn milliseconds(text: &str) -> Option<i64> {
    let (whole, rest) = text.split_once('.')?;
    let fraction: i64 = rest.strip_suffix('Z')?.parse().ok()?;
    let seconds = parse_utc(&format!("{whole}Z"))?;
    (0..1000)
        .contains(&fraction)
        .then_some(seconds * 1000 + fraction)
}

fn page(
    past: &Past,
    file: &str,
    kind: ChapterKind,
    ids: &Identities,
    reminders: &Reminders,
    originals: &mut Vec<OriginalFile>,
) -> Option<PastPage> {
    let html = past.folder.text(file).whole()?;
    let (title, page) = titled(kind, None, &html);
    // A section that is named in the page keeps its identity; its sketch is not part
    // of a snapshot here.
    let named: BTreeSet<&str> = page
        .paragraphs
        .iter()
        .filter_map(|paragraph| paragraph.section.as_deref())
        .collect();
    let sketch = |id: &&str| SourceSketch {
        id: (*id).to_owned(),
        text: String::new(),
        dismissed: false,
    };
    let sketches: Vec<SourceSketch> = named.iter().map(sketch).collect();
    let mut own = ids.apart();
    let converted = prose::chapter(&page, &sketches, &mut own, &mut reminders.clone());
    let is_generated = kind == ChapterKind::Contents;
    if !converted.exact {
        originals.push(OriginalFile {
            path: Path::new("neo/snapshots").join(&past.name).join(file),
            bytes: html.into_bytes(),
        });
    }
    let words = if kind.tells_story() {
        source_words(&page)
    } else {
        0
    };
    Some(PastPage {
        title,
        text: if is_generated {
            text_of(&parse_body(""))
        } else {
            text_of(&converted.body)
        },
        words,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_snapshot_tells_when() {
        assert_eq!(
            parsed_name("20261226T180433Z-k-3-84210-x7q2"),
            Some(1_798_308_273)
        );
        for name in [
            "20261226T180433Z-x-3-1-a",
            "20261326T180433Z-k-3-1-a",
            "k",
            "",
        ] {
            assert_eq!(parsed_name(name), None, "{name}");
        }
        assert_eq!(
            milliseconds("2026-12-26T18:04:33.007Z"),
            Some(1_798_308_273_007)
        );
    }
}
