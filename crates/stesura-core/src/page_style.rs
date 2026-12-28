//! How the text of a book is set: the body font, the initial that opens a chapter
//! and the announcement of each chapter.
//!
//! These belong to the library, not to the computer: the page on the screen, the
//! preview and the PDF read the same choice, so they show the same book.

use crate::page_format::PageFormat;

/// The font of the body text. Stesura carries the files of each, so a book looks
/// the same on every computer (design bible 4.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BodyFont {
    #[default]
    Gelasio,
    TexGyrePagella,
    LibreBaskerville,
    SourceSerif,
    Jost,
    /// iA Writer Quattro, under the name its licence asks of a changed copy: see
    /// `data/fonts/README.md`.
    Quattro,
}

impl BodyFont {
    /// Every font, in the order the author sees them.
    pub const ALL: [Self; 6] = [
        Self::Gelasio,
        Self::TexGyrePagella,
        Self::LibreBaskerville,
        Self::SourceSerif,
        Self::Jost,
        Self::Quattro,
    ];

    /// The name of the font in a settings file. It never changes.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Gelasio => "gelasio",
            Self::TexGyrePagella => "tex-gyre-pagella",
            Self::LibreBaskerville => "libre-baskerville",
            Self::SourceSerif => "source-serif",
            Self::Jost => "jost",
            Self::Quattro => "quattro",
        }
    }

    /// The font with this [`BodyFont::id`]; `None` for one this build does not have.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|font| font.id() == id)
    }

    /// The name the author reads. A proper name, the same in every language.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Gelasio => "Gelasio",
            Self::TexGyrePagella => "TeX Gyre Pagella",
            Self::LibreBaskerville => "Libre Baskerville",
            Self::SourceSerif => "Source Serif",
            Self::Jost => "Jost",
            Self::Quattro => "Quattro",
        }
    }

    /// The family name inside the font files, for the screen and for Typst.
    #[must_use]
    pub fn family(self) -> &'static str {
        match self {
            Self::Gelasio => "Gelasio",
            Self::TexGyrePagella => "TeX Gyre Pagella",
            Self::LibreBaskerville => "Libre Baskerville",
            Self::SourceSerif => "Source Serif 4",
            Self::Jost => "Jost*",
            Self::Quattro => "Stesura Quattro",
        }
    }
}

/// The initial that opens the first paragraph of each chapter (EDT-06).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DropCap {
    /// No initial: the paragraph opens like the others.
    Off,
    #[default]
    Literary,
    Fantasy,
    SciFi,
}

impl DropCap {
    /// Lines of text beside the initial (design bible 4.3).
    pub const LINES: usize = 3;

    /// Every choice, in the order the author sees them.
    pub const ALL: [Self; 4] = [Self::Literary, Self::Fantasy, Self::SciFi, Self::Off];

    /// The name of the choice in a settings file. It never changes.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Literary => "literary",
            Self::Fantasy => "fantasy",
            Self::SciFi => "sci-fi",
        }
    }

    /// The choice with this [`DropCap::id`]; `None` for one this build does not have.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|cap| cap.id() == id)
    }

    /// The family of the initial, among the font files of Stesura; `None` when
    /// there is no initial.
    #[must_use]
    pub fn family(self) -> Option<&'static str> {
        match self {
            Self::Off => None,
            Self::Literary => Some("Libre Bodoni"),
            Self::Fantasy => Some("TeX Gyre Chorus"),
            Self::SciFi => Some("Jost*"),
        }
    }

    /// How far `letter` draws past its own width, in em of the initial: the text
    /// beside it starts after that. The capitals of TeX Gyre Chorus end in a
    /// flourish; those of the other fonts stay inside, or nearly.
    #[must_use]
    pub fn overhang(self, letter: &str) -> f64 {
        if self != Self::Fantasy {
            return 0.0;
        }
        // The right edge of the outline less the advance, from the font file.
        match letter.chars().last() {
            Some('H' | 'N' | 'Q' | 'R' | 'T' | 'Y') => 0.22,
            Some('F' | 'K' | 'M' | 'V' | 'W') => 0.17,
            _ => 0.09,
        }
    }
}

/// The opening of a paragraph that becomes its initial, as `(before, initial)`:
/// the quotation marks and brackets that stand before the first letter, and the
/// letter or digit with the marks combined with it. Both are the start of `text`.
///
/// `None` when the paragraph opens with anything else, such as the dash of a line
/// of dialogue: a large initial after it would leave the dash alone.
#[must_use]
pub fn initial(text: &str) -> Option<(&str, &str)> {
    let opening = |c: char| {
        matches!(
            c,
            '"' | '\'' | '«' | '‹' | '“' | '‘' | '„' | '‚' | '(' | '[' | '¿' | '¡'
        )
    };
    let start = text.find(|c| !opening(c))?;
    let mut rest = text[start..].char_indices();
    let (_, letter) = rest.next().filter(|(_, c)| c.is_alphanumeric())?;
    let end = rest
        .find(|(_, c)| !('\u{0300}'..='\u{036F}').contains(c))
        .map_or(text.len(), |(at, _)| start + at);
    debug_assert!(end >= start + letter.len_utf8());
    Some((&text[..start], &text[start..end]))
}

/// How a chapter is announced on the page (TIT-04, OPT-02).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeadingStyle {
    /// The number of the chapter, and its title under it.
    #[default]
    NumberAndTitle,
    /// The title alone; a chapter without a title keeps its number.
    TitleOnly,
}

/// The settings of the page a library keeps in `page.toml`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageSettings {
    pub format: PageFormat,
    pub body_font: BodyFont,
    pub drop_cap: DropCap,
    /// The headings of the preview and of the PDF.
    pub headings: HeadingStyle,
    /// The pages of the screenplays.
    pub script: ScriptStyle,
}

/// How the screenplays of a library are set (SCR-03, SCR-04).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptStyle {
    /// The headings of the scenes are underlined, and bold as always.
    pub underlines_headings: bool,
    /// `(CONT'D)` follows the name of who spoke last in the scene. It is on the page
    /// and in the PDF, never in the text.
    pub marks_continued: bool,
}

impl Default for ScriptStyle {
    fn default() -> Self {
        Self {
            underlines_headings: false,
            marks_continued: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{initial, BodyFont, DropCap};

    #[test]
    fn every_font_and_every_initial_is_found_by_its_id() {
        for font in BodyFont::ALL {
            assert_eq!(BodyFont::from_id(font.id()), Some(font));
        }
        for cap in DropCap::ALL {
            assert_eq!(DropCap::from_id(cap.id()), Some(cap));
        }
        assert_eq!(BodyFont::from_id("comic"), None);
        assert_eq!(DropCap::from_id("comic"), None);
        assert_eq!(BodyFont::default(), BodyFont::Gelasio);
        assert_eq!(DropCap::default(), DropCap::Literary);
    }

    #[test]
    fn only_the_letters_with_a_flourish_push_the_text_away() {
        assert_eq!(DropCap::Literary.overhang("T"), 0.0);
        assert!(DropCap::Fantasy.overhang("«T") > DropCap::Fantasy.overhang("A"));
    }

    #[test]
    fn the_initial_takes_the_marks_that_open_the_paragraph() {
        assert_eq!(initial("Tutto tace."), Some(("", "T")));
        assert_eq!(initial("«È tardi»"), Some(("«", "È")));
        assert_eq!(initial("“‘Tis"), Some(("“‘", "T")));
        assert_eq!(initial("e\u{0301} qui"), Some(("", "e\u{0301}")));
        assert_eq!(initial("7"), Some(("", "7")));
    }

    #[test]
    fn a_paragraph_that_opens_with_something_else_has_no_initial() {
        for text in [
            "",
            "— Vieni?",
            "– No.",
            "«",
            " spazio",
            "…e poi",
            "\u{FFFC}a",
            "🌱",
        ] {
            assert_eq!(initial(text), None, "{text:?}");
        }
    }
}
