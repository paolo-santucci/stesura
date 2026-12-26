//! Replacing what a search found (FIND-01).
//!
//! The session looks for the hits itself and never takes the word of its caller
//! for where they are, so a list that is older than the text cannot damage it.

use super::*;
use crate::manuscript::{chapter_hits, ChapterChange, ChapterDocument, Hit, HitPlace, Query};
use std::ops::Range;

/// What a replacement did.
#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub struct Replaced {
    /// The edit for the views and the history. The caret stays with the text it
    /// was in.
    pub outcome: EditOutcome,
    /// How many hits were replaced.
    pub replaced: usize,
    /// How many were left alone, because this build does not edit the content
    /// around them.
    pub refused: usize,
}

impl EditingSession {
    /// Replaces one hit of `query` with `text`, as one closed history entry. The
    /// text takes the look of the first character it stands in for. Memory only.
    ///
    /// `caret` is where the caret is now: Undo puts it back there. A hit in a
    /// title is only found, never replaced.
    ///
    /// # Errors
    /// Nothing changes on error: [`Error::InvalidLocation`] when the text no
    /// longer holds `hit`, [`Error::UnsupportedText`] when the text of a chapter
    /// cannot hold `text`.
    pub fn replace_hit(
        &mut self,
        query: &Query,
        hit: &Hit,
        text: &str,
        caret: Position,
    ) -> Result<Replaced> {
        let chapters = self.live.chapters();
        let chapter = chapters.iter().find(|chapter| chapter.id() == hit.chapter);
        let chapter = chapter.ok_or(Error::InvalidLocation)?;
        if !chapter_hits(chapter, query).contains(hit) {
            return Err(Error::InvalidLocation);
        }
        self.replace_found(std::slice::from_ref(hit), text, caret)
    }

    /// Replaces every hit of `query` in the text of the book, as one closed
    /// history entry: one Undo brings all of them back. Otherwise as
    /// [`EditingSession::replace_hit`].
    ///
    /// # Errors
    /// [`Error::UnsupportedText`] when the text of a chapter cannot hold `text`;
    /// nothing changes then.
    pub fn replace_every_hit(
        &mut self,
        query: &Query,
        text: &str,
        caret: Position,
    ) -> Result<Replaced> {
        let hits = self.live.find(query);
        self.replace_found(&hits, text, caret)
    }

    /// Replaces `hits`, which the live text holds in this order.
    fn replace_found(&mut self, hits: &[Hit], text: &str, caret: Position) -> Result<Replaced> {
        let mut live = self.live.clone();
        let grown_by = text.chars().count();
        let mut after = caret;
        let mut changes = Vec::new();
        let (mut replaced, mut refused) = (0, 0);
        for chapter in self.live.chapters() {
            let ranges = text_ranges(hits, chapter.id());
            if ranges.is_empty() {
                continue;
            }
            let mut edited = ChapterDocument::clone(chapter);
            let done = edited.replace_in_place(&ranges, text)?;
            replaced += done.len();
            refused += ranges.len() - done.len();
            let (Some(first), Some(last)) = (done.first(), done.last()) else {
                continue;
            };
            if edited == **chapter {
                continue;
            }
            // One change for the whole stretch: the views then write it once.
            let old = first.start..last.end;
            let gone: usize = done.iter().map(ExactSizeIterator::len).sum();
            changes.push(ChapterChange {
                chapter: chapter.id(),
                new_len: old.len() - gone + done.len() * grown_by,
                old,
            });
            if caret.chapter == chapter.id() {
                after.offset = moved_offset(caret.offset, &done, grown_by);
            }
            live.replace_shared(chapter, &Arc::new(edited));
        }
        let outcome = if changes.is_empty() {
            EditOutcome::Unchanged
        } else {
            self.record_passage_edit(live, caret, after, changes)
        };
        Ok(Replaced {
            outcome,
            replaced,
            refused,
        })
    }
}

/// The ranges of the hits in the text of `chapter`; those in its title are left
/// out.
fn text_ranges(hits: &[Hit], chapter: Uuid) -> Vec<Range<usize>> {
    let hits = hits.iter().filter(|hit| hit.chapter == chapter);
    hits.filter_map(|hit| match &hit.place {
        HitPlace::Text(range) => Some(range.clone()),
        HitPlace::Title(_) => None,
    })
    .collect()
}

/// Where `offset` is once each of the ascending `ranges` became `new_len`
/// scalars. A place inside a range goes to its start.
fn moved_offset(offset: usize, ranges: &[Range<usize>], new_len: usize) -> usize {
    let mut moved = offset;
    for range in ranges.iter().take_while(|range| range.start < offset) {
        moved = if range.end <= offset {
            moved - range.len() + new_len
        } else {
            moved - (offset - range.start)
        };
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::super::tests::run;
    use super::*;
    use crate::manuscript::SearchOptions;
    use crate::storage::{reset_storage_calls, storage_calls_on_this_thread};
    use std::fs;

    struct Rig {
        _root: tempfile::TempDir,
        chapters: Vec<Uuid>,
        session: EditingSession,
    }

    /// A session on a book with one chapter for each Markdown source.
    fn rig(sources: &[&str]) -> Rig {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        for _ in 1..sources.len() {
            library.append_chapter(&mut book, None, "seed").unwrap();
        }
        let id = book.manifest.book.id;
        let chapters: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
        let folder = root.path().join("books").join(id.to_string());
        for (chapter, source) in chapters.iter().zip(sources) {
            let file = folder.join("manuscript").join(format!("{chapter}.md"));
            fs::write(file, source).unwrap();
        }
        let session = EditingSession::open(library, id).unwrap();
        Rig {
            _root: root,
            chapters,
            session,
        }
    }

    impl Rig {
        fn at(&self, chapter: usize, offset: usize) -> Position {
            Position {
                chapter: self.chapters[chapter],
                offset,
            }
        }

        fn sources(&self) -> Vec<String> {
            let chapters = self.session.manuscript().chapters().iter();
            chapters
                .map(|chapter| crate::markdown::serialise_chapter(chapter))
                .collect()
        }

        fn change(&self, chapter: usize, old: Range<usize>, new_len: usize) -> ChapterChange {
            ChapterChange {
                chapter: self.chapters[chapter],
                old,
                new_len,
            }
        }
    }

    fn query(text: &str) -> Query {
        Query::new(text, SearchOptions::default())
    }

    fn applied(replaced: &Replaced) -> (Position, &ChangeReport) {
        match &replaced.outcome {
            EditOutcome::Applied { caret, report } => (*caret, report),
            other => panic!("nothing was applied: {other:?}"),
        }
    }

    #[test]
    fn every_hit_is_replaced_and_one_undo_brings_all_of_them_back() {
        let sources = [
            "Un lume e un **lume**.\n",
            "Niente.\n",
            "Lume, l’*allume*.\n",
        ];
        let mut rig = rig(&sources);
        let caret = rig.at(0, 9);
        reset_storage_calls();
        let done = rig
            .session
            .replace_every_hit(&query("lume"), "faro 🌱", caret)
            .unwrap();
        assert_eq!(storage_calls_on_this_thread(), 0);
        assert_eq!((done.replaced, done.refused), (4, 0));
        let (after, report) = applied(&done);
        // One range for each chapter, in the text it had.
        let changes = [rig.change(0, 3..17, 18), rig.change(2, 0..14, 18)];
        assert_eq!(report.chapters, changes);
        assert!(!report.structure_changed);
        // The caret stays after the same word, two scalars further on.
        assert_eq!(after, rig.at(0, 11));
        let new = [
            "Un faro 🌱 e un **faro 🌱**.\n",
            "Niente.\n",
            "faro 🌱, l’*alfaro 🌱*.\n",
        ];
        assert_eq!(rig.sources(), new);

        let undone = rig.session.undo().unwrap().unwrap();
        assert_eq!(undone.caret, caret);
        assert_eq!(rig.sources(), sources);
        assert!(!rig.session.can_undo());
        rig.session.redo().unwrap().unwrap();
        assert_eq!(rig.sources(), new);
    }

    #[test]
    fn one_hit_is_replaced_and_the_others_stay() {
        let mut rig = rig(&["Un lume, un lume.\n"]);
        let query = query("lume");
        let hits = rig.session.manuscript().find(&query);
        let caret = rig.at(0, 14);
        let done = rig
            .session
            .replace_hit(&query, &hits[1], "sole nero", caret)
            .unwrap();
        assert_eq!((done.replaced, done.refused), (1, 0));
        // A caret inside the word goes to its start.
        assert_eq!(applied(&done).0, rig.at(0, 12));
        assert_eq!(rig.sources(), ["Un lume, un sole nero.\n"]);
        assert_eq!(rig.session.undo().unwrap().unwrap().caret, caret);
        assert_eq!(rig.sources(), ["Un lume, un lume.\n"]);
    }

    #[test]
    fn a_hit_the_text_no_longer_holds_is_refused() {
        let mut rig = rig(&["Un lume.\n"]);
        let lume = query("lume");
        let hits = rig.session.manuscript().find(&lume);
        let start = rig.at(0, 0);
        let typed = TextEdit {
            start,
            end: start,
            text: "Oh! ",
            source: EditSource::Paste,
        };
        let _ = rig.session.replace(typed).unwrap();
        let refused = rig.session.replace_hit(&lume, &hits[0], "faro", start);
        assert!(matches!(refused, Err(Error::InvalidLocation)));
        assert_eq!(rig.sources(), ["Oh! Un lume.\n"]);
    }

    #[test]
    fn protected_content_is_counted_and_left() {
        let mut rig = rig(&["Un lume e `lume`.\n"]);
        let start = rig.at(0, 0);
        let lume = query("lume");
        let done = rig.session.replace_every_hit(&lume, "faro", start).unwrap();
        assert_eq!((done.replaced, done.refused), (1, 1));
        assert_eq!(rig.sources(), ["Un faro e `lume`.\n"]);
    }

    #[test]
    fn a_title_is_found_and_never_replaced() {
        let mut rig = rig(&["Un lume.\n"]);
        let chapter = rig.chapters[0];
        let title = StructuralRequest::Rename {
            chapter,
            title: Some("Il lume".to_owned()),
        };
        let _ = run(&mut rig.session, title);
        let lume = query("lume");
        let hits = rig.session.manuscript().find(&lume);
        assert!(matches!(hits[0].place, HitPlace::Title(_)));
        let start = rig.at(0, 0);
        let one = rig.session.replace_hit(&lume, &hits[0], "faro", start);
        assert_eq!(one.unwrap().outcome, EditOutcome::Unchanged);
        let all = rig.session.replace_every_hit(&lume, "faro", start).unwrap();
        assert_eq!((all.replaced, all.refused), (1, 0));
        let live = rig.session.manuscript();
        assert_eq!(live.chapters()[0].title(), Some("Il lume"));
    }

    #[test]
    fn a_replacement_that_changes_nothing_leaves_no_entry() {
        let mut rig = rig(&["Un lume.\n"]);
        let start = rig.at(0, 0);
        for (find, text) in [("lume", "lume"), ("buio", "luce"), ("", "x")] {
            let done = rig.session.replace_every_hit(&query(find), text, start);
            assert_eq!(done.unwrap().outcome, EditOutcome::Unchanged);
        }
        assert!(!rig.session.can_undo());
    }

    #[test]
    fn text_a_chapter_cannot_hold_changes_nothing() {
        let mut rig = rig(&["Un lume.\n"]);
        let start = rig.at(0, 0);
        let refused = rig.session.replace_every_hit(&query("lume"), "a\nb", start);
        assert!(matches!(refused, Err(Error::UnsupportedText)));
        assert_eq!(rig.sources(), ["Un lume.\n"]);
        assert!(!rig.session.can_undo());
    }
}
