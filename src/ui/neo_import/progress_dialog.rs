//! The wait during an import: the book that is read now, and a button to stop.

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{glib, pango};
use stesura_core::neo::Progress;

pub(super) struct ProgressDialog {
    dialog: adw::Dialog,
    bar: gtk::ProgressBar,
    book: gtk::Label,
}

impl ProgressDialog {
    /// `stop` runs once, when the author asks to stop. The dialog stays until
    /// [`ProgressDialog::close`], because the book of now is finished first.
    pub(super) fn new(stop: impl Fn() + 'static) -> Self {
        let bar = gtk::ProgressBar::new();
        bar.update_property(&[gtk::accessible::Property::Label(&gettext(
            "Importing From NEO",
        ))]);
        let book = gtk::Label::builder()
            .ellipsize(pango::EllipsizeMode::End)
            .build();
        let cancel = gtk::Button::with_mnemonic(&pgettext("button", "_Stop"));
        cancel.set_halign(gtk::Align::Center);
        cancel.add_css_class("pill");
        let content = gtk::Box::new(gtk::Orientation::Vertical, 18);
        content.set_margin_start(24);
        content.set_margin_end(24);
        content.set_margin_top(12);
        content.set_margin_bottom(24);
        content.append(&book);
        content.append(&bar);
        content.append(&cancel);
        let header = adw::HeaderBar::builder()
            .show_start_title_buttons(false)
            .show_end_title_buttons(false)
            .build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&content));
        let dialog = adw::Dialog::builder()
            .title(gettext("Importing From NEO"))
            .content_width(400)
            .can_close(false)
            .child(&view)
            .focus_widget(&cancel)
            .build();
        let label = book.clone();
        cancel.connect_clicked(move |button| {
            button.set_sensitive(false);
            label.set_text(&gettext("Stopping after this book…"));
            stop();
        });
        Self { dialog, bar, book }
    }

    pub(super) fn present(&self, window: Option<&adw::ApplicationWindow>) {
        self.dialog.present(window);
    }

    /// Shows how far the import is; it can be called on any thread.
    pub(super) fn reporter(&self) -> impl Fn(Progress) + Send + 'static {
        let bar: glib::SendWeakRef<gtk::ProgressBar> = self.bar.downgrade().into();
        let book: glib::SendWeakRef<gtk::Label> = self.book.downgrade().into();
        move |at| {
            let (bar, book) = (bar.clone(), book.clone());
            glib::MainContext::default().invoke(move || {
                if let (Some(bar), Some(book)) = (bar.upgrade(), book.upgrade()) {
                    book.set_text(&at.title);
                    bar.set_fraction(fraction(at.book, at.books));
                }
            });
        }
    }

    pub(super) fn close(&self) {
        self.dialog.force_close();
    }
}

/// The part of the books that is done.
fn fraction(book: usize, books: usize) -> f64 {
    let number = |count: usize| f64::from(u32::try_from(count).unwrap_or(u32::MAX));
    number(book) / number(books.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_goes_from_nothing_to_almost_all() {
        assert_eq!(fraction(0, 4), 0.0);
        assert_eq!(fraction(3, 4), 0.75);
        assert_eq!(fraction(0, 0), 0.0);
    }
}
