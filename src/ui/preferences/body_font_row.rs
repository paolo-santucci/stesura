//! The Body Font row (EDT-04; mockup 59): the fonts Stesura carries, and with the module
//! Alignment and Other Fonts any font installed on the computer.
//!
//! A book keeps the font the author chose when the module goes off: its entry stays, and
//! only "Other Font…" leaves the list.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib, pango};
use stesura_core::page_style::{BodyFont, InstalledFont};

use super::choice_list::{ChoiceList, ListEntry};
use super::setting_rows::{Setting, ShowToast};

/// Whether the module that offers other fonts is on.
pub(super) type OffersOthers = Rc<dyn Fn() -> bool>;

struct BodyFontRow {
    row: adw::ComboRow,
    list: ChoiceList,
    setting: Setting<BodyFont>,
    show_toast: ShowToast,
    offers_others: OffersOthers,
    /// Set while the row itself changes its list or its choice.
    is_showing: Cell<bool>,
}

/// Builds the row. It holds what it needs for as long as it is there.
pub(super) fn body_font_row(
    setting: Setting<BodyFont>,
    show_toast: &ShowToast,
    offers_others: OffersOthers,
) -> adw::ComboRow {
    let row = adw::ComboRow::builder().title(gettext("Body Font")).build();
    let fonts = Rc::new(BodyFontRow {
        list: ChoiceList::on(&row),
        row: row.clone(),
        setting,
        show_toast: Rc::clone(show_toast),
        offers_others,
        is_showing: Cell::new(false),
    });
    fonts.show();
    // The module can be turned on and off in the Features page of the same window.
    let weak = Rc::downgrade(&fonts);
    row.connect_map(move |_| {
        if let Some(fonts) = weak.upgrade() {
            fonts.show();
        }
    });
    let weak = Rc::downgrade(&fonts);
    row.connect_selected_notify(move |_| {
        if let Some(fonts) = weak.upgrade() {
            fonts.chosen();
        }
    });
    // The row owns its parts; they know it only while it lives.
    row.connect_destroy(move |_| {
        let _kept = &fonts;
    });
    row
}

/// Whether the computer has a font of the family `name`.
fn is_installed(row: &adw::ComboRow, name: &str) -> bool {
    let map = row.pango_context().font_map();
    map.is_some_and(|map| map.list_families().iter().any(|own| own.name() == name))
}

/// A map with the fonts of the computer alone, without the files that Stesura gave to the
/// map of its widgets: Pango knows no usual face for those, and the dialog of GTK stops
/// the application when the author chooses such a font.
fn fonts_of_the_computer(widget: &impl IsA<gtk::Widget>) -> Option<pango::FontMap> {
    let of_widgets = widget.pango_context().font_map()?;
    // A new map of the same kind starts from the configuration of the system.
    glib::Object::with_type(of_widgets.type_()).downcast().ok()
}

/// Whether the dialog may list `family`: a settings file can keep its name, and it has the
/// usual face that the dialog shows. A family of italics alone has none.
fn can_be_offered(family: &pango::FontFamily) -> bool {
    BodyFont::of_family(&family.name()).is_some() && family.face(None).is_some()
}

impl BodyFontRow {
    /// The fonts of the list, in its order; "Other Font…" comes after them.
    fn fonts(&self) -> Vec<BodyFont> {
        let mut fonts = BodyFont::ALL.to_vec();
        let in_use = (self.setting.current)();
        if matches!(in_use, BodyFont::Installed(_)) {
            fonts.push(in_use);
        }
        fonts
    }

    /// Shows the list as it is now, with the font in use chosen.
    fn show(&self) {
        let fonts = self.fonts();
        let entry = |font: &BodyFont| ListEntry {
            name: font.name().to_owned(),
            note: match font {
                BodyFont::Installed(font) => Some(self.note(*font)),
                _ => None,
            },
        };
        let (own, installed) = fonts.split_at(BodyFont::ALL.len());
        let own: Vec<ListEntry> = own.iter().map(entry).collect();
        let mut others: Vec<ListEntry> = installed.iter().map(entry).collect();
        if (self.offers_others)() {
            others.push(ListEntry {
                name: gettext("Other Font…"),
                note: None,
            });
        }
        let in_use = (self.setting.current)();
        let place = fonts.iter().position(|font| *font == in_use).unwrap_or(0);
        self.is_showing.set(true);
        self.list.show(&[own, others]);
        self.row.set_selected(u32::try_from(place).unwrap_or(0));
        self.is_showing.set(false);
    }

    /// Shows the list again once the choice is done, and then runs `after`. The list that
    /// the author chose from is still at work until then, and must keep its entries.
    fn show_later(self: &Rc<Self>, after: impl Fn(&Rc<Self>) + 'static) {
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            if let Some(fonts) = weak.upgrade() {
                fonts.show();
                after(&fonts);
            }
        });
    }

    fn note(&self, font: InstalledFont) -> String {
        if is_installed(&self.row, font.family()) {
            gettext("Installed on this computer")
        } else {
            gettext("Not installed on this computer")
        }
    }

    /// The author chose an entry: stores its font, or asks for another one.
    fn chosen(self: &Rc<Self>) {
        if self.is_showing.get() {
            return;
        }
        let place = usize::try_from(self.row.selected()).unwrap_or(usize::MAX);
        match self.fonts().get(place) {
            Some(font) => {
                if self.setting.choose(*font, &self.show_toast) != *font {
                    self.show_later(|_| ());
                }
            }
            None => {
                // The row names the font in use while the author looks for another.
                self.show_later(Self::ask);
            }
        }
    }

    /// Opens the list of the fonts of the computer.
    fn ask(self: &Rc<Self>) {
        let window = self.row.root().and_downcast::<gtk::Window>();
        let can_be_offered = gtk::CustomFilter::new(|family| {
            let family = family.downcast_ref::<pango::FontFamily>();
            family.is_some_and(can_be_offered)
        });
        let dialog = gtk::FontDialog::builder()
            .title(gettext("Body Font"))
            .modal(true)
            .filter(&can_be_offered)
            .build();
        dialog.set_font_map(fonts_of_the_computer(&self.row).as_ref());
        let fonts = Rc::downgrade(self);
        dialog.choose_family(
            window.as_ref(),
            pango::FontFamily::NONE,
            gio::Cancellable::NONE,
            move |answer| {
                // Without an answer the author closed the list.
                let family = answer.ok().map(|family| family.name());
                let font = family.and_then(|name| BodyFont::of_family(&name));
                if let (Some(fonts), Some(font)) = (fonts.upgrade(), font) {
                    fonts.setting.choose(font, &fonts.show_toast);
                    fonts.show();
                }
            },
        );
    }
}
