//! Why a file cannot be imported, and what the author can do about it (mockup 51).

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use stesura_core::import::ImportError;

/// The alert that `file` was not read.
pub(in crate::ui) fn dialog(file: &str, error: &ImportError) -> adw::AlertDialog {
    let dialog = adw::AlertDialog::new(Some(&heading(file)), Some(&body(error)));
    dialog.add_response("close", &pgettext("button", "_Close"));
    dialog
}

/// The alert that the screenplay `file` was not read.
pub(super) fn of_script(file: &str, error: &ImportError) -> adw::AlertDialog {
    let alert = dialog(file, error);
    if matches!(error, ImportError::Damaged) {
        alert.set_body(&gettext(
            "This file is damaged or is not a Final Draft document. Open it in Final Draft, save it as an FDX file and import it again.",
        ));
    }
    alert
}

/// The alert that `file` is a screenplay, which nothing here opens while its module is
/// off, or not in this build.
pub(super) fn script_dialog(file: &str, has_module: bool) -> adw::AlertDialog {
    let alert = dialog(file, &ImportError::UnknownFormat);
    if has_module {
        alert.set_body(&gettext(
            "This file is a screenplay. Turn on Screenplay in the features of the Preferences and import it again.",
        ));
    }
    alert
}

fn heading(file: &str) -> String {
    gettext("“{file}” Cannot Be Imported").replace("{file}", file)
}

fn body(error: &ImportError) -> String {
    match error {
        ImportError::Io(_) => {
            gettext("The file could not be read. Check that it is still there and that you can open it.")
        }
        ImportError::UnknownFormat => gettext(
            "Stesura imports Word documents (.docx), plain text (.txt) and Markdown (.md). Open this file in a word processor, save it as a Word document and import that.",
        ),
        ImportError::OldFormat => gettext(
            "This file comes from an old version of Word. Open it in a word processor, save it as a Word document (.docx) and import it again.",
        ),
        ImportError::Protected => gettext(
            "A password protects this file. Open it in a word processor, save it without the password and import it again.",
        ),
        ImportError::Damaged => gettext(
            "This file is damaged or is not a Word document. Open it in a word processor, save it as a Word document (.docx) and import it again.",
        ),
        ImportError::NotText => gettext("This file does not contain text."),
        ImportError::TooLarge => gettext(
            "This file is too large for one book. Divide it into smaller files and import them one at a time.",
        ),
        ImportError::Empty => gettext("There is no text in this file."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_refusal_names_the_file_and_never_shows_the_text_of_the_system() {
        assert_eq!(
            heading("Old Draft.doc"),
            "“Old Draft.doc” Cannot Be Imported"
        );
        assert!(body(&ImportError::OldFormat).contains(".docx"));
        let secret = std::io::Error::other("/home/x/secret");
        assert!(!body(&ImportError::Io(secret)).contains("secret"));
    }
}
