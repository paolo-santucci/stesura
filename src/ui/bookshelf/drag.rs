//! Moving a book with the pointer, and dropping the file of a manuscript on a shelf.
//! Every drag has a command and a key beside it ([`tile`](super::tile), and Import
//! Manuscript in the New menu).

use std::rc::Rc;

use gettextrs::gettext;
use gtk::prelude::*;
use gtk::{gdk, glib};
use stesura_core::storage::ShelfPlace;
use uuid::Uuid;

use crate::ui::cover::Cover;
use crate::ui::feature_modules::on_shelf;
use crate::ui::window::Workspace;

/// A book being dragged. A type of its own, so that no other application takes it for
/// text and nothing else can be dropped on a shelf.
#[derive(Clone, Debug, glib::Boxed)]
#[boxed_type(name = "StesuraDraggedBook")]
struct DraggedBook(Uuid);

/// Lets book `id` be dragged by its tile, with its cover under the pointer.
pub(super) fn offer(button: &gtk::Button, id: Uuid, cover: &Cover) {
    let source = gtk::DragSource::builder()
        .actions(gdk::DragAction::MOVE)
        .content(&gdk::ContentProvider::for_value(
            &DraggedBook(id).to_value(),
        ))
        .build();
    source.set_icon(
        Some(cover),
        cover.intrinsic_width() / 2,
        cover.intrinsic_height() / 2,
    );
    button.add_controller(source);
}

/// Takes a book dropped on `target`, to stand on `shelf` at `place`.
pub(super) fn accept(
    state: &Rc<Workspace>,
    target: &impl IsA<gtk::Widget>,
    shelf: Uuid,
    place: ShelfPlace,
) {
    let drop = gtk::DropTarget::new(DraggedBook::static_type(), gdk::DragAction::MOVE);
    let weak = Rc::downgrade(state);
    drop.connect_drop(move |_, value, _, _| {
        let (Some(state), Ok(DraggedBook(id))) = (weak.upgrade(), value.get()) else {
            return false;
        };
        // After the drop: the shelves it ends on are built again.
        glib::idle_add_local_once(move || state.move_book(id, shelf, place));
        true
    });
    target.add_controller(drop);
}

/// Takes the file of a manuscript dropped on `target`, to make a book on `shelf`
/// (IMP-01). One file at a time: each has its own preview. A module that is on can take
/// the file for `book`, whose tile the target is, such as a picture for its cover.
pub(super) fn accept_file(
    state: &Rc<Workspace>,
    target: &impl IsA<gtk::Widget>,
    shelf: Uuid,
    book: Option<Uuid>,
) {
    let drop = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    let weak = Rc::downgrade(state);
    drop.connect_drop(move |_, value, _, _| {
        let (Some(state), Ok(files)) = (weak.upgrade(), value.get::<gdk::FileList>()) else {
            return false;
        };
        let files = files.files();
        let [file] = files.as_slice() else {
            state.tell(&gettext("Drop one file at a time"));
            return false;
        };
        let Some(path) = file.path() else {
            return false;
        };
        let is_for = |book| on_shelf(&state).any(|module| (module.take_file)(&state, book, &path));
        if !book.is_some_and(is_for) {
            state.look_at_manuscript(path, Some(shelf));
        }
        true
    });
    target.add_controller(drop);
}
