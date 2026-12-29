//! The page settings of a library, `page.toml` at the library root (specification
//! 14.1): the format of the pages, the body font, the initial of a chapter and the
//! headings, on the screen and in the PDF.
//!
//! It is a file of its own, not a part of `library.toml`: a build that does not
//! know a key of that file refuses it, and would lose the feature flags.

use super::{settings_file, Library};
use crate::page_format::PageFormat;
use crate::page_style::{BodyFont, DropCap, HeadingStyle, PageSettings, ScriptStyle};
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    body_font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drop_cap: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    chapter_titles_only: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    underline_scene_headings: bool,
    /// `false` leaves `(CONT'D)` out; without the key it is there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    continued: Option<bool>,
}

impl From<PageFile> for PageSettings {
    /// A value this build does not have counts as the default.
    fn from(file: PageFile) -> Self {
        Self {
            format: file
                .format
                .as_deref()
                .and_then(PageFormat::from_id)
                .unwrap_or_default(),
            body_font: file
                .body_font
                .as_deref()
                .and_then(BodyFont::from_id)
                .unwrap_or_default(),
            drop_cap: file
                .drop_cap
                .as_deref()
                .and_then(DropCap::from_id)
                .unwrap_or_default(),
            headings: if file.chapter_titles_only {
                HeadingStyle::TitleOnly
            } else {
                HeadingStyle::NumberAndTitle
            },
            script: ScriptStyle {
                underlines_headings: file.underline_scene_headings,
                marks_continued: file.continued.unwrap_or(true),
            },
        }
    }
}

impl From<PageSettings> for PageFile {
    fn from(settings: PageSettings) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            format: Some(settings.format.id().to_owned()),
            body_font: Some(settings.body_font.id().into_owned()),
            drop_cap: Some(settings.drop_cap.id().to_owned()),
            chapter_titles_only: settings.headings == HeadingStyle::TitleOnly,
            underline_scene_headings: settings.script.underlines_headings,
            continued: (!settings.script.marks_continued).then_some(false),
        }
    }
}

impl Library {
    /// Reads the page settings from `page.toml`. Takes no lock and creates nothing.
    /// Without the file, without a key, and for a value this build does not have, a
    /// setting has its default.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its
    ///   content is not UTF-8, not valid TOML, of another version or has an
    ///   unknown key. The file is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn page_settings(&self) -> Result<PageSettings> {
        let Some(source) = settings_file::read(&self.root, FILE_NAME)? else {
            return Ok(PageSettings::default());
        };
        let file: PageFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        Ok(file.into())
    }

    /// Runs `change` on the settings as they are on disk and writes them back to
    /// `page.toml`, atomically and durably, so a setting that `change` leaves alone
    /// keeps what another window chose. Returns what was written. Blocks while
    /// another handle holds the library lock.
    ///
    /// # Errors
    ///
    /// Those of [`Library::page_settings`]: a file that cannot be trusted is not
    /// replaced. [`Error::InvalidRegistry`] also when `.library-lock` is not a
    /// regular file, [`Error::Serialization`], and [`Error::Io`] when the write
    /// failed. The old file or the complete new one is on disk.
    pub fn change_page_settings(
        &self,
        change: impl FnOnce(&mut PageSettings),
    ) -> Result<PageSettings> {
        let mut settings = PageSettings::default();
        settings_file::replace(&self.root, FILE_NAME, || {
            settings = self.page_settings()?;
            change(&mut settings);
            let source = toml::to_string_pretty(&PageFile::from(settings))
                .map_err(|_| Error::Serialization)?;
            Ok(Some(source))
        })?;
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::Library;
    use crate::page_format::PageFormat;
    use crate::page_style::{BodyFont, DropCap, HeadingStyle, PageSettings};
    use crate::Error;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    #[test]
    fn a_library_without_the_file_has_the_defaults() {
        let (root, library) = library();
        assert_eq!(library.page_settings().unwrap(), PageSettings::default());
        assert!(!root.path().join("page.toml").exists());
    }

    #[test]
    fn a_change_is_read_back_and_leaves_the_other_settings() {
        let (root, library) = library();
        let choose = |change: fn(&mut PageSettings)| library.change_page_settings(change).unwrap();
        choose(|page| page.format = PageFormat::In6x9);
        choose(|page| page.body_font = BodyFont::Jost);
        choose(|page| page.drop_cap = DropCap::SciFi);
        choose(|page| page.body_font = BodyFont::of_family("EB Garamond").unwrap());
        let kept = library.page_settings().unwrap().body_font;
        assert_eq!(kept.family(), "EB Garamond");
        choose(|page| page.body_font = BodyFont::Jost);
        let written = choose(|page| page.headings = HeadingStyle::TitleOnly);
        assert_eq!(library.page_settings().unwrap(), written);
        assert_eq!(
            fs::read_to_string(root.path().join("page.toml")).unwrap(),
            "schema_version = 1\nformat = \"6x9in\"\nbody_font = \"jost\"\n\
             drop_cap = \"sci-fi\"\nchapter_titles_only = true\n"
        );
    }

    #[test]
    fn the_style_of_the_screenplays_is_written_when_it_is_not_the_usual_one() {
        let (root, library) = library();
        let change = |page: &mut PageSettings| {
            page.script.underlines_headings = true;
            page.script.marks_continued = false;
        };
        let written = library.change_page_settings(change).unwrap();
        assert_eq!(library.page_settings().unwrap(), written);
        let source = fs::read_to_string(root.path().join("page.toml")).unwrap();
        assert!(source.ends_with("underline_scene_headings = true\ncontinued = false\n"));
    }

    #[test]
    fn a_file_with_only_the_format_keeps_it() {
        let (root, library) = library();
        let path = root.path().join("page.toml");
        fs::write(&path, "schema_version = 1\nformat = \"6x9in\"\n").unwrap();
        let expected = PageSettings {
            format: PageFormat::In6x9,
            ..PageSettings::default()
        };
        assert_eq!(library.page_settings().unwrap(), expected);
    }

    #[test]
    fn a_value_this_build_does_not_have_counts_as_the_default() {
        let (root, library) = library();
        let path = root.path().join("page.toml");
        fs::write(
            &path,
            "schema_version = 1\nformat = \"a4\"\nbody_font = \"comic\"\ndrop_cap = \"gothic\"\n",
        )
        .unwrap();
        assert_eq!(library.page_settings().unwrap(), PageSettings::default());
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
            assert!(matches!(
                library.page_settings(),
                Err(Error::InvalidRegistry)
            ));
            let saved = library.change_page_settings(|page| page.format = PageFormat::In6x9);
            assert!(matches!(saved, Err(Error::InvalidRegistry)), "{bytes:?}");
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        let (root, library) = library();
        symlink("elsewhere", root.path().join("page.toml")).unwrap();
        assert!(matches!(
            library.page_settings(),
            Err(Error::InvalidRegistry)
        ));
    }
}
