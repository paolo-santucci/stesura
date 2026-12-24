//! One corner status label of the project window: the desk label and its twin
//! in the footer of the pane on the same side (FR-48, FR-49).
//!
//! The parent module decides where each label is shown (see
//! [`layout`](super::layout)); this module only owns the widgets.

use adw::prelude::*;

use super::super::corner_status::Placement;

/// Distance of the desk labels from the window edge (bible 5 `space.unit` steps).
pub(super) const DESK_LABEL_MARGIN: i32 = 12;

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

        let footer_label = gtk::Label::builder()
            .xalign(0.0)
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

    /// Shows the label where `at` says; the others stay hidden.
    pub(super) fn show_at(&self, at: Placement) {
        self.desk.set_visible(at == Placement::Desk);
        self.footer.set_visible(at == Placement::PaneFooter);
    }

    /// Sets the text of both twins, wherever the layout shows them.
    pub(super) fn set_text(&self, text: &str) {
        self.desk.set_label(text);
        self.footer_label.set_label(text);
    }

    /// Announces `message` politely from the desk label. The label is always
    /// in the tree; the announcement is not tied to its visibility.
    pub(super) fn announce(&self, message: &str) {
        self.desk
            .announce(message, gtk::AccessibleAnnouncementPriority::Low);
    }
}
