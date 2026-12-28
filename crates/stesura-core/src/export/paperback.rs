//! A paperback for Kindle Direct Publishing: the inside pages and the cover, as two
//! PDFs (EXP-05, EXP-06).
//!
//! The numbers are those of the help pages of KDP, "Set Trim Size, Bleed, and
//! Margins", "Paperback Submission Guidelines" and "Create a Paperback Cover", as
//! they were on 2026-12-28. Amazon checks both files itself; nothing here says that
//! it will take them.

use super::composition::Composition;
use super::destination::Destination;
use super::process::{publish, CancelFlag, ExportError, Typst};
use super::publication::Publication;

/// What KDP cuts away on each outer side of a cover, in inches.
pub(super) const BLEED: f64 = 0.125;
/// The fewest pages of a paperback.
const LEAST_PAGES: usize = 24;
/// The fewest pages whose spine is wide enough for words. KDP allows 79 to a file of
/// one's own and 80 in its own tools.
const LEAST_PAGES_FOR_SPINE: usize = 80;
/// The margin at the spine that KDP asks for: up to this many pages, this many inches.
const INSIDE_MARGINS: [(usize, f64); 5] = [
    (150, 0.375),
    (300, 0.5),
    (500, 0.625),
    (700, 0.75),
    (828, 0.875),
];
/// What a page has at the spine over what KDP asks for, so that the lines do not
/// run into the fold.
const MORE_INSIDE: f64 = 0.25;

/// The size of the pages after they are cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trim {
    In5x8,
    In525x8,
    #[default]
    In55x85,
    In6x9,
}

impl Trim {
    /// Every size, in the order the author sees them.
    pub const ALL: [Self; 4] = [Self::In5x8, Self::In525x8, Self::In55x85, Self::In6x9];

    /// The name of the size in a settings file. It never changes.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::In5x8 => "5x8in",
            Self::In525x8 => "5.25x8in",
            Self::In55x85 => "5.5x8.5in",
            Self::In6x9 => "6x9in",
        }
    }

    /// The size with this [`Trim::id`]; `None` for one this build does not have.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|trim| trim.id() == id)
    }

    /// Width and height in inches.
    #[must_use]
    pub fn inches(self) -> (f64, f64) {
        match self {
            Self::In5x8 => (5.0, 8.0),
            Self::In525x8 => (5.25, 8.0),
            Self::In55x85 => (5.5, 8.5),
            Self::In6x9 => (6.0, 9.0),
        }
    }
}

/// The paper of the inside, for black ink.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paper {
    #[default]
    Cream,
    White,
}

impl Paper {
    /// Every paper, in the order the author sees them.
    pub const ALL: [Self; 2] = [Self::Cream, Self::White];

    /// The name of the paper in a settings file. It never changes.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Cream => "cream",
            Self::White => "white",
        }
    }

    /// The paper with this [`Paper::id`]; `None` for one this build does not have.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|paper| paper.id() == id)
    }

    /// The thickness that a page adds to the spine, in inches.
    fn page_thickness(self) -> f64 {
        match self {
            Self::Cream => 0.0025,
            Self::White => 0.002_252,
        }
    }

    fn most_pages(self) -> usize {
        match self {
            Self::Cream => 776,
            Self::White => 828,
        }
    }
}

/// A page at the back of the book, in the words of the caller.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackPage {
    pub title: Option<String>,
    /// Short paragraphs, each on its own line.
    pub lines: Vec<String>,
}

/// The front of the cover and the colour of the rest of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoverFront {
    /// A PNG in the proportions of the trim size.
    pub picture: Vec<u8>,
    /// Red, green and blue of the back and of the spine.
    pub ground: [u8; 3],
}

/// Everything the two files are made from.
#[derive(Clone, Debug)]
pub struct Paperback {
    /// The whole book. Its page format is not used: `trim` is.
    pub publication: Publication,
    pub trim: Trim,
    pub paper: Paper,
    /// The lines on the back of the title page, such as the ISBN, after what the
    /// copyright page of the book says.
    pub copyright: Vec<String>,
    /// The page after the last one of the story, if any: the request for a review.
    pub after_story: Option<BackPage>,
    /// The last page, if any: the other books and the links of the author.
    pub last: Option<BackPage>,
    pub cover: CoverFront,
}

/// The margin at the spine for a book of `pages`, in inches.
fn inside_margin(pages: usize) -> f64 {
    let band = INSIDE_MARGINS.iter().find(|(most, _)| pages <= *most);
    let (_, least) = band.unwrap_or(&INSIDE_MARGINS[INSIDE_MARGINS.len() - 1]);
    least + MORE_INSIDE
}

/// The width of the spine of `pages` on `paper`, in inches.
pub(super) fn spine(pages: usize, paper: Paper) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let pages = pages as f64;
    pages * paper.page_thickness()
}

/// Whether the spine of a book of `pages` has room for words.
pub(super) fn has_spine_words(pages: usize) -> bool {
    pages >= LEAST_PAGES_FOR_SPINE
}

/// How many pages `pdf` has. The pinned compiler leaves the page tree of a PDF
/// uncompressed, and compresses every text.
fn page_count(pdf: &[u8]) -> usize {
    const PAGE: &[u8] = b"/Type /Page";
    pdf.windows(PAGE.len() + 1)
        .filter(|found| found.starts_with(PAGE) && found[PAGE.len()] != b's')
        .count()
}

impl Typst {
    /// Writes the inside pages of `book` to `inside` and its cover to `cover`, and
    /// returns how many pages the book has. Blocks until both are durable.
    ///
    /// The margin at the spine depends on the number of pages and the number of pages
    /// on that margin, so the book is laid out again while it needs a wider one.
    ///
    /// # Errors
    /// Every [`ExportError`]; [`ExportError::PageCount`] for a book too short or too
    /// long for the paper. After an error neither file is new: when the second cannot
    /// be written the first is taken away again, if it was not there before.
    pub fn export_paperback(
        &self,
        book: &Paperback,
        inside: &Destination,
        cover: &Destination,
        cancel: &CancelFlag,
    ) -> Result<usize, ExportError> {
        let mut margin = inside_margin(0);
        // The margin only grows, so this ends at the widest one at the latest.
        let (pdf, pages) = loop {
            let pdf = self.pdf(&Composition::paperback(book, margin), cancel)?;
            let pages = page_count(&pdf);
            if pages == 0 {
                return Err(ExportError::Compiler(String::new()));
            }
            let needed = inside_margin(pages);
            if needed <= margin {
                break (pdf, pages);
            }
            margin = needed;
        };
        let most = book.paper.most_pages();
        if !(LEAST_PAGES..=most).contains(&pages) {
            return Err(ExportError::PageCount {
                pages,
                least: LEAST_PAGES,
                most,
            });
        }
        let cover_pdf = self.pdf(&Composition::paperback_cover(book, pages), cancel)?;
        publish(&pdf, inside, cancel)?;
        let written = publish(&cover_pdf, cover, cancel);
        if written.is_err() {
            inside.withdraw();
        }
        written.map(|()| pages)
    }
}

/// The digits of an ISBN as the author typed it, with hyphens and spaces or without;
/// `None` when it is not one. The last digit is checked.
#[must_use]
pub fn isbn_digits(typed: &str) -> Option<String> {
    let digits: String = typed
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '‐' | '‑' | '–'))
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let values: Vec<u32> = digits
        .char_indices()
        .map(|(place, c)| match c {
            'X' if place == 9 && digits.len() == 10 => Some(10),
            _ => c.to_digit(10),
        })
        .collect::<Option<_>>()?;
    let is_valid = match values.len() {
        10 => {
            let sum: u32 = values.iter().zip((1..=10).rev()).map(|(v, w)| v * w).sum();
            sum.is_multiple_of(11)
        }
        13 => {
            let weights = [1, 3].into_iter().cycle();
            let sum: u32 = values.iter().zip(weights).map(|(v, w)| v * w).sum();
            sum.is_multiple_of(10) && (digits.starts_with("978") || digits.starts_with("979"))
        }
        _ => false,
    };
    is_valid.then_some(digits)
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::printed::tests::{heading, publication, rich_book};
    use super::*;
    use crate::page_kind::ChapterKind;
    use std::fs;

    /// A white picture of one pixel.
    const PIXEL: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 0,
        0, 0, 0, 58, 126, 155, 85, 0, 0, 0, 10, 73, 68, 65, 84, 120, 156, 99, 248, 15, 0, 1, 1, 1,
        0, 177, 56, 246, 20, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    pub(in crate::export) fn paperback(publication: Publication) -> Paperback {
        Paperback {
            publication,
            trim: Trim::default(),
            paper: Paper::default(),
            copyright: vec!["ISBN 9788800000007".to_owned()],
            after_story: None,
            last: None,
            cover: CoverFront {
                picture: PIXEL.to_vec(),
                ground: [10, 20, 30],
            },
        }
    }

    #[test]
    fn the_margin_at_the_spine_grows_with_the_pages() {
        for (pages, inches) in [
            (24, 0.625),
            (150, 0.625),
            (151, 0.75),
            (300, 0.75),
            (301, 0.875),
            (501, 1.0),
            (701, 1.125),
            (900, 1.125),
        ] {
            assert!((inside_margin(pages) - inches).abs() < 1e-9, "{pages}");
        }
    }

    #[test]
    fn the_paper_decides_the_width_of_the_spine() {
        assert!((spine(300, Paper::Cream) - 0.75).abs() < 1e-9);
        assert!((spine(300, Paper::White) - 0.6756).abs() < 1e-9);
        assert!(!has_spine_words(78) && has_spine_words(80));
    }

    #[test]
    fn every_size_and_paper_is_found_by_its_id() {
        for trim in Trim::ALL {
            assert_eq!(Trim::from_id(trim.id()), Some(trim));
        }
        for paper in Paper::ALL {
            assert_eq!(Paper::from_id(paper.id()), Some(paper));
        }
        assert_eq!((Trim::from_id("a4"), Paper::from_id("blue")), (None, None));
    }

    #[test]
    fn an_isbn_is_checked_by_its_last_digit() {
        let digits = |typed| isbn_digits(typed);
        assert_eq!(
            digits("978-0-306-40615-7").as_deref(),
            Some("9780306406157")
        );
        assert_eq!(digits(" 0-306-40615-2 ").as_deref(), Some("0306406152"));
        assert_eq!(digits("0-8044-2957-x").as_deref(), Some("080442957X"));
        for wrong in [
            "",
            "9780306406158",
            "1230306406157",
            "030640615X",
            "abc",
            "97803",
        ] {
            assert_eq!(digits(wrong), None, "{wrong}");
        }
    }

    fn long_book(chapters: usize) -> Publication {
        let text = "Il ponte attraversava l'acqua nera della laguna. ".repeat(60) + "\n";
        let pages: Vec<_> = (0..chapters)
            .map(|_| {
                (
                    ChapterKind::Chapter,
                    heading(Some("Capitolo"), None),
                    text.as_str(),
                )
            })
            .collect();
        publication(&pages)
    }

    /// The real compiler, as in the tests of `process`.
    fn real() -> Option<Typst> {
        let found = Typst::find();
        let is_required = std::env::var_os("CI").is_some_and(|value| !value.is_empty());
        assert!(found.is_some() || !is_required, "CI has no typst on PATH");
        found
    }

    #[test]
    fn both_files_have_the_size_that_the_printer_asks_for() {
        let Some(typst) = real() else { return };
        let root = tempfile::tempdir().unwrap();
        let path = |name: &str| Destination::chosen(root.path().join(name));
        let (inside, cover) = (path("inside.pdf"), path("cover.pdf"));
        // Each chapter takes two pages, or three and a blank one.
        for (chapters, margin) in [(12, "45pt"), (80, "54pt")] {
            let book = paperback(long_book(chapters));
            let pages = typst
                .export_paperback(&book, &inside, &cover, &CancelFlag::default())
                .unwrap();
            assert_eq!(pages % 2, 0, "{pages}");
            assert_eq!(pages > 150, margin == "54pt", "{pages}");
            let pdf = fs::read(inside.path()).unwrap();
            let holds = |text: &str| pdf.windows(text.len()).any(|part| part == text.as_bytes());
            assert!(holds("/MediaBox [0 0 396 612]"), "5.5 by 8.5 inches");
            assert_eq!(page_count(&fs::read(cover.path()).unwrap()), 1);
            fs::remove_file(inside.path()).unwrap();
            fs::remove_file(cover.path()).unwrap();
        }
    }

    /// A rule of Typst that looks for the names fails on a paragraph like this one.
    #[test]
    fn a_paragraph_of_a_thousand_names_is_set() {
        let Some(typst) = real() else { return };
        let names = "Il mare e Tomaso. ".repeat(1000);
        let book = paperback(publication(&[(
            ChapterKind::Chapter,
            heading(Some("Uno"), None),
            &names,
        )]));
        let composition = Composition::paperback(&book, 0.625);
        typst.pdf(&composition, &CancelFlag::default()).unwrap();
    }

    #[test]
    fn a_book_the_printer_does_not_take_gives_no_file() {
        let Some(typst) = real() else { return };
        let root = tempfile::tempdir().unwrap();
        let path = |name: &str| Destination::chosen(root.path().join(name));
        let result = typst.export_paperback(
            &paperback(rich_book()),
            &path("inside.pdf"),
            &path("cover.pdf"),
            &CancelFlag::default(),
        );
        assert!(
            matches!(result, Err(ExportError::PageCount { pages, least: 24, most: 776 }) if pages < 24),
            "{result:?}"
        );
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_cover_that_cannot_be_written_takes_the_inside_away_too() {
        let Some(typst) = real() else { return };
        let root = tempfile::tempdir().unwrap();
        let inside = Destination::chosen(root.path().join("inside.pdf"));
        let cover = Destination::chosen(root.path().join("gone/cover.pdf"));
        let result = typst.export_paperback(
            &paperback(long_book(12)),
            &inside,
            &cover,
            &CancelFlag::default(),
        );
        assert!(
            matches!(result, Err(ExportError::Destination(_))),
            "{result:?}"
        );
        assert!(!inside.path().exists());
    }
}
