//! MARGIN side pane: the title and word count of the caret's chapter.
//!
//! The pane holds no control for a feature that does not exist yet (FR-47).
//! It takes plain values and reads no other module's widgets.

use super::chapter_label;
use super::hosts::margin_host::MarginHost;
use super::style;
use gettextrs::{ngettext, pgettext};
use gtk::prelude::*;

/// The lines the pane shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MarginText {
    /// The pane heading with the chapter, for example "Margin · Chapter 3".
    pub(crate) heading: String,
    /// The chapter title; the translated "Untitled chapter" when empty.
    pub(crate) title: String,
    /// The word count with its unit, for example "10 words".
    pub(crate) words: String,
}

impl MarginText {
    /// Builds the lines for chapter `number` with `title` and `words` words.
    pub(crate) fn new(number: usize, title: &str, words: usize) -> Self {
        // The plural rule takes a u32; a larger count only needs the plural form.
        let plural_count = u32::try_from(words).unwrap_or(u32::MAX);
        Self {
            heading: pgettext("pane heading", "Margin · {chapter}")
                .replace("{chapter}", &chapter_label::numbered(number)),
            title: chapter_label::list_title(Some(title)),
            words: ngettext("{count} word", "{count} words", plural_count)
                .replace("{count}", &words.to_string()),
        }
    }
}

/// The MARGIN pane. Cloning shares the same widgets.
#[derive(Clone)]
pub(crate) struct MarginPane {
    root: gtk::Box,
    heading: gtk::Label,
    title: gtk::Label,
    words: gtk::Label,
    host: MarginHost,
}

impl MarginPane {
    /// Builds the pane with empty lines; call [`MarginPane::refresh`] to fill it.
    pub(crate) fn new() -> Self {
        let heading = style::pane_heading("");
        let title = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .margin_start(12)
            .margin_end(12)
            .build();
        title.add_css_class("title-4");
        let words = gtk::Label::builder()
            .xalign(0.0)
            .margin_start(12)
            .margin_end(12)
            .build();
        words.add_css_class("numeric");
        words.add_css_class("dim-label");
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        // The pane has no control of its own, so the pane itself takes the focus when F6
        // lands here (FR-49); a GtkBox does not take it unless it is focusable.
        root.set_focusable(true);
        root.append(&heading);
        root.append(&title);
        root.append(&words);
        // The sections of later milestones go below the header, in a container
        // that stays hidden while none is registered.
        let sections = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let scroller = gtk::ScrolledWindow::builder()
            .child(&sections)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        root.append(&scroller);
        let host = MarginHost::new(&sections);
        Self {
            root,
            heading,
            title,
            words,
            host,
        }
    }

    /// The widget to place in the sidebar.
    pub(crate) fn widget(&self) -> &gtk::Widget {
        self.root.upcast_ref()
    }

    /// The host of the sections below the header. A registration lives as long
    /// as this pane, that is, one book window.
    pub(crate) fn host(&self) -> &MarginHost {
        &self.host
    }

    /// Puts `row` at the bottom of the pane, below every section (bible 6.3).
    pub(crate) fn add_bottom_row(&self, row: &gtk::Button) {
        style::margin(row, 6);
        self.root.append(row);
    }

    /// Shows the caret chapter's `number`, `title` (empty for untitled) and `words`.
    pub(crate) fn refresh(&self, number: usize, title: &str, words: usize) {
        let text = MarginText::new(number, title, words);
        self.heading.set_label(&text.heading);
        self.title.set_label(&text.title);
        self.words.set_label(&text.words);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untitled_chapter_shows_the_placeholder_and_zero_words() {
        let text = MarginText::new(1, "", 0);
        assert_eq!(text.title, "Untitled chapter");
        assert_eq!(text.words, "0 words");
    }

    #[test]
    fn titled_chapter_shows_its_title_and_singular_words() {
        let text = MarginText::new(3, "Arrival", 1);
        assert_eq!(text.heading, "Margin \u{b7} Chapter 3");
        assert_eq!(text.title, "Arrival");
        assert_eq!(text.words, "1 word");
    }
}
