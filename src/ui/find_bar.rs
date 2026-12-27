//! The Find and Replace bar under the header (FIND-01, mockup 10).
//!
//! Widgets only: what a field or a button does is connected by `find_tools`.
//! The bar has two rows, each centred: the words to find with the number of the
//! hit and the way to the others, and the words to put in their place.
//!
//! <!-- CANON GAP: mockup 10 shows no place for Match Case and Whole Words, which
//!      the agreed scope of Milestone 13 asks for; they are check items of a menu
//!      after the arrows, as in GNOME Text Editor. -->

use adw::prelude::*;
use gettextrs::gettext;
use gtk::gio;

use super::accelerators::label_of;

/// Space between the rows and between the parts of a row.
const SPACING: i32 = 6;
/// Natural width of a field, in characters: about the 360 px of mockup 10.
const FIELD_CHARS: i32 = 38;
/// A field never gets narrower, so that a word can be read in it.
const FIELD_MIN_CHARS: i32 = 8;

/// The stateful actions behind the two check items of the options menu.
pub(super) const MATCH_CASE: &str = "find-match-case";
pub(super) const WHOLE_WORDS: &str = "find-whole-words";

/// Which steps the bar can take now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Steps {
    /// There is a hit to go to.
    pub(super) go: bool,
    /// The hit on screen can be replaced.
    pub(super) replace: bool,
    /// Some hit can be replaced.
    pub(super) replace_all: bool,
}

/// The widgets of the bar.
pub(super) struct FindBar {
    pub(super) bar: gtk::SearchBar,
    pub(super) find: gtk::Text,
    /// The number of the hit on screen and how many there are.
    pub(super) count: gtk::Label,
    pub(super) previous: gtk::Button,
    pub(super) next: gtk::Button,
    pub(super) replacement: gtk::Entry,
    pub(super) replace: gtk::Button,
    pub(super) replace_all: gtk::Button,
}

impl FindBar {
    /// A closed bar with empty fields.
    pub(super) fn new() -> Self {
        let find = gtk::Text::builder()
            .name("find-field")
            .placeholder_text(gettext("Find"))
            .hexpand(true)
            .width_chars(FIELD_MIN_CHARS)
            .max_width_chars(FIELD_CHARS)
            .build();
        find.update_property(&[gtk::accessible::Property::Label(&gettext("Find"))]);
        let count = gtk::Label::new(None);
        count.add_css_class("dim-label");
        count.add_css_class("numeric");
        // An entry with something at its end other than an icon: GTK draws every
        // node of this name as one.
        let field = gtk::Box::builder().css_name("entry").build();
        field.append(&gtk::Image::from_icon_name("system-search-symbolic"));
        field.append(&find);
        field.append(&count);

        let previous = icon_button("go-up-symbolic", &label_of("win.find-previous"));
        let next = icon_button("go-down-symbolic", &label_of("win.find-next"));
        let first = gtk::Box::new(gtk::Orientation::Horizontal, SPACING);
        first.set_halign(gtk::Align::Center);
        first.append(&field);
        first.append(&previous);
        first.append(&next);
        first.append(&options_button());

        let replacement = gtk::Entry::builder()
            .name("replace-field")
            .placeholder_text(gettext("Replace with"))
            .primary_icon_name("edit-find-replace-symbolic")
            .primary_icon_activatable(false)
            .width_chars(FIELD_MIN_CHARS)
            .max_width_chars(FIELD_CHARS)
            .build();
        let label = gettext("Replace with");
        replacement.update_property(&[gtk::accessible::Property::Label(&label)]);
        let replace = gtk::Button::with_label(&gettext("Replace"));
        let replace_all = gtk::Button::with_label(&gettext("Replace All"));
        // The buttons go under the field where the window has no room for a row.
        let second = adw::WrapBox::builder()
            .child_spacing(SPACING)
            .line_spacing(SPACING)
            .align(0.5)
            .build();
        second.append(&replacement);
        second.append(&replace);
        second.append(&replace_all);
        let fields = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
        fields.add_widget(&field);
        fields.add_widget(&replacement);

        let rows = gtk::Box::new(gtk::Orientation::Vertical, SPACING);
        rows.append(&first);
        rows.append(&second);
        let bar = gtk::SearchBar::builder()
            .child(&rows)
            .show_close_button(false)
            .build();
        // The bar is there at once. During the first frame of its slide the field has
        // the focus but is not mapped, and GTK drops the letters typed in it.
        if let Some(slide) = bar.first_child().and_downcast::<gtk::Revealer>() {
            slide.set_transition_duration(0);
        }
        let name = label_of("win.find-replace");
        bar.update_property(&[gtk::accessible::Property::Label(&name)]);
        let this = Self {
            bar,
            find,
            count,
            previous,
            next,
            replacement,
            replace,
            replace_all,
        };
        this.set_steps(Steps::default());
        this
    }

    pub(super) fn is_open(&self) -> bool {
        self.bar.is_search_mode()
    }

    /// Whether the focus is in the bar or in its menu.
    pub(super) fn has_focus(&self) -> bool {
        let focused = self.bar.root().and_then(|root| root.focus());
        focused.is_some_and(|focused| focused.is_ancestor(&self.bar))
    }

    /// Puts the focus in `field` with its words selected, ready to be typed over.
    pub(super) fn focus(&self, field: &(impl IsA<gtk::Editable> + IsA<gtk::Widget>)) {
        field.grab_focus();
        field.select_region(0, -1);
    }

    /// Makes the buttons sensitive for `steps`. A button that goes insensitive
    /// with the focus hands it to the find field, or the keys would go nowhere.
    pub(super) fn set_steps(&self, steps: Steps) {
        let buttons = [
            (&self.previous, steps.go),
            (&self.next, steps.go),
            (&self.replace, steps.replace),
            (&self.replace_all, steps.replace_all),
        ];
        for (button, sensitive) in buttons {
            if !sensitive && button.has_focus() {
                self.find.grab_focus_without_selecting();
            }
            button.set_sensitive(sensitive);
        }
    }
}

fn icon_button(icon: &str, label: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(label)
        .build();
    button.update_property(&[gtk::accessible::Property::Label(label)]);
    button
}

/// The button of the menu with the two ways to narrow a search.
fn options_button() -> gtk::MenuButton {
    let menu = gio::Menu::new();
    for (label, action) in [
        (gettext("Match Case"), MATCH_CASE),
        (gettext("Whole Words"), WHOLE_WORDS),
    ] {
        menu.append(Some(&label), Some(&format!("win.{action}")));
    }
    let label = gettext("Search Options");
    let button = gtk::MenuButton::builder()
        .icon_name("view-more-symbolic")
        .tooltip_text(&label)
        .menu_model(&menu)
        .build();
    button.update_property(&[gtk::accessible::Property::Label(&label)]);
    button
}
