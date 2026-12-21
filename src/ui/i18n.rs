//! Inline English/Italian selection for user-visible text.

use super::error_text::Message;
use gtk::glib;

pub(super) fn italian() -> bool {
    glib::language_names()
        .first()
        .is_some_and(|language| language.starts_with("it"))
}

pub(super) fn tr(english: &'static str, italian_text: &'static str) -> &'static str {
    if italian() {
        italian_text
    } else {
        english
    }
}

pub(super) fn tr_message(message: Message) -> &'static str {
    tr(message.english, message.italian)
}
