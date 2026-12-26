//! What the structure view and each way to show it ask of each other (OUT-01).
//!
//! A face shows the outline it is given and tells its owner what the author did;
//! it holds no copy of the book. The Outline is one, the Corkboard another, and
//! neither knows the view, the editor or the other face.

use std::rc::Rc;

use gtk::gio;
use stesura_core::manuscript::OutlineChapter;
use uuid::Uuid;

use super::hosts::ordered::Keyed;
use super::hosts::Owner;
use super::structure_edit::{Edit, Line};
use super::structure_keys::StructureKey;

/// Takes the title typed for a chapter.
type WriteTitle = Box<dyn Fn(Uuid, &str)>;
/// Takes the text a sketch now has.
type WriteSketch = Box<dyn Fn(Line, &str)>;

/// What a face asks of its owner. Each call may return before the change is made.
pub(super) struct Callbacks {
    /// The author gave this chapter another title.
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

    /// Shows `outline`. A field that has the caret keeps it.
    fn show(&self, outline: &[OutlineChapter]);

    /// Follows the zoom of the page.
    fn set_zoom(&self, zoom: f64);

    /// Whether the view offers the zoom beside this face.
    fn offers_zoom(&self) -> bool;

    /// Puts the caret in `line`: in its sketch at `offset` or, without one, in
    /// the title of a chapter or at the end of the sketch of a section. `false`
    /// when the face does not show the line.
    fn focus_line(&self, line: Line, offset: Option<usize>) -> bool;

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
    pub(super) build: fn(Callbacks, Menus) -> Rc<dyn StructureFace>,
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
