//! The popover that edits one short text in place: the reminder of a placeholder
//! and the short note of a chapter (bible 6.7, mockup 11).
//!
//! There is nothing to confirm: Enter, Esc and a click outside all close the
//! popover and keep what was typed, so a reminder is three keys away and none is
//! lost by leaving. Only the button, where there is one, answers otherwise.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gettextrs::gettext;
use gtk::prelude::*;
use gtk::{gdk, glib};

use super::enter_controller::is_enter_press;
use super::{before_input, style};

/// Width of the text box and height for three lines of it. The size is fixed:
/// an X11 popover that grows while it is open is dismissed.
const TEXT_WIDTH: i32 = 276;
const TEXT_HEIGHT: i32 = 66;
/// Space around the text in its box.
const TEXT_PADDING: i32 = 8;

/// How the author left the popover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    /// The text as it was when the popover closed.
    Text(String),
    /// The button beside the hint.
    Button,
}

type Done = Box<dyn FnOnce(Answer)>;

/// The popover. It belongs to one parent widget and is used again for each text.
pub(super) struct NotePopover {
    popover: gtk::Popover,
    text: gtk::TextView,
    button: gtk::Button,
    pressed: Cell<bool>,
    done: RefCell<Option<Done>>,
}

impl NotePopover {
    /// Builds the popover under `parent`, the widget [`NotePopover::open`]'s
    /// rectangles are in. A `button` has this label and closes the popover with an answer
    /// of its own.
    pub(super) fn new(parent: &impl IsA<gtk::Widget>, button: Option<&str>) -> Rc<Self> {
        let text = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .build();
        // The name the keyboard smoke reads; the popover hangs from other widgets.
        text.set_widget_name("note-popover");
        style::text_padding(&text, TEXT_PADDING);
        let scrolled = gtk::ScrolledWindow::builder()
            .child(&text)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .width_request(TEXT_WIDTH)
            .height_request(TEXT_HEIGHT)
            .has_frame(true)
            .build();
        let hint = gtk::Label::builder()
            .label(gettext("Esc returns to the text"))
            .xalign(0.0)
            .hexpand(true)
            .build();
        hint.add_css_class("caption");
        hint.add_css_class("dim-label");
        let is_answerable = button.is_some();
        let button = gtk::Button::with_label(button.unwrap_or_default());
        button.set_visible(is_answerable);
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        foot.append(&hint);
        foot.append(&button);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
        style::margin(&content, 6);
        content.append(&scrolled);
        content.append(&foot);
        let popover = gtk::Popover::builder().child(&content).build();
        popover.set_parent(parent);
        parent.connect_destroy({
            let popover = popover.clone();
            move |_| {
                if popover.parent().is_some() {
                    popover.unparent();
                }
            }
        });

        let this = Rc::new(Self {
            popover,
            text,
            button,
            pressed: Cell::new(false),
            done: RefCell::new(None),
        });
        this.connect();
        this
    }

    fn connect(self: &Rc<Self>) {
        // While the input method composes, Enter belongs to it.
        let composing = Rc::new(Cell::new(false));
        self.text.connect_preedit_changed({
            let composing = composing.clone();
            move |_, preedit| composing.set(!preedit.is_empty())
        });
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, state| {
            let Some(this) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if composing.get() || !is_enter_press(key, state) {
                return glib::Propagation::Proceed;
            }
            this.popover.popdown();
            glib::Propagation::Stop
        });
        self.text.add_controller(keys);

        let weak = Rc::downgrade(self);
        self.button.connect_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                this.pressed.set(true);
                this.popover.popdown();
            }
        });
        let weak = Rc::downgrade(self);
        self.popover.connect_closed(move |_| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            let answer = if this.pressed.replace(false) {
                Answer::Button
            } else {
                Answer::Text(style::buffer_text(&this.text.buffer()))
            };
            let done = this.done.take();
            if let Some(done) = done {
                // After the signal: the answer writes the book and moves the focus.
                before_input::run(move || done(answer));
            }
        });
    }

    /// Opens the popover at `place` with `text`, named `label` for assistive
    /// technology. `done` runs once, after it closed.
    pub(super) fn open(
        &self,
        place: &gdk::Rectangle,
        label: &str,
        text: &str,
        done: impl FnOnce(Answer) + 'static,
    ) {
        let buffer = self.text.buffer();
        buffer.set_text(text);
        buffer.place_cursor(&buffer.end_iter());
        self.text
            .update_property(&[gtk::accessible::Property::Label(label)]);
        self.done.replace(Some(Box::new(done)));
        self.popover.set_pointing_to(Some(place));
        self.popover.popup();
        self.text.grab_focus();
    }

    /// Takes the popover off its parent, for a feature that is turned off. What was
    /// typed in an open one is answered first.
    #[cfg(feature = "footnotes")]
    pub(super) fn remove(&self) {
        self.popover.popdown();
        if self.popover.parent().is_some() {
            self.popover.unparent();
        }
    }

    /// Points the open popover at `place`, for a page that moves under it.
    /// Closed, it stays as it is.
    pub(super) fn point_to(&self, place: &gdk::Rectangle) {
        if self.popover.is_visible() && self.popover.pointing_to() != (true, *place) {
            self.popover.set_pointing_to(Some(place));
        }
    }

    /// The popover, its text and its button.
    pub(super) fn parts(&self) -> (&gtk::Popover, &gtk::TextView, &gtk::Button) {
        (&self.popover, &self.text, &self.button)
    }
}
