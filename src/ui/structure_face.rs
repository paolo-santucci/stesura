//! What the structure view and each way to show it ask of each other (OUT-01).
//!
//! A face shows the outline it is given and tells its owner what the author did;
//! it holds no copy of the book. The Outline is one, the Corkboard another, and
//! neither knows the view, the editor or the other face.

use std::rc::Rc;

use gtk::gio;
use stesura_core::manuscript::{LooseOutline, OutlineChapter};
use stesura_core::screenplay::counts::Eighths;
use uuid::Uuid;

use super::card_edit::CardEdit;
use super::hosts::ordered::Keyed;
use super::hosts::{Books, Owner};
use super::shortcuts_dialog::ExtraShortcut;
use super::structure_edit::{Edit, Line};
use super::structure_keys::StructureKey;

/// Takes the title typed for a chapter, or the heading typed for a scene.
type WriteTitle = Box<dyn Fn(Line, &str)>;
/// Takes the text a sketch now has.
type WriteSketch = Box<dyn Fn(Line, &str)>;

/// Takes the text the sketch of a loose card now has.
#[cfg_attr(
    not(feature = "cards"),
    allow(dead_code, reason = "only the Corkboard has loose cards")
)]
type WriteLoose = Box<dyn Fn(Uuid, &str)>;

/// What a face asks of its owner. Each call may return before the change is made.
pub(super) struct Callbacks {
    /// The author gave this chapter another title, or this scene another heading.
    pub(super) on_title: WriteTitle,
    /// The author typed in the sketch of this line, which now has this text.
    pub(super) on_sketch: WriteSketch,
    pub(super) on_key: Box<dyn Fn(Line, StructureKey)>,
    /// The author dropped a line somewhere.
    #[cfg_attr(
        not(feature = "cards"),
        allow(dead_code, reason = "only the Corkboard has lines to drop")
    )]
    pub(super) on_edit: Box<dyn Fn(Edit)>,
    /// The author moved, deleted or added cards, or pasted a list.
    pub(super) on_cards: Box<dyn Fn(CardEdit)>,
    /// The author typed in the sketch of this loose card.
    #[cfg_attr(
        not(feature = "cards"),
        allow(dead_code, reason = "only the Corkboard has loose cards")
    )]
    pub(super) on_loose_sketch: WriteLoose,
    /// The focus entered this line.
    pub(super) on_line: Box<dyn Fn(Line)>,
}

/// What the context menu of a field adds, for each kind of line.
pub(super) struct Menus {
    pub(super) chapter: gio::Menu,
    pub(super) section: gio::Menu,
}

/// The fields of one line: the title, if the line has one, and the sketch.
pub(super) type LineFields = (Line, Option<gtk::Text>, gtk::TextView);

/// One way to show the structure of the book.
pub(super) trait StructureFace {
    fn widget(&self) -> gtk::Widget;

    /// Shows `outline`. A field that has the caret keeps it. `lengths` are those of the
    /// scenes of a screenplay, in order, and none for a book of prose.
    fn show(&self, outline: &[OutlineChapter], lengths: &[Eighths]);

    /// Follows the zoom of the page.
    fn set_zoom(&self, zoom: f64);

    /// Whether the view offers the zoom beside this face.
    fn offers_zoom(&self) -> bool;

    /// Puts the caret in `line`: in its sketch at `offset` or, without one, in
    /// the title of a chapter or at the end of the sketch of a section. `false`
    /// when the face does not show the line.
    fn focus_line(&self, line: Line, offset: Option<usize>) -> bool;

    /// What stands in the MARGIN pane beside the view, in place of what the pane
    /// says of the page: the loose cards of the face, if it has them.
    fn beside(&self) -> Option<gtk::Widget> {
        None
    }

    /// Shows `loose` in the widget of [`StructureFace::beside`].
    fn show_loose(&self, _loose: &[LooseOutline]) {}

    /// Puts the caret in the sketch of a loose card, at `offset` or at its end.
    /// `false` when the face does not show the card.
    fn focus_loose(&self, _card: Uuid, _offset: Option<usize>) -> bool {
        false
    }

    /// Tells the owner the title that is being typed, before a command or Undo.
    fn commit_title(&self);

    /// The fields on screen, one entry per line in order, for the smoke.
    fn fields(&self) -> Vec<LineFields>;
}

/// A face a module offers to the structure view.
#[derive(Clone)]
pub(super) struct FaceItem {
    /// The face id, unique in the host.
    pub(super) id: &'static str,
    pub(super) owner: Owner,
    /// The canonical order; lower comes first.
    pub(super) order: u32,
    /// The label of the switch, translated when called.
    pub(super) title: fn() -> String,
    /// The books that have the face: see [`for_book`].
    pub(super) books: Books,
    pub(super) build: fn(Callbacks, Menus) -> Rc<dyn StructureFace>,
    /// The keys of the face that the view does not have, for the shortcuts window.
    pub(super) shortcuts: fn() -> Vec<ExtraShortcut>,
}

/// The faces of `offers` that a screenplay, or another book, has. A face that is made for
/// screenplays stands there in place of all the others (MOD-08).
pub(super) fn for_book(mut offers: Vec<FaceItem>, is_script: bool) -> Vec<FaceItem> {
    let is_own = |offer: &FaceItem| offer.books == Books::Screenplays;
    if is_script && offers.iter().any(is_own) {
        offers.retain(is_own);
    }
    offers.retain(|offer| offer.books.include(is_script));
    offers
}

impl Keyed for FaceItem {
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
