//! The outline of a book, read from the manuscript (OUT-01, OUT-02).
//!
//! There is no stored outline: chapters come from the manifest, sections from the
//! breaks in the text, and sketches from the notes. Every view of the structure
//! reads this one model, so none can disagree with the text.

use super::{count_words, Manuscript, Position};
use crate::document::model::{Block, ChapterDocument, ScriptElement, SectionId, SectionMark};
use crate::document::scene::SectionStart;
use crate::document::script::speaker;
use crate::document::{ItemLists, SectionNote};
use crate::page_kind::{ChapterKind, PageRole};
use std::ops::Range;
use uuid::Uuid;

/// Scalars of a section's text that [`OutlineSection::opening`] keeps at most.
const OPENING_CHARS: usize = 160;
/// The mark of a break or a placeholder in the visible text.
const OBJECT: char = '\u{FFFC}';

/// A section by its place: an unmarked one has no other name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SectionPlace {
    pub chapter: Uuid,
    /// Zero-based, in reading order.
    pub index: usize,
}

/// One section as the outline shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineSection {
    pub place: SectionPlace,
    /// Zero-based among the sections the chapter lists, which its letter counts:
    /// see [`OutlineChapter::sections`].
    pub ordinal: usize,
    /// The identity, once the section has one.
    pub id: Option<SectionId>,
    /// Scalar offset of the first letter in the chapter.
    pub start: usize,
    pub words: usize,
    /// The sketch, empty when there is none.
    pub sketch: String,
    /// The author closed the sketch beside the text.
    pub dismissed: bool,
    /// The first words of the text on one line, empty while there are none. Those of a
    /// scene of a screenplay are after its heading.
    pub opening: String,
    /// What a scene of a screenplay says of itself; `None` for a section of prose.
    pub scene: Option<SceneHead>,
}

/// The heading of a scene and who speaks in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SceneHead {
    /// Empty while it is not written.
    pub heading: String,
    /// The names in the order in which they speak, each once and without what follows it
    /// in parentheses.
    pub cast: Vec<String>,
}

/// A sketch that stands on the page: in place of the text of a section that has
/// none, or under the text the author is writing from it, until they close it
/// (OUT-08). It is no part of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageSketch {
    pub section: SectionId,
    pub chapter: Uuid,
    /// Scalar offset in the chapter of the first letter of the section.
    pub start: usize,
    /// Scalar offset of the end of its text.
    pub end: usize,
    /// The section has no text yet.
    pub is_blank: bool,
    pub text: String,
}

/// One chapter as the outline shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineChapter {
    pub id: Uuid,
    pub title: Option<String>,
    /// What the page is in the book, with its number.
    pub role: PageRole,
    pub words: usize,
    /// The sketch, empty when there is none.
    pub sketch: String,
    /// The first words of the text the chapter itself stands for, on one line:
    /// the one before its first section. Empty while there are none.
    pub opening: String,
    /// The sections. The text before the first break is the chapter's own, not a
    /// section, until the author makes one of it: see [`Manuscript::outline_of`].
    pub sections: Vec<OutlineSection>,
    /// The parts the breaks cut the text in, listed or not: one more than the
    /// breaks, and so the index of a section added at the end.
    pub parts: usize,
}

impl OutlineChapter {
    /// The section at `place`, or `None` when the chapter does not list it.
    #[must_use]
    pub fn section(&self, place: SectionPlace) -> Option<&OutlineSection> {
        self.sections.iter().find(|section| section.place == place)
    }

    /// The section that holds `offset`; a break belongs to the section it opens.
    /// `None` in the text that is the chapter's own.
    #[must_use]
    pub fn section_at(&self, offset: usize) -> Option<&OutlineSection> {
        let after = |section: &&OutlineSection| {
            // The caret is in a section from its break on, and in a scene from its heading.
            let ahead = usize::from(section.scene.is_none());
            section.place.index == 0 || section.start <= offset.saturating_add(ahead)
        };
        self.sections.iter().rev().find(after)
    }
}

impl Manuscript {
    /// The outline of the whole book, in reading order.
    #[must_use]
    pub fn outline(&self) -> Vec<OutlineChapter> {
        self.chapters()
            .iter()
            .zip(self.page_roles())
            .map(|(chapter, role)| self.outline_entry(chapter, role))
            .collect()
    }

    /// The outline that `pages` would have in this book, before the chapter `index` or
    /// at the end: with the numbers they get there. The book stays as it is.
    ///
    /// The identifiers of `pages` have to be new to the book.
    #[must_use]
    pub fn outline_of_added(&self, pages: &Self, index: usize) -> Vec<OutlineChapter> {
        let index = index.min(self.chapters().len());
        let mut chapters = self.chapters().to_vec();
        chapters.splice(index..index, pages.chapters().iter().cloned());
        let book = self.with_chapters(chapters);
        let roles = book.page_roles().into_iter().skip(index);
        let added = pages.chapters().iter().zip(roles);
        added
            .map(|(chapter, role)| book.outline_entry(chapter, role))
            .collect()
    }

    /// The outline of one chapter, or `None` when the book does not hold it.
    ///
    /// The text before the first break belongs to the chapter, as in NEO, so a
    /// chapter without breaks lists no section. It is a section of its own only when
    /// the author made one of it: it has a sketch, or is still waiting for its first
    /// words.
    #[must_use]
    pub fn outline_of(&self, chapter: Uuid) -> Option<OutlineChapter> {
        let mut chapters = self.chapters().iter();
        let found = chapters.find(|candidate| candidate.id() == chapter)?;
        Some(self.outline_entry(found, self.role_of(chapter)?))
    }

    /// The sketches that stand on the page, in reading order: those of sections
    /// that the author has not closed. Only chapters with one are read.
    #[must_use]
    pub fn page_sketches(&self) -> Vec<PageSketch> {
        let open = |record: &&SectionNote| !record.dismissed && record.card.offsets().len() > 0;
        if !self.items().sections().iter().any(|record| open(&record)) {
            return Vec::new();
        }
        let mut found = Vec::new();
        for chapter in self.chapters() {
            // The pages of a screenplay hold nothing but the screenplay.
            if chapter.kind() == ChapterKind::Screenplay {
                continue;
            }
            let starts = chapter.section_starts();
            let marks = starts.iter().map(|start| start.mark);
            let holds = marks.into_iter().any(|mark| match mark {
                SectionMark::Marked(id) => self.items().section(id).is_some_and(|r| open(&r)),
                SectionMark::Unmarked => false,
            });
            if !holds {
                continue;
            }
            let text: Vec<char> = chapter.body().visible_text().chars().collect();
            for (index, own) in starts.iter().enumerate() {
                let SectionMark::Marked(id) = &own.mark else {
                    continue;
                };
                let Some(record) = self.items().section(*id).filter(|record| open(record)) else {
                    continue;
                };
                let own = extent_of(&starts, index, text.len());
                // Two breaks in a row, as another program may write them, leave no
                // line between them for the sketch to stand on.
                let next = starts.get(index + 1);
                if next.is_some_and(|next| next.opens < own.start + 1) {
                    continue;
                }
                found.push(PageSketch {
                    section: *id,
                    chapter: chapter.id(),
                    start: own.start,
                    end: own.end,
                    is_blank: text[own.clone()].iter().all(|c| c.is_whitespace()),
                    text: record.card.visible_text(),
                });
            }
        }
        found
    }

    /// The place of the first letter of section `id`, or `None` when no chapter
    /// holds the section.
    #[must_use]
    pub fn section_start(&self, id: SectionId) -> Option<Position> {
        self.chapters().iter().find_map(|chapter| {
            let starts = chapter.section_starts();
            let mark = SectionMark::Marked(id);
            let start = starts.iter().find(|start| start.mark == mark)?;
            Some(Position {
                chapter: chapter.id(),
                offset: start.text,
            })
        })
    }

    /// The text of the section at `place` in its chapter, without its break, or
    /// `None` when the chapter is not cut there.
    pub(crate) fn section_extent(&self, place: SectionPlace) -> Option<Range<usize>> {
        let mut chapters = self.chapters().iter();
        let chapter = chapters.find(|chapter| chapter.id() == place.chapter)?;
        let starts = chapter.section_starts();
        let len = chapter.body().offsets().len();
        (place.index < starts.len()).then(|| extent_of(&starts, place.index, len))
    }

    fn outline_entry(&self, chapter: &ChapterDocument, role: PageRole) -> OutlineChapter {
        let text: Vec<char> = chapter.body().visible_text().chars().collect();
        let mut sections = sections_of(chapter, &text, self.items());
        let words = sections.iter().map(|section| section.words).sum();
        let parts = sections.len();
        // What is before the first scene of a screenplay is no scene.
        let is_script = chapter.kind() == ChapterKind::Screenplay;
        let is_own = sections.first().is_some_and(|first| {
            let record = record_of(self.items(), first.id);
            is_script || record.is_none() || (first.sketch.is_empty() && first.words > 0)
        });
        let mut opening = String::new();
        if is_own {
            opening = sections.remove(0).opening;
            for section in &mut sections {
                section.ordinal -= 1;
            }
        }
        OutlineChapter {
            id: chapter.id(),
            title: chapter.title().map(str::to_owned),
            role,
            words,
            sketch: self
                .outline_note(chapter.id())
                .map(|note| note.text())
                .unwrap_or_default(),
            opening,
            sections,
            parts,
        }
    }
}

fn record_of(items: &ItemLists, id: Option<SectionId>) -> Option<&SectionNote> {
    id.and_then(|id| items.section(id))
}

/// The text of section `index` of a chapter whose text has `len` scalars.
fn extent_of(starts: &[SectionStart], index: usize, len: usize) -> Range<usize> {
    let start = starts[index].text;
    // The last letter precedes the separator before what opens the next section.
    let next = starts.get(index + 1);
    let end = next.map_or(len, |next| next.opens.saturating_sub(1));
    start..end.max(start)
}

/// Every part of `chapter`, whose visible text is `text`, as a section.
fn sections_of(chapter: &ChapterDocument, text: &[char], items: &ItemLists) -> Vec<OutlineSection> {
    let starts = chapter.section_starts();
    let is_script = chapter.kind() == ChapterKind::Screenplay;
    let mut scenes = is_script.then(|| scene_heads(chapter));
    let mut sections = Vec::with_capacity(starts.len());
    for (index, own_start) in starts.iter().enumerate() {
        let extent = extent_of(&starts, index, text.len());
        let start = extent.start;
        let own = &text[extent];
        let id = match own_start.mark {
            SectionMark::Marked(id) => Some(id),
            SectionMark::Unmarked => None,
        };
        let record = record_of(items, id);
        let scene = scenes
            .as_mut()
            .and_then(|scenes| scenes.get_mut(index)?.take());
        sections.push(OutlineSection {
            place: SectionPlace {
                chapter: chapter.id(),
                index,
            },
            ordinal: index,
            id,
            start,
            words: count_words(&own.iter().collect::<String>()),
            sketch: record
                .map(|record| record.card.visible_text())
                .unwrap_or_default(),
            dismissed: record.is_some_and(|record| record.dismissed),
            opening: opening(&own[heading_len(scene.as_ref())..]),
            scene,
        });
    }
    sections
}

/// The scene of each section of a screenplay, in order; `None` for what is before the
/// first.
fn scene_heads(chapter: &ChapterDocument) -> Vec<Option<SceneHead>> {
    let mut scenes = vec![None];
    for block in chapter.body().blocks() {
        let Block::Paragraph(paragraph) = block else {
            continue;
        };
        if block.opens().is_some() {
            scenes.push(Some(SceneHead {
                heading: paragraph.visible_text(),
                cast: Vec::new(),
            }));
        } else if paragraph.element() == Some(ScriptElement::Character) {
            let name = speaker(&paragraph.visible_text()).to_owned();
            if let Some(Some(scene)) = scenes.last_mut() {
                if !name.is_empty() && !scene.cast.contains(&name) {
                    scene.cast.push(name);
                }
            }
        }
    }
    scenes
}

/// The scalars before what follows the heading of `scene`: those of the heading and the
/// separator after it.
fn heading_len(scene: Option<&SceneHead>) -> usize {
    scene.map_or(0, |scene| scene.heading.chars().count())
}

/// The first words of `text` on one line, without the marks that are not words.
pub(super) fn opening(text: &[char]) -> String {
    // White space and marks may take room, so more is read than is kept.
    let head: String = text
        .iter()
        .take(OPENING_CHARS * 2)
        .map(|&c| if c == OBJECT { ' ' } else { c })
        .collect();
    let line = head.split_whitespace().collect::<Vec<_>>().join(" ");
    line.chars().take(OPENING_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::{parse_chapter, parse_item_body};

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(0x4000_8000_0000_0000_0000 + n)
    }

    fn book(source: &str, sketches: &[(u128, &str)]) -> Manuscript {
        let chapter = parse_chapter(id(1), Some("Title".into()), source);
        let mut book = Manuscript::new(vec![chapter]).unwrap();
        let records = sketches.iter().map(|(n, text)| SectionNote {
            id: SectionId::from_uuid(id(*n)),
            card: parse_item_body(text),
            dismissed: false,
        });
        let items = book.items().with_sections(records.collect()).unwrap();
        book.set_items(items);
        book
    }

    #[test]
    fn sections_come_from_the_breaks_with_their_words_and_sketches() {
        let source = format!(
            "One two\n\nthree\n\n***\n\n***\n\n[]{{#s-{}}}\n\nfour  five",
            id(9)
        );
        let outline = book(&source, &[(9, "He leaves")]).outline();
        let chapter = &outline[0];
        assert_eq!(
            (chapter.words, chapter.title.as_deref()),
            (5, Some("Title"))
        );
        assert_eq!(chapter.opening, "One two three");
        let seen: Vec<_> = chapter
            .sections
            .iter()
            .map(|s| (s.place.index, s.ordinal, s.words, s.sketch.as_str()))
            .collect();
        assert_eq!(seen, [(1, 0, 0, ""), (2, 1, 2, "He leaves")]);
        assert_eq!(chapter.sections[1].opening, "four five");
        assert_eq!(chapter.parts, 3);
    }

    #[test]
    fn the_text_before_the_first_break_is_a_section_only_with_a_sketch() {
        let source = format!("[]{{#s-{}}}\n\none\n\n***\n\ntwo", id(9));
        let seen = |sketches: &[(u128, &str)]| {
            let chapter = book(&source, sketches).outline().swap_remove(0);
            let sections = chapter.sections.iter();
            let sections: Vec<_> = sections.map(|s| (s.place.index, s.ordinal)).collect();
            (chapter.opening, sections)
        };
        assert_eq!(seen(&[]), ("one".to_owned(), vec![(1, 0)]));
        assert_eq!(seen(&[(9, "")]), ("one".to_owned(), vec![(1, 0)]));
        assert_eq!(seen(&[(9, "why")]), (String::new(), vec![(0, 0), (1, 1)]));
    }

    #[test]
    fn a_section_starts_at_its_first_letter_and_holds_the_offsets_after_it() {
        let book = book("ab\n\n***\n\ncd", &[]);
        let chapter = &book.outline()[0];
        let text: Vec<char> = book.project().text.chars().collect();
        assert_eq!(text[chapter.sections[0].start], 'c');
        let at = |offset| chapter.section_at(offset).map(|s| s.place.index);
        assert_eq!([at(0), at(2), at(5), at(7)], [None, None, Some(1), Some(1)]);
    }

    #[test]
    fn a_section_without_a_line_has_no_sketch_on_the_page() {
        let source = format!("ab\n\n***\n\n[]{{#s-{}}}\n\n***\n\ncd", id(8));
        let book = book(&source, &[(8, "nowhere")]);
        assert_eq!(book.outline()[0].parts, 3);
        assert_eq!(book.page_sketches(), []);
    }

    #[test]
    fn a_sketch_stands_on_the_page_until_it_is_closed() {
        let marked = |n: u128| format!("[]{{#s-{}}}", id(n));
        let source = format!(
            "ab\n\n***\n\n{}\n\ncd\n\nef\n\n***\n\n{}\n\n",
            marked(8),
            marked(9)
        );
        let mut book = book(&source, &[(8, "under"), (9, "in place")]);
        let text: Vec<char> = book.project().text.chars().collect();
        let seen: Vec<_> = book
            .page_sketches()
            .into_iter()
            .map(|s| {
                (
                    text[s.start..s.end].iter().collect::<String>(),
                    s.is_blank,
                    s.text,
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                ("cd\nef".to_owned(), false, "under".to_owned()),
                (String::new(), true, "in place".to_owned())
            ]
        );
        let mut sections = book.items().sections().to_vec();
        sections[0].dismissed = true;
        let items = book.items().with_sections(sections).unwrap();
        book.set_items(items);
        let left: Vec<_> = book.page_sketches().into_iter().map(|s| s.text).collect();
        assert_eq!(left, ["in place"]);
    }

    #[test]
    fn an_undivided_chapter_has_no_section_until_the_author_makes_one() {
        let marked = |text: &str| format!("[]{{#s-{}}}\n\n{text}", id(9));
        let shown = |source: &str, sketches: &[(u128, &str)]| {
            book(source, sketches).outline()[0].sections.len()
        };
        assert_eq!(shown("text", &[]), 0);
        assert_eq!(shown(&marked("text"), &[]), 0);
        assert_eq!(shown(&marked("text"), &[(9, "sketch")]), 1);
        assert_eq!(shown(&marked("text"), &[(9, "")]), 0);
        assert_eq!(shown(&marked(""), &[(9, "")]), 1);
    }
}
