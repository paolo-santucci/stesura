//! How long the scenes of a screenplay are, for the faces of the Structure view (GOA-04).

use std::cell::RefCell;
use std::sync::Arc;

use stesura_core::manuscript::{ChapterDocument, Manuscript};
use stesura_core::page_style::ScriptStyle;
use stesura_core::screenplay::counts::{Eighths, ScriptCounts};

use super::look;

struct Kept {
    page: Arc<ChapterDocument>,
    style: ScriptStyle,
    lengths: Vec<Eighths>,
}

/// The lengths, kept until the text or the way it is set changes.
#[derive(Default)]
pub(super) struct SceneLengths(RefCell<Option<Kept>>);

impl SceneLengths {
    /// The length of each scene of `book` in order; none for a book of prose.
    pub(super) fn of(&self, book: &Manuscript) -> Vec<Eighths> {
        let Some(page) = book.chapters().first().filter(|_| book.is_screenplay()) else {
            return Vec::new();
        };
        let style = look::current().library.script;
        let mut kept = self.0.borrow_mut();
        let same = |kept: &&Kept| Arc::ptr_eq(&kept.page, page) && kept.style == style;
        if let Some(kept) = kept.as_ref().filter(same) {
            return kept.lengths.clone();
        }
        let counts = ScriptCounts::of(page.body(), style);
        let lengths: Vec<Eighths> = counts.scenes.iter().map(|scene| scene.length).collect();
        *kept = Some(Kept {
            page: page.clone(),
            style,
            lengths: lengths.clone(),
        });
        lengths
    }
}
