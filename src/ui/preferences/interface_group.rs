//! The group Interface of the General page: the language (LNG-01; mockups 62 and 63) and
//! the size (OPT-02).

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use stesura_core::page_look::InterfaceSize;
use stesura_core::storage::DeviceSettings;

use super::choice_list::{ChoiceList, ListEntry};
use super::setting_rows::{choice_row, Setting, ShowToast};
use crate::ui::error_text;
use crate::ui::interface_language::LANGUAGES;
use crate::ui::look;
use crate::ui::look_store::LookStore;

pub(super) fn interface_group(looks: &LookStore, show_toast: &ShowToast) -> adw::PreferencesGroup {
    let name = |size: InterfaceSize| {
        pgettext("interface size", "{percent} %").replace("{percent}", &size.percent().to_string())
    };
    let store = looks.clone();
    let size = choice_row(
        &gettext("Interface Size"),
        InterfaceSize::ALL.map(|size| (size, name(size))).into(),
        Setting {
            current: || look::current().device.interface_size,
            store: Rc::new(move |size| store.change_device(|look| look.interface_size = size)),
        },
        show_toast,
    );
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Interface"))
        .build();
    group.add(&language_row(looks.device(), show_toast));
    group.add(&size);
    group
}

/// The place in the list of the language in the settings; 0 is Follow System. A file
/// that cannot be read, and a language this build does not have, count as no choice, as
/// they do at the start.
fn stored(device: &DeviceSettings) -> u32 {
    let tag = device.interface_language().ok().flatten();
    let place = LANGUAGES
        .iter()
        .position(|language| Some(language.tag) == tag.as_deref());
    place.map_or(0, |place| u32::try_from(place + 1).unwrap_or(0))
}

/// Each language is written in itself, so that who does not read the one on screen
/// finds theirs.
fn language_row(device: &DeviceSettings, show_toast: &ShowToast) -> adw::ComboRow {
    let row = adw::ComboRow::builder()
        .title(gettext("Language"))
        .enable_search(true)
        .search_match_mode(gtk::StringFilterMatchMode::Substring)
        .build();
    let entry = |name: String| ListEntry { name, note: None };
    let languages = LANGUAGES.iter().map(|own| entry(own.name.to_owned()));
    ChoiceList::on(&row).show(&[vec![entry(gettext("Follow System"))], languages.collect()]);
    row.set_selected(stored(device));
    // Said when the author opens the list, and there from then on.
    if let Some(list) = popover_in(row.upcast_ref()) {
        let weak = row.downgrade();
        list.connect_show(move |_| {
            if let Some(row) = weak.upgrade() {
                row.set_subtitle(&gettext(
                    "A new language appears when you start Stesura again",
                ));
            }
        });
    }
    let (device, show_toast) = (device.clone(), Rc::clone(show_toast));
    row.connect_selected_notify(move |row| {
        // Also the end of the notification that going back causes below.
        if row.selected() == stored(&device) {
            return;
        }
        let place = usize::try_from(row.selected()).unwrap_or(0);
        let chosen = place.checked_sub(1).and_then(|place| LANGUAGES.get(place));
        let saved = device.set_interface_language(chosen.map(|language| language.tag));
        if let Err(error) = saved {
            let toast = adw::Toast::builder()
                .title(error_text::message(&error))
                .use_markup(false)
                .build();
            show_toast(&toast);
            row.set_selected(stored(&device));
        }
    });
    row
}

/// The popover below `widget`, which a combo row opens for its list and has no property
/// for.
fn popover_in(widget: &gtk::Widget) -> Option<gtk::Popover> {
    let mut child = widget.first_child();
    // Depth first, one child after another, until one is a popover or has it.
    while let Some(widget) = child {
        if let Some(popover) = widget.downcast_ref::<gtk::Popover>() {
            return Some(popover.clone());
        }
        if let Some(popover) = popover_in(&widget) {
            return Some(popover);
        }
        child = widget.next_sibling();
    }
    None
}
