//! The size of the covers on the shelf, kept on this computer (LIB-06, OPT-04).

use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gio, glib};
use stesura_core::storage::ShelfZoom;
use stesura_core::window_layout::WindowLayout;

use crate::ui::cover::{HEIGHT, WIDTH};
use crate::ui::error_text::message;
use crate::ui::window::Workspace;

/// The name of the shelf among the zooms that this computer keeps.
const VIEW: &str = "library";

/// The step a command goes to; `None` when there is none, or it is the one in use.
type Next = fn(ShelfZoom) -> Option<ShelfZoom>;

const COMMANDS: [(&str, Next); 3] = [
    ("zoom-in", ShelfZoom::larger),
    ("zoom-out", ShelfZoom::smaller),
    ("zoom-reset", |zoom| {
        let usual = ShelfZoom::default();
        (zoom != usual).then_some(usual)
    }),
];

/// Adds the commands, and starts from the size this computer remembers.
pub(super) fn install(state: &Rc<Workspace>) {
    for (name, next) in COMMANDS {
        let action = gio::SimpleAction::new(name, None);
        let weak = Rc::downgrade(state);
        action.connect_activate(move |_, _| {
            let Some(state) = weak.upgrade() else {
                return;
            };
            if let Some(zoom) = next(state.shelf.zoom.get()) {
                state.zoom_shelf(zoom);
            }
        });
        state.shelf.actions.add_action(&action);
    }
    // Settings that cannot be read must not stop the library: the size is the usual one.
    let layout = state.device.window_layout().unwrap_or_else(|error| {
        eprintln!("{}", message(&error));
        WindowLayout::default()
    });
    let kept = layout.zooms.get(VIEW).copied();
    let zoom = kept.map_or_else(ShelfZoom::default, ShelfZoom::of);
    state.shelf.zoom.set(zoom);
    state.shelf.offer_zoom_steps();
    resize(&state.shelf.new_book, zoom);
    resize(&state.shelf.new_screenplay, zoom);
}

/// Gives the cover of `tile` the size of `zoom`.
pub(super) fn resize(tile: &gtk::Button, zoom: ShelfZoom) {
    let cover = tile.child().map(|child| match child.first_child() {
        // A book has its cover over its title; New Book is a cover only.
        Some(first) if first.is::<gtk::Overlay>() => first.first_child().unwrap_or(first),
        _ => child,
    });
    if let Some(cover) = cover {
        let scaled = |length: i32| length * i32::from(zoom.percent()) / 100;
        cover.set_size_request(scaled(WIDTH), scaled(HEIGHT));
    }
}

impl super::Bookshelf {
    /// Switches off the commands that have no step to go to.
    fn offer_zoom_steps(&self) {
        for (name, next) in COMMANDS {
            let action = self.actions.lookup_action(name);
            if let Some(action) = action.and_downcast::<gio::SimpleAction>() {
                action.set_enabled(next(self.zoom.get()).is_some());
            }
        }
    }
}

impl Workspace {
    /// Shows the covers at `zoom` and remembers it. The book in focus stays in sight.
    fn zoom_shelf(self: &Rc<Self>, zoom: ShelfZoom) {
        let shelf = &self.shelf;
        shelf.zoom.set(zoom);
        shelf.offer_zoom_steps();
        resize(&shelf.new_book, zoom);
        resize(&shelf.new_screenplay, zoom);
        for tile in shelf.tiles.borrow().iter() {
            resize(&tile.button, zoom);
        }
        // After the layout, which moves the books to other lines.
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            let Some(state) = weak.upgrade() else {
                return;
            };
            let focus = state.shelf.page.root().and_then(|root| root.focus());
            let Some(tile) = focus.filter(|focus| focus.has_css_class("book-tile")) else {
                return;
            };
            let view = tile.ancestor(gtk::Viewport::static_type());
            if let Some(view) = view.and_downcast::<gtk::Viewport>() {
                view.scroll_to(&tile, None);
            }
        });
        let written = self.device.change_window_layout(|layout| {
            layout.zooms.insert(VIEW.to_owned(), zoom.zoom());
        });
        if let Err(error) = written {
            self.tell(&message(&error));
        }
    }
}
