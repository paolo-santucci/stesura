//! The title and the author on a cover, in one of seven type layouts.
//!
//! The title is the design: it is broken into lines, every line is set as wide as
//! the cover, and the small words between ("of", "the") are dropped to a whisper.

use unicode_normalization::UnicodeNormalization;

use super::random::Random;
use super::Seed;

/// Width of the space the lettering is in.
pub const TILE_WIDTH: f64 = 104.0;
/// Height of the space the lettering is in.
pub const TILE_HEIGHT: f64 = 156.0;
/// Space the lettering keeps from the edges.
pub const PADDING: f64 = 8.0;
const TEXT_WIDTH: f64 = TILE_WIDTH - PADDING * 2.0;
/// The same inside the frame.
const FRAMED_WIDTH: f64 = 78.0;

const AUTHOR_SIZE: f64 = 7.5;
const LONG_AUTHOR_SIZE: f64 = 6.5;
const SMALLEST_AUTHOR_SIZE: f64 = 4.5;
/// An author of more characters than this is set smaller.
const LONG_AUTHOR: usize = 16;
const AUTHOR_GAP: f64 = 7.0;

/// The faces of the covers. They are bundled with the application (SEC-02).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// Anton.
    Anton,
    /// Oswald, bold.
    Oswald,
    /// Bebas Neue.
    Bebas,
    /// Playfair Display, black.
    Playfair,
    /// Playfair Display, black italic: the small words of the two serif layouts.
    PlayfairItalic,
    /// Abril Fatface.
    Abril,
    /// Cinzel, black.
    Cinzel,
    /// Josefin Sans, bold.
    Josefin,
    /// Josefin Sans, semibold: the author.
    JosefinAuthor,
}

impl Face {
    /// Every face.
    pub const ALL: [Self; 9] = [
        Self::Anton,
        Self::Oswald,
        Self::Bebas,
        Self::Playfair,
        Self::PlayfairItalic,
        Self::Abril,
        Self::Cinzel,
        Self::Josefin,
        Self::JosefinAuthor,
    ];

    /// The name of the font family.
    #[must_use]
    pub fn family(self) -> &'static str {
        match self {
            Self::Anton => "Anton",
            Self::Oswald => "Oswald",
            Self::Bebas => "Bebas Neue",
            Self::Playfair | Self::PlayfairItalic => "Playfair Display",
            Self::Abril => "Abril Fatface",
            Self::Cinzel => "Cinzel",
            Self::Josefin | Self::JosefinAuthor => "Josefin Sans",
        }
    }

    /// The weight, from 100 to 900.
    #[must_use]
    pub fn weight(self) -> i32 {
        match self {
            Self::Anton | Self::Bebas | Self::Abril => 400,
            Self::JosefinAuthor => 600,
            Self::Oswald | Self::Josefin => 700,
            Self::Playfair | Self::PlayfairItalic | Self::Cinzel => 900,
        }
    }

    /// Whether it is the italic of the family.
    #[must_use]
    pub fn is_italic(self) -> bool {
        self == Self::PlayfairItalic
    }
}

/// The seven type layouts (design bible 6.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TypeLayout {
    /// Tall letters from the top, at the left.
    TallFromTop,
    /// Tall letters in the middle.
    TallCentred,
    /// A heavy serif in the middle.
    SerifCentred,
    /// A heavy serif at the foot.
    SerifAtFoot,
    /// Capitals inside a frame.
    FramedCapitals,
    /// The title on a band across the cover.
    TitleOnBand,
    /// A short rule, then the title from the top, at the left.
    RuleAndTitle,
}

/// Where the title stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// From the top, at the left.
    Top,
    /// In the middle.
    Middle,
    /// At the foot.
    Foot,
}

/// What becomes of the small words of a title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmallWords {
    /// On a line of their own, small.
    Small,
    /// The same, in italic.
    Italic,
    /// Like the other words.
    Plain,
}

/// The measures of a type layout.
struct Measures {
    face: Face,
    capitals: bool,
    anchor: Anchor,
    /// Height of a line, in sizes of its text.
    leading: f64,
    largest: f64,
    most_lines: usize,
    small_words: SmallWords,
    spacing: f64,
    small_spacing: f64,
}

impl TypeLayout {
    /// Every layout, in the order a seed chooses from.
    pub const ALL: [Self; 7] = [
        Self::TallFromTop,
        Self::TallCentred,
        Self::SerifCentred,
        Self::SerifAtFoot,
        Self::FramedCapitals,
        Self::TitleOnBand,
        Self::RuleAndTitle,
    ];

    /// Where the title stands.
    #[must_use]
    pub fn anchor(self) -> Anchor {
        self.measures().anchor
    }

    fn measures(self) -> Measures {
        let plain = Measures {
            face: Face::Anton,
            capitals: true,
            anchor: Anchor::Middle,
            leading: 1.0,
            largest: 30.0,
            most_lines: 4,
            small_words: SmallWords::Small,
            spacing: 0.0,
            small_spacing: 2.0,
        };
        match self {
            Self::TallFromTop => Measures {
                anchor: Anchor::Top,
                leading: 0.9,
                largest: 46.0,
                spacing: 0.3,
                ..plain
            },
            Self::TallCentred => Measures {
                face: Face::Bebas,
                leading: 0.88,
                largest: 48.0,
                spacing: 0.5,
                small_spacing: 3.0,
                ..plain
            },
            Self::SerifCentred => Measures {
                face: Face::Playfair,
                capitals: false,
                leading: 0.98,
                largest: 40.0,
                most_lines: 3,
                small_words: SmallWords::Italic,
                ..plain
            },
            Self::SerifAtFoot => Measures {
                face: Face::Abril,
                capitals: false,
                anchor: Anchor::Foot,
                leading: 0.98,
                largest: 40.0,
                most_lines: 3,
                small_words: SmallWords::Italic,
                ..plain
            },
            Self::FramedCapitals => Measures {
                face: Face::Cinzel,
                leading: 1.05,
                spacing: 0.5,
                small_spacing: 2.5,
                ..plain
            },
            Self::TitleOnBand => Measures {
                face: Face::Josefin,
                most_lines: 3,
                small_words: SmallWords::Plain,
                spacing: 0.8,
                ..plain
            },
            Self::RuleAndTitle => Measures {
                face: Face::Oswald,
                anchor: Anchor::Top,
                leading: 0.95,
                largest: 40.0,
                ..plain
            },
        }
    }
}

/// A part of the cover: left, top, right and bottom, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    /// The left edge.
    pub left: f64,
    /// The top edge.
    pub top: f64,
    /// The right edge.
    pub right: f64,
    /// The bottom edge.
    pub bottom: f64,
}

/// The colour of the letters over a part of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink {
    /// White letters, for a dark picture; near-black ones otherwise.
    pub white: bool,
    /// The picture is busy or half light there, so the letters need a veil or a
    /// plate behind them.
    pub needs_veil: bool,
}

impl Ink {
    /// The ink over a part whose brightness has this mean and this spread (its
    /// standard deviation), both from 0 to 1.
    #[must_use]
    pub fn over(mean: f64, spread: f64) -> Self {
        Self {
            white: mean < 0.56,
            needs_veil: (mean - 0.5).abs() < 0.22 || spread > 0.2,
        }
    }
}

/// One line of letters.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The text, in capitals where the layout wants them.
    pub text: String,
    /// The face it is set in.
    pub face: Face,
    /// The size of the text.
    pub size: f64,
    /// Space added after every letter.
    pub spacing: f64,
    /// Where the top of the letters is.
    pub top: f64,
}

/// The lettering of a cover, ready to draw.
#[derive(Clone, Debug)]
pub struct Lettering {
    /// Its type layout.
    pub layout: TypeLayout,
    /// The lines of the title.
    pub title: Vec<Line>,
    /// The ink of the title.
    pub ink: Ink,
    /// The author, when the book has one.
    pub author: Option<Line>,
    /// The ink of the author, and whether it stands on a plate.
    pub author_ink: Ink,
    /// Top and height of the band behind the title.
    pub band: Option<(f64, f64)>,
    /// Top of the short dash between title and author.
    pub dash: Option<f64>,
}

impl Lettering {
    /// Sets `title` and `author` on the cover of `seed`.
    ///
    /// `width_at_100` measures a text in a face at size 100, without added space.
    /// `ink_over` looks at the picture and gives the ink for a part of it.
    #[must_use]
    pub fn set(
        seed: &Seed,
        title: &str,
        author: &str,
        width_at_100: &dyn Fn(&str, Face) -> f64,
        ink_over: &dyn Fn(Region) -> Ink,
    ) -> Self {
        let layout = seed.lettering().pick_layout();
        let measures = layout.measures();
        let mut words = broken_into_lines(title, &measures);
        size_lines(&mut words, layout, &measures, width_at_100);
        let sampled: f64 = words.iter().map(|line| line.size * measures.leading).sum();
        let (title_region, author_region) = regions(measures.anchor, sampled);
        let ink = ink_over(title_region);

        let line_height =
            |line: &Words| line.size * if line.small { 1.4 } else { measures.leading };
        let height: f64 = words.iter().map(line_height).sum();
        let banded = layout == TypeLayout::TitleOnBand;
        let top = match measures.anchor {
            Anchor::Top if layout == TypeLayout::RuleAndTitle => 21.0,
            Anchor::Top => 10.0,
            Anchor::Foot => TILE_HEIGHT - 10.0 - AUTHOR_SIZE - AUTHOR_GAP - height,
            Anchor::Middle if banded => {
                (TILE_HEIGHT - (height + AUTHOR_SIZE + AUTHOR_GAP + 6.0)) / 2.0
            }
            Anchor::Middle => (TILE_HEIGHT - height) / 2.0 - 2.0,
        };
        // Line under line; the text sits in the middle of its line.
        let mut place = top;
        let mut lines = Vec::with_capacity(words.len());
        for line in words {
            let height = line_height(&line);
            lines.push(Line {
                top: place + (height - line.size) / 2.0,
                spacing: if line.small {
                    measures.small_spacing
                } else {
                    measures.spacing
                },
                text: line.text,
                face: line.face,
                size: line.size,
            });
            place += height;
        }
        let dash = banded.then_some(place + 6.0);
        let author_top = match (measures.anchor, dash) {
            (Anchor::Top, _) => TILE_HEIGHT - 9.0 - AUTHOR_SIZE,
            (_, Some(dash)) => dash + 2.0 + AUTHOR_GAP,
            (_, None) => place + AUTHOR_GAP,
        };
        Self {
            layout,
            title: lines,
            ink,
            author: author_line(author, author_top, width_at_100),
            author_ink: if banded { ink } else { ink_over(author_region) },
            band: banded.then_some((top - 9.0, height + 6.0 + AUTHOR_GAP + AUTHOR_SIZE + 17.0)),
            dash,
        }
    }
}

impl Random {
    fn pick_layout(mut self) -> TypeLayout {
        self.pick(&TypeLayout::ALL)
    }
}

/// A line of the title while it is being set.
struct Words {
    text: String,
    small: bool,
    face: Face,
    size: f64,
}

/// Breaks the title into at most the lines of the layout. A short title has a word on
/// each line; a long one is balanced by its characters, with a small word kept beside
/// the word after it.
fn broken_into_lines(title: &str, measures: &Measures) -> Vec<Words> {
    let line = |text: String, small: bool| Words {
        text: if measures.capitals {
            text.to_uppercase()
        } else {
            text
        },
        small,
        face: if small && measures.small_words == SmallWords::Italic {
            Face::PlayfairItalic
        } else {
            measures.face
        },
        size: 0.0,
    };
    let words: Vec<&str> = title.split_whitespace().collect();
    let sets_apart = measures.small_words != SmallWords::Plain;
    if words.len() <= measures.most_lines {
        // A small word that opens a title of two words ("The Road") stays big.
        let keeps_big = |index: usize| words.len() == 1 || (words.len() == 2 && index == 0);
        return words
            .iter()
            .enumerate()
            .map(|(index, word)| {
                let small = sets_apart && !keeps_big(index) && is_small_word(word);
                line((*word).to_owned(), small)
            })
            .collect();
    }
    let mut groups: Vec<String> = Vec::new();
    let mut opens_group = true;
    // A small word waits for the word after it.
    for word in &words {
        match groups.last_mut() {
            Some(group) if !opens_group => {
                group.push(' ');
                group.push_str(word);
                opens_group = true;
            }
            _ => {
                groups.push((*word).to_owned());
                opens_group = !(sets_apart && is_small_word(word));
            }
        }
    }
    let total = groups.join(" ").chars().count();
    let target = total.div_ceil(measures.most_lines);
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    // Groups fill a line until it passes its share of the characters.
    for group in groups {
        if current.is_empty() {
            current = group;
            continue;
        }
        let length = current.chars().count() + 1 + group.chars().count();
        if length > target && lines.len() < measures.most_lines - 1 {
            lines.push(std::mem::replace(&mut current, group));
        } else {
            current = format!("{current} {group}");
        }
    }
    lines.push(current);
    lines.into_iter().map(|text| line(text, false)).collect()
}

/// Sizes every line to the width of the cover, then the block to its height.
fn size_lines(
    lines: &mut [Words],
    layout: TypeLayout,
    measures: &Measures,
    width_at_100: &dyn Fn(&str, Face) -> f64,
) {
    let width = if layout == TypeLayout::FramedCapitals {
        FRAMED_WIDTH
    } else {
        TEXT_WIDTH
    };
    let mut biggest: f64 = 0.0;
    for line in lines.iter_mut() {
        let natural = width_at_100(&line.text, line.face).max(1.0);
        line.size = (width / natural * 100.0).min(measures.largest);
        if !line.small {
            biggest = biggest.max(line.size);
        }
    }
    for line in lines.iter_mut().filter(|line| line.small) {
        line.size = line.size.min((biggest * 0.34).max(8.0));
    }
    let room = TILE_HEIGHT
        * if measures.anchor == Anchor::Middle {
            0.62
        } else {
            0.66
        };
    let height: f64 = lines.iter().map(|line| line.size * measures.leading).sum();
    if height > room {
        for line in lines {
            line.size = (line.size * room / height).max(7.0);
        }
    }
}

/// The parts of the cover under a title of this height and under its author.
fn regions(anchor: Anchor, title_height: f64) -> (Region, Region) {
    let height = title_height / TILE_HEIGHT;
    let author_height = 14.0 / TILE_HEIGHT;
    let top = match anchor {
        Anchor::Top => 10.0 / TILE_HEIGHT,
        Anchor::Foot => 1.0 - author_height - 0.06 - height,
        Anchor::Middle => 0.5 - height / 2.0 - 0.02,
    };
    let author_top = match anchor {
        Anchor::Top => 1.0 - author_height - 0.05,
        Anchor::Foot | Anchor::Middle => (1.0 - author_height).min(top + height + 0.03),
    };
    let region = |top: f64, height: f64| Region {
        left: PADDING / TILE_WIDTH,
        top: top.max(0.0),
        right: 1.0 - PADDING / TILE_WIDTH,
        bottom: (top + height).min(1.0),
    };
    (region(top, height), region(author_top, author_height))
}

/// The author in capitals; a long name is set smaller, down to a limit.
fn author_line(author: &str, top: f64, width_at_100: &dyn Fn(&str, Face) -> f64) -> Option<Line> {
    let text = author.trim().to_uppercase();
    if text.is_empty() {
        return None;
    }
    let length = text.chars().count();
    let (size, spacing) = if length > LONG_AUTHOR {
        (LONG_AUTHOR_SIZE, 0.8)
    } else {
        (AUTHOR_SIZE, 1.6)
    };
    let face = Face::JosefinAuthor;
    #[allow(clippy::cast_precision_loss)]
    let width = width_at_100(&text, face) * size / 100.0 + spacing * length as f64;
    let size = if width > TEXT_WIDTH {
        (size * TEXT_WIDTH / width).max(SMALLEST_AUTHOR_SIZE)
    } else {
        size
    };
    Some(Line {
        text,
        face,
        size,
        spacing,
        top,
    })
}

/// Whether `word` is one of the small words of a title, in any language of NEO.
fn is_small_word(word: &str) -> bool {
    let key: String = word
        .nfd()
        .filter(|letter| letter.is_alphabetic())
        .flat_map(char::to_lowercase)
        .collect();
    SMALL_WORDS.contains(&key.as_str())
}

/// Lower case, without accents.
const SMALL_WORDS: &[&str] = &[
    // English
    "the",
    "of",
    "a",
    "an",
    "and",
    "in",
    "on",
    "to",
    "for",
    "at",
    "by",
    "from",
    "or",
    "with",
    "is",
    "are",
    "my",
    "your",
    "our",
    "his",
    "her",
    "its",
    // Italian
    "il",
    "lo",
    "i",
    "gli",
    "di",
    "della",
    "dei",
    "nel",
    "nella",
    "per",
    "e",
    "con",
    "da",
    "la",
    "le",
    "un",
    "una",
    "del",
    "al",
    // French
    "les",
    "une",
    "des",
    "du",
    "de",
    "et",
    "en",
    "au",
    "aux",
    "sur",
    "pour",
    "par",
    "dans",
    "ou",
    "avec",
    "mon",
    "ma",
    "mes",
    "ton",
    "ta",
    "tes",
    "son",
    "sa",
    "ses",
    // Spanish and Portuguese
    "el",
    "los",
    "las",
    "y",
    "por",
    "sin",
    "mi",
    "tu",
    "su",
    "o",
    "os",
    "as",
    "do",
    "dos",
    "das",
    "em",
    "um",
    "uma",
    "no",
    "na",
    // German and Dutch
    "der",
    "die",
    "und",
    "von",
    "im",
    "ein",
    "eine",
    "dem",
    "den",
    "mit",
    "zum",
    "zur",
    "het",
    "een",
    "van",
    "op",
    "met",
    // Polish, Romanian and Hungarian
    "w",
    "z",
    "ze",
    "we",
    "si",
    "din",
    "cu",
    "pe",
    "pentru",
    "ale",
    "sau",
    "spre",
    "sub",
    "intre",
    "fara",
    "az",
    "egy",
    "es",
    "meg",
    "vagy",
    // Greek
    "ο",
    "η",
    "το",
    "οι",
    "τα",
    "του",
    "τησ",
    "της",
    "των",
    "ενας",
    "ενα",
    "μια",
    "και",
    "κι",
    "σε",
    "στο",
    "στη",
    "στην",
    "στον",
    "στους",
    "στις",
    "με",
    "για",
    "απο",
    "προς",
    "ως",
    "που",
    // Russian and Ukrainian
    "и",
    "а",
    "но",
    "или",
    "в",
    "во",
    "на",
    "о",
    "об",
    "с",
    "со",
    "к",
    "по",
    "из",
    "за",
    "от",
    "до",
    "для",
    "без",
    "под",
    "над",
    "про",
    "у",
    "мои",
    "моя",
    "мое",
    "его",
    "ее",
    "их",
    "і",
    "та",
    "але",
    "або",
    "чи",
    "із",
    "зі",
    "від",
    "міи",
    "моє",
    "мої",
    "її",
    "їх",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every letter as wide as half its size.
    fn half_wide(text: &str, _face: Face) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let letters = text.chars().count() as f64;
        letters * 50.0
    }

    fn lettering(layout: TypeLayout, title: &str, author: &str) -> Lettering {
        let seed = (0..)
            .map(|number| Seed::from_text(&format!("q{number}")))
            .find(|seed| seed.lettering().pick_layout() == layout)
            .unwrap();
        let ink = |_| Ink::over(0.1, 0.0);
        Lettering::set(&seed, title, author, &half_wide, &ink)
    }

    fn texts(lettering: &Lettering) -> Vec<&str> {
        lettering.title.iter().map(|line| &*line.text).collect()
    }

    #[test]
    fn a_seed_has_the_layout_it_has_in_neo() {
        // The books of mockup 18.
        let expected = [
            ("The Lighthouse Keeper249", TypeLayout::FramedCapitals),
            ("Salt Roads83", TypeLayout::RuleAndTitle),
            ("The Glass Cartographer105", TypeLayout::TallFromTop),
            ("Short Stories 2025192", TypeLayout::TitleOnBand),
            ("Notes on Tides122", TypeLayout::SerifCentred),
            ("Winter Orchard204", TypeLayout::SerifAtFoot),
            ("A Map of Small Hours133", TypeLayout::TallCentred),
        ];
        for (seed, layout) in expected {
            let chosen = Seed::from_text(seed).lettering().pick_layout();
            assert_eq!(chosen, layout, "{seed}");
        }
    }

    #[test]
    fn a_small_word_has_a_small_line_of_its_own() {
        let set = lettering(TypeLayout::SerifCentred, "Notes on Tides", "");
        assert_eq!(texts(&set), ["Notes", "on", "Tides"]);
        assert_eq!(set.title[1].face, Face::PlayfairItalic);
        assert!(set.title[1].size < set.title[0].size / 2.0);
    }

    #[test]
    fn a_small_word_that_opens_a_title_of_two_words_stays_big() {
        let set = lettering(TypeLayout::TallCentred, "La strada", "");
        assert_eq!(texts(&set), ["LA", "STRADA"]);
        assert!(set.title[0].size > 20.0);
    }

    #[test]
    fn a_long_title_is_balanced_and_keeps_small_words_with_the_next() {
        let set = lettering(TypeLayout::TallCentred, "A Map of Small Hours", "");
        assert_eq!(texts(&set), ["A MAP", "OF SMALL", "HOURS"]);
        let long = "Se una notte d’inverno un viaggiatore entra in una libreria";
        for layout in TypeLayout::ALL {
            let set = lettering(layout, long, "");
            assert!(set.title.len() <= layout.measures().most_lines);
            assert_eq!(
                texts(&set).join(" ").to_lowercase(),
                long.to_lowercase(),
                "{layout:?}"
            );
        }
    }

    #[test]
    fn the_title_stays_on_the_cover_and_above_its_author() {
        let titles = ["X", "The Quiet Harbour", "Precipitevolissimevolmente"];
        for layout in TypeLayout::ALL {
            for title in titles {
                let set = lettering(layout, title, "E. Marini");
                let last = set.title.last().unwrap();
                let author = set.author.unwrap();
                assert!(set.title[0].top >= 0.0, "{layout:?} {title}");
                assert!(
                    last.top + last.size <= author.top + 4.0,
                    "{layout:?} {title}"
                );
                assert!(
                    author.top + author.size <= TILE_HEIGHT,
                    "{layout:?} {title}"
                );
                for line in &set.title {
                    let width = half_wide(&line.text, line.face) * line.size / 100.0;
                    assert!(width <= TEXT_WIDTH + 0.01, "{layout:?} {title}");
                }
            }
        }
    }

    #[test]
    fn a_book_without_author_or_title_has_no_such_line() {
        let set = lettering(TypeLayout::TallFromTop, "  ", " ");
        assert!(set.title.is_empty());
        assert!(set.author.is_none());
    }

    #[test]
    fn a_long_author_is_set_smaller() {
        let short = lettering(TypeLayout::TallFromTop, "X", "E. Marini");
        let long = lettering(
            TypeLayout::TallFromTop,
            "X",
            "Maria Antonietta Berlinghieri",
        );
        assert!(long.author.unwrap().size < short.author.unwrap().size);
    }

    #[test]
    fn ink_is_white_on_a_dark_picture_and_veiled_on_a_busy_one() {
        assert_eq!(
            Ink::over(0.1, 0.05),
            Ink {
                white: true,
                needs_veil: false
            }
        );
        assert!(!Ink::over(0.9, 0.05).white);
        assert!(Ink::over(0.5, 0.0).needs_veil);
        assert!(Ink::over(0.1, 0.3).needs_veil);
    }
}
