//! The Page page of Preferences: how the page looks and what typing does (UX-05,
//! UX-06, EDT-01, EDT-04, EDT-06, EDT-07, OPT-02; bible 6.9, mockup 22).
//!
//! The fonts, the size of the pages and the headings belong to the library, because
//! the PDF has them too; the other settings belong to this computer (OPT-04).

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use stesura_core::page_format::PageFormat;
use stesura_core::page_look::{FocusUnit, PageLook, PageProfile, PageWidth, TextSize};
use stesura_core::page_style::{DropCap, HeadingStyle, PageSettings};

use super::body_font_row::body_font_row;
use super::setting_rows::{choice_row, switch_row, Setting, ShowToast};
use crate::ui::error_text;
use crate::ui::look;
use crate::ui::look_store::LookStore;

/// What the page needs to store the settings and to tell about a failure.
pub(in crate::ui) struct PageContext {
    pub(in crate::ui) store: LookStore,
    pub(in crate::ui) show_toast: ShowToast,
    /// Whether Focus Mode is on in the Features page: its settings show only then.
    pub(in crate::ui) has_focus_mode: Rc<dyn Fn() -> bool>,
    /// Whether Alignment and Other Fonts is on: the list of fonts then goes on.
    pub(in crate::ui) has_other_fonts: Rc<dyn Fn() -> bool>,
}

impl PageContext {
    /// A setting of this computer: `current` reads it, `put` writes it in the look.
    fn device<T: 'static>(&self, current: fn() -> T, put: fn(&mut PageLook, T)) -> Setting<T> {
        let store = self.store.clone();
        Setting {
            current,
            store: Rc::new(move |value| store.change_device(|look| put(look, value))),
        }
    }

    /// A setting of the library: `current` reads it, `put` writes it in the settings.
    fn library<T: 'static>(&self, current: fn() -> T, put: fn(&mut PageSettings, T)) -> Setting<T> {
        let store = self.store.clone();
        Setting {
            current,
            store: Rc::new(move |value| store.change_library(|page| put(page, value))),
        }
    }
}

/// The name of a profile; `None` is the one that follows the system.
pub(in crate::ui) fn profile_name(profile: Option<PageProfile>) -> String {
    match profile {
        None => gettext("Follow System"),
        Some(PageProfile::Paper) => pgettext("page profile", "Paper"),
        Some(PageProfile::Night) => pgettext("page profile", "Night"),
        Some(PageProfile::Light) => pgettext("page profile", "Light"),
    }
}

pub(in crate::ui) fn drop_cap_name(style: DropCap) -> String {
    match style {
        DropCap::Off => pgettext("drop cap", "Off"),
        DropCap::Literary => pgettext("drop cap", "Literary"),
        DropCap::Fantasy => pgettext("drop cap", "Fantasy"),
        DropCap::SciFi => pgettext("drop cap", "Sci-Fi"),
    }
}

fn width_name(width: PageWidth) -> String {
    match width {
        PageWidth::Regular => pgettext("page width", "Regular"),
        PageWidth::Wide => pgettext("page width", "Wide"),
        PageWidth::Wider => pgettext("page width", "Wider"),
    }
}

/// The name of what Focus Mode leaves in full ink; `None` is Focus Mode off.
fn focus_name(unit: Option<FocusUnit>) -> String {
    match unit {
        None => pgettext("focus mode", "Off"),
        Some(FocusUnit::Paragraph) => pgettext("focus mode", "Paragraph"),
        Some(FocusUnit::Sentence) => pgettext("focus mode", "Sentence"),
    }
}

/// The size in the unit it is known by, and in the other one.
fn names_of(format: PageFormat) -> (String, String) {
    match format {
        PageFormat::Cm135x215 => (gettext("13.5 × 21.5 cm"), gettext("5.3 × 8.5 inches")),
        PageFormat::In6x9 => (gettext("6 × 9 inches"), gettext("15.2 × 22.9 cm")),
    }
}

/// Builds the page from the settings in use.
pub(in crate::ui) fn page_page(context: &Rc<PageContext>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title(gettext("Page"))
        .icon_name("text-x-generic-symbolic")
        .build();
    page.add(&look_group(context));
    page.add(&format_group(context));
    page.add(&brighter_group(context));
    page.add(&typing_group(context));
    page.add(&heading_group(context));
    page
}

/// The first group: the colours, the fonts and the measures of the page.
fn look_group(context: &PageContext) -> adw::PreferencesGroup {
    let toast = &context.show_toast;
    let profiles = std::iter::once(None).chain(PageProfile::ALL.map(Some));
    let profile = choice_row(
        &gettext("Profile"),
        profiles.map(|it| (it, profile_name(it))).collect(),
        context.device(
            || look::current().device.profile,
            |look, it| look.profile = it,
        ),
        toast,
    );
    profile.set_subtitle(&gettext("Follows the system style unless you choose one"));
    let font = body_font_row(
        context.library(
            || look::current().library.body_font,
            |page, it| page.body_font = it,
        ),
        toast,
        Rc::clone(&context.has_other_fonts),
    );
    let drop_cap = choice_row(
        &gettext("Drop Cap"),
        DropCap::ALL.map(|it| (it, drop_cap_name(it))).into(),
        context.library(
            || look::current().library.drop_cap,
            |page, it| page.drop_cap = it,
        ),
        toast,
    );
    // CANON GAP (EDT-04): a GtkTextView cannot set text around an initial, so the
    // continuous view has none, and the row says where it is.
    drop_cap.set_subtitle(&gettext(
        "In single and facing pages, the preview and the PDF",
    ));
    let sizes = TextSize::all().map(|size| {
        let name = gettext("{size} px").replace("{size}", &size.pixels().to_string());
        (size, name)
    });
    let text_size = choice_row(
        &gettext("Text Size"),
        sizes.collect(),
        context.device(
            || look::current().device.text_size,
            |look, it| look.text_size = it,
        ),
        toast,
    );
    let width = choice_row(
        &gettext("Page Width"),
        PageWidth::ALL.map(|it| (it, width_name(it))).into(),
        context.device(
            || look::current().device.page_width,
            |look, it| look.page_width = it,
        ),
        toast,
    );
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Page"))
        .build();
    for row in [&profile, &font, &drop_cap, &text_size, &width] {
        group.add(row);
    }
    let (focus, typewriter) = focus_rows(context);
    let rows: [gtk::Widget; 2] = [focus.upcast(), typewriter.upcast()];
    for row in &rows {
        group.add(row);
    }
    // The module can be turned on and off in the Features page of the same window, so
    // the rows follow each time the author comes to this page.
    let show = {
        let has_focus_mode = Rc::clone(&context.has_focus_mode);
        move || {
            rows.iter()
                .for_each(|row| row.set_visible(has_focus_mode()))
        }
    };
    show();
    group.connect_map(move |_| show());
    group
}

/// The rows of the Focus Mode module (EDT-08).
fn focus_rows(context: &PageContext) -> (adw::ComboRow, adw::SwitchRow) {
    // CANON GAP: mockup 22 has no row to choose between the paragraph and the
    // sentence. The menu turns the mode on and off; what it leaves in ink is here.
    let units = std::iter::once(None).chain(FocusUnit::ALL.map(Some));
    let focus = choice_row(
        &gettext("Focus Mode"),
        units.map(|it| (it, focus_name(it))).collect(),
        context.device(
            || {
                let look = look::current().device;
                look.focus_mode.then_some(look.focus_unit)
            },
            |look, unit| {
                look.focus_mode = unit.is_some();
                look.focus_unit = unit.unwrap_or(look.focus_unit);
            },
        ),
        &context.show_toast,
    );
    let typewriter = switch_row(
        &gettext("Typewriter Scrolling"),
        &gettext("Keep the line you write at the same height"),
        context.device(
            || look::current().device.typewriter_scrolling,
            |look, on| look.typewriter_scrolling = on,
        ),
        &context.show_toast,
    );
    (focus, typewriter)
}

/// Brighter Interface, in two parts like in NEO.
fn brighter_group(context: &PageContext) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Brighter Interface"))
        .build();
    group.add(&switch_row(
        &gettext("Writing and Library"),
        &gettext("Make the quiet text of these views easier to read"),
        context.device(
            || look::current().device.brighter_writing,
            |look, on| look.brighter_writing = on,
        ),
        &context.show_toast,
    ));
    group.add(&switch_row(
        &gettext("Structure, Notes and Darlings"),
        &gettext("The same for these views and for the side panes"),
        context.device(
            || look::current().device.brighter_panes,
            |look, on| look.brighter_panes = on,
        ),
        &context.show_toast,
    ));
    group
}

fn typing_group(context: &PageContext) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Typing"))
        .build();
    group.add(&switch_row(
        &gettext("Markdown Emphasis"),
        &gettext("Type *word* for italics and **word** for bold"),
        context.device(
            || look::current().device.markdown_emphasis,
            |look, on| look.markdown_emphasis = on,
        ),
        &context.show_toast,
    ));
    // CANON GAP: mockup 22 has no row for the typographic help (EDT-02). It changes
    // what the author types, so it can be turned off, as Markdown Emphasis can.
    group.add(&switch_row(
        &gettext("Smart Typography"),
        &gettext("Quotation marks, dashes and capitals in the language of the book"),
        context.device(
            || look::current().device.smart_typography,
            |look, on| look.smart_typography = on,
        ),
        &context.show_toast,
    ));
    group.add(&switch_row(
        &gettext("Show Non-Breaking Marks"),
        &gettext("Mark non-breaking spaces and soft hyphens"),
        context.device(
            || look::current().device.show_marks,
            |look, on| look.show_marks = on,
        ),
        &context.show_toast,
    ));
    group
}

fn heading_group(context: &PageContext) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Preview and Export"))
        .build();
    group.add(&switch_row(
        &gettext("Chapter Titles Only"),
        &gettext("Leave the chapter number out where a chapter has a title"),
        context.library(
            || look::current().library.headings == HeadingStyle::TitleOnly,
            |page, on| {
                page.headings = if on {
                    HeadingStyle::TitleOnly
                } else {
                    HeadingStyle::NumberAndTitle
                };
            },
        ),
        &context.show_toast,
    ));
    group
}

/// The size of the pages: two radio buttons, because the HIG keeps drop-downs for
/// three choices or more.
fn format_group(context: &Rc<PageContext>) -> adw::PreferencesGroup {
    let in_use = || look::current().library.format;
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Page Size"))
        .description(gettext(
            "For single and facing pages, the preview and the PDF",
        ))
        .build();
    let radios = PageFormat::ALL.map(|format| {
        let radio = gtk::CheckButton::builder()
            .valign(gtk::Align::Center)
            .active(format == in_use())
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
            if !radio.is_active() || format == in_use() {
                return;
            }
            let stored = context.store.change_library(|page| page.format = format);
            if let Err(error) = stored {
                let toast = adw::Toast::builder()
                    .title(error_text::message(&error))
                    .use_markup(false)
                    .build();
                (context.show_toast)(&toast);
                let kept = others.iter().find(|(id, _)| *id == in_use());
                if let Some(button) = kept.and_then(|(_, button)| button.upgrade()) {
                    button.set_active(true);
                }
            }
        });
    }
    group
}
