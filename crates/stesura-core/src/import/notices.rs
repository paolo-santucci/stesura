//! What a manuscript has that its import does not carry over, or carries over changed.
//!
//! Only facts and numbers: the application words them.

use std::collections::BTreeMap;

/// Something of the source the author should know about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Notice {
    /// The text is not Unicode. It was read as Western European, so letters with
    /// accents need a check.
    OldEncoding,
    /// Tables, now one paragraph for each row.
    Tables,
    /// Lists, now paragraphs that start with their bullet or number.
    Lists,
    /// Headings below the chapters, now bold paragraphs.
    Subheadings,
    /// Changes that were tracked and not accepted yet: they are taken as accepted.
    TrackedChanges,
    /// Endnotes, now footnotes.
    Endnotes,
    /// Footnotes on a title, now a paragraph below it.
    TitleNotes,
    /// Raised or lowered letters, now on the line.
    RaisedLetters,
    /// Links: their words are here, their addresses are not.
    Links,
    /// Pictures, drawings and embedded objects. Left out.
    Pictures,
    /// Comments. Left out.
    Comments,
    /// Text that is hidden in the source. Left out.
    HiddenText,
    /// Formulas. Left out.
    Formulas,
    /// Signs of a symbol font, which has no letters. Left out.
    Symbols,
    /// The list of the chapters. Left out, because Stesura makes its own.
    Contents,
    /// Tags of a web page inside Markdown. Left out, their words kept.
    Tags,
}

/// The notices of one manuscript, each with how many times it applies.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notices(BTreeMap<Notice, usize>);

impl Notices {
    pub(super) fn add(&mut self, notice: Notice) {
        *self.0.entry(notice).or_default() += 1;
    }

    /// The notices in the order of [`Notice`]; no count is 0.
    pub fn iter(&self) -> impl Iterator<Item = (Notice, usize)> + '_ {
        self.0.iter().map(|(notice, count)| (*notice, *count))
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
