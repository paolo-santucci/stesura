//! The page settings of a library, `page.toml` at the library root (specification
//! 14.1): the format of the pages, on the screen and in the PDF.
//!
//! It is a file of its own, not a part of `library.toml`: a build that does not
//! know a key of that file refuses it, and would lose the feature flags.

use super::{settings_file, Library};
use crate::page_format::PageFormat;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "page.toml";
const SCHEMA_VERSION: u32 = 1;

/// The accepted and written shape of the file. An unknown key is refused, so that
/// nothing a later version wrote is dropped.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PageFile {
    schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    format: Option<String>,
}

impl Library {
    /// Reads the format of the pages from `page.toml`. Takes no lock and creates
    /// nothing. Without the file, and for a format this build does not have, it is
    /// [`PageFormat::default`].
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its
    ///   content is not UTF-8, not valid TOML, of another version or has an
    ///   unknown key. The file is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn page_format(&self) -> Result<PageFormat> {
        let Some(source) = settings_file::read(&self.root, FILE_NAME)? else {
            return Ok(PageFormat::default());
        };
        let file: PageFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        let format = file.format.as_deref().and_then(PageFormat::from_id);
        Ok(format.unwrap_or_default())
    }

    /// Writes the format of the pages to `page.toml`, atomically and durably. The
    /// last choice wins over one made elsewhere. Blocks while another handle holds
    /// the library lock.
    ///
    /// # Errors
    ///
    /// Those of [`Library::page_format`]: a file that cannot be trusted is not
    /// replaced. [`Error::InvalidRegistry`] also when `.library-lock` is not a
    /// regular file, [`Error::Serialization`], and [`Error::Io`] when the write
    /// failed. The old file or the complete new one is on disk.
    pub fn set_page_format(&self, format: PageFormat) -> Result<()> {
        settings_file::replace(&self.root, FILE_NAME, || {
            self.page_format()?;
            let file = PageFile {
                schema_version: SCHEMA_VERSION,
                format: Some(format.id().to_owned()),
            };
            let source = toml::to_string_pretty(&file).map_err(|_| Error::Serialization)?;
            Ok(Some(source))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Library;
    use crate::page_format::PageFormat;
    use crate::Error;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    #[test]
    fn a_library_without_the_file_has_the_default_format() {
        let (root, library) = library();
        assert_eq!(library.page_format().unwrap(), PageFormat::Cm135x215);
        assert!(!root.path().join("page.toml").exists());
    }

    #[test]
    fn a_chosen_format_is_read_back() {
        let (root, library) = library();
        for format in [PageFormat::In6x9, PageFormat::Cm135x215] {
            library.set_page_format(format).unwrap();
            assert_eq!(library.page_format().unwrap(), format);
        }
        assert_eq!(
            fs::read_to_string(root.path().join("page.toml")).unwrap(),
            "schema_version = 1\nformat = \"13.5x21.5cm\"\n"
        );
    }

    #[test]
    fn a_format_this_build_does_not_have_counts_as_the_default() {
        let (root, library) = library();
        let path = root.path().join("page.toml");
        fs::write(&path, "schema_version = 1\nformat = \"a4\"\n").unwrap();
        assert_eq!(library.page_format().unwrap(), PageFormat::default());
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_left_as_it_was() {
        let damaged: [&[u8]; 4] = [
            b"",
            b"schema_version = 2\n",
            b"schema_version = 1\nmargins = 3\n",
            &[0xff, 0xfe],
        ];
        for bytes in damaged {
            let (root, library) = library();
            let path = root.path().join("page.toml");
            fs::write(&path, bytes).unwrap();
            assert!(matches!(library.page_format(), Err(Error::InvalidRegistry)));
            let saved = library.set_page_format(PageFormat::In6x9);
            assert!(matches!(saved, Err(Error::InvalidRegistry)), "{bytes:?}");
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        let (root, library) = library();
        symlink("elsewhere", root.path().join("page.toml")).unwrap();
        assert!(matches!(library.page_format(), Err(Error::InvalidRegistry)));
    }
}
