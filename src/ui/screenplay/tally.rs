//! The scenes of a screenplay and how long they are (GOA-04), kept until the text changes.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use stesura_core::manuscript::{ChapterDocument, Manuscript, OutlineChapter, SectionPlace};
use stesura_core::page_style::ScriptStyle;
use stesura_core::screenplay::counts::{Eighths, ScriptCounts};
use uuid::Uuid;

/// One scene, as the BOOK pane lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Scene {
    pub(super) place: SectionPlace,
    /// Where its heading starts in the screenplay.
    pub(super) start: usize,
    /// Empty while it is not written.
    pub(super) heading: String,
    pub(super) length: Eighths,
}

/// What a screenplay holds.
pub(super) struct Counted {
    pub(super) chapter: Uuid,
    pub(super) scenes: Vec<Scene>,
    pub(super) counts: ScriptCounts,
}

impl Counted {
    fn new(page: &ChapterDocument, outline: OutlineChapter, style: ScriptStyle) -> Self {
        let counts = ScriptCounts::of(page.body(), style);
        let lengths = counts.scenes.iter().map(|scene| scene.length);
        let scenes = outline.sections.into_iter().zip(lengths);
        let scenes = scenes.map(|(section, length)| Scene {
            place: section.place,
            start: section.start,
            heading: section.scene.unwrap_or_default().heading,
            length,
        });
        Self {
            chapter: outline.id,
            scenes: scenes.collect(),
            counts,
        }
    }

    /// The index of the scene that holds the character `offset`; `None` before the first.
    pub(super) fn scene_at(&self, offset: usize) -> Option<usize> {
        self.scenes.iter().rposition(|scene| scene.start <= offset)
    }

    /// Where a scene goes that follows the scene `index`, or that is the first one.
    pub(super) fn after(&self, index: Option<usize>) -> SectionPlace {
        let own = index.and_then(|index| self.scenes.get(index));
        SectionPlace {
            chapter: self.chapter,
            // The first part is what stands before every scene.
            index: own.map_or(0, |scene| scene.place.index) + 1,
        }
    }
}

struct Kept {
    page: Arc<ChapterDocument>,
    style: ScriptStyle,
    counted: Rc<Counted>,
}

/// Counts a screenplay once for each text and style.
#[derive(Default)]
pub(super) struct Tally {
    kept: RefCell<Option<Kept>>,
}

impl Tally {
    /// What `book`, set in `style`, holds; `None` for a book without a page.
    pub(super) fn of(&self, book: &Manuscript, style: ScriptStyle) -> Option<Rc<Counted>> {
        let page = book.chapters().first()?;
        let mut kept = self.kept.borrow_mut();
        let same = |kept: &&Kept| Arc::ptr_eq(&kept.page, page) && kept.style == style;
        if let Some(kept) = kept.as_ref().filter(same) {
            return Some(kept.counted.clone());
        }
        let counted = Rc::new(Counted::new(page, book.outline_of(page.id())?, style));
        *kept = Some(Kept {
            page: page.clone(),
            style,
            counted: counted.clone(),
        });
        Some(counted)
    }

    /// What was counted last.
    pub(super) fn last(&self) -> Option<Rc<Counted>> {
        let kept = self.kept.borrow();
        kept.as_ref().map(|kept| kept.counted.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(index: usize, start: usize) -> Scene {
        let chapter = Uuid::nil();
        Scene {
            place: SectionPlace { chapter, index },
            start,
            heading: String::new(),
            length: Eighths(1),
        }
    }

    fn counted(scenes: Vec<Scene>) -> Counted {
        Counted {
            chapter: Uuid::nil(),
            scenes,
            counts: ScriptCounts {
                pages: 1,
                scenes: Vec::new(),
            },
        }
    }

    #[test]
    fn a_scene_starts_with_its_heading_and_ends_at_the_next_one() {
        let script = counted(vec![scene(1, 10), scene(2, 30)]);
        let at = |offset| script.scene_at(offset);
        assert_eq!([at(0), at(9)], [None, None]);
        assert_eq!([at(10), at(29)], [Some(0), Some(0)]);
        assert_eq!([at(30), at(99)], [Some(1), Some(1)]);
    }

    #[test]
    fn a_new_scene_follows_that_of_the_caret() {
        let script = counted(vec![scene(1, 10), scene(2, 30)]);
        let index = |own| script.after(own).index;
        assert_eq!([index(None), index(Some(0)), index(Some(1))], [1, 2, 3]);
        assert_eq!(counted(Vec::new()).after(None).index, 1);
    }
}
