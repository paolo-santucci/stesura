//! Manuscript Format: the book as agents and editors ask for it (EXP-03).
//!
//! The layout is the one William Shunn describes and NEO writes: a title page with the
//! address of the writer and a rounded count of the words, then the story in a plain
//! face, double-spaced, numbered from 1 under "Surname / TITLE / page". The Word
//! document and the PDF are made from the same [`ManuscriptFormat`], each by its writer.

use super::composition::Composition;
use super::document::now;
use super::process::{publish, CancelFlag, ExportError, Typst};
use super::publication::Publication;
use super::{docx, Destination};
use crate::document::model::Alignment;
use crate::page_kind::{ChapterKind, PageGroup};
use crate::page_style::DropCap;

/// The two faces that agents know.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ManuscriptFont {
    #[default]
    TimesNewRoman,
    Courier,
}

impl ManuscriptFont {
    /// Every font, in the order the author sees them.
    pub const ALL: [Self; 2] = [Self::TimesNewRoman, Self::Courier];

    /// The name of the font in a settings file. It never changes.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::TimesNewRoman => "times-new-roman",
            Self::Courier => "courier",
        }
    }

    /// The font with this [`ManuscriptFont::id`]; `None` for one this build does not
    /// have.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|font| font.id() == id)
    }

    /// The family that the reader of a Word document has.
    pub(super) fn word_family(self) -> &'static str {
        match self {
            Self::TimesNewRoman => "Times New Roman",
            Self::Courier => "Courier New",
        }
    }

    /// The family that Stesura carries and puts in the PDF. Its letters are as wide as
    /// those of the other one.
    pub(super) fn own_family(self) -> &'static str {
        match self {
            Self::TimesNewRoman => "Liberation Serif",
            Self::Courier => "Courier Prime",
        }
    }
}

/// A book for an agent, with the words the caller chose: the core translates nothing.
#[derive(Clone, Debug)]
pub struct ManuscriptFormat {
    /// The whole book. The pages that an agent does not want are left out here.
    pub publication: Publication,
    /// The name of the writer and where to find them, a line each.
    pub contact: Vec<String>,
    /// The count of the words, such as "about 48,000 words".
    pub words: String,
    /// The line under the title, such as "by E. Marini".
    pub byline: Option<String>,
    /// The surname over the pages of the story.
    pub header_name: Option<String>,
    pub font: ManuscriptFont,
    /// The word after the last line, such as "END".
    pub end: Option<String>,
}

impl ManuscriptFormat {
    /// Writes the Word document to `destination` and returns its size in bytes. Blocks
    /// until the file is durable.
    ///
    /// # Errors
    /// Those of [`super::DocumentFormat::export`].
    pub fn export_word(
        &self,
        destination: &Destination,
        cancel: &CancelFlag,
    ) -> Result<usize, ExportError> {
        if cancel.is_cancelled() {
            return Err(ExportError::Cancelled);
        }
        let bytes = docx::manuscript::write(self, &now())?;
        publish(&bytes, destination, cancel)?;
        Ok(bytes.len())
    }

    /// What stands before the number over a page: "Marini / THE LIGHTHOUSE KEEPER / ".
    pub(super) fn header(&self) -> String {
        let title = self.publication.title.to_uppercase();
        let parts = self.header_name.iter().chain([&title]);
        parts.map(|part| format!("{part} / ")).collect()
    }

    /// The place of the only page, when the book is a short story: one text without a
    /// heading, which begins under the title and not on a page of its own.
    pub(super) fn short_story(&self) -> Option<usize> {
        let pages = self.publication.manuscript.chapters().iter();
        let mut kept = pages.enumerate().filter(|(_, page)| is_kept(page.kind()));
        let (index, _) = kept.next()?;
        let heading = self.publication.headings.get(index)?;
        let is_named = heading.number.is_some() || heading.title.is_some();
        (kept.next().is_none() && !is_named).then_some(index)
    }
}

impl Typst {
    /// Writes the PDF of `manuscript` to `destination` and returns its size in bytes.
    /// Blocks until it is durable.
    ///
    /// # Errors
    /// Those of [`Typst::export_pdf`].
    pub fn export_manuscript(
        &self,
        manuscript: &ManuscriptFormat,
        destination: &Destination,
        cancel: &CancelFlag,
    ) -> Result<usize, ExportError> {
        self.export_pdf(&Composition::manuscript(manuscript), destination, cancel)
    }
}

/// Whether an agent gets the pages of `kind`: the story, its Parts and its epigraphs.
/// The rest is the work of the publisher.
pub(super) fn is_kept(kind: ChapterKind) -> bool {
    kind.group() == PageGroup::Story || kind == ChapterKind::Epigraph
}

/// `publication` without the looks of a printed book.
pub(super) fn plain(publication: &Publication) -> Publication {
    let mut plain = publication.clone();
    plain.settings.drop_cap = DropCap::Off;
    // The format says where its lines stand; a paragraph the author set apart, such as
    // the words of a sign, stays where it is.
    plain.manuscript = plain.manuscript.aligned(Alignment::default());
    plain
}

/// `words` as a title page says them: to the thousand from 10,000 up, else to the
/// hundred, and never none for a text that has some.
#[must_use]
pub fn rounded_words(words: usize) -> usize {
    let unit = if words >= 10_000 { 1000 } else { 100 };
    let rounded = words.saturating_add(unit / 2) / unit * unit;
    if rounded == 0 {
        words
    } else {
        rounded
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::printed::tests::{heading, left_book, publication, rich_book};
    use super::*;
    use std::fs;

    pub(in crate::export) fn manuscript(publication: Publication) -> ManuscriptFormat {
        ManuscriptFormat {
            publication,
            contact: vec!["Anna <Rossi>".to_owned(), "anna@example.org".to_owned()],
            words: "circa 48.000 parole".to_owned(),
            byline: Some("di A. Rossi".to_owned()),
            header_name: Some("Rossi".to_owned()),
            font: ManuscriptFont::default(),
            end: Some("FINE".to_owned()),
        }
    }

    pub(in crate::export) fn short_story() -> Publication {
        publication(&[
            (ChapterKind::Copyright, heading(None, None), "Mio.\n"),
            (ChapterKind::Chapter, heading(None, None), "Uno.\n\nDue.\n"),
        ])
    }

    #[test]
    fn the_words_are_rounded_as_agents_expect() {
        for (words, rounded) in [
            (0, 0),
            (30, 30),
            (149, 100),
            (150, 200),
            (9_960, 10_000),
            (10_499, 10_000),
            (48_312, 48_000),
            (48_500, 49_000),
        ] {
            assert_eq!(rounded_words(words), rounded, "{words}");
        }
    }

    #[test]
    fn the_header_has_the_surname_and_the_title() {
        let mut own = manuscript(rich_book());
        own.publication.title = "Il caffè".to_owned();
        assert_eq!(own.header(), "Rossi / IL CAFFÈ / ");
        own.header_name = None;
        assert_eq!(own.header(), "IL CAFFÈ / ");
    }

    #[test]
    fn a_short_story_is_one_text_without_a_heading() {
        assert_eq!(manuscript(short_story()).short_story(), Some(1));
        assert_eq!(manuscript(rich_book()).short_story(), None);
        let mut named = short_story();
        named.headings[1] = heading(None, Some("Uno"));
        assert_eq!(manuscript(named).short_story(), None);
    }

    #[test]
    fn every_font_is_found_by_its_id() {
        for font in ManuscriptFont::ALL {
            assert_eq!(ManuscriptFont::from_id(font.id()), Some(font));
        }
        assert_eq!(ManuscriptFont::from_id("comic"), None);
    }

    #[test]
    fn both_files_are_written_whole() {
        let root = tempfile::tempdir().unwrap();
        let place = |name: &str| Destination::chosen(root.path().join(name));
        let cancel = CancelFlag::default();
        let books = [
            ("libro", rich_book()),
            ("racconto", short_story()),
            ("allineato", left_book()),
        ];
        for (name, book) in books {
            let own = manuscript(book);
            let word = place(&format!("{name}.docx"));
            let size = own.export_word(&word, &cancel).unwrap();
            assert_eq!(fs::read(word.path()).unwrap().len(), size);
            let Some(typst) = Typst::find() else { continue };
            let pdf = place(&format!("{name}.pdf"));
            let size = typst.export_manuscript(&own, &pdf, &cancel).unwrap();
            assert_eq!(fs::read(pdf.path()).unwrap().len(), size);
        }
    }
}
