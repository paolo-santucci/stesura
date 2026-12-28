//! The choice of the format before the file chooser (EXP-01, EXP-02; mockups 55, 56).
//!
//! The formats of the shell come first, without a heading; those of the modules
//! follow under "More Formats".

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};

use super::export_format::FormatItem;
use super::hosts::Owner;

const WIDTH: i32 = 660;

/// Builds the dialog called `title` for the text called `subject`.
///
/// `formats` are the offers in the order they are shown, and `last` is the id of the one
/// that is chosen at first; without it, or when it is not offered, the first is.
/// `chosen` runs with the format after the dialog has closed on Export….
///
/// Returns `None` when there is no format to choose.
pub(super) fn build(
    title: &str,
    subject: &str,
    formats: &[FormatItem],
    last: Option<&str>,
    chosen: impl Fn(FormatItem) + 'static,
) -> Option<adw::Dialog> {
    let at_first = formats
        .iter()
        .position(|format| Some(format.id) == last)
        .unwrap_or(0);
    let selected = *formats.get(at_first)?;
    let selected = Rc::new(std::cell::Cell::new(selected));

    let own = adw::PreferencesGroup::new();
    let more = adw::PreferencesGroup::builder()
        .title(gettext("More Formats"))
        .visible(false)
        .build();
    let mut first: Option<gtk::CheckButton> = None;
    for (index, format) in formats.iter().copied().enumerate() {
        let radio = gtk::CheckButton::builder()
            .valign(gtk::Align::Center)
            .active(index == at_first)
            .build();
        radio.set_group(first.as_ref());
        first.get_or_insert_with(|| radio.clone());
        let selected = Rc::clone(&selected);
        radio.connect_toggled(move |radio| {
            if radio.is_active() {
                selected.set(format);
            }
        });
        let row = adw::ActionRow::builder()
            .title((format.title)())
            .subtitle((format.subtitle)())
            .activatable_widget(&radio)
            .build();
        row.add_prefix(&radio);
        if format.owner == Owner::Shell {
            own.add(&row);
        } else {
            more.add(&row);
            more.set_visible(true);
        }
    }
    let page = adw::PreferencesPage::new();
    page.add(&own);
    page.add(&more);
    page.add(
        &adw::PreferencesGroup::builder()
            .description(gettext("Notes, placeholders and Darlings stay in Stesura."))
            .build(),
    );

    let cancel = gtk::Button::with_mnemonic(&pgettext("button", "_Cancel"));
    let export = gtk::Button::with_label(&gettext("Export…"));
    export.add_css_class("suggested-action");
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .title_widget(&adw::WindowTitle::new(title, subject))
        .build();
    header.pack_start(&cancel);
    header.pack_end(&export);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&page));
    // The format of the last time is chosen, so Enter alone goes on.
    let dialog = adw::Dialog::builder()
        .title(title)
        .content_width(WIDTH)
        .child(&view)
        .default_widget(&export)
        .focus_widget(&export)
        .build();
    dialog.set_widget_name("export-dialog");

    let weak = dialog.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
    });
    let weak = dialog.downgrade();
    export.connect_clicked(move |_| {
        // Closed first, so that the file chooser belongs to the window.
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
        chosen(selected.get());
    });
    Some(dialog)
}
