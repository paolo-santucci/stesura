//! Finding the pages of a book in the pieces of a document: Parts, chapters and the
//! pages before and after them.
//!
//! The headings decide when there are some. A document without headings is divided at
//! the lines that read "Chapter 3", at numbers that stand alone and count up, or at its
//! page breaks, in this order. Whatever is not taken for the title of a page, or for the
//! title and the author of the book, stays in its text.

use super::labels::{bare_number, is_break, leading_number, read, Label, Trust};
use super::notices::{Notice, Notices};
use super::source::{words_of, Align, Look, Piece, Source, Text};
use crate::document::model::Mark;
use crate::page_kind::ChapterKind;
use std::collections::BTreeMap;

/// What told where the pages of the book start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoundBy {
    Headings,
    /// Lines such as "Chapter 3" or "3" that are not marked as headings.
    Lines,
    PageBreaks,
    /// Nothing did: the whole text is one chapter.
    Nothing,
}

/// A page of the book before its text is converted.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Draft {
    pub(super) kind: ChapterKind,
    pub(super) title: Option<String>,
    pub(super) pieces: Vec<Piece>,
}

/// A document divided into pages; there is one at least.
#[derive(Debug)]
pub(super) struct Divided {
    pub(super) title: Option<String>,
    pub(super) found_by: FoundBy,
    pub(super) drafts: Vec<Draft>,
    /// The drafts, by their index, that hold something of [`Source::replaced`].
    pub(super) replaced: Vec<usize>,
}

/// A place where a page starts: the pieces of its heading, and what they say.
#[derive(Clone, Debug)]
struct Opening {
    at: usize,
    /// How many pieces the heading takes.
    length: usize,
    label: Label,
}

/// Longest paragraph that can be a title or a line of a title page.
const SHORT: usize = 80;
/// How many short paragraphs a title page has between the title and the first chapter.
const TITLE_PAGE: usize = 4;

/// Divides `source` and takes its pieces.
pub(super) fn divide(source: &mut Source) -> Divided {
    let mut pieces = std::mem::take(&mut source.pieces);
    for piece in &mut pieces {
        if matches!(piece, Piece::Text(text) if text.single_line().is_some_and(|l| is_break(&l))) {
            *piece = Piece::Break;
        }
    }
    let mut replaced = std::mem::take(&mut source.replaced);
    let title = take_title(&mut pieces, &mut replaced, source.author.as_deref());
    let (book, headings) = heading_openings(&mut pieces, &mut replaced);
    let lines = line_openings(&pieces);
    let (found_by, openings) = if headings.len() > 1 || (headings.len() == 1 && lines.len() < 2) {
        (FoundBy::Headings, headings)
    } else if !lines.is_empty() {
        (FoundBy::Lines, lines)
    } else {
        let breaks = page_break_openings(&pieces);
        if breaks.is_empty() {
            (FoundBy::Nothing, Vec::new())
        } else {
            (FoundBy::PageBreaks, breaks)
        }
    };
    let mut drafts = cut(pieces, &openings);
    // A page before the first opening has no opening of its own.
    let front = drafts.len() - openings.len();
    let page_of = |at: &usize| {
        let opened = openings.partition_point(|opening| opening.at <= *at);
        (front + opened).checked_sub(1)
    };
    let mut replaced: Vec<usize> = replaced.iter().filter_map(page_of).collect();
    replaced.dedup();
    set_contents_aside(&mut drafts, &mut source.notices);
    if drafts.is_empty() {
        drafts.push(Draft {
            kind: ChapterKind::Chapter,
            title: None,
            pieces: Vec::new(),
        });
    }
    for draft in &mut drafts {
        soften_headings(&mut draft.pieces, &mut source.notices);
    }
    Divided {
        title: title.or(book),
        found_by,
        drafts,
        replaced,
    }
}

/// The text of the lines of a heading, joined.
fn joined(lines: &[String]) -> String {
    let words = lines.iter().flat_map(|line| line.split_whitespace());
    words.collect::<Vec<_>>().join(" ")
}

/// Takes out the piece at `at`; the places after it are one less.
fn remove(pieces: &mut Vec<Piece>, at: usize, places: &mut [usize]) -> Piece {
    for place in places.iter_mut().filter(|place| **place > at) {
        *place -= 1;
    }
    pieces.remove(at)
}

/// Takes out the title of the document, and the line below it when that is the name of
/// `author`: the book has a place of its own for each. The style is the one of the
/// chapters when a document uses it more than once.
fn take_title(
    pieces: &mut Vec<Piece>,
    replaced: &mut [usize],
    author: Option<&str>,
) -> Option<String> {
    let titles = pieces.iter().filter(|p| matches!(p, Piece::Title(_)));
    if titles.count() == 1 {
        let at = pieces.iter().position(|p| matches!(p, Piece::Title(_)))?;
        let Piece::Title(lines) = remove(pieces, at, replaced) else {
            return None;
        };
        let is_author = |piece: &Piece| match piece {
            Piece::Text(text) => author.is_some() && text.single_line().as_deref() == author,
            _ => false,
        };
        if pieces.get(at).is_some_and(is_author) {
            remove(pieces, at, replaced);
        }
        return Some(joined(&lines)).filter(|title| !title.is_empty());
    }
    for piece in pieces {
        if let Piece::Title(lines) = piece {
            *piece = Piece::Heading(0, std::mem::take(lines));
        }
    }
    None
}

/// What the lines of a heading say. The label can have a line of its own.
fn heading_label(lines: &[String]) -> Option<Label> {
    let first = lines.first()?;
    let mut label = read(first, Trust::Heading).or_else(|| {
        // "3" is a chapter without a title.
        bare_number(first).map(|_| Label {
            kind: ChapterKind::Chapter,
            title: None,
        })
    });
    if let (Some(label), [_, rest @ ..]) = (&mut label, lines) {
        let rest = joined(rest);
        if !rest.is_empty() {
            let title = label
                .title
                .take()
                .filter(|_| label.kind != ChapterKind::UnnumberedChapter);
            label.title =
                Some(title.map_or_else(|| rest.clone(), |title| format!("{title} {rest}")));
        }
    }
    label.or_else(|| read(&joined(lines), Trust::Heading))
}

/// A heading of the document.
struct Heading {
    at: usize,
    level: u8,
    words: String,
    label: Option<Label>,
}

fn headings(pieces: &[Piece]) -> Vec<Heading> {
    let heading = |(at, piece): (usize, &Piece)| match piece {
        Piece::Heading(level, lines) => Some(Heading {
            at,
            level: *level,
            words: joined(lines),
            label: heading_label(lines),
        }),
        _ => None,
    };
    pieces.iter().enumerate().filter_map(heading).collect()
}

/// The pages the headings open, and the title of the book when a heading is that. Its
/// piece is taken out.
fn heading_openings(
    pieces: &mut Vec<Piece>,
    replaced: &mut [usize],
) -> (Option<String>, Vec<Opening>) {
    let mut found = headings(pieces);
    let mut book = None;
    if is_book_title(pieces, &found) {
        remove(pieces, found[0].at, replaced);
        book = Some(found[0].words.clone());
        found = headings(pieces);
    }
    let has = |kind| {
        let mut labels = found.iter().filter_map(|heading| heading.label.as_ref());
        labels.any(|label| label.kind == kind)
    };
    let (has_parts, has_chapters) = (has(ChapterKind::Part), has(ChapterKind::Chapter));
    let Some(level) = chapter_level(pieces, &found) else {
        return (book, Vec::new());
    };
    let numbered = are_numbered(&found, level);
    let mut openings: Vec<Opening> = Vec::new();
    let mut index = 0;
    while let Some(heading) = found.get(index) {
        index += 1;
        let Some(mut label) = heading.label.clone().or_else(|| {
            let (kind, title) = if heading.level > level {
                return None;
            } else if heading.level < level && !has_parts {
                (ChapterKind::Part, heading.words.clone())
            } else if numbered {
                match leading_number(&heading.words) {
                    Some((_, title)) => (ChapterKind::Chapter, title),
                    None => (ChapterKind::UnnumberedChapter, heading.words.clone()),
                }
            } else if has_chapters {
                (ChapterKind::UnnumberedChapter, heading.words.clone())
            } else {
                (ChapterKind::Chapter, heading.words.clone())
            };
            Some(Label {
                kind,
                title: Some(title),
            })
        }) else {
            continue;
        };
        // A label alone, with its title in the heading below it.
        let mut length = 1;
        if label.title.is_none() && takes_title(label.kind) {
            let next = found.get(index).filter(|next| {
                let between = &pieces[heading.at + 1..next.at];
                let after = found.get(index + 1);
                // Below a Part, a heading of the chapters is a chapter.
                let is_only = next.level == heading.level
                    || (next.level != level && after.is_none_or(|after| after.level < next.level));
                next.label.is_none()
                    && next.level >= heading.level
                    && is_only
                    && between.iter().all(|piece| matches!(piece, Piece::Blank))
            });
            if let Some(next) = next {
                label.title = Some(next.words.clone());
                length = next.at + 1 - heading.at;
                index += 1;
            }
        }
        openings.push(Opening {
            at: heading.at,
            length,
            label,
        });
    }
    (book, openings)
}

fn takes_title(kind: ChapterKind) -> bool {
    kind.tells_story() || kind == ChapterKind::Part
}

/// Whether the first heading is the title of the book: it opens the document, nothing
/// but a title page is between it and the next heading, and it stands above the others
/// or before numbered ones.
fn is_book_title(pieces: &[Piece], found: &[Heading]) -> bool {
    let [first, others @ ..] = found else {
        return false;
    };
    let Some(next) = others.first() else {
        return false;
    };
    let is_text = |piece: &&Piece| !matches!(piece, Piece::Blank | Piece::PageBreak);
    let between: Vec<&Piece> = pieces[first.at + 1..next.at]
        .iter()
        .filter(is_text)
        .collect();
    let is_short = |piece: &&Piece| match piece {
        Piece::Text(text) => {
            text.lines.len() <= TITLE_PAGE && text.lines.iter().all(|line| line.len() <= SHORT)
        }
        _ => false,
    };
    let is_above = others.iter().all(|other| other.level > first.level);
    let before_numbers = || {
        let labelled = others.iter().filter_map(|other| other.label.as_ref());
        next.label.is_some()
            && labelled
                .into_iter()
                .any(|label| label.kind == ChapterKind::Chapter)
    };
    first.label.is_none()
        && !pieces[..first.at].iter().any(|piece| is_text(&piece))
        && between.len() <= TITLE_PAGE
        && between.iter().all(is_short)
        && (is_above || (next.level == first.level && before_numbers()))
}

/// The level of the headings that open chapters. A heading that says what it is opens
/// its page at any level.
fn chapter_level(pieces: &[Piece], found: &[Heading]) -> Option<u8> {
    let of = |kind| {
        let is_kind =
            move |heading: &&Heading| heading.label.as_ref().is_some_and(|l| l.kind == kind);
        found.iter().filter(is_kind).map(|heading| heading.level)
    };
    if let Some(level) = of(ChapterKind::Chapter).max() {
        return Some(level);
    }
    let unlabelled = || {
        let is_free = |heading: &&Heading| heading.label.is_none();
        found.iter().filter(is_free).map(|heading| heading.level)
    };
    if let Some(part) = of(ChapterKind::Part).max() {
        let below = unlabelled().filter(|level| *level > part).min();
        return below.or(Some(part));
    }
    let top = unlabelled()
        .min()
        .or(found.first().map(|heading| heading.level))?;
    // Several headings with others directly below them, and no text of their own, are
    // Parts without the word.
    let mut parts = 0;
    let is_part = |pair: &[Heading]| pair[0].level == top && pair[1].level > top;
    for pair in found.windows(2) {
        if pair[0].level == top && pair[0].label.is_none() {
            let mut between = pieces[pair[0].at + 1..pair[1].at].iter();
            if !is_part(pair) || !between.all(|piece| matches!(piece, Piece::Blank)) {
                return Some(top);
            }
            parts += 1;
        }
    }
    let below = unlabelled().filter(|level| *level > top).min();
    let last = found.last().is_some_and(|heading| heading.level > top);
    Some(below.filter(|_| parts > 1 && last).unwrap_or(top))
}

/// Whether the chapters at `level` carry their numbers in their headings, counting up
/// from the first or again from 1.
fn are_numbered(found: &[Heading], level: u8) -> bool {
    let chapters = found
        .iter()
        .filter(|h| h.level == level && h.label.is_none());
    let numbers: Vec<u32> = chapters
        .filter_map(|heading| leading_number(&heading.words))
        .map(|(number, _)| number)
        .collect();
    count_up(&numbers)
}

fn count_up(numbers: &[u32]) -> bool {
    let follows = |pair: &[u32]| pair[1] == pair[0] + 1 || pair[1] == 1;
    numbers.len() > 1 && numbers.windows(2).all(follows)
}

/// The pages that paragraphs open: "Chapter 3", or numbers that count up.
fn line_openings(pieces: &[Piece]) -> Vec<Opening> {
    let short = |piece: &Piece| match piece {
        Piece::Text(text) if text.look == Look::Prose => text.single_line(),
        _ => None,
    };
    let lines: Vec<(usize, String)> = pieces
        .iter()
        .enumerate()
        .filter_map(|(at, piece)| Some((at, short(piece)?)))
        .collect();
    let labelled = |(at, line): &(usize, String)| {
        Some(Opening {
            at: *at,
            length: 1,
            label: read(line, Trust::Line)?,
        })
    };
    let mut openings: Vec<Opening> = lines.iter().filter_map(labelled).collect();
    let is_chapter = |opening: &Opening| opening.label.kind == ChapterKind::Chapter;
    if !openings.iter().any(is_chapter) {
        // Any other name of a page can be a word of the text, unless there are chapters.
        let numbers: Vec<(usize, u32)> = lines
            .iter()
            .filter_map(|(at, line)| Some((*at, bare_number(line)?)))
            .collect();
        let values: Vec<u32> = numbers.iter().map(|(_, number)| *number).collect();
        if values.first() == Some(&1) && count_up(&values) {
            openings.extend(numbers.iter().map(|(at, _)| Opening {
                at: *at,
                length: 1,
                label: Label {
                    kind: ChapterKind::Chapter,
                    title: None,
                },
            }));
            openings.sort_by_key(|opening| opening.at);
        } else {
            let is_sure = |opening: &Opening| {
                let kind = opening.label.kind;
                kind == ChapterKind::Part
                    || matches!(kind, ChapterKind::Prologue | ChapterKind::Epilogue)
            };
            openings.retain(is_sure);
        }
    }
    add_titles_below(pieces, &mut openings);
    openings
}

/// Gives the chapters of `openings` the line below them as their title, when every one
/// of them has a line there that looks like one.
fn add_titles_below(pieces: &[Piece], openings: &mut [Opening]) {
    let starts: Vec<usize> = openings.iter().map(|opening| opening.at).collect();
    let below = |opening: &Opening| {
        let mut following = pieces.iter().enumerate().skip(opening.at + 1);
        let (at, piece) = following.find(|(_, piece)| !matches!(piece, Piece::Blank))?;
        let Piece::Text(text) = piece else {
            return None;
        };
        let line = text
            .single_line()
            .filter(|line| line.chars().count() <= SHORT)?;
        let is_sentence = line.ends_with(['.', '!', '?', '…', ',', ';', ':', '»', '”', '"'])
            || line.starts_with(['«', '“', '"', '—', '–', '-', '‘', '\'']);
        // Something has to be left for the text of the chapter.
        let next = pieces.iter().enumerate().skip(at + 1);
        let has_text = next
            .take_while(|(at, _)| !starts.contains(at))
            .any(|(_, piece)| matches!(piece, Piece::Text(_) | Piece::Block(_)));
        (!is_sentence && has_text && !starts.contains(&at)).then_some((at, line))
    };
    let is_untitled = |opening: &Opening| {
        opening.label.kind == ChapterKind::Chapter && opening.label.title.is_none()
    };
    let titles: Vec<Option<(usize, String)>> = openings
        .iter()
        .map(|opening| is_untitled(opening).then(|| below(opening)).flatten())
        .collect();
    let untitled = openings
        .iter()
        .filter(|opening| is_untitled(opening))
        .count();
    if untitled < 2 || titles.iter().flatten().count() < untitled {
        return;
    }
    for (opening, title) in openings.iter_mut().zip(titles) {
        if let Some((at, line)) = title {
            opening.length = at + 1 - opening.at;
            opening.label.title = Some(line);
        }
    }
}

/// The pages after a page break; the first line of one is its title when it is short
/// and stands out.
fn page_break_openings(pieces: &[Piece]) -> Vec<Opening> {
    let mut openings = Vec::new();
    let is_text = |piece: &Piece| !matches!(piece, Piece::Blank | Piece::PageBreak | Piece::Break);
    let mut start = 0;
    for page in pieces.split_inclusive(|piece| *piece == Piece::PageBreak) {
        let first = page.iter().position(is_text);
        if let Some(first) = first {
            let title = match &page[first] {
                Piece::Text(text) if page[first + 1..].iter().any(is_text) => standing_out(text),
                _ => None,
            };
            openings.push(Opening {
                at: start + first,
                length: usize::from(title.is_some()),
                label: Label {
                    kind: ChapterKind::Chapter,
                    title,
                },
            });
        }
        start += page.len();
    }
    if openings.len() > 1 {
        openings
    } else {
        Vec::new()
    }
}

/// The words of a short line in the middle of the page or in bold.
fn standing_out(text: &Text) -> Option<String> {
    let line = text
        .single_line()
        .filter(|line| line.chars().count() <= SHORT)?;
    let is_bold = text.lines[0]
        .iter()
        .all(|styled| styled.marks.contains(&Mark::Strong));
    (is_bold || text.align == Some(Align::Center)).then_some(line)
}

/// The pages between the openings, and one for what comes before the first.
fn cut(pieces: Vec<Piece>, openings: &[Opening]) -> Vec<Draft> {
    let mut drafts = Vec::with_capacity(openings.len() + 1);
    let first = openings.first().map_or(pieces.len(), |opening| opening.at);
    let mut rest = pieces.into_iter();
    let before: Vec<Piece> = rest.by_ref().take(first).collect();
    if before.iter().any(is_written) {
        drafts.push(Draft {
            kind: if openings.is_empty() {
                ChapterKind::Chapter
            } else {
                kind_of_front(&before)
            },
            title: None,
            pieces: before,
        });
    }
    for (index, opening) in openings.iter().enumerate() {
        let end = openings.get(index + 1).map(|next| next.at - opening.at);
        let own = rest.by_ref().take(end.unwrap_or(usize::MAX));
        drafts.push(Draft {
            kind: opening.label.kind,
            title: opening.label.title.clone(),
            pieces: own.skip(opening.length).collect(),
        });
    }
    drafts
}

fn is_written(piece: &Piece) -> bool {
    match piece {
        Piece::Text(_) | Piece::Block(_) | Piece::Heading(..) => true,
        Piece::Title(_) | Piece::Break | Piece::Blank | Piece::PageBreak => false,
    }
}

/// What the page before the first chapter is.
fn kind_of_front(pieces: &[Piece]) -> ChapterKind {
    let is_notice = |piece: &Piece| match piece {
        Piece::Text(text) => text.lines.iter().any(|line| words_of(line).contains('©')),
        _ => false,
    };
    if pieces.iter().any(is_notice) {
        ChapterKind::Copyright
    } else {
        ChapterKind::UnnumberedChapter
    }
}

/// A book has one Contents, and it is generated: the list that was in the document is
/// left out. A page of that name with prose in it is a chapter.
fn set_contents_aside(drafts: &mut [Draft], notices: &mut Notices) {
    let mut has_contents = false;
    for draft in drafts {
        if draft.kind != ChapterKind::Contents {
            continue;
        }
        let is_entry = |piece: &Piece| match piece {
            Piece::Text(text) => text.lines.iter().all(|line| line.len() <= SHORT + 40),
            Piece::Block(_) => false,
            _ => true,
        };
        if has_contents || !draft.pieces.iter().all(is_entry) {
            draft.kind = ChapterKind::UnnumberedChapter;
            continue;
        }
        has_contents = true;
        if draft.pieces.iter().any(is_written) {
            notices.add(Notice::Contents);
        }
        draft.pieces.clear();
    }
}

/// Turns the headings left in a page into bold paragraphs.
fn soften_headings(pieces: &mut [Piece], notices: &mut Notices) {
    for piece in pieces {
        if let Piece::Heading(_, lines) = piece {
            let bold = |line: &String| {
                let mut styled = Vec::new();
                super::source::add_styled(&mut styled, line, &[Mark::Strong]);
                styled
            };
            let lines = lines.iter().map(bold).collect();
            *piece = Text::new(Look::Flush, None, lines).map_or(Piece::Blank, Piece::Text);
            notices.add(Notice::Subheadings);
        }
    }
}

/// How the empty lines of a document are used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spacing {
    /// Every paragraph has this many after it: more of them divide two scenes.
    Usual(usize),
    /// Most paragraphs have none after them: any divides two scenes.
    Rare,
}

impl Spacing {
    /// Reads it from the runs of empty lines between two paragraphs.
    pub(super) fn of(pieces: &[Piece]) -> Self {
        let mut runs: BTreeMap<usize, usize> = BTreeMap::new();
        let mut blanks = None;
        for piece in pieces {
            match piece {
                Piece::Blank => blanks = blanks.map(|count| count + 1),
                Piece::Text(_) | Piece::Block(_) => {
                    if let Some(count) = blanks {
                        *runs.entry(count).or_default() += 1;
                    }
                    blanks = Some(0);
                }
                _ => blanks = None,
            }
        }
        let gaps: usize = runs.values().sum();
        let without = runs.remove(&0).unwrap_or(0);
        // The most common run, the shortest of those.
        let usual = runs.iter().rev().max_by_key(|(_, times)| **times);
        match usual {
            Some((count, _)) if (gaps - without) * 4 >= gaps => Self::Usual(*count),
            _ => Self::Rare,
        }
    }

    /// Whether `count` empty lines between two paragraphs divide two scenes.
    pub(super) fn divides(self, count: usize) -> bool {
        match self {
            Self::Usual(usual) => count > usual,
            Self::Rare => count > 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::plain_text;
    use super::*;
    use ChapterKind::*;

    /// A document of these pieces: "# x" is a heading, "" an empty line, "=x" the
    /// title, "^" a page break and anything else a paragraph.
    fn source(lines: &[&str]) -> Source {
        let piece = |line: &&str| {
            let words = |line: &str| vec![line.trim().to_owned()];
            if line.is_empty() {
                return Piece::Blank;
            }
            if *line == "^" {
                return Piece::PageBreak;
            }
            if let Some(title) = line.strip_prefix('=') {
                return Piece::Title(words(title));
            }
            let level = line.bytes().take_while(|b| *b == b'#').count();
            if level > 0 && line[level..].starts_with(' ') {
                return Piece::Heading(u8::try_from(level).unwrap(), words(&line[level..]));
            }
            let mut source = plain_text::read(line.as_bytes()).unwrap();
            source.pieces.remove(0)
        };
        Source {
            pieces: lines.iter().map(piece).collect(),
            ..Source::default()
        }
    }

    /// The title of the book, and for each page its kind, title and paragraphs.
    fn divided(lines: &[&str]) -> (Option<String>, FoundBy, Vec<(ChapterKind, String, usize)>) {
        let divided = divide(&mut source(lines));
        let page = |draft: &Draft| {
            let texts = draft.pieces.iter().filter(|piece| is_written(piece));
            let title = draft.title.clone().unwrap_or_default();
            (draft.kind, title, texts.count())
        };
        let pages = divided.drafts.iter().map(page).collect();
        (divided.title, divided.found_by, pages)
    }

    #[track_caller]
    fn check(
        lines: &[&str],
        title: Option<&str>,
        by: FoundBy,
        pages: &[(ChapterKind, &str, usize)],
    ) {
        let (found_title, found_by, found) = divided(lines);
        let found: Vec<_> = found.iter().map(|(k, t, n)| (*k, t.as_str(), *n)).collect();
        assert_eq!(
            (found_title.as_deref(), found_by, &*found),
            (title, by, pages)
        );
    }

    #[test]
    fn headings_of_one_level_are_chapters() {
        let pages = [(Chapter, "Il ponte", 2), (Chapter, "La piena", 1)];
        check(
            &["# Il ponte", "Uno.", "Due.", "# La piena", "Tre."],
            None,
            FoundBy::Headings,
            &pages,
        );
        check(
            &["# Il ponte", "Uno."],
            None,
            FoundBy::Headings,
            &[(Chapter, "Il ponte", 1)],
        );
    }

    #[test]
    fn a_heading_above_the_others_is_the_title() {
        let pages = [(Chapter, "Uno", 1), (Chapter, "Due", 1)];
        check(
            &["# Libro", "## Uno", "a", "## Due", "b"],
            Some("Libro"),
            FoundBy::Headings,
            &pages,
        );
        check(
            &["=Libro", "# Uno", "a", "# Due", "b"],
            Some("Libro"),
            FoundBy::Headings,
            &pages,
        );
        // Its page stays, apart from the title.
        check(
            &[
                "# Libro",
                "di Anna Neri",
                "## Capitolo 1",
                "a",
                "## Capitolo 2",
                "b",
            ],
            Some("Libro"),
            FoundBy::Headings,
            &[
                (UnnumberedChapter, "", 1),
                (Chapter, "", 1),
                (Chapter, "", 1),
            ],
        );
        check(
            &["# Libro", "# Capitolo 1", "a", "# Capitolo 2", "b"],
            Some("Libro"),
            FoundBy::Headings,
            &[(Chapter, "", 1), (Chapter, "", 1)],
        );
    }

    #[test]
    fn parts_hold_chapters_with_or_without_the_word() {
        let named = [
            "# Parte prima",
            "## Uno",
            "a",
            "## Due",
            "b",
            "# Parte seconda",
            "## Tre",
            "c",
        ];
        check(
            &named,
            None,
            FoundBy::Headings,
            &[
                (Part, "", 0),
                (Chapter, "Uno", 1),
                (Chapter, "Due", 1),
                (Part, "", 0),
                (Chapter, "Tre", 1),
            ],
        );
        check(
            &[
                "# Inverno",
                "## Uno",
                "a",
                "## Due",
                "b",
                "# Estate",
                "## Tre",
                "c",
            ],
            None,
            FoundBy::Headings,
            &[
                (Part, "Inverno", 0),
                (Chapter, "Uno", 1),
                (Chapter, "Due", 1),
                (Part, "Estate", 0),
                (Chapter, "Tre", 1),
            ],
        );
        // A chapter before the first Part is as good as one in it.
        check(
            &[
                "# Chapter 1",
                "a",
                "# Part One",
                "## Chapter 2",
                "b",
                "# Interlude",
                "c",
            ],
            None,
            FoundBy::Headings,
            &[
                (Chapter, "", 1),
                (Part, "", 0),
                (Chapter, "", 1),
                (UnnumberedChapter, "Interlude", 1),
            ],
        );
    }

    #[test]
    fn headings_below_the_chapters_stay_in_the_text() {
        let lines = [
            "# Uno",
            "a",
            "## Mattina",
            "b",
            "# Due",
            "c",
            "## Sera",
            "d",
        ];
        check(
            &lines,
            None,
            FoundBy::Headings,
            &[(Chapter, "Uno", 3), (Chapter, "Due", 3)],
        );
        let mut source = source(&lines);
        divide(&mut source);
        assert_eq!(
            source.notices.iter().collect::<Vec<_>>(),
            [(Notice::Subheadings, 2)]
        );
    }

    #[test]
    fn a_title_can_have_a_heading_or_a_line_of_its_own() {
        let pages = [(Chapter, "Il ponte", 1), (Chapter, "La piena", 1)];
        check(
            &[
                "# Capitolo 1",
                "# Il ponte",
                "a",
                "# Capitolo 2",
                "# La piena",
                "b",
            ],
            None,
            FoundBy::Headings,
            &pages,
        );
        check(
            &[
                "# Capitolo 1",
                "## Il ponte",
                "a",
                "# Capitolo 2",
                "## La piena",
                "b",
            ],
            None,
            FoundBy::Headings,
            &pages,
        );
        check(
            &[
                "CAPITOLO 1",
                "",
                "Il ponte",
                "",
                "a.",
                "",
                "CAPITOLO 2",
                "",
                "La piena",
                "",
                "b.",
            ],
            None,
            FoundBy::Lines,
            &pages,
        );
        // One chapter whose text starts with a sentence: none has a title.
        check(
            &[
                "Capitolo 1",
                "Il ponte",
                "a.",
                "Capitolo 2",
                "Era tardi.",
                "b.",
            ],
            None,
            FoundBy::Lines,
            &[(Chapter, "", 2), (Chapter, "", 2)],
        );
    }

    #[test]
    fn numbers_in_the_headings_are_not_part_of_the_titles() {
        check(
            &[
                "# 1. Il ponte",
                "a",
                "# Intermezzo",
                "b",
                "# 2. La piena",
                "c",
            ],
            None,
            FoundBy::Headings,
            &[
                (Chapter, "Il ponte", 1),
                (UnnumberedChapter, "Intermezzo", 1),
                (Chapter, "La piena", 1),
            ],
        );
        check(
            &["# 1", "a", "# 2", "b"],
            None,
            FoundBy::Headings,
            &[(Chapter, "", 1), (Chapter, "", 1)],
        );
        check(
            &["# 7 giorni", "a", "# 1984", "b"],
            None,
            FoundBy::Headings,
            &[(Chapter, "7 giorni", 1), (Chapter, "1984", 1)],
        );
    }

    #[test]
    fn lines_open_chapters_when_no_heading_does() {
        check(
            &[
                "Prologo",
                "a.",
                "Capitolo 1: Il ponte",
                "b.",
                "Capitolo 2: La piena",
                "c.",
                "Ringraziamenti",
                "d.",
            ],
            None,
            FoundBy::Lines,
            &[
                (Prologue, "", 1),
                (Chapter, "Il ponte", 1),
                (Chapter, "La piena", 1),
                (Acknowledgments, "", 1),
            ],
        );
        // The only heading is the title of the book.
        check(
            &["# Libro", "Capitolo 1", "a.", "Capitolo 2", "b."],
            None,
            FoundBy::Lines,
            &[
                (UnnumberedChapter, "", 1),
                (Chapter, "", 1),
                (Chapter, "", 1),
            ],
        );
        check(
            &["1", "a.", "2", "b.", "3", "c."],
            None,
            FoundBy::Lines,
            &[(Chapter, "", 1); 3],
        );
        // Numbers that do not count up, and a word that is also the name of a page.
        for lines in [["12", "a.", "7", "b."], ["a.", "Dedica", "b.", "c."]] {
            check(&lines, None, FoundBy::Nothing, &[(Chapter, "", 4)]);
        }
    }

    #[test]
    fn page_breaks_are_the_last_resort() {
        check(
            &["a.", "^", "b.", "", "^", "^", "c."],
            None,
            FoundBy::PageBreaks,
            &[(Chapter, "", 1); 3],
        );
        check(
            &["a.", "b.", "^"],
            None,
            FoundBy::Nothing,
            &[(Chapter, "", 2)],
        );
        check(&[], None, FoundBy::Nothing, &[(Chapter, "", 0)]);
    }

    #[test]
    fn the_contents_are_generated_and_the_front_page_is_kept() {
        check(
            &[
                "© 2026 Anna Neri",
                "# Indice",
                "Uno 3",
                "Due 9",
                "# Uno",
                "a",
                "# Due",
                "b",
            ],
            None,
            FoundBy::Headings,
            &[
                (Copyright, "", 1),
                (Contents, "", 0),
                (Chapter, "Uno", 1),
                (Chapter, "Due", 1),
            ],
        );
    }

    #[test]
    fn the_use_of_empty_lines_is_read_from_the_whole_text() {
        let of = |lines: &[&str]| Spacing::of(&source(lines).pieces);
        assert_eq!(of(&["a", "", "b", "", "", "c", "", "d"]), Spacing::Usual(1));
        assert_eq!(of(&["a", "b", "c", "d", "e", "", "f"]), Spacing::Rare);
        assert_eq!(of(&["a", "b"]), Spacing::Rare);
        assert!(Spacing::Usual(1).divides(2) && !Spacing::Usual(1).divides(1));
        assert!(Spacing::Rare.divides(1) && !Spacing::Rare.divides(0));
    }
}
