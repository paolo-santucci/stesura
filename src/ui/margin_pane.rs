//! MARGIN side pane: the title and word count of the caret's chapter.
//!
//! The pane holds no control for a feature that does not exist yet (FR-47).
//! It takes plain values and reads no other module's widgets.

use super::chapter_label;
use super::hosts::margin_host::MarginHost;
use super::style;
use gettextrs::{ngettext, pgettext};
use gtk::prelude::*;
use stesura_core::page_kind::PageRole;

/// The lines the pane shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MarginText {
    /// The pane heading with the chapter, for example "Margin · Chapter 3".
    pub(crate) heading: String,
    /// The title. A chapter without one has none: the heading names it.
    pub(crate) title: Option<String>,
    /// The word count with its unit, for example "10 words".
    pub(crate) words: String,
}

impl MarginText {
    /// Builds the lines for the page `role` with `title` and `words` words.
    pub(crate) fn new(role: PageRole, title: &str, words: usize) -> Self {
        // The plural rule takes a u32; a larger count only needs the plural form.
        let plural_count = u32::try_from(words).unwrap_or(u32::MAX);
        Self {
            heading: pgettext("pane heading", "Margin · {chapter}")
                .replace("{chapter}", &chapter_label::name(role)),
            title: chapter_label::known_title(role, Some(title)),
            words: ngettext("{count} word", "{count} words", plural_count)
                .replace("{count}", &words.to_string()),
        }
    }
}

/// The MARGIN pane. Cloning shares the same widgets.
#[derive(Clone)]
pub(crate) struct MarginPane {
    root: gtk::Box,
    /// What the pane says of the page, there while nothing takes its place.
    own: gtk::Box,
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
        let own = gtk::Box::new(gtk::Orientation::Vertical, 6);
        own.append(&heading);
        own.append(&title);
        own.append(&words);
        root.append(&own);
        // The sections of later milestones go below the header, in a container
        // that stays hidden while none is registered.
        let sections = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let scroller = gtk::ScrolledWindow::builder()
            .child(&sections)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        own.append(&scroller);
        let host = MarginHost::new(&sections);
        Self {
            root,
            own,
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
        self.own.append(row);
    }

    /// Shows `widget` in place of what the pane says of the page, or that again.
    pub(crate) fn set_beside(&self, widget: Option<&gtk::Widget>) {
        let shown = self.own.next_sibling();
        if shown.as_ref() == widget {
            return;
        }
        if let Some(shown) = shown {
            self.root.remove(&shown);
        }
        if let Some(widget) = widget {
            self.root.append(widget);
        }
        self.own.set_visible(widget.is_none());
    }

    /// Shows what the caret's page is (`role`), its `title` (empty for untitled) and `words`.
    pub(crate) fn refresh(&self, role: PageRole, title: &str, words: usize) {
        let text = MarginText::new(role, title, words);
        self.heading.set_label(&text.heading);
        self.title.set_visible(text.title.is_some());
        self.title
            .set_label(text.title.as_deref().unwrap_or_default());
        self.words.set_label(&text.words);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::page_kind::ChapterKind;

    fn chapter(number: usize) -> PageRole {
        PageRole {
            kind: ChapterKind::Chapter,
            number: Some(number),
            is_alone: false,
        }
    }

    #[test]
    fn a_chapter_without_a_title_is_named_by_the_heading_alone() {
        let text = MarginText::new(chapter(1), "", 0);
        assert_eq!(text.heading, "Margin \u{b7} Chapter 1");
        assert_eq!(text.title, None);
        assert_eq!(text.words, "0 words");
    }

    #[test]
    fn titled_chapter_shows_its_title_and_singular_words() {
        let text = MarginText::new(chapter(3), "Arrival", 1);
        assert_eq!(text.heading, "Margin \u{b7} Chapter 3");
        assert_eq!(text.title.as_deref(), Some("Arrival"));
        assert_eq!(text.words, "1 word");
    }
}
