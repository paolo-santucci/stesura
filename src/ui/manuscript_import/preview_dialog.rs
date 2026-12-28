//! The preview of an import on screen (mockups 49, 50 and 53).

#[cfg(feature = "more-exports")]
use std::cell::RefCell;
#[cfg(feature = "more-exports")]
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::pango;
use stesura_core::import::FoundManuscript;
#[cfg(feature = "more-exports")]
use stesura_core::manuscript::Manuscript;
use stesura_core::manuscript::OutlineChapter;

use super::preview_text::{list_heading, looks, page_lines, Look, PageLine};
use super::script::SceneList;
#[cfg(feature = "more-exports")]
use crate::ui::chapter_label::{list_number, list_title};
use crate::ui::rename_popover::validate_title;

/// Width of the dialog and of the column of the numbers, in letters.
const WIDTH: i32 = 660;
const NUMBER_CHARS: i32 = 4;

/// The names on the new book.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Signature {
    pub(super) title: String,
    pub(super) author: String,
}

/// Shows over `window` the preview of a new book made of `found`, which was read from
/// the file called `file`. `import` gets the names as the author left them.
pub(super) fn present_book(
    file: &str,
    found: &FoundManuscript,
    proposed: &Signature,
    window: Option<&adw::ApplicationWindow>,
    import: impl Fn(Signature) + 'static,
) {
    let groups = groups_of(found, &found.pages.outline());
    let heading = gettext("Import Manuscript");
    present_new(&heading, file, proposed, &groups, window, import);
}

/// Shows over `window` the preview of a new screenplay with the scenes in `list`, which
/// was read from the file called `file` and needs `looks`. `import` gets the names as the
/// author left them.
pub(super) fn present_script(
    file: &str,
    list: &SceneList,
    looks: &[Look],
    proposed: &Signature,
    window: Option<&adw::ApplicationWindow>,
    import: impl Fn(Signature) + 'static,
) {
    let scenes = adw::PreferencesGroup::builder()
        .title(gettext("Scenes Found"))
        .description(&list.about)
        .build();
    for (index, scene) in list.scenes.iter().enumerate() {
        scenes.add(&page_row(
            Some(index + 1),
            &scene.heading,
            "",
            &scene.length,
        ));
    }
    let mut groups = Vec::new();
    if !looks.is_empty() {
        groups.push(looks_group(looks));
    }
    groups.push(scenes);
    let heading = gettext("Import Screenplay");
    present_new(&heading, file, proposed, &groups, window, import);
}

/// Shows over `window` a dialog called `heading` that asks for the names of a new book
/// over `groups`.
fn present_new(
    heading: &str,
    file: &str,
    proposed: &Signature,
    groups: &[adw::PreferencesGroup],
    window: Option<&adw::ApplicationWindow>,
    import: impl Fn(Signature) + 'static,
) {
    let title = adw::EntryRow::builder()
        .title(pgettext("book", "Book title"))
        .text(&proposed.title)
        .build();
    title.set_widget_name("import-title");
    let author = adw::EntryRow::builder()
        .title(pgettext("book", "Author"))
        .text(&proposed.author)
        .build();
    let names = adw::PreferencesGroup::new();
    names.add(&title);
    names.add(&author);
    let page = adw::PreferencesPage::new();
    page.add(&names);
    for group in groups {
        page.add(group);
    }

    let (dialog, accept) = frame(heading, file, &page);
    dialog.set_focus(Some(&title));
    let is_title = |entry: &adw::EntryRow| matches!(validate_title(&entry.text()), Ok(Some(_)));
    let show_validity = {
        let accept = accept.clone();
        move |entry: &adw::EntryRow| {
            let valid = is_title(entry);
            accept.set_sensitive(valid);
            if valid {
                entry.remove_css_class("error");
            } else {
                entry.add_css_class("error");
            }
        }
    };
    show_validity(&title);
    title.connect_changed(show_validity);
    for entry in [&title, &author] {
        let accept = accept.clone();
        entry.connect_entry_activated(move |_| {
            if accept.is_sensitive() {
                accept.emit_clicked();
            }
        });
    }
    let weak = dialog.downgrade();
    accept.connect_clicked(move |_| {
        let signature = Signature {
            title: title.text().into(),
            author: author.text().into(),
        };
        // Closed first, so that the focus is back in the window when the book opens.
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
        import(signature);
    });
    dialog.present(window);
}

/// Shows over `window` the preview of the pages of `found` in the open book `book`,
/// after its page `after` at first. `import` gets the page the author chose.
#[cfg(feature = "more-exports")]
pub(in crate::ui) fn present_chapters(
    file: &str,
    found: FoundManuscript,
    book: Manuscript,
    after: usize,
    window: &adw::ApplicationWindow,
    import: impl Fn(usize) + 'static,
) {
    let name = |page: &OutlineChapter| {
        let title = list_title(page.role, page.title.as_deref());
        match list_number(page.role) {
            Some(number) => format!("{number} · {title}"),
            None => title,
        }
    };
    let names: Vec<String> = book.outline().iter().map(name).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let place = adw::ComboRow::builder()
        .title(gettext("Place After"))
        .model(&gtk::StringList::new(&names))
        .selected(u32::try_from(after).unwrap_or(0))
        .build();
    place.set_widget_name("import-place");
    let places = adw::PreferencesGroup::new();
    places.add(&place);
    let page = adw::PreferencesPage::new();
    page.add(&places);
    // The numbers of the pages, and of those that need a look, follow the place.
    let shown: Rc<RefCell<Vec<adw::PreferencesGroup>>> = Rc::default();
    let show = {
        let page = page.clone();
        move |after: usize| {
            for group in shown.take() {
                page.remove(&group);
            }
            let outline = book.outline_of_added(&found.pages, after + 1);
            let groups = groups_of(&found, &outline);
            for group in &groups {
                page.add(group);
            }
            shown.replace(groups);
        }
    };
    show(after);
    place.connect_selected_notify(move |place| show(chosen(place)));

    let (dialog, accept) = frame(&gettext("Import Chapters"), file, &page);
    dialog.set_focus(Some(&accept));
    let weak = dialog.downgrade();
    accept.connect_clicked(move |_| {
        let after = chosen(&place);
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
        import(after);
    });
    dialog.present(Some(window));
}

#[cfg(feature = "more-exports")]
fn chosen(place: &adw::ComboRow) -> usize {
    usize::try_from(place.selected()).unwrap_or(0)
}

/// What needs a look, when something does, and the pages.
fn groups_of(found: &FoundManuscript, outline: &[OutlineChapter]) -> Vec<adw::PreferencesGroup> {
    let needs_a_look = looks(found, outline);
    let mut groups = Vec::new();
    if !needs_a_look.is_empty() {
        groups.push(looks_group(&needs_a_look));
    }
    groups.push(pages_group(found, outline));
    groups
}

/// A dialog called `title` about `file`, with Cancel, and Import, which it returns.
fn frame(title: &str, file: &str, content: &impl IsA<gtk::Widget>) -> (adw::Dialog, gtk::Button) {
    let cancel = gtk::Button::with_mnemonic(&pgettext("button", "_Cancel"));
    let accept = gtk::Button::with_mnemonic(&pgettext("button", "_Import"));
    accept.add_css_class("suggested-action");
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .title_widget(&adw::WindowTitle::new(title, file))
        .build();
    header.pack_start(&cancel);
    header.pack_end(&accept);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(content));
    let dialog = adw::Dialog::builder()
        .title(title)
        .content_width(WIDTH)
        .child(&view)
        .default_widget(&accept)
        .build();
    dialog.set_widget_name("import-preview");
    let weak = dialog.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
    });
    (dialog, accept)
}

fn looks_group(looks: &[Look]) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Needs a Look"))
        .build();
    for look in looks {
        let mark = gtk::Image::from_icon_name("dialog-warning-symbolic");
        mark.add_css_class("warning");
        let row = adw::ActionRow::builder()
            .use_markup(false)
            .title(&look.title)
            .subtitle(&look.detail)
            .subtitle_lines(0)
            .build();
        row.add_prefix(&mark);
        group.add(&row);
    }
    group
}

fn pages_group(found: &FoundManuscript, outline: &[OutlineChapter]) -> adw::PreferencesGroup {
    let heading = list_heading(found.found_by, outline);
    let group = adw::PreferencesGroup::builder()
        .title(&heading.title)
        .description(&heading.about)
        .build();
    for line in page_lines(outline) {
        match line {
            PageLine::Part { name, title } => group.add(&part_row(&name, title.as_deref())),
            PageLine::Page {
                number,
                title,
                detail,
                words,
            } => group.add(&page_row(number, &title, &detail, &words)),
        }
    }
    group
}

/// The heading over the chapters of a Part: "PART I · The Coast".
fn part_row(name: &str, title: Option<&str>) -> adw::PreferencesRow {
    let text = match title {
        Some(title) => format!("{name} · {title}"),
        None => name.to_owned(),
    };
    // Capitals that are drawn: assistive technology meets the plain word.
    let mut capitals = pango::AttrInt::new_text_transform(pango::TextTransform::Uppercase);
    capitals.set_end_index(u32::try_from(name.len()).unwrap_or(u32::MAX));
    let attributes = pango::AttrList::new();
    attributes.insert(capitals);
    let label = gtk::Label::builder()
        .label(&text)
        .attributes(&attributes)
        .xalign(0.0)
        .wrap(true)
        .margin_start(12)
        .margin_end(12)
        .margin_top(12)
        .margin_bottom(6)
        .build();
    label.add_css_class("caption-heading");
    label.add_css_class("dim-label");
    adw::PreferencesRow::builder()
        .title(&text)
        .use_markup(false)
        .activatable(false)
        .child(&label)
        .build()
}

fn page_row(number: Option<usize>, title: &str, detail: &str, words: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .use_markup(false)
        .title(title)
        .subtitle(detail)
        .build();
    // Pages without a number keep the column, so that the titles line up.
    let place = gtk::Label::builder()
        .label(number.map(|number| number.to_string()).unwrap_or_default())
        .width_chars(NUMBER_CHARS)
        .xalign(1.0)
        .build();
    let count = gtk::Label::new(Some(words));
    for label in [&place, &count] {
        label.add_css_class("numeric");
        label.add_css_class("dim-label");
    }
    row.add_prefix(&place);
    row.add_suffix(&count);
    row
}
