//! One corner status label of the project window: the desk label and its twin
//! in the footer of the pane on the same side (FR-48, FR-49).
//!
//! The parent module decides where each label is shown (see
//! [`layout`](super::layout)); this module only owns the widgets.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib, pango};

use super::super::corner_status::{
    corner_form, CornerForm, CornerText, Placement, DESK_LABEL_MARGIN,
};

/// The corner status as the shell last received it, and what the short form
/// needs to decide: the full text, its width and the desk margin.
///
/// The full text stays here because the desk label may show the short form
/// while the pane footer and the compact subtitle always use the full one.
pub(super) struct StatusState {
    /// The last text of both corners, in full.
    pub(super) text: RefCell<CornerText>,
    /// Width of the full right text on the desk label, measured once per text.
    pub(super) full_px: Cell<i32>,
    /// Free desk width at the right of the visible sheet. Before the first
    /// layout nothing narrows the label, so it starts at the maximum.
    pub(super) margin_px: Cell<i32>,
    /// How many announcements the live region received (observed by the smoke).
    pub(super) announced: Cell<usize>,
}

impl StatusState {
    pub(super) fn new() -> Self {
        StatusState {
            text: RefCell::new(CornerText::default()),
            full_px: Cell::new(0),
            margin_px: Cell::new(i32::MAX),
            announced: Cell::new(0),
        }
    }
}

/// Puts the bytes `strong` of the text of `label` in bold, and no others.
fn embolden(label: &gtk::Label, strong: &[Range<usize>]) {
    let look = pango::AttrList::new();
    for part in strong {
        let mut bold = pango::AttrInt::new_weight(pango::Weight::Bold);
        bold.set_start_index(u32::try_from(part.start).unwrap_or(u32::MAX));
        bold.set_end_index(u32::try_from(part.end).unwrap_or(u32::MAX));
        look.insert(bold);
    }
    label.set_attributes(Some(&look).filter(|_| !strong.is_empty()));
}

/// One corner label on the desk and its twin in the footer of the pane on the
/// same side. Cloning shares the widgets.
#[derive(Clone)]
pub(super) struct Corner {
    pub(super) desk: gtk::Label,
    pub(super) footer: gtk::Box,
    pub(super) footer_label: gtk::Label,
}

impl Corner {
    pub(super) fn new(halign: gtk::Align) -> Self {
        let desk = gtk::Label::builder()
            .halign(halign)
            .valign(gtk::Align::End)
            .margin_start(DESK_LABEL_MARGIN)
            .margin_end(DESK_LABEL_MARGIN)
            .margin_bottom(DESK_LABEL_MARGIN)
            .build();
        desk.add_css_class("numeric");
        desk.add_css_class("caption");
        // F6 lands on whichever of the two labels is on screen (FR-49). GtkLabel only
        // takes the keyboard focus when it is selectable.
        desk.set_focusable(true);
        desk.set_selectable(true);
        // The colour of the desk text token, defined under `.page-surface`.
        desk.add_css_class("page-muted");

        // The footer keeps the text on the side its desk twin is on.
        let (side, justify) = if halign == gtk::Align::End {
            (1.0, gtk::Justification::Right)
        } else {
            (0.0, gtk::Justification::Left)
        };
        let footer_label = gtk::Label::builder()
            .xalign(side)
            .justify(justify)
            .margin_start(DESK_LABEL_MARGIN)
            .margin_end(DESK_LABEL_MARGIN)
            .margin_top(6)
            .margin_bottom(6)
            .wrap(true)
            .build();
        footer_label.add_css_class("numeric");
        footer_label.add_css_class("caption");
        footer_label.set_focusable(true);
        footer_label.set_selectable(true);
        let footer = gtk::Box::new(gtk::Orientation::Vertical, 0);
        footer.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        footer.append(&footer_label);
        footer.set_visible(false);
        Corner {
            desk,
            footer,
            footer_label,
        }
    }

    /// Runs `open` on a click and on Enter on the label that is on screen. What `open`
    /// shows may hang from the label, whose controllers then see its keys and its
    /// clicks too: those are not for the label.
    pub(super) fn connect_chosen(&self, open: &Rc<impl Fn() -> bool + 'static>) {
        for label in [&self.desk, &self.footer_label] {
            let keys = gtk::EventControllerKey::new();
            let run = Rc::clone(open);
            keys.connect_key_pressed(move |keys, key, _, _| {
                let is_enter = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter);
                let is_here = keys.widget().is_some_and(|label| label.is_focus());
                if is_enter && is_here && run() {
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            label.add_controller(keys);
            // At the press and before the label, which would take it for its selection.
            let click = gtk::GestureClick::builder()
                .button(gdk::BUTTON_PRIMARY)
                .propagation_phase(gtk::PropagationPhase::Capture)
                .build();
            let run = Rc::clone(open);
            click.connect_pressed(move |click, _, _, _| {
                let clicked = click.current_event().and_then(|event| event.surface());
                let native = click.widget().and_then(|label| label.native());
                let is_here = clicked == native.and_then(|native| native.surface());
                if is_here && run() {
                    click.set_state(gtk::EventSequenceState::Claimed);
                }
            });
            label.add_controller(click);
        }
    }

    /// Shows the label where `at` says; the others stay hidden.
    pub(super) fn show_at(&self, at: Placement) {
        self.desk.set_visible(at == Placement::Desk);
        self.footer.set_visible(at == Placement::PaneFooter);
    }

    /// Sets the text of both twins, wherever the layout shows them, with the parts at
    /// `strong` in bold.
    pub(super) fn set_text(&self, text: &str, strong: &[Range<usize>]) {
        for label in [&self.desk, &self.footer_label] {
            label.set_label(text);
            embolden(label, strong);
        }
    }

    /// The width in px of the text the desk label shows now, without its margins.
    ///
    /// A measure first, so that the style (the caption font) is resolved and
    /// the label's layout carries it; the width then is the label's own text
    /// width whatever the allocation.
    pub(super) fn desk_text_width(&self) -> i32 {
        self.desk.measure(gtk::Orientation::Horizontal, -1);
        self.desk.layout().pixel_size().0
    }

    /// Shows on the desk label the text of the form that fits `margin_px`.
    /// The footer twin is not touched: it always has the full text.
    pub(super) fn show_form(&self, state: &StatusState) {
        let text = state.text.borrow();
        let shown = match corner_form(state.margin_px.get(), state.full_px.get()) {
            CornerForm::Full => &text.right,
            CornerForm::Short => &text.right_short,
        };
        self.desk.set_label(shown);
        embolden(&self.desk, &text.strong_figures(shown));
    }

    /// Announces `message` politely from the desk label. The label is always
    /// in the tree; the announcement is not tied to its visibility.
    pub(super) fn announce(&self, message: &str) {
        self.desk
            .announce(message, gtk::AccessibleAnnouncementPriority::Low);
    }
}
