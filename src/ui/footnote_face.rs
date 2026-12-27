//! What the footnote commands and the widget a footnote is written in ask of each
//! other (NOT-03).
//!
//! The widget shows the words it is given and answers once with what the author left
//! in it; it knows neither the book nor the place of the footnote.

use std::rc::Rc;

use gtk::gdk;
use stesura_core::manuscript::FootnoteWords;

use super::edit_actions::EditAction;
use super::hosts::ordered::Keyed;
use super::hosts::Owner;
use super::page_area::PageArea;

/// How the author left a footnote.
#[cfg_attr(
    not(feature = "footnotes"),
    allow(dead_code, reason = "only the footnotes module answers")
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    /// Its words as they were when the widget closed.
    Words(FootnoteWords),
    /// The author takes the footnote out of the text.
    Remove,
}

/// Takes the answer, once, after the widget closed.
pub(super) type Done = Box<dyn FnOnce(Answer)>;

/// A widget over the page to write a footnote in.
pub(super) trait FootnoteEditor {
    /// Opens at `place`, in the coordinates of the page area, with the words of
    /// footnote `number`.
    fn open(&self, place: &gdk::Rectangle, number: usize, words: &FootnoteWords, done: Done);

    /// Follows the footnote to `place` while the page scrolls.
    fn point_to(&self, place: &gdk::Rectangle);

    /// Offers `action` to the words being written. `true` while the widget is open:
    /// the action is then not for the text of the book.
    fn take(&self, action: EditAction) -> bool;

    /// The popover, its text and the button that takes the footnote out, for the smoke.
    #[cfg_attr(
        not(feature = "footnotes"),
        allow(dead_code, reason = "only a build with footnotes has fields to read")
    )]
    fn parts(&self) -> (gtk::Popover, gtk::TextView, gtk::Button);
}

/// A way to write a footnote that a module offers.
#[derive(Clone)]
pub(super) struct FootnoteItem {
    pub(super) id: &'static str,
    pub(super) owner: Owner,
    /// The canonical order; lower comes first.
    pub(super) order: u32,
    pub(super) build: fn(&PageArea) -> Rc<dyn FootnoteEditor>,
}

impl Keyed for FootnoteItem {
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
