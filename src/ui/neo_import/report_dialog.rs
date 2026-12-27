//! The report of an import on screen.

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use stesura_core::neo::ImportReport;

use super::report_text::{as_plain_text, words_of, BookText, Line, ReportText};

pub(super) fn present(report: &ImportReport, window: Option<&adw::ApplicationWindow>) {
    build(&words_of(report)).present(window);
}

fn build(text: &ReportText) -> adw::Dialog {
    let page = adw::PreferencesPage::new();
    page.set_description(&text.about);
    let books = adw::PreferencesGroup::builder()
        .title(gettext("Books"))
        .build();
    for book in &text.books {
        // One book has nothing to choose from: its lines are open.
        books.add(&book_row(book, text.books.len() == 1));
    }
    let set_aside = adw::PreferencesGroup::builder()
        .title(gettext("Not Imported"))
        .build();
    let library = adw::PreferencesGroup::builder()
        .title(pgettext("window title", "Library"))
        .build();
    for (group, lines) in [(&set_aside, &text.set_aside), (&library, &text.library)] {
        for line in lines {
            group.add(&row(line));
        }
    }
    for (group, is_shown) in [
        (&books, !text.books.is_empty()),
        (&set_aside, !text.set_aside.is_empty()),
        (&library, !text.library.is_empty()),
    ] {
        if is_shown {
            page.add(group);
        }
    }

    let copy = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .tooltip_text(gettext("Copy Report"))
        .build();
    copy.update_property(&[gtk::accessible::Property::Label(&gettext("Copy Report"))]);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&page));
    let (plain, shown) = (as_plain_text(text), toasts.clone());
    copy.connect_clicked(move |button| {
        button.clipboard().set_text(&plain);
        shown.add_toast(adw::Toast::new(&gettext("Report copied")));
    });
    let header = adw::HeaderBar::new();
    header.pack_start(&copy);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&toasts));
    let dialog = adw::Dialog::builder()
        .title(&text.heading)
        .content_width(560)
        .content_height(640)
        .child(&view)
        .build();
    dialog.set_widget_name("neo-report");
    dialog
}

fn book_row(book: &BookText, is_open: bool) -> adw::ExpanderRow {
    let row = adw::ExpanderRow::builder()
        .use_markup(false)
        .title(&book.title)
        .subtitle(&book.summary)
        .expanded(is_open || book.needs_care)
        .build();
    if book.needs_care {
        let mark = gtk::Image::from_icon_name("dialog-warning-symbolic");
        let about = gettext("Something needs a look");
        mark.set_tooltip_text(Some(&about));
        mark.update_property(&[gtk::accessible::Property::Label(&about)]);
        mark.add_css_class("warning");
        row.add_suffix(&mark);
    }
    for line in &book.lines {
        row.add_row(&self::row(line));
    }
    row
}

/// A line to read: the detail below the title, or a number at the end of the row.
fn row(line: &Line) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .use_markup(false)
        .title(&line.title)
        .build();
    if line.is_count {
        let number = gtk::Label::new(Some(&line.detail));
        number.add_css_class("numeric");
        number.add_css_class("dim-label");
        row.add_suffix(&number);
    } else {
        row.set_subtitle(&line.detail);
        row.set_subtitle_lines(0);
    }
    row
}
