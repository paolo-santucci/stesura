//! What an export publishes: a book, or one of its chapters, with the words the
//! caller chose for it.

use crate::manuscript::Manuscript;
use crate::page_style::{HeadingStyle, PageSettings};
use uuid::Uuid;

/// How a page is announced, in the words of the caller: the core translates
/// nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChapterHeading {
    /// The page as one line, such as "Chapter 3 – The Ferry": the entry in the
    /// outline of the PDF, in the Contents and in the lists of a reader. `None`
    /// for a page that has none.
    pub bookmark: Option<String>,
    /// The line above the title, such as "Chapter Three", when the page has one.
    pub number: Option<String>,
    /// The title, when the page has one.
    pub title: Option<String>,
}

impl ChapterHeading {
    /// The heading as `style` announces it. A page with a title is announced by it
    /// alone when `style` says so; one without keeps its number (TIT-04).
    #[must_use]
    pub(super) fn styled(&self, style: HeadingStyle) -> Self {
        if style == HeadingStyle::TitleOnly && self.title.is_some() {
            return Self {
                bookmark: self.title.clone(),
                number: None,
                title: self.title.clone(),
            };
        }
        self.clone()
    }
}

/// A text ready to be published in any format.
///
/// A chapter on its own is a publication with that one page, its own `title` and
/// `id`, and no title page (EXP-02).
#[derive(Clone, Debug)]
pub struct Publication {
    /// Names the publication in the lists of a reader. The same text exported again
    /// keeps it, so that a reader replaces its older copy.
    pub id: Uuid,
    /// The title, on the title page and in the metadata. Never empty: the caller
    /// has a name for a book without one.
    pub title: String,
    /// The name on the title page; `None` for an anonymous book.
    pub author: Option<String>,
    /// A language tag such as `it-IT`: hyphenation, spelling and speech follow it.
    pub language: String,
    /// The pages, in book order.
    pub manuscript: Manuscript,
    /// One heading for each page of `manuscript`, in the same order. A page past the
    /// end of the list is a programming error of the caller, seen in debug builds;
    /// its text is never left out.
    pub headings: Vec<ChapterHeading>,
    /// The body font, what a heading says and, for the PDF, the size of the pages
    /// and the initials.
    pub settings: PageSettings,
    /// Whether a page with the title comes first.
    pub has_title_page: bool,
}

impl Publication {
    /// The language as a tag of BCP 47, or `und` for one that is not.
    pub(super) fn language_tag(&self) -> String {
        let tag = self.language.replace('_', "-");
        let mut parts = tag.split('-');
        let is_language = parts.next().is_some_and(|part| {
            (2..=3).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphabetic())
        });
        let is_subtag = |part: &str| {
            (1..=8).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
        };
        if is_language && parts.all(is_subtag) {
            tag
        } else {
            "und".to_owned()
        }
    }

    /// Whether a printer in an office takes Letter for this text, as in the United
    /// States and Canada, and not A4.
    pub(super) fn is_for_letter_paper(&self) -> bool {
        let tag = self.language_tag();
        tag.ends_with("-US") || tag.ends_with("-CA")
    }

    /// The width and the height of that sheet, in twentieths of a point.
    pub(super) fn office_sheet(&self) -> (u32, u32) {
        if self.is_for_letter_paper() {
            (12240, 15840)
        } else {
            (11906, 16838)
        }
    }
}
