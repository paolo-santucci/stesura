//! The import of a screenplay: Fountain and Final Draft (IMP-03, SCR-06).

mod final_draft;

use super::notices::{Notice, Notices};
use super::{plain_text, whole, without_controls, ImportError};
use crate::document::model::{Body, ScriptElement, TitleField};
use crate::fountain;
use crate::screenplay::printed::printed;
use std::path::Path;

/// The endings of the names of the screenplays that can be imported.
pub const SCRIPT_EXTENSIONS: [&str; 2] = ["fountain", "fdx"];

/// A screenplay as found in a file.
#[derive(Clone, Debug)]
pub struct FoundScript {
    /// The title of the title page, else the name of the file. It can be a title of a
    /// book as it is.
    pub title: String,
    /// The name on the title page.
    pub author: Option<String>,
    pub body: Body,
    pub notices: Notices,
}

impl FoundScript {
    /// Reads the file at `path`. Its format follows from its name.
    ///
    /// Reads the whole file: call it off the main thread.
    ///
    /// # Errors
    /// [`ImportError::Io`], [`ImportError::UnknownFormat`], [`ImportError::NotText`],
    /// [`ImportError::Damaged`], [`ImportError::TooLarge`] and [`ImportError::Empty`].
    pub fn read(path: &Path) -> Result<Self, ImportError> {
        let extension = path.extension().and_then(|extension| extension.to_str());
        let extension = extension.unwrap_or_default().to_ascii_lowercase();
        let mut notices = Notices::default();
        let body = match extension.as_str() {
            "fountain" => {
                let (text, is_guessed) = plain_text::decode(&whole(path)?)?;
                if is_guessed {
                    notices.add(Notice::OldEncoding);
                }
                fountain::parse(&text)
            }
            "fdx" => final_draft::read(&whole(path)?, &mut notices)?,
            _ => return Err(ImportError::UnknownFormat),
        };
        let paragraphs = printed(&body);
        if paragraphs.iter().all(|own| own.text().trim().is_empty()) {
            return Err(ImportError::Empty);
        }
        let line = |field| {
            let own = paragraphs
                .iter()
                .filter(|own| own.element == ScriptElement::Title(field));
            let words: Vec<String> = own.map(|own| own.text()).collect();
            Some(without_controls(&words.join(" "))).filter(|line| !line.is_empty())
        };
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        Ok(Self {
            title: line(TitleField::Title).unwrap_or_else(|| without_controls(&name)),
            author: line(TitleField::Author),
            body,
            notices,
        })
    }

    /// The headings of its scenes, in reading order.
    #[must_use]
    pub fn headings(&self) -> Vec<String> {
        let lines = printed(&self.body);
        let headings = lines.iter().filter(|own| own.element.is_heading());
        headings.map(|own| own.text()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{CancelFlag, Destination, ScriptFormat, ScriptPublication};
    use crate::page_style::ScriptStyle;
    use std::fs;

    const SOURCE: &str = "Title: **NIGHT FERRY**\nCredit: Written by\nAuthor: E. Marini\n\
        Contact:\n\tElena Marini\n\tLivorno\nDraft date: Second draft\n\nINT. A - DAY\n\n\
        He *waits*.\nHe goes.\n\nELIO (O.S.)\n(beat)\nGo.\n\n===\n\n> THE END <\n\nCUT TO:\n\n\
        ANGLE ON THE DOOR [[element: shot]]\n";

    #[test]
    fn what_is_exported_comes_back() {
        let folder = tempfile::tempdir().unwrap();
        for format in ScriptFormat::ALL {
            let path = folder.path().join(format!("a.{}", format.extension()));
            let script = ScriptPublication {
                title: "Night Ferry".to_owned(),
                author: None,
                language: "en".to_owned(),
                body: fountain::parse(SOURCE),
                style: ScriptStyle::default(),
            };
            let destination = Destination::chosen(path.clone());
            format
                .export(&script, &destination, &CancelFlag::default())
                .unwrap();
            let found = FoundScript::read(&path).unwrap();
            assert_eq!(found.title, "NIGHT FERRY");
            assert_eq!(found.author.as_deref(), Some("E. Marini"));
            let read = fountain::write(&found.body, fountain::Identities::Apart);
            assert_eq!(read, SOURCE, "{format:?}");
            assert!(found.notices.is_empty());
        }
    }

    #[test]
    fn a_file_without_words_or_of_another_kind_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let read = |name: &str, text: &str| {
            let path = folder.path().join(name);
            fs::write(&path, text).unwrap();
            FoundScript::read(&path)
        };
        assert!(matches!(read("a.fountain", "\n"), Err(ImportError::Empty)));
        assert!(matches!(read("a.fdx", "INT. A"), Err(ImportError::Damaged)));
        assert!(matches!(
            read("a.txt", "INT. A"),
            Err(ImportError::UnknownFormat)
        ));
        let named = read("Low Tide.fountain", "INT. A - DAY\n").unwrap();
        assert_eq!((named.title.as_str(), named.author), ("Low Tide", None));
    }
}
