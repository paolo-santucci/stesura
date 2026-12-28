//! The name of the mode of the keys before the corner status on the left (EDT-09,
//! NAT-02; bible 6.10, mockups 38, 39 and 47).
//!
//! Keys that change their meaning must always say so. The mark is thus the one part of
//! the corner status that does not dim: it is beside the label on the desk and in the
//! footer of the pane, never inside what dims.

use std::cell::RefCell;

use adw::prelude::*;
use gettextrs::pgettext;
use gtk::pango;

use super::super::corner_status::{Placement, DESK_LABEL_MARGIN};
use super::super::page_theme::MODE_MARK_CLASS;
use super::corner::Corner;

/// The mark on the desk and its twin in the footer of the pane.
pub(super) struct ModeMark {
    desk: gtk::Label,
    footer: gtk::Label,
    /// The mark of the desk with the corner label after it.
    row: gtk::Box,
    /// The name of the mode, while the keys have modes.
    name: RefCell<Option<String>>,
}

impl ModeMark {
    /// Puts a mark, still hidden, before both labels of `corner`. Its label of the desk
    /// goes in [`ModeMark::row`].
    pub(super) fn before(corner: &Corner) -> Self {
        let [desk, footer] = [(); 2].map(|()| {
            let mark = gtk::Label::builder()
                .margin_start(DESK_LABEL_MARGIN)
                .valign(gtk::Align::Center)
                .visible(false)
                .build();
            mark.add_css_class("caption");
            mark.add_css_class(MODE_MARK_CLASS);
            mark
        });
        desk.set_margin_bottom(DESK_LABEL_MARGIN);
        let row = gtk::Box::builder()
            .halign(gtk::Align::Start)
            .valign(gtk::Align::End)
            .build();
        row.append(&desk);
        corner.desk.set_valign(gtk::Align::Center);
        row.append(&corner.desk);
        let footer_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        corner.footer.remove(&corner.footer_label);
        footer_row.append(&footer);
        corner.footer_label.set_hexpand(true);
        footer_row.append(&corner.footer_label);
        corner.footer.append(&footer_row);
        Self {
            desk,
            footer,
            row,
            name: RefCell::default(),
        }
    }

    /// What goes on the desk.
    pub(super) fn row(&self) -> &gtk::Box {
        &self.row
    }

    /// Takes the name of the mode, or `None` when the keys have none.
    pub(super) fn set(&self, name: Option<&str>) {
        self.name.replace(name.map(str::to_owned));
        for mark in [&self.desk, &self.footer] {
            mark.set_label(name.unwrap_or_default());
        }
    }

    pub(super) fn is_on(&self) -> bool {
        self.name.borrow().is_some()
    }

    /// Shows the mark where the corner status is.
    pub(super) fn show_at(&self, at: Placement) {
        let is_on = self.is_on();
        self.desk.set_visible(is_on && at == Placement::Desk);
        self.footer
            .set_visible(is_on && at == Placement::PaneFooter);
    }

    /// Makes `status` the subtitle of `title`, after the name of the mode in bold.
    pub(super) fn lead_subtitle(&self, title: &adw::WindowTitle, status: &str) {
        let name = self.name.borrow();
        let Some(name) = name.as_deref() else {
            title.set_subtitle(status);
            set_bold(title, 0);
            return;
        };
        let led = pgettext("corner status", "{mode} · {status}")
            .replace("{mode}", name)
            .replace("{status}", status);
        title.set_subtitle(&led);
        set_bold(title, name.len());
    }

    /// The name on screen beside the corner label; `None` where the subtitle has it.
    #[cfg(feature = "vim-keys")]
    pub(super) fn shown(&self) -> Option<String> {
        let marks = [&self.desk, &self.footer];
        let mark = marks.into_iter().find(|mark| mark.is_visible());
        mark.map(|mark| mark.label().to_string())
    }
}

/// Makes the first `bytes` of the subtitle bold. `AdwWindowTitle` takes plain text only,
/// so the weight goes to the label it has inside.
fn set_bold(title: &adw::WindowTitle, bytes: usize) {
    let Some(label) = subtitle_label(title.upcast_ref()) else {
        return;
    };
    let attributes = pango::AttrList::new();
    if bytes > 0 {
        let mut bold = pango::AttrInt::new_weight(pango::Weight::Bold);
        bold.set_start_index(0);
        bold.set_end_index(u32::try_from(bytes).unwrap_or(u32::MAX));
        attributes.insert(bold);
    }
    label.set_attributes(Some(&attributes));
}

/// The label with the style class `subtitle` under `widget`.
fn subtitle_label(widget: &gtk::Widget) -> Option<gtk::Label> {
    let label = widget.downcast_ref::<gtk::Label>();
    if let Some(label) = label.filter(|label| label.has_css_class("subtitle")) {
        return Some(label.clone());
    }
    let mut child = widget.first_child();
    // Depth first, until the label is found.
    while let Some(widget) = child {
        if let Some(label) = subtitle_label(&widget) {
            return Some(label);
        }
        child = widget.next_sibling();
    }
    None
}
