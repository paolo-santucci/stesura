//! What the MARGIN pane and the widget that shows the sections of a chapter there
//! ask of each other (OUT-08, bible 6.3).
//!
//! The widget shows the chapter it is given and tells its owner what the author
//! did; it holds no copy of the book and knows neither the pane nor the editor.

use std::rc::Rc;

use stesura_core::manuscript::OutlineChapter;

use super::hosts::ordered::Keyed;
use super::hosts::Owner;
use super::structure_edit::Line;
use super::structure_face::LineFields;

/// The chapter of the caret, as the pane shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ChapterSections {
    /// The number of the chapter in the book, from 1.
    pub(super) number: usize,
    pub(super) chapter: OutlineChapter,
    /// The index of the section that holds the caret; `None` in the text that is
    /// the chapter's own.
    pub(super) current: Option<usize>,
}

/// Takes the text a sketch now has.
type WriteSketch = Box<dyn Fn(Line, &str)>;

/// What the widget asks of its owner. Each call may return before the change is made.
#[cfg_attr(
    not(feature = "cards"),
    allow(dead_code, reason = "only the cards call back")
)]
pub(super) struct Callbacks {
    /// The author typed in the sketch of this line, which now has this text.
    pub(super) on_sketch: WriteSketch,
    /// The focus entered this line.
    pub(super) on_line: Box<dyn Fn(Line)>,
    /// The author asks for the text of this line.
    pub(super) on_open: Box<dyn Fn(Line)>,
}

/// A way to show the sections of a chapter beside the page.
pub(super) trait SectionsFace {
    fn widget(&self) -> gtk::Widget;

    /// Shows `sections`. A field that has the caret keeps it.
    fn show(&self, sections: &ChapterSections);

    /// Puts the caret in the sketch of `line`, at `offset` or at its end. `false`
    /// when the line is not shown.
    fn focus_line(&self, line: Line, offset: Option<usize>) -> bool;

    /// The fields on screen, one entry per line in order, for the smoke.
    #[cfg_attr(
        not(feature = "cards"),
        allow(dead_code, reason = "only a build with cards has fields to read")
    )]
    fn fields(&self) -> Vec<LineFields>;
}

/// A widget for the sections that a module offers to the MARGIN pane.
#[derive(Clone)]
pub(super) struct SectionsItem {
    /// The id of its group in the pane.
    pub(super) id: &'static str,
    pub(super) owner: Owner,
    /// The canonical order; lower comes first.
    pub(super) order: u32,
    pub(super) build: fn(Callbacks) -> Rc<dyn SectionsFace>,
}

impl Keyed for SectionsItem {
    fn id(&self) -> &'static str {
        self.id
    }
    fn owner(&self) -> Owner {
        self.owner
    }
    fn order(&self) -> u32 {
        self.order
    }
}
