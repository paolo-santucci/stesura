//! The pointer on the pages: placing the caret, selecting, opening a placeholder.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, glib};

use super::book::BookPages;
use super::chapter::Spot;
use super::view::PagedView;
use crate::ui::footnote_marks::{target, EDIT_ACTION};

/// How often the page scrolls while a selection is dragged out of the window.
const SCROLL_PERIOD: Duration = Duration::from_millis(30);
/// Part of the distance from the edge that one scroll covers.
const SCROLL_SHARE: f64 = 0.2;

/// A selection being dragged.
#[derive(Default)]
struct Drag {
    /// Where the pointer is, in the coordinates of the widget.
    at: Cell<(f64, f64)>,
    scrolling: RefCell<Option<glib::SourceId>>,
}

impl PagedView {
    pub(super) fn connect_pointer(&self) {
        self.connect_clicks();
        self.connect_drag();
        self.connect_menu();
        let motion = gtk::EventControllerMotion::new();
        let weak = self.downgrade();
        motion.connect_motion(move |_, x, y| {
            if let Some(view) = weak.upgrade() {
                let over = view.placeholder_at(x, y).is_some() || view.footnote_at(x, y).is_some();
                view.set_cursor_from_name(Some(if over { "pointer" } else { "text" }));
            }
        });
        self.add_controller(motion);
    }

    fn connect_clicks(&self) {
        let click = gtk::GestureClick::new();
        click.set_button(gdk::BUTTON_PRIMARY);
        let weak = self.downgrade();
        click.connect_pressed(move |click, count, x, y| {
            let Some(view) = weak.upgrade() else {
                return;
            };
            view.finish_composing();
            view.grab_focus();
            let extend = click
                .current_event_state()
                .contains(gdk::ModifierType::SHIFT_MASK);
            // Two clicks take the word and three the paragraph, then it starts again.
            match (count - 1) % 3 {
                0 => {
                    if let Some(spot) = view.spot_at(x, y) {
                        view.point_caret(spot, extend);
                    }
                }
                1 => view.select_around_caret(word_around),
                _ => view.select_around_caret(paragraph_around),
            }
        });
        let weak = self.downgrade();
        click.connect_released(move |_, count, x, y| {
            let Some(view) = weak.upgrade() else {
                return;
            };
            // A drag that ended over a placeholder is a selection.
            if count != 1 || view.selection().is_some() {
                return;
            }
            view.open_mark_at(x, y);
        });
        self.add_controller(click);
    }

    /// Opens the placeholder or the footnote under a point. `false` where there is none.
    pub(in crate::ui) fn open_mark_at(&self, x: f64, y: f64) -> bool {
        if let Some(id) = self.placeholder_at(x, y) {
            self.activate_action("win.edit-placeholder", Some(&id.to_variant()))
                // The window has the action as long as it shows a book.
                .unwrap_or_else(|error| glib::g_warning!("stesura", "{error}"));
            return true;
        }
        let Some(number) = self.footnote_at(x, y) else {
            return false;
        };
        // Without the module that writes footnotes the action is not there, and a click
        // does nothing, as on the continuous page.
        self.activate_action(EDIT_ACTION, Some(&target(number)))
            .is_ok()
    }

    /// The id of the placeholder under a point.
    fn placeholder_at(&self, x: f64, y: f64) -> Option<String> {
        let chip = self.mark_at(x, y, BookPages::chip_at)?;
        Some(chip.id.uuid().to_string())
    }

    /// The number of the footnote under a point: its mark in the text, or its words
    /// after the chapter.
    fn footnote_at(&self, x: f64, y: f64) -> Option<usize> {
        if let Some((number, _)) = self.mark_at(x, y, BookPages::footnote_at) {
            return Some(number);
        }
        let (page, x, y) = self.page_point(x, y)?;
        self.pages().borrow().endnote_at(page, x, y)
    }

    /// What `find` knows of the character that the point is on.
    fn mark_at<T>(
        &self,
        x: f64,
        y: f64,
        find: fn(&mut BookPages, usize) -> Option<T>,
    ) -> Option<T> {
        let spot = self.spot_at(x, y)?;
        let mut pages = self.pages().borrow_mut();
        // The point is on the half of the mark that is nearer to one of its ends.
        let near = [spot.offset.checked_sub(1), Some(spot.offset)];
        let found = near
            .into_iter()
            .flatten()
            .find_map(|at| Some((at, find(&mut pages, at)?)));
        drop(pages);
        let (at, mark) = found?;
        let start = self.area(plain(at))?;
        let end = self.area(plain(at + 1))?;
        let inside = x >= start.x && x <= end.x && y >= start.y && y <= start.y + start.height;
        inside.then_some(mark)
    }

    fn select_around_caret(&self, around: fn(gtk::TextIter) -> (gtk::TextIter, gtk::TextIter)) {
        let buffer = self.buffer();
        let caret = buffer.iter_at_mark(&buffer.get_insert());
        let (start, end) = around(caret);
        buffer.select_range(&end, &start);
    }

    fn connect_drag(&self) {
        let gesture = gtk::GestureDrag::new();
        gesture.set_button(gdk::BUTTON_PRIMARY);
        let drag = Rc::new(Drag::default());
        gesture.connect_drag_begin(|gesture, _, _| {
            // A finger scrolls the page.
            let finger = gesture
                .current_event_device()
                .is_some_and(|device| device.source() == gdk::InputSource::Touchscreen);
            if finger {
                gesture.set_state(gtk::EventSequenceState::Denied);
            }
        });
        let (weak, state) = (self.downgrade(), drag.clone());
        gesture.connect_drag_update(move |gesture, x, y| {
            let (Some(view), Some((from_x, from_y))) = (weak.upgrade(), gesture.start_point())
            else {
                return;
            };
            // The hand always moves a little in a click.
            if !view.drag_check_threshold(0, 0, x as i32, y as i32) && view.selection().is_none() {
                return;
            }
            state.at.set((from_x + x, from_y + y));
            view.drag_to(&state);
        });
        gesture.connect_drag_end(move |_, _, _| stop_scrolling(&drag));
        self.add_controller(gesture);
    }

    /// Moves the end of the selection to the pointer, and scrolls while that is
    /// out of the window.
    fn drag_to(&self, drag: &Rc<Drag>) {
        let (x, y) = drag.at.get();
        let height = f64::from(self.height());
        if let Some(spot) = self.spot_at(x, y.clamp(0.0, height)) {
            let buffer = self.buffer();
            let place = buffer.iter_at_offset(i32::try_from(spot.offset).unwrap_or(i32::MAX));
            buffer.move_mark(&buffer.get_insert(), &place);
        }
        if (0.0..=height).contains(&y) {
            stop_scrolling(drag);
            return;
        }
        if drag.scrolling.borrow().is_some() {
            return;
        }
        let (weak, state) = (self.downgrade(), Rc::downgrade(drag));
        let source = glib::timeout_add_local(SCROLL_PERIOD, move || {
            let (Some(view), Some(drag)) = (weak.upgrade(), state.upgrade()) else {
                return glib::ControlFlow::Break;
            };
            let (_, y) = drag.at.get();
            let past = y - y.clamp(0.0, f64::from(view.height()));
            let scroll = view.vertical();
            scroll.set_value(scroll.value() + past * SCROLL_SHARE);
            view.drag_to(&drag);
            glib::ControlFlow::Continue
        });
        drag.scrolling.replace(Some(source));
    }

    fn connect_menu(&self) {
        let click = gtk::GestureClick::new();
        click.set_button(gdk::BUTTON_SECONDARY);
        let weak = self.downgrade();
        click.connect_pressed(move |_, _, x, y| {
            if let Some(view) = weak.upgrade() {
                view.open_menu_at(x, y);
            }
        });
        self.add_controller(click);
        let press = gtk::GestureLongPress::new();
        press.set_touch_only(true);
        let weak = self.downgrade();
        press.connect_pressed(move |_, x, y| {
            if let Some(view) = weak.upgrade() {
                view.open_menu_at(x, y);
            }
        });
        self.add_controller(press);
    }

    /// Opens the context menu. Out of the selection, the caret goes there first.
    fn open_menu_at(&self, x: f64, y: f64) {
        self.finish_composing();
        self.grab_focus();
        if let Some(spot) = self.spot_at(x, y) {
            let selected = self.selection();
            if !selected.is_some_and(|range| range.contains(&spot.offset)) {
                self.point_caret(spot, false);
            }
        }
        self.open_menu(Some((x, y)));
    }
}

fn stop_scrolling(drag: &Drag) {
    if let Some(source) = drag.scrolling.take() {
        source.remove();
    }
}

fn plain(offset: usize) -> Spot {
    Spot {
        offset,
        upstream: false,
    }
}

/// The word at `iter`, or nothing between two words.
fn word_around(iter: gtk::TextIter) -> (gtk::TextIter, gtk::TextIter) {
    let (mut start, mut end) = (iter, iter);
    if iter.inside_word() || iter.ends_word() {
        if !iter.starts_word() {
            start.backward_word_start();
        }
        if !iter.ends_word() {
            end.forward_word_end();
        }
    }
    (start, end)
}

/// The paragraph at `iter`, without its line break.
fn paragraph_around(iter: gtk::TextIter) -> (gtk::TextIter, gtk::TextIter) {
    let (mut start, mut end) = (iter, iter);
    start.set_line_offset(0);
    if !end.ends_line() {
        end.forward_to_line_end();
    }
    (start, end)
}
