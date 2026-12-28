//! The choice of the format before the file chooser (EXP-01, EXP-02; mockups 55, 56 and
//! 73 to 75).
//!
//! The formats of the shell come first, without a heading; those of the modules
//! follow under "More Formats". The rows of "Agents and Printers" have more to ask, so
//! each opens a page of the same dialog, with an Export… of its own.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};

use super::export_format::FormatItem;
use super::export_job::Job;
use super::export_page::{ExportPage, PageContext};
use super::hosts::Owner;

const WIDTH: i32 = 660;

/// What the author chose with Export….
pub(super) enum Choice {
    Format(FormatItem),
    /// The export of a page for agents and printers.
    Job(Job),
}

/// What the dialog offers.
pub(super) struct Offers<'a> {
    /// The formats, in the order they are shown.
    pub(super) formats: &'a [FormatItem],
    /// The id of the format that is chosen at first; without it, or when it is not
    /// offered, the first is.
    pub(super) last: Option<&'a str>,
    /// The pages for agents and printers; without one their group is absent.
    pub(super) pages: Option<Pages>,
}

/// The pages for agents and printers, which need the open book.
pub(super) struct Pages {
    /// In the order they are shown.
    pub(super) items: Vec<ExportPage>,
    pub(super) context: PageContext,
}

/// Builds the dialog called `title` for the text called `subject`. `chosen` runs with the
/// choice after the dialog has closed on Export….
///
/// Returns `None` when there is no format to choose.
pub(super) fn build(
    title: &str,
    subject: &str,
    offers: Offers<'_>,
    chosen: impl Fn(Choice) + 'static,
) -> Option<adw::Dialog> {
    let formats = offers.formats;
    let at_first = formats
        .iter()
        .position(|format| Some(format.id) == offers.last)
        .unwrap_or(0);
    let selected = Rc::new(Cell::new(*formats.get(at_first)?));

    let navigation = adw::NavigationView::new();
    let dialog = adw::Dialog::builder()
        .title(title)
        .content_width(WIDTH)
        .child(&navigation)
        .build();
    dialog.set_widget_name("export-dialog");

    let page = adw::PreferencesPage::new();
    for group in format_groups(formats, at_first, &selected) {
        page.add(&group);
    }
    let chosen: Rc<dyn Fn(Choice)> = Rc::new(chosen);
    if let Some(pages) = offers.pages.filter(|pages| !pages.items.is_empty()) {
        page.add(&page_rows(pages, &navigation, &dialog, &chosen));
    }
    page.add(
        &adw::PreferencesGroup::builder()
            .description(gettext("Notes, placeholders and Darlings stay in Stesura."))
            .build(),
    );

    let cancel = gtk::Button::with_mnemonic(&pgettext("button", "_Cancel"));
    let export = export_button();
    let header = header(title, subject, &export);
    header.pack_start(&cancel);
    let first = navigation_page(title, "formats", &header, &page);
    navigation.add(&first);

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
        chosen(Choice::Format(selected.get()));
    });
    // Enter is the Export… of the page on screen.
    // The format of the last time is chosen, so Enter alone goes on.
    dialog.set_default_widget(Some(&export));
    dialog.set_focus(Some(&export));
    let weak = dialog.downgrade();
    first.connect_showing(move |_| {
        if let Some(dialog) = weak.upgrade() {
            dialog.set_content_height(-1);
            dialog.set_default_widget(Some(&export));
        }
    });
    Some(dialog)
}

/// The formats of the shell, and those of the modules under their heading.
fn format_groups(
    formats: &[FormatItem],
    at_first: usize,
    selected: &Rc<Cell<FormatItem>>,
) -> [adw::PreferencesGroup; 2] {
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
        let selected = Rc::clone(selected);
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
    [own, more]
}

/// The rows that open a page of `navigation`.
fn page_rows(
    pages: Pages,
    navigation: &adw::NavigationView,
    dialog: &adw::Dialog,
    chosen: &Rc<dyn Fn(Choice)>,
) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Agents and Printers"))
        .build();
    let context = Rc::new(pages.context);
    for page in pages.items {
        let row = adw::ActionRow::builder()
            .title((page.title)())
            .subtitle((page.subtitle)())
            .activatable(true)
            .build();
        row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
        let (context, chosen) = (Rc::clone(&context), Rc::clone(chosen));
        let (navigation, dialog) = (navigation.downgrade(), dialog.downgrade());
        row.connect_activated(move |_| {
            let (Some(navigation), Some(dialog)) = (navigation.upgrade(), dialog.upgrade()) else {
                return;
            };
            navigation.push(&open_page(page, &context, &dialog, Rc::clone(&chosen)));
        });
        group.add(&row);
    }
    group
}

fn open_page(
    page: ExportPage,
    context: &PageContext,
    dialog: &adw::Dialog,
    chosen: Rc<dyn Fn(Choice)>,
) -> adw::NavigationPage {
    let built = (page.build)(context);
    let title = (page.title)();
    let export = export_button();
    let header = header(&title, &built.subject, &export);
    let shown = navigation_page(&title, page.id, &header, &built.content);
    let (keep, job) = (Rc::new(built.keep), built.job);
    // Whichever way the page goes, once: back to the formats, or with the dialog.
    let on_close = RefCell::new(Some(dialog.connect_closed({
        let keep = Rc::clone(&keep);
        move |_| keep()
    })));
    let weak = dialog.downgrade();
    shown.connect_hidden(move |_| {
        let (Some(dialog), Some(handler)) = (weak.upgrade(), on_close.take()) else {
            return;
        };
        dialog.disconnect(handler);
        keep();
    });
    let weak = dialog.downgrade();
    export.connect_clicked(move |_| {
        let Some(job) = job() else {
            return;
        };
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
        chosen(Choice::Job(job));
    });
    let weak = dialog.downgrade();
    shown.connect_showing(move |shown| {
        if let Some(dialog) = weak.upgrade() {
            // The dialog keeps the height that it opened with, unless it is told that of
            // the page. A window that is lower makes the page scroll.
            let (_, height, ..) = shown.measure(gtk::Orientation::Vertical, WIDTH);
            dialog.set_content_height(height);
            dialog.set_default_widget(Some(&export));
        }
    });
    shown
}

fn export_button() -> gtk::Button {
    let export = gtk::Button::with_label(&gettext("Export…"));
    export.add_css_class("suggested-action");
    export
}

fn header(title: &str, subject: &str, export: &gtk::Button) -> adw::HeaderBar {
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .title_widget(&adw::WindowTitle::new(title, subject))
        .build();
    header.pack_end(export);
    header
}

fn navigation_page(
    title: &str,
    tag: &str,
    header: &adw::HeaderBar,
    content: &adw::PreferencesPage,
) -> adw::NavigationPage {
    let view = adw::ToolbarView::new();
    view.add_top_bar(header);
    view.set_content(Some(content));
    adw::NavigationPage::with_tag(&view, title, tag)
}
