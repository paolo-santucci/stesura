//! Opens a word in Wiktionary, in the browser of the author.
//!
//! Nothing leaves the computer before the author chooses the entry, and then only the
//! word does.

use adw::prelude::*;
use gettextrs::gettext;
use gtk::gio;
use stesura_core::dictionary::{wiktionary_address, word_to_look_up};

use crate::ui::hosts::aid_host::AidContext;
use crate::ui::hosts::page_host::PageText;

/// More than this is a passage and not something a dictionary has.
const LONGEST_SELECTION: usize = 60;

/// What the menu at `offset` offers to look up: the selection it opened on, when it is
/// a few words of one paragraph, or the word there.
pub(super) fn word_at(text: &PageText, offset: i32) -> Option<String> {
    let buffer = &text.buffer;
    if let Some((start, end)) = buffer.selection_bounds() {
        let is_in = (start.offset()..=end.offset()).contains(&offset);
        let selected = buffer.slice(&start, &end, true);
        let selected = selected.trim();
        let is_short = start.line() == end.line() && selected.chars().count() <= LONGEST_SELECTION;
        let is_text = selected.contains(char::is_alphabetic) && !selected.contains('\u{FFFC}');
        // A selection of one word can have the article written with it, so it is looked
        // up like the word at a place.
        if is_in && is_short && is_text && selected.contains(char::is_whitespace) {
            return Some(selected.to_owned());
        }
    }
    let at = buffer.iter_at_offset(offset);
    let (mut start, mut end) = (at, at);
    start.set_line_offset(0);
    if !end.ends_line() {
        end.forward_to_line_end();
    }
    let paragraph = buffer.slice(&start, &end, true);
    let place = usize::try_from(at.line_offset()).ok()?;
    let word = word_to_look_up(&paragraph, place, &text.language)?;
    word.contains(char::is_alphabetic).then_some(word)
}

/// Opens `word` in the dictionary of the language of the book, and says so when there
/// is no browser to open it.
pub(super) fn open(context: &AidContext, word: &str) {
    let address = wiktionary_address(word, &context.text.language);
    let show_toast = context.show_toast.clone();
    gtk::UriLauncher::new(&address).launch(
        Some(&context.window),
        gio::Cancellable::NONE,
        move |opened| {
            let Err(error) = opened else {
                return;
            };
            // The author chose no browser in the window that asked for one.
            if error.matches(gtk::DialogError::Dismissed) {
                return;
            }
            let toast = adw::Toast::builder()
                .title(gettext("The dictionary could not be opened in a browser"))
                .use_markup(false)
                .build();
            show_toast(&toast);
        },
    );
}
