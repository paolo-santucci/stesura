//! The styles of a Word document: what a paragraph or a run has without saying it.

use super::super::source::Align;
use super::super::ImportError;
use super::xml::{for_each_child, Element};
use crate::document::model::Mark;
use std::collections::HashMap;
use std::io::BufRead;

/// Styles based on each other; the chain can be a ring in a damaged file.
const LONGEST_CHAIN: usize = 32;

/// The properties of letters that Stesura has too, or has to know. `None` is not said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Letters {
    pub(super) strong: Option<bool>,
    pub(super) emphasis: Option<bool>,
    pub(super) underline: Option<bool>,
    pub(super) strike: Option<bool>,
    pub(super) hidden: Option<bool>,
}

/// Whether a property that is on or off is on; `None` when it is not there.
fn switch(properties: &Element, name: &str) -> Option<bool> {
    let property = properties.child(name)?;
    Some(!matches!(property.val(), Some("0" | "false" | "off")))
}

impl Letters {
    /// Reads `rPr`.
    pub(super) fn of(properties: Option<&Element>) -> Self {
        let Some(properties) = properties else {
            return Self::default();
        };
        let underline = properties.child("u");
        let strikes = [switch(properties, "strike"), switch(properties, "dstrike")];
        Self {
            strong: switch(properties, "b"),
            emphasis: switch(properties, "i"),
            underline: underline.map(|line| !matches!(line.val(), None | Some("none"))),
            strike: strikes.into_iter().flatten().reduce(|a, b| a || b),
            hidden: switch(properties, "vanish"),
        }
    }

    /// These over `below`: what is not said here is said there.
    fn over(self, below: Self) -> Self {
        Self {
            strong: self.strong.or(below.strong),
            emphasis: self.emphasis.or(below.emphasis),
            underline: self.underline.or(below.underline),
            strike: self.strike.or(below.strike),
            hidden: self.hidden.or(below.hidden),
        }
    }

    /// What a run shows that says `self`, in a character style and a paragraph style.
    /// Bold and italic of the two styles cancel each other, so that a stressed word
    /// stands out in a paragraph that is italic as a whole.
    pub(super) fn shown(self, character: Self, paragraph: Self) -> Self {
        let cancelled = |a: Option<bool>, b: Option<bool>| match (a, b) {
            (Some(a), Some(b)) => Some(a != b),
            (a, b) => a.or(b),
        };
        let styles = Self {
            strong: cancelled(character.strong, paragraph.strong),
            emphasis: cancelled(character.emphasis, paragraph.emphasis),
            strike: cancelled(character.strike, paragraph.strike),
            ..character.over(paragraph)
        };
        self.over(styles)
    }

    pub(super) fn marks(self) -> Vec<Mark> {
        [
            (self.strong, Mark::Strong),
            (self.emphasis, Mark::Emphasis),
            (self.underline, Mark::Underline),
            (self.strike, Mark::Strike),
        ]
        .into_iter()
        .filter_map(|(on, mark)| (on == Some(true)).then_some(mark))
        .collect()
    }
}

/// The properties of a paragraph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Setting {
    /// The level of a heading, from 1; 0 for a paragraph that says it is none.
    pub(super) level: Option<u8>,
    /// `Some(None)` is the alignment of the book.
    pub(super) align: Option<Option<Align>>,
    pub(super) starts_page: Option<bool>,
    /// Whether a line is drawn around it, or on one side.
    pub(super) has_border: Option<bool>,
}

impl Setting {
    /// Reads `pPr`.
    pub(super) fn of(properties: Option<&Element>) -> Self {
        let Some(properties) = properties else {
            return Self::default();
        };
        let level = properties.child("outlineLvl").and_then(Element::val);
        // Word counts from 0, and 9 is the text.
        let level = level
            .and_then(|level| level.parse::<u8>().ok())
            .map(|level| if level < 9 { level + 1 } else { 0 });
        let align = properties.child("jc").and_then(Element::val);
        Self {
            level,
            align: align.map(|align| match align {
                "center" => Some(Align::Center),
                "right" | "end" => Some(Align::Right),
                _ => None,
            }),
            starts_page: switch(properties, "pageBreakBefore"),
            has_border: properties.child("pBdr").map(|borders| {
                let is_drawn = |side: &Element| !matches!(side.val(), None | Some("none" | "nil"));
                borders.elements().any(is_drawn)
            }),
        }
    }

    pub(super) fn over(self, below: Self) -> Self {
        Self {
            level: self.level.or(below.level),
            align: self.align.or(below.align),
            starts_page: self.starts_page.or(below.starts_page),
            has_border: self.has_border.or(below.has_border),
        }
    }
}

/// What a style is for, when its name says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Purpose {
    Title,
    /// A line of a list of contents, or its heading.
    Contents,
    Verse,
    Flush,
}

fn purpose(name: &str) -> Option<Purpose> {
    let name = name.to_lowercase();
    let is_line_of_contents =
        |rest: &str| rest.trim_start().bytes().all(|byte| byte.is_ascii_digit());
    match name.as_str() {
        "title" => Some(Purpose::Title),
        "toc heading" | "contents heading" => Some(Purpose::Contents),
        "verse" | "poem" | "poetry" | "poesia" | "versi" => Some(Purpose::Verse),
        "flush" => Some(Purpose::Flush),
        name => name
            .strip_prefix("toc")
            .or_else(|| name.strip_prefix("contents"))
            .is_some_and(|rest| !rest.is_empty() && is_line_of_contents(rest))
            .then_some(Purpose::Contents),
    }
}

/// The level in the name of a heading style. The names are English in every language of
/// Word. "Front Heading" is the one an export gives the pages before the story, which
/// Word is not to list in its contents.
fn heading_level(name: &str) -> Option<u8> {
    let name = name.to_lowercase();
    if name == "front heading" {
        return Some(1);
    }
    let level = name.strip_prefix("heading")?.trim_start().parse().ok()?;
    (1..=9).contains(&level).then_some(level)
}

#[derive(Clone, Debug, Default)]
struct Style {
    base: Option<String>,
    name: String,
    letters: Letters,
    setting: Setting,
    numbering: Option<Element>,
}

/// A paragraph style with everything it takes from those it is based on.
#[derive(Clone, Debug, Default)]
pub(super) struct ParagraphStyle {
    pub(super) purpose: Option<Purpose>,
    pub(super) letters: Letters,
    pub(super) setting: Setting,
    /// The `numPr` of a style that makes lists.
    pub(super) numbering: Option<Element>,
}

#[derive(Debug, Default)]
pub(super) struct Styles {
    styles: HashMap<String, Style>,
    /// The style of a paragraph that names none.
    usual: Option<String>,
}

impl Styles {
    pub(super) fn read(part: impl BufRead) -> Result<Self, ImportError> {
        let mut read = Self::default();
        for_each_child(part, None, |element| {
            let Some(id) = element
                .attribute("styleId")
                .filter(|_| element.name == "style")
            else {
                return Ok(());
            };
            let is_usual = matches!(element.attribute("default"), Some("1" | "true" | "on"));
            if is_usual && element.attribute("type") == Some("paragraph") {
                read.usual = Some(id.to_owned());
            }
            let of = |name| {
                element
                    .child(name)
                    .and_then(Element::val)
                    .map(str::to_owned)
            };
            let name = of("name").unwrap_or_default();
            let properties = element.child("pPr");
            let mut setting = Setting::of(properties);
            setting.level = setting.level.or_else(|| heading_level(&name));
            let style = Style {
                base: of("basedOn"),
                letters: Letters::of(element.child("rPr")),
                setting,
                numbering: properties.and_then(|p| p.child("numPr")).cloned(),
                name,
            };
            read.styles.insert(id.to_owned(), style);
            Ok(())
        })?;
        Ok(read)
    }

    /// The style `id` and those it is based on, the nearest first.
    fn chain<'a>(&'a self, id: Option<&'a str>) -> impl Iterator<Item = &'a Style> {
        let next = |style: &&'a Style| self.styles.get(style.base.as_deref()?);
        let first = id.and_then(|id| self.styles.get(id));
        std::iter::successors(first, next).take(LONGEST_CHAIN)
    }

    /// The paragraph style `id`, or the usual one.
    pub(super) fn paragraph(&self, id: Option<&str>) -> ParagraphStyle {
        let id = id.filter(|id| self.styles.contains_key(*id));
        let mut whole = ParagraphStyle::default();
        for style in self.chain(id.or(self.usual.as_deref())) {
            whole.purpose = whole.purpose.or_else(|| purpose(&style.name));
            whole.letters = whole.letters.over(style.letters);
            whole.setting = whole.setting.over(style.setting);
            whole.numbering = whole.numbering.or_else(|| style.numbering.clone());
        }
        whole
    }

    /// The letters of the character style `id`.
    pub(super) fn character(&self, id: Option<&str>) -> Letters {
        self.chain(id).fold(Letters::default(), |letters, style| {
            letters.over(style.letters)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PART: &str = r#"<styles>
        <docDefaults/>
        <style type="paragraph" default="1" styleId="Normale"><name val="Normal"/><pPr><jc val="both"/></pPr></style>
        <style type="paragraph" styleId="Titolo1"><name val="heading 1"/><basedOn val="Normale"/><pPr><pageBreakBefore/></pPr><rPr><b/></rPr></style>
        <style type="paragraph" styleId="Mio"><name val="Capitoli miei"/><basedOn val="Titolo1"/><rPr><b val="0"/><i/></rPr></style>
        <style type="paragraph" styleId="Livello"><name val="x"/><pPr><outlineLvl val="1"/><jc val="end"/></pPr></style>
        <style type="paragraph" styleId="Sommario1"><name val="toc 1"/></style>
        <style type="character" styleId="Enfasi"><name val="Emphasis"/><rPr><i/></rPr></style>
        <style type="paragraph" styleId="A"><name val="a"/><basedOn val="B"/></style>
        <style type="paragraph" styleId="B"><name val="b"/><basedOn val="A"/></style>
    </styles>"#;

    #[test]
    fn a_style_takes_what_it_does_not_say_from_the_one_below() {
        let styles = Styles::read(PART.as_bytes()).unwrap();
        let own = styles.paragraph(Some("Mio"));
        assert_eq!(own.setting.level, Some(1));
        assert_eq!(own.setting.starts_page, Some(true));
        assert_eq!(own.setting.align, Some(None));
        assert_eq!(
            (own.letters.strong, own.letters.emphasis),
            (Some(false), Some(true))
        );
        let level = styles.paragraph(Some("Livello")).setting;
        assert_eq!(
            (level.level, level.align),
            (Some(2), Some(Some(Align::Right)))
        );
        assert_eq!(
            styles.paragraph(Some("Sommario1")).purpose,
            Some(Purpose::Contents)
        );
        assert_eq!(styles.paragraph(None).setting.align, Some(None));
        assert_eq!(styles.paragraph(Some("missing")).setting.align, Some(None));
        assert_eq!(styles.paragraph(Some("A")).setting, Setting::default());
    }

    #[test]
    fn a_stressed_word_stands_out_in_an_italic_paragraph() {
        let styles = Styles::read(PART.as_bytes()).unwrap();
        let italic = styles.paragraph(Some("Mio")).letters;
        let stressed = styles.character(Some("Enfasi"));
        let said = Letters::default();
        assert_eq!(
            said.shown(stressed, Letters::default()).marks(),
            [Mark::Emphasis]
        );
        assert_eq!(
            said.shown(Letters::default(), italic).marks(),
            [Mark::Emphasis]
        );
        assert_eq!(said.shown(stressed, italic).marks(), []);
        let direct = Letters {
            emphasis: Some(true),
            ..said
        };
        assert_eq!(direct.shown(stressed, italic).marks(), [Mark::Emphasis]);
    }

    #[test]
    fn names_of_styles() {
        assert_eq!(heading_level("Heading 2"), Some(2));
        assert_eq!(heading_level("heading 10"), None);
        assert_eq!(heading_level("Heading"), None);
        assert_eq!(heading_level("Front Heading"), Some(1));
        assert_eq!(purpose("TOC 3"), Some(Purpose::Contents));
        assert_eq!(purpose("Contents 1"), Some(Purpose::Contents));
        assert_eq!(purpose("Tock"), None);
        assert_eq!(purpose("contents"), None);
    }
}
