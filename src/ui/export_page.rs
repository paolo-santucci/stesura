//! What the export dialog needs to know of a page for agents and printers (EXP-03,
//! EXP-05).
//!
//! The pages are offers of the window (slot `export-page`), so a module adds its own
//! without the dialog knowing which they are, as with the formats.

use std::rc::Rc;

use gettextrs::pgettext;
use stesura_core::export::Typst;
use stesura_core::storage::Library;

use super::book_editor::BookEditor;
use super::error_text;
use super::export_job::Job;
use super::hosts::ordered::Keyed;
use super::hosts::Owner;

/// What a page is built from.
pub(super) struct PageContext {
    pub(super) editor: Rc<BookEditor>,
    pub(super) library: Library,
    /// `None` where there is no compiler.
    pub(super) typst: Option<Typst>,
}

/// A page that is on screen.
pub(super) struct BuiltPage {
    /// The line under the title.
    pub(super) subject: String,
    pub(super) content: adw::PreferencesPage,
    /// Remembers what the author set. Runs when they leave the page, whichever way.
    pub(super) keep: Box<dyn Fn()>,
    /// The export with what is set, for Export…. `None` when something on the page has
    /// to be put right first, which it then shows.
    pub(super) job: Box<dyn Fn() -> Option<Job>>,
}

/// One row of the group "Agents and Printers" and the page it opens.
#[derive(Clone, Copy)]
pub(super) struct ExportPage {
    pub(super) id: &'static str,
    pub(super) owner: Owner,
    /// The canonical order; lower comes first.
    pub(super) order: u32,
    /// Its name, translated when called.
    pub(super) title: fn() -> String,
    /// What it is good for, translated when called.
    pub(super) subtitle: fn() -> String,
    pub(super) build: fn(&PageContext) -> BuiltPage,
}

impl Keyed for ExportPage {
    fn id(&self) -> &'static str {
        self.id
    }
    fn owner(&self) -> Owner {
        self.owner
    }
    fn order(&self) -> u32 {
        self.order
    }
}

/// What a file of settings holds, or nothing when it cannot be read: the author can still
/// export, and the file stays as it is.
pub(super) fn kept<T: Default>(read: stesura_core::Result<T>) -> T {
    read.unwrap_or_else(|error| {
        eprintln!("{}", error_text::message(&error));
        T::default()
    })
}

/// The entry called `title` with what the author set, or else with what is `proposed`.
/// Enter in it is Export….
pub(super) fn entry(title: &str, set: Option<&str>, proposed: &str) -> adw::EntryRow {
    adw::EntryRow::builder()
        .title(title)
        .text(set.unwrap_or(proposed))
        .activates_default(true)
        .build()
}

/// `text` as a setting: `None` when it is what Stesura proposes, so that a later
/// proposal counts.
pub(super) fn setting(text: &str, proposed: &str) -> Option<String> {
    let text = text.trim();
    (text != proposed.trim()).then(|| text.to_owned())
}

/// `title` and `what` as one name, such as "The Lighthouse Keeper – Cover".
pub(super) fn file_title(title: &str, what: &str) -> String {
    pgettext("name of a file", "{title} – {part}")
        .replace("{part}", what)
        .replace("{title}", title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stesura_proposes_is_not_a_setting() {
        assert_eq!(setting(" Rossi ", "Rossi"), None);
        assert_eq!(setting("A. Rossi", "Rossi").as_deref(), Some("A. Rossi"));
        assert_eq!(setting("", "Rossi").as_deref(), Some(""));
    }

    #[test]
    fn a_title_is_never_read_as_a_pattern() {
        assert_eq!(file_title("Il {part}", "Cover"), "Il {part} – Cover");
    }
}
