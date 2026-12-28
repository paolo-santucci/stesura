//! The dialog before a painting: the key, what is sent and who pays (COV-03, mockup 70).

use adw::prelude::*;
use gettextrs::{gettext, pgettext};

/// Width of the dialog, as that of the export (mockup 70).
const WIDTH: i32 = 660;
/// Where an author makes a key.
const KEYS_PAGE: &str = "https://platform.openai.com/api-keys";

/// Builds the dialog for the book called `title`. The field of the key is there only
/// while none is kept. `paint` runs after the dialog closed on Paint, with the key that
/// was typed.
pub(super) fn build(
    title: &str,
    has_key: bool,
    paint: impl Fn(Option<String>) + 'static,
) -> adw::Dialog {
    let cancel = gtk::Button::with_mnemonic(&pgettext("button", "_Cancel"));
    let accept = gtk::Button::with_mnemonic(&pgettext("button", "_Paint"));
    accept.add_css_class("suggested-action");
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .title_widget(&adw::WindowTitle::new(&gettext("Paint a Cover"), title))
        .build();
    header.pack_start(&cancel);
    header.pack_end(&accept);

    let page = adw::PreferencesPage::new();
    let key = (!has_key).then(key_row);
    if let Some(key) = &key {
        page.add(&key_group(key));
    }
    page.add(&what_happens());
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&page));
    let dialog = adw::Dialog::builder()
        .title(gettext("Paint a Cover"))
        .content_width(WIDTH)
        .child(&view)
        .default_widget(&accept)
        .build();
    dialog.set_widget_name("paint-cover");

    match &key {
        Some(key) => {
            accept.set_sensitive(false);
            let button = accept.clone();
            key.connect_changed(move |key| button.set_sensitive(typed(key).is_some()));
            let button = accept.clone();
            key.connect_entry_activated(move |_| {
                if button.is_sensitive() {
                    button.emit_clicked();
                }
            });
            dialog.set_focus(Some(key));
        }
        None => dialog.set_focus(Some(&accept)),
    }
    let weak = dialog.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
    });
    let weak = dialog.downgrade();
    accept.connect_clicked(move |_| {
        let typed = key.as_ref().and_then(typed);
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
        paint(typed);
    });
    dialog
}

/// The key in the field. Spaces around it come from copying; one inside is no key, and
/// neither is a character that a header cannot carry.
fn typed(row: &adw::PasswordEntryRow) -> Option<String> {
    let text = row.text();
    let key = text.trim();
    let is_key = !key.is_empty() && key.chars().all(|letter| letter.is_ascii_graphic());
    is_key.then(|| key.to_owned())
}

fn key_row() -> adw::PasswordEntryRow {
    let row = adw::PasswordEntryRow::builder()
        .title(gettext("OpenAI Key"))
        .build();
    row.set_widget_name("openai-key");
    row
}

fn key_group(row: &adw::PasswordEntryRow) -> adw::PreferencesGroup {
    let link = format!(
        "<a href=\"{KEYS_PAGE}\">{}</a>",
        gtk::glib::markup_escape_text(&gettext("Get a key from OpenAI"))
    );
    let text = gettext("Kept in the keyring of this computer, never in the library.");
    let text = gtk::glib::markup_escape_text(&text);
    let note = gtk::Label::builder()
        .label(format!("{text} {link}"))
        .use_markup(true)
        .wrap(true)
        .xalign(0.0)
        .margin_top(12)
        .build();
    note.add_css_class("caption");
    note.add_css_class("dimmed");
    let group = adw::PreferencesGroup::new();
    group.add(row);
    group.add(&note);
    group
}

fn what_happens() -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title(gettext("What Happens"))
        .build();
    for (title, subtitle) in [
        (
            gettext("A part of the text goes to OpenAI"),
            gettext("The title and your name are not sent: Stesura writes them on the picture"),
        ),
        (
            gettext("OpenAI charges your account for each picture"),
            gettext("Stesura asks for one picture and only when you press Paint"),
        ),
    ] {
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(subtitle)
            .build();
        group.add(&row);
    }
    group
}
