//! The groups Reading Aloud and Look Up of the General page (LNG-07; mockup 62), there
//! while the module is on.
//!
//! The voices are those of the computer. Asking for them can start the speech service,
//! so it happens when the page is first seen, away from the thread of GTK.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gio, glib};
use stesura_core::speech::{Speaker, SpeechError, Speed, Voice};
use stesura_core::storage::{DeviceSettings, SpeechSettings};

use super::choice_list::{ChoiceList, ListEntry};
use super::setting_rows::ShowToast;
use crate::ui::error_text;
use crate::ui::language_name::voice_name;

/// Builds both groups. `is_on` says whether the module is on; it can change in the
/// Features page of the same window.
pub(super) fn reading_groups(
    page: &adw::PreferencesPage,
    device: &DeviceSettings,
    show_toast: &ShowToast,
    is_on: Rc<dyn Fn() -> bool>,
) -> [adw::PreferencesGroup; 2] {
    let reading = adw::PreferencesGroup::builder()
        .title(gettext("Reading Aloud"))
        .build();
    reading.add(&voice_row(device, show_toast));
    reading.add(&speed_row(device, show_toast));
    let look_up = adw::PreferencesGroup::builder()
        .title(gettext("Look Up"))
        .build();
    look_up.add(&dictionary_row());
    let groups = [reading, look_up];
    let follow = {
        let groups = groups.clone();
        move || {
            for group in &groups {
                group.set_visible(is_on());
            }
        }
    };
    follow();
    page.connect_map(move |_| follow());
    groups
}

/// The settings in use. A file that cannot be read counts as no choice, which is what
/// reading does with it.
fn stored(device: &DeviceSettings) -> SpeechSettings {
    device.speech().unwrap_or_default()
}

/// Changes the settings; `false`, with a toast, when they could not be stored.
fn change(
    device: &DeviceSettings,
    show_toast: &ShowToast,
    change: impl FnOnce(&mut SpeechSettings),
) -> bool {
    let changed = device.change_speech(change);
    if let Err(error) = &changed {
        let toast = adw::Toast::builder()
            .title(error_text::message(error))
            .use_markup(false)
            .build();
        show_toast(&toast);
    }
    changed.is_ok()
}

fn speed_row(device: &DeviceSettings, show_toast: &ShowToast) -> adw::ComboRow {
    let names = Speed::ALL.map(|speed| match speed {
        Speed::Slower => gettext("Slower"),
        Speed::Normal => pgettext("reading speed", "Normal"),
        Speed::Faster => gettext("Faster"),
        Speed::Fastest => gettext("Fastest"),
    });
    let place = |device: &DeviceSettings| {
        let speed = stored(device).speed;
        let place = Speed::ALL.iter().position(|own| *own == speed);
        place
            .and_then(|place| u32::try_from(place).ok())
            .unwrap_or(0)
    };
    let row = adw::ComboRow::builder()
        .title(gettext("Speed"))
        .model(&gtk::StringList::new(&names.each_ref().map(String::as_str)))
        .selected(place(device))
        .build();
    let (device, show_toast) = (device.clone(), Rc::clone(show_toast));
    row.connect_selected_notify(move |row| {
        let chosen = usize::try_from(row.selected()).ok();
        let Some(speed) = chosen.and_then(|place| Speed::ALL.get(place)) else {
            return;
        };
        // Going back notifies again, and then the choice is the one in use.
        if row.selected() != place(&device)
            && !change(&device, &show_toast, |settings| settings.speed = *speed)
        {
            row.set_selected(place(&device));
        }
    });
    row
}

/// The only dictionary (decision Q-08). The row says where Look Up goes before the
/// author uses it.
fn dictionary_row() -> adw::ComboRow {
    adw::ComboRow::builder()
        .title(gettext("Dictionary"))
        .subtitle(gettext(
            "Opens in your browser, in the language of the book",
        ))
        .model(&gtk::StringList::new(&["Wiktionary"]))
        .build()
}

struct VoiceRow {
    row: adw::ComboRow,
    list: ChoiceList,
    device: DeviceSettings,
    show_toast: ShowToast,
    /// The voices of the list, after the entry for that of the book.
    voices: RefCell<Vec<Voice>>,
    /// Set while the row itself changes its list or its choice.
    is_showing: Cell<bool>,
    is_asked: Cell<bool>,
}

fn voice_row(device: &DeviceSettings, show_toast: &ShowToast) -> adw::ComboRow {
    let row = adw::ComboRow::builder()
        .title(gettext("Voice"))
        .subtitle(gettext("The voices installed on this computer"))
        .enable_search(true)
        .search_match_mode(gtk::StringFilterMatchMode::Substring)
        .build();
    let voices = Rc::new(VoiceRow {
        list: ChoiceList::on(&row),
        row: row.clone(),
        device: device.clone(),
        show_toast: Rc::clone(show_toast),
        voices: RefCell::default(),
        is_showing: Cell::new(false),
        is_asked: Cell::new(false),
    });
    voices.show(Vec::new());
    let weak = Rc::downgrade(&voices);
    row.connect_map(move |_| {
        if let Some(voices) = weak.upgrade() {
            voices.ask();
        }
    });
    let weak = Rc::downgrade(&voices);
    row.connect_selected_notify(move |_| {
        if let Some(voices) = weak.upgrade() {
            voices.chosen();
        }
    });
    // The row owns its parts; they know it only while it lives.
    row.connect_destroy(move |_| {
        let _kept = &voices;
    });
    row
}

/// The names of `voices`, each of them once: two programs can have a voice of one name.
fn names(voices: &[Voice]) -> Vec<String> {
    let plain = |voice: &Voice| voice_name(&voice.language, &voice.name);
    voices
        .iter()
        .map(|voice| {
            let name = plain(voice);
            let is_shared = voices.iter().filter(|other| plain(other) == name).count() > 1;
            if is_shared {
                format!("{name} ({}, {})", voice.module, voice.language)
            } else {
                name
            }
        })
        .collect()
}

impl VoiceRow {
    /// Shows `voices`, with the one the author chose, also where the computer does not
    /// have it now.
    fn show(&self, mut voices: Vec<Voice>) {
        let chosen = stored(&self.device).voice;
        if let Some(chosen) = chosen.as_ref().filter(|chosen| !voices.contains(chosen)) {
            voices.push(chosen.clone());
        }
        voices.sort_by_cached_key(|voice| voice_name(&voice.language, &voice.name));
        voices.dedup();
        let entry = |name| ListEntry { name, note: None };
        let entries = names(&voices).into_iter().map(entry).collect();
        let place = voices
            .iter()
            .position(|voice| Some(voice) == chosen.as_ref());
        let place = place.map_or(0, |place| u32::try_from(place + 1).unwrap_or(0));
        self.voices.replace(voices);
        self.is_showing.set(true);
        self.list
            .show(&[vec![entry(gettext("As in the Book"))], entries]);
        self.row.set_selected(place);
        self.is_showing.set(false);
    }

    /// Asks the computer for its voices, once.
    fn ask(self: &Rc<Self>) {
        if self.is_asked.replace(true) {
            return;
        }
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let asked = gio::spawn_blocking(|| Speaker::connect()?.voices(None)).await;
            let Some(this) = weak.upgrade() else {
                return;
            };
            // A worker that failed has found no voice.
            let found = asked.unwrap_or(Err(SpeechError::Unavailable));
            let voices = found.unwrap_or_else(|error| {
                if !matches!(error, SpeechError::Unavailable) {
                    glib::g_warning!("stesura", "the voices of the computer: {error}");
                }
                Vec::new()
            });
            if voices.is_empty() {
                this.row
                    .set_subtitle(&gettext("No voices on this computer"));
            }
            this.show(voices);
        });
    }

    fn chosen(self: &Rc<Self>) {
        if self.is_showing.get() {
            return;
        }
        let place = usize::try_from(self.row.selected()).unwrap_or(0);
        let voice = place.checked_sub(1).and_then(|place| {
            let voices = self.voices.borrow();
            voices.get(place).cloned()
        });
        if !change(&self.device, &self.show_toast, |settings| {
            settings.voice = voice
        }) {
            // The list the author chose from is still at work and must keep its entries.
            let weak = Rc::downgrade(self);
            glib::idle_add_local_once(move || {
                if let Some(row) = weak.upgrade() {
                    let voices = row.voices.borrow().clone();
                    row.show(voices);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_voices_of_one_name_are_told_apart() {
        let voice = |module: &str, name: &str| Voice {
            module: module.to_owned(),
            name: name.to_owned(),
            language: "it".to_owned(),
        };
        let voices = [
            voice("rhvoice", "Giulia"),
            voice("piper", "Giulia"),
            voice("piper", "Luca"),
        ];
        assert_eq!(
            names(&voices),
            [
                "Italian, Giulia (rhvoice, it)",
                "Italian, Giulia (piper, it)",
                "Italian, Luca"
            ]
        );
    }
}
