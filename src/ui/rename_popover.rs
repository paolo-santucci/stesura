//! Inline entry popover for the name of a chapter, a book or a shelf (FR-29, EC-23,
//! LIB-03).
//!
//! The popover is a `GtkPopover` with one entry, anchored to what it names,
//! never a dialog. Enter validates the text with [`validate_title`]: a valid
//! title closes the popover and is handed to the callback, which stores it
//! through a session metadata command; an invalid one keeps the popover open
//! with the error wording under the entry. Esc closes it without a call.
//! Returning the caret after the popover closes is the caller's job, through
//! `connect_closed` on [`RenamePopover::popover`].

use super::error_text;
use gtk::glib;
use gtk::prelude::*;
use stesura_core::Error;

/// U+FFFC OBJECT REPLACEMENT CHARACTER: GTK uses it for a child anchor, so it
/// would corrupt the buffer if it appeared in a title shown through it.
const OBJECT_REPLACEMENT: char = '\u{fffc}';

/// Why a typed title was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TitleError {
    /// The title holds a control character (newline and tab included) or U+FFFC.
    Invalid,
}

/// The title to store for `text`: the trimmed text, or `None` (untitled) when
/// nothing is left after trimming. There is no length limit.
///
/// # Errors
/// [`TitleError::Invalid`] when the trimmed text holds a control character or
/// U+FFFC. The core refuses control characters too; U+FFFC is refused here.
pub(super) fn validate_title(text: &str) -> Result<Option<String>, TitleError> {
    let trimmed = text.trim();
    if trimmed
        .chars()
        .any(|c| c.is_control() || c == OBJECT_REPLACEMENT)
    {
        return Err(TitleError::Invalid);
    }
    if trimmed.is_empty() {
        return Ok(None);
    }
    Ok(Some(trimmed.to_string()))
}

/// What the popover calls itself and its field.
pub(super) struct RenameWords {
    /// The hint in the empty field, which is also its accessible name.
    pub(super) field: String,
    /// The accessible name of the popover.
    pub(super) name: String,
}

/// The rename popover. Cloning shares the same widgets.
#[derive(Clone)]
pub(super) struct RenamePopover {
    popover: gtk::Popover,
    entry: gtk::Entry,
    error: gtk::Label,
}

impl RenamePopover {
    /// Builds the popover under `anchor`. `on_title`
    /// receives the validated title after the popover has closed.
    pub(super) fn new(
        anchor: &impl IsA<gtk::Widget>,
        words: &RenameWords,
        on_title: impl Fn(Option<String>) + 'static,
    ) -> Self {
        let entry = gtk::Entry::builder()
            .placeholder_text(&words.field)
            .activates_default(false)
            .build();
        entry.update_property(&[gtk::accessible::Property::Label(&words.field)]);

        // The label reserves room for three lines of its message: when the popover
        // grows as the message appears, the X11 surface of a popover (no compositor,
        // as under Xvfb) is dismissed, and the Italian wording is the longer one.
        let error = gtk::Label::builder()
            .wrap(true)
            .max_width_chars(36)
            .xalign(0.0)
            .height_request(60)
            .build();
        error.add_css_class("error");
        error.add_css_class("caption");

        let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
        content.set_width_request(280);
        content.append(&entry);
        content.append(&error);
        let popover = gtk::Popover::builder().child(&content).build();
        popover.set_parent(anchor);
        popover.update_property(&[gtk::accessible::Property::Label(&words.name)]);

        let this = Self {
            popover,
            entry,
            error,
        };
        this.entry.connect_activate(glib::clone!(
            #[weak(rename_to = popover)]
            this.popover,
            #[weak(rename_to = error)]
            this.error,
            move |entry| match validate_title(&entry.text()) {
                Ok(title) => {
                    popover.popdown();
                    on_title(title);
                }
                Err(TitleError::Invalid) => {
                    error.set_label(&error_text::message(&Error::InvalidTitle));
                    entry.add_css_class("error");
                }
            }
        ));
        // Typing again clears the complaint about the previous text.
        this.entry.connect_changed(glib::clone!(
            #[weak(rename_to = error)]
            this.error,
            move |entry| {
                error.set_label("");
                entry.remove_css_class("error");
            }
        ));
        // The popover's parent is the head, which the caller may remove; the
        // popover must be unparented first or GTK warns on destruction.
        anchor.connect_destroy({
            let popover = this.popover.clone();
            move |_| popover.unparent()
        });
        this
    }

    /// Opens the popover with `current` in the entry, selected, and focus in it.
    /// What has no name yet passes `None` and gets an empty entry.
    pub(super) fn present(&self, current: Option<&str>) {
        self.entry.set_text(current.unwrap_or(""));
        self.error.set_label("");
        self.entry.remove_css_class("error");
        self.popover.popup();
        self.entry.grab_focus();
    }

    /// The popover, for `connect_closed` (caret return) and tests.
    pub(super) fn popover(&self) -> &gtk::Popover {
        &self.popover
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trimmed_text_is_passed_on() {
        assert_eq!(
            validate_title("  Arrival  "),
            Ok(Some("Arrival".to_string()))
        );
    }

    #[test]
    fn blank_text_means_untitled() {
        assert_eq!(validate_title("   "), Ok(None));
        assert_eq!(validate_title(""), Ok(None));
    }

    #[test]
    fn newline_tab_and_object_replacement_are_invalid() {
        for bad in ["A\nB", "A\tB", "A\u{fffc}B", "\u{fffc}", "A\u{7}"] {
            assert_eq!(validate_title(bad), Err(TitleError::Invalid), "{bad:?}");
        }
    }

    #[test]
    fn a_title_of_two_hundred_characters_is_accepted_unchanged() {
        let long = "\u{e8}".repeat(200);
        assert_eq!(validate_title(&long), Ok(Some(long.clone())));
    }

    #[test]
    fn inner_spaces_are_kept() {
        assert_eq!(
            validate_title("The  Crossing"),
            Ok(Some("The  Crossing".to_string()))
        );
    }
}
