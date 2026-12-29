//! Tells where in the text its context menu is about to open.
//!
//! What the menu offers for a word has to be there before the menu is. The text opens it
//! in three ways and in more than one widget, so this listens on the page area, ahead of
//! the text, and lets every event go on.

use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, glib};

use super::page_area::PageArea;

/// A context menu that is about to open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Opening {
    /// The place in the text it is about; `None` where there is no text.
    pub(super) offset: Option<i32>,
    /// A key opens it, at the caret, and not the pointer.
    pub(super) by_key: bool,
}

/// The controllers on the page area. Dropping it takes them away.
pub(super) struct ContextWord {
    area: glib::WeakRef<PageArea>,
    controllers: Vec<gtk::EventController>,
}

impl ContextWord {
    /// Calls `opens` just before the context menu of the text in `area` opens. `buffer`
    /// is that text.
    pub(super) fn connect(
        area: &PageArea,
        buffer: &gtk::TextBuffer,
        opens: impl Fn(Opening) + 'static,
    ) -> Self {
        let opens: Rc<dyn Fn(Opening)> = Rc::new(opens);
        let at_point = |weak: glib::WeakRef<PageArea>, opens: Rc<dyn Fn(Opening)>| {
            move |x: f64, y: f64| {
                if let Some(area) = weak.upgrade() {
                    opens(Opening {
                        offset: area.surface().offset_at(x, y),
                        by_key: false,
                    });
                }
            }
        };

        let click = gtk::GestureClick::builder()
            .button(gdk::BUTTON_SECONDARY)
            .build();
        let pressed = at_point(area.downgrade(), Rc::clone(&opens));
        click.connect_pressed(move |_, _, x, y| pressed(x, y));

        // A long press opens the menu of the pages on a touch screen.
        let press = gtk::GestureLongPress::builder().touch_only(true).build();
        let pressed = at_point(area.downgrade(), Rc::clone(&opens));
        press.connect_pressed(move |_, x, y| pressed(x, y));

        let keys = gtk::EventControllerKey::new();
        let weak = buffer.downgrade();
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            let is_menu_key = key == gdk::Key::Menu
                || (key == gdk::Key::F10 && modifiers.contains(gdk::ModifierType::SHIFT_MASK));
            if is_menu_key {
                opens(Opening {
                    offset: weak.upgrade().map(|buffer| buffer.cursor_position()),
                    by_key: true,
                });
            }
            glib::Propagation::Proceed
        });

        let controllers: Vec<gtk::EventController> =
            vec![click.upcast(), press.upcast(), keys.upcast()];
        for controller in &controllers {
            controller.set_propagation_phase(gtk::PropagationPhase::Capture);
            area.add_controller(controller.clone());
        }
        Self {
            area: area.downgrade(),
            controllers,
        }
    }
}

impl Drop for ContextWord {
    fn drop(&mut self) {
        if let Some(area) = self.area.upgrade() {
            for controller in &self.controllers {
                area.remove_controller(controller);
            }
        }
    }
}
