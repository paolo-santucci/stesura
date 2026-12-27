//! Title, author and language of a book (LIB-03).

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use stesura_core::spelling::Language;
use stesura_core::storage::BookDetails;
use uuid::Uuid;

use crate::ui::preferences::general_page::name_of;
use crate::ui::rename_popover::validate_title;
use crate::ui::window::Workspace;

/// The languages to choose from, as tag and name: those of the build, and that of the
/// book when it is another one.
fn languages(of_book: &str) -> Vec<(String, String)> {
    let known = |language: &Language| (language.tag().to_owned(), name_of(*language));
    let mut languages: Vec<_> = Language::ALL.iter().map(known).collect();
    if !languages.iter().any(|(tag, _)| tag == of_book) {
        languages.insert(0, (of_book.to_owned(), of_book.to_owned()));
    }
    languages
}

/// Whether the dialog can store this title: not blank, no control character.
fn is_title(text: &str) -> bool {
    matches!(validate_title(text), Ok(Some(_)))
}

impl Workspace {
    /// Shows the details of book `id`, to change and save them.
    pub(super) fn show_book_details(self: &Rc<Self>, id: Uuid) {
        let (Some(details), Some(window)) = (self.shelf.details_of(id), self.window.upgrade())
        else {
            return;
        };
        let weak = Rc::downgrade(self);
        let dialog = build(&details, move |changed| {
            if let Some(state) = weak.upgrade() {
                state.change_details(id, |details| {
                    details.title = changed.title;
                    details.author = changed.author;
                    details.language = changed.language;
                });
            }
        });
        dialog.present(Some(&window));
    }
}

fn build(details: &BookDetails, save: impl Fn(BookDetails) + 'static) -> adw::Dialog {
    let title = adw::EntryRow::builder()
        .title(pgettext("book", "Book title"))
        .text(&details.title)
        .build();
    let author = adw::EntryRow::builder()
        .title(pgettext("book", "Author"))
        .text(details.author.as_deref().unwrap_or_default())
        .build();
    let choices = languages(&details.language);
    let names: Vec<&str> = choices.iter().map(|(_, name)| name.as_str()).collect();
    let used = choices.iter().position(|(tag, _)| *tag == details.language);
    let language = adw::ComboRow::builder()
        .title(gettext("Language"))
        .model(&gtk::StringList::new(&names))
        .selected(
            used.and_then(|index| u32::try_from(index).ok())
                .unwrap_or(0),
        )
        .build();
    let group = adw::PreferencesGroup::new();
    group.add(&title);
    group.add(&author);
    group.add(&language);
    let page = adw::PreferencesPage::new();
    page.add(&group);

    let cancel = gtk::Button::with_mnemonic(&pgettext("button", "_Cancel"));
    let done = gtk::Button::with_mnemonic(&pgettext("button", "_Save"));
    done.add_css_class("suggested-action");
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .build();
    header.pack_start(&cancel);
    header.pack_end(&done);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&page));
    let dialog = adw::Dialog::builder()
        .title(gettext("Book Details"))
        .content_width(420)
        .child(&view)
        .default_widget(&done)
        .focus_widget(&title)
        .build();

    let weak = dialog.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
    });
    let button = done.clone();
    title.connect_changed(move |title| {
        let valid = is_title(&title.text());
        button.set_sensitive(valid);
        if valid {
            title.remove_css_class("error");
        } else {
            title.add_css_class("error");
        }
    });
    for entry in [&title, &author] {
        let button = done.clone();
        entry.connect_entry_activated(move |_| {
            if button.is_sensitive() {
                button.emit_clicked();
            }
        });
    }
    let weak = dialog.downgrade();
    let cover_seed = details.cover_seed;
    done.connect_clicked(move |_| {
        let index = usize::try_from(language.selected()).unwrap_or(0);
        let Some((tag, _)) = choices.get(index) else {
            return;
        };
        let changed = BookDetails {
            title: title.text().into(),
            author: Some(author.text().into()),
            language: tag.clone(),
            cover_seed,
        };
        // Closed first, so that the focus can go back to the tile.
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
        save(changed);
    });
    dialog
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_of_the_book_is_always_there_to_choose() {
        let tags = |of_book| -> Vec<String> {
            languages(of_book).into_iter().map(|(tag, _)| tag).collect()
        };
        assert_eq!(tags("it-IT").len(), Language::ALL.len());
        assert_eq!(tags("fr-FR")[0], "fr-FR");
        assert_eq!(tags("fr-FR").len(), Language::ALL.len() + 1);
    }

    #[test]
    fn a_blank_title_cannot_be_saved() {
        assert!(is_title(" Il faro "));
        assert!(!is_title("  "));
        assert!(!is_title("a\nb"));
    }
}
