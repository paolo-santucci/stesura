//! The Page page of Preferences: the size of the pages (EDT-06, bible 6.9).
//!
//! One size for the page views, the preview and the PDF. The other rows of mockup
//! 22 come with their settings. A choice that cannot be saved goes back to the one
//! in use, with a toast.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use stesura_core::page_format::PageFormat;
use stesura_core::storage::Library;

use crate::ui::error_text;

/// What the page needs to store the size and to tell about it.
pub(in crate::ui) struct PageContext {
    /// The library whose `page.toml` holds the size.
    pub(in crate::ui) library: Library,
    /// The size in use, which this page changes once it is stored.
    pub(in crate::ui) format: Rc<Cell<PageFormat>>,
    /// Presents a toast; the window shows it over the dialog.
    pub(in crate::ui) show_toast: Rc<dyn Fn(&adw::Toast)>,
    /// Runs after another size was stored and taken into use.
    pub(in crate::ui) format_changed: Rc<dyn Fn()>,
}

/// The size in the unit it is known by, and in the other one.
fn names_of(format: PageFormat) -> (String, String) {
    match format {
        PageFormat::Cm135x215 => (gettext("13.5 × 21.5 cm"), gettext("5.3 × 8.5 inches")),
        PageFormat::In6x9 => (gettext("6 × 9 inches"), gettext("15.2 × 22.9 cm")),
    }
}

/// Builds the page from the size in use.
pub(in crate::ui) fn page_page(context: &Rc<PageContext>) -> adw::PreferencesPage {
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Page Size"))
        .description(gettext(
            "For single and facing pages, the preview and the PDF",
        ))
        .build();
    let radios = PageFormat::ALL.map(|format| {
        let radio = gtk::CheckButton::builder()
            .valign(gtk::Align::Center)
            .active(format == context.format.get())
            .build();
        (format, radio)
    });
    for (_, radio) in &radios[1..] {
        radio.set_group(Some(&radios[0].1));
    }
    for (format, radio) in &radios {
        let (title, subtitle) = names_of(*format);
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(subtitle)
            .activatable_widget(radio)
            .build();
        row.add_prefix(radio);
        group.add(&row);
    }
    for (format, radio) in &radios {
        let (context, format) = (Rc::clone(context), *format);
        // The group holds the buttons, and a button must not hold the group.
        let others = radios
            .each_ref()
            .map(|(format, radio)| (*format, radio.downgrade()));
        radio.connect_active_notify(move |radio| {
            // Also the end of the notification that going back causes below.
            if !radio.is_active() || format == context.format.get() {
                return;
            }
            if let Err(error) = context.library.set_page_format(format) {
                let toast = adw::Toast::builder()
                    .title(error_text::message(&error))
                    .use_markup(false)
                    .build();
                (context.show_toast)(&toast);
                let in_use = others.iter().find(|(id, _)| *id == context.format.get());
                if let Some(button) = in_use.and_then(|(_, button)| button.upgrade()) {
                    button.set_active(true);
                }
                return;
            }
            context.format.set(format);
            (context.format_changed)();
        });
    }
    let page = adw::PreferencesPage::builder()
        .title(gettext("Page"))
        .icon_name("text-x-generic-symbolic")
        .build();
    page.add(&group);
    page
}
