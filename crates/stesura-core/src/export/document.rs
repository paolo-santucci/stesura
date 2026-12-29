//! The formats that need no compiler, and their way to a file.

use super::process::{publish, CancelFlag, ExportError};
use super::{docx, epub, Destination, Publication};
#[cfg(feature = "more-exports")]
use super::{html, markdown, text};
use crate::calendar::utc_text;
use std::time::{SystemTime, UNIX_EPOCH};

/// A format whose text flows, written by Stesura itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentFormat {
    /// EPUB 3, for e-readers and stores.
    Epub,
    /// Word, for editors.
    Docx,
    #[cfg(feature = "more-exports")]
    Markdown,
    /// One web page.
    #[cfg(feature = "more-exports")]
    Html,
    /// Plain text in UTF-8.
    #[cfg(feature = "more-exports")]
    Text,
}

impl DocumentFormat {
    /// Every format of this build, in the order the author sees them.
    pub const ALL: &[Self] = &[
        Self::Epub,
        Self::Docx,
        #[cfg(feature = "more-exports")]
        Self::Markdown,
        #[cfg(feature = "more-exports")]
        Self::Html,
        #[cfg(feature = "more-exports")]
        Self::Text,
    ];

    /// The ending of a file name, without its dot.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Epub => "epub",
            Self::Docx => "docx",
            #[cfg(feature = "more-exports")]
            Self::Markdown => "md",
            #[cfg(feature = "more-exports")]
            Self::Html => "html",
            #[cfg(feature = "more-exports")]
            Self::Text => "txt",
        }
    }

    /// The type of the file, for a file chooser.
    #[must_use]
    pub fn media_type(self) -> &'static str {
        match self {
            Self::Epub => "application/epub+zip",
            Self::Docx => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            #[cfg(feature = "more-exports")]
            Self::Markdown => "text/markdown",
            #[cfg(feature = "more-exports")]
            Self::Html => "text/html",
            #[cfg(feature = "more-exports")]
            Self::Text => "text/plain",
        }
    }

    /// Writes `publication` to `destination` and returns the size in bytes. Blocks
    /// until the file is durable.
    ///
    /// `cover` is the cover as a PNG, JPEG or WebP picture, which only an EPUB has.
    ///
    /// # Errors
    /// [`ExportError::Cancelled`], [`ExportError::Working`],
    /// [`ExportError::DestinationExists`] and [`ExportError::Destination`]. The
    /// destination is touched only once the whole file is made, and never after a
    /// cancellation.
    pub fn export(
        self,
        publication: &Publication,
        cover: Option<&[u8]>,
        destination: &Destination,
        cancel: &CancelFlag,
    ) -> Result<usize, ExportError> {
        if cancel.is_cancelled() {
            return Err(ExportError::Cancelled);
        }
        let bytes = match self {
            Self::Epub => epub::write(publication, cover, &now())?,
            Self::Docx => docx::write(publication, &now())?,
            #[cfg(feature = "more-exports")]
            Self::Markdown => markdown::write(publication).into_bytes(),
            #[cfg(feature = "more-exports")]
            Self::Html => html::write(publication).into_bytes(),
            #[cfg(feature = "more-exports")]
            Self::Text => text::write(publication).into_bytes(),
        };
        publish(&bytes, destination, cancel)?;
        Ok(bytes.len())
    }
}

/// The time now. A clock before 1970 gives 1970: a book is not refused for it.
pub(super) fn now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    utc_text(i64::try_from(seconds).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::super::printed::tests::rich_book;
    use super::*;
    use std::fs;

    #[test]
    fn every_format_is_written_whole_to_the_chosen_file() {
        let root = tempfile::tempdir().unwrap();
        for format in DocumentFormat::ALL {
            let path = root.path().join(format!("libro.{}", format.extension()));
            let size = format
                .export(
                    &rich_book(),
                    None,
                    &Destination::chosen(path.clone()),
                    &CancelFlag::default(),
                )
                .unwrap();
            assert_eq!(fs::read(&path).unwrap().len(), size, "{format:?}");
        }
        let count = fs::read_dir(root.path()).unwrap().count();
        assert_eq!(count, DocumentFormat::ALL.len(), "nothing else is left");
    }

    #[test]
    fn a_cancelled_export_touches_nothing() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("libro.epub");
        fs::write(&path, b"old").unwrap();
        let cancel = CancelFlag::default();
        cancel.cancel();
        let result = DocumentFormat::Epub.export(
            &rich_book(),
            None,
            &Destination::chosen(path.clone()),
            &cancel,
        );
        assert!(matches!(result, Err(ExportError::Cancelled)), "{result:?}");
        assert_eq!(fs::read(&path).unwrap(), b"old");
    }

    #[test]
    fn a_file_nobody_agreed_to_replace_stays() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("libro.docx");
        let destination = Destination::chosen(path.clone());
        fs::write(&path, b"someone else").unwrap();
        let result =
            DocumentFormat::Docx.export(&rich_book(), None, &destination, &CancelFlag::default());
        assert!(
            matches!(result, Err(ExportError::DestinationExists)),
            "{result:?}"
        );
        assert_eq!(fs::read(&path).unwrap(), b"someone else");
    }
}
