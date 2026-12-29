//! The General page of Preferences (bible 6.9, mockup 62): the interface, the language
//! of the spell check (LNG-03, LNG-04), reading aloud, where the books are and their
//! backups (STO-06).
//!
//! The list holds the dictionaries of this build and nothing else, so a language
//! that can be chosen always works. A choice that cannot be saved goes back to
//! the stored one, with a toast.

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::glib;
use stesura_core::spelling::Language;
use stesura_core::storage::{DeviceSettings, FirstView, Library};

use super::backup_group::backup_group;
use super::interface_group::interface_group;
#[cfg(feature = "read-aloud")]
use super::reading_groups::reading_groups;
use crate::ui::backups::Backups;
use crate::ui::error_text;
use crate::ui::library_folder::shown_name;
use crate::ui::look_store::LookStore;

/// What the page needs to store the language and to tell about it.
pub(in crate::ui) struct GeneralContext {
    /// The library whose `custom-words.toml` holds the language.
    pub(in crate::ui) library: Library,
    /// Where the size of the interface is kept, on this computer.
    pub(in crate::ui) looks: LookStore,
    /// The settings of this computer, with where a new book begins.
    pub(in crate::ui) device: DeviceSettings,
    /// Presents a toast; the window shows it over the dialog.
    pub(in crate::ui) show_toast: Rc<dyn Fn(&adw::Toast)>,
    /// Runs after another language was stored.
    pub(in crate::ui) language_changed: Rc<dyn Fn()>,
    /// The backups of the library, where the application makes them.
    pub(in crate::ui) backups: Rc<dyn Fn() -> Option<Rc<Backups>>>,
    /// Whether the module that reads aloud and looks words up is on.
    #[cfg(feature = "read-aloud")]
    pub(in crate::ui) reads_aloud: Rc<dyn Fn() -> bool>,
    /// The groups of the optional features that are on.
    pub(in crate::ui) feature_groups: Rc<dyn Fn() -> Vec<adw::PreferencesGroup>>,
}

/// The name of `language` in the list.
pub(in crate::ui) fn name_of(language: Language) -> String {
    match language {
        Language::Italian => gettext("Italian"),
        Language::EnglishUnitedStates => gettext("English (US)"),
        Language::EnglishUnitedKingdom => gettext("English (UK)"),
        Language::EnglishCanada => gettext("English (Canada)"),
        Language::EnglishAustralia => gettext("English (Australia)"),
    }
}

/// The stored choice. A file that cannot be read counts as no choice, which is
/// what the spell check does with it.
fn stored(library: &Library) -> Option<Language> {
    library
        .spelling_settings()
        .ok()
        .and_then(|settings| settings.language())
}

/// The row of the list that shows `language`: the first is that of the book.
fn row_of(language: Option<Language>) -> u32 {
    let index = language.and_then(|language| Language::ALL.iter().position(|l| *l == language));
    index.map_or(0, |index| u32::try_from(index).unwrap_or(0) + 1)
}

/// The language of row `row`; `None` for that of the book.
fn language_of(row: u32) -> Option<Language> {
    let index = usize::try_from(row).ok()?.checked_sub(1)?;
    Language::ALL.get(index).copied()
}

/// Builds the page from the stored state.
pub(in crate::ui) fn general_page(context: &Rc<GeneralContext>) -> adw::PreferencesPage {
    let mut names = vec![gettext("As in the Book")];
    names.extend(Language::ALL.iter().copied().map(name_of));
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let row = adw::ComboRow::builder()
        .title(gettext("Language"))
        .model(&gtk::StringList::new(&names))
        .selected(row_of(stored(&context.library)))
        .build();
    let (backups, show_toast) = (context.backups.clone(), context.show_toast.clone());
    let interface = interface_group(&context.looks, &show_toast);
    let of_features = (context.feature_groups)();
    let books = books_group(context);
    #[cfg(feature = "read-aloud")]
    let (device, reads_aloud) = (context.device.clone(), Rc::clone(&context.reads_aloud));
    let context = context.clone();
    row.connect_selected_notify(move |row| {
        let chosen = language_of(row.selected());
        // Also the end of the notification that going back causes below.
        if chosen == stored(&context.library) {
            return;
        }
        let saved = context
            .library
            .change_spelling_settings(|settings| settings.set_language(chosen));
        match saved {
            Ok(_) => (context.language_changed)(),
            Err(error) => {
                let toast = adw::Toast::builder()
                    .title(error_text::message(&error))
                    .use_markup(false)
                    .build();
                (context.show_toast)(&toast);
                row.set_selected(row_of(stored(&context.library)));
            }
        }
    });
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Spelling"))
        .build();
    group.add(&row);
    let page = adw::PreferencesPage::builder()
        .title(gettext("General"))
        .icon_name("preferences-system-symbolic")
        .build();
    page.add(&interface);
    page.add(&group);
    #[cfg(feature = "read-aloud")]
    for group in reading_groups(&page, &device, &show_toast, reads_aloud) {
        page.add(&group);
    }
    for group in &of_features {
        page.add(group);
    }
    page.add(&books);
    if let Some(backups) = (backups)() {
        page.add(&backup_group(&backups, &show_toast));
    }
    page
}

/// The folder of the library and where a new book begins (LIB-01, LIB-06, OPT-02).
fn books_group(context: &Rc<GeneralContext>) -> adw::PreferencesGroup {
    let change = gtk::Button::builder()
        .label(gettext("Change…"))
        .valign(gtk::Align::Center)
        .action_name("win.choose-library-folder")
        .build();
    let folder = adw::ActionRow::builder()
        .title(gettext("Library Folder"))
        .subtitle(glib::markup_escape_text(&shown_name(
            context.library.folder(),
        )))
        .build();
    folder.add_suffix(&change);

    let in_outline = |device: &DeviceSettings| {
        let start = device.start().unwrap_or_default();
        start.first_view == FirstView::Structure
    };
    let outline = adw::SwitchRow::builder()
        .title(gettext("Begin New Books in the Outline"))
        .subtitle(gettext("Otherwise a new book opens on its first page"))
        .active(in_outline(&context.device))
        .build();
    let context = Rc::clone(context);
    outline.connect_active_notify(move |row| {
        // Also the end of the notification that going back causes below.
        if row.is_active() == in_outline(&context.device) {
            return;
        }
        let view = if row.is_active() {
            FirstView::Structure
        } else {
            FirstView::Page
        };
        let stored = context.device.change_start(|start| start.first_view = view);
        if let Err(error) = stored {
            let toast = adw::Toast::builder()
                .title(error_text::message(&error))
                .use_markup(false)
                .build();
            (context.show_toast)(&toast);
            row.set_active(in_outline(&context.device));
        }
    });
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Books"))
        .build();
    group.add(&folder);
    group.add(&outline);
    group
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_its_own_row_after_that_of_the_book() {
        assert_eq!(row_of(None), 0);
        assert_eq!(language_of(0), None);
        for language in Language::ALL {
            assert_ne!(row_of(Some(language)), 0);
            assert_eq!(language_of(row_of(Some(language))), Some(language));
        }
    }

    #[test]
    fn a_row_past_the_list_is_no_choice() {
        assert_eq!(language_of(u32::MAX), None);
    }
}
