//! Moving a book with the pointer. Every drag has a command and a key beside it
//! ([`tile`](super::tile)).

use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, glib};
use stesura_core::storage::ShelfPlace;
use uuid::Uuid;

use crate::ui::cover::Cover;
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
