//! The languages this build has a dictionary for.

/// A language the spelling can be checked in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Language {
    Italian,
    EnglishUnitedStates,
    EnglishUnitedKingdom,
    EnglishCanada,
    EnglishAustralia,
}

impl Language {
    /// Every language of this build.
    pub const ALL: [Self; 5] = [
        Self::Italian,
        Self::EnglishUnitedStates,
        Self::EnglishUnitedKingdom,
        Self::EnglishCanada,
        Self::EnglishAustralia,
    ];

    /// The BCP 47 tag, which is also how the language is stored.
    #[must_use]
    pub fn tag(self) -> &'static str {
        match self {
            Self::Italian => "it-IT",
            Self::EnglishUnitedStates => "en-US",
            Self::EnglishUnitedKingdom => "en-GB",
            Self::EnglishCanada => "en-CA",
            Self::EnglishAustralia => "en-AU",
        }
    }

    /// The language with exactly this [`Language::tag`].
    #[must_use]
    pub fn from_tag(tag: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|language| language.tag() == tag)
    }

    /// The nearest language for a text whose language is `tag`, such as the one
    /// recorded in a book: `it-CH` is Italian. English of a country without a
    /// dictionary of its own is British, and English of no country is that of
    /// the United States. `None` when no dictionary fits.
    #[must_use]
    pub fn for_text(tag: &str) -> Option<Self> {
        if let Some(exact) = Self::from_tag(tag) {
            return Some(exact);
        }
        match tag.split_once('-') {
            None if tag == "en" => Some(Self::EnglishUnitedStates),
            Some(("en", _)) => Some(Self::EnglishUnitedKingdom),
            None if tag == "it" => Some(Self::Italian),
            Some(("it", _)) => Some(Self::Italian),
            _ => None,
        }
    }

    /// The Hunspell affix file and word list.
    pub(super) fn files(self) -> (&'static str, &'static str) {
        macro_rules! dictionary {
            ($name:literal) => {
                (
                    include_str!(concat!("../../dictionaries/", $name, ".aff")),
                    include_str!(concat!("../../dictionaries/", $name, ".dic")),
                )
            };
        }
        match self {
            Self::Italian => dictionary!("it_IT"),
            Self::EnglishUnitedStates => dictionary!("en_US"),
            Self::EnglishUnitedKingdom => dictionary!("en_GB"),
            Self::EnglishCanada => dictionary!("en_CA"),
            Self::EnglishAustralia => dictionary!("en_AU"),
        }
    }

    pub(super) fn is_english(self) -> bool {
        self != Self::Italian
    }
}

#[cfg(test)]
mod tests {
    use super::Language;

    #[test]
    fn every_language_is_found_by_its_own_tag_only() {
        for language in Language::ALL {
            assert_eq!(Language::from_tag(language.tag()), Some(language));
            assert_eq!(Language::for_text(language.tag()), Some(language));
        }
        for tag in ["", "it", "it_IT", "en", "xx-XX"] {
            assert_eq!(Language::from_tag(tag), None, "{tag}");
        }
    }

    #[test]
    fn a_text_takes_the_nearest_dictionary() {
        let nearest = [
            ("it", Some(Language::Italian)),
            ("it-CH", Some(Language::Italian)),
            ("en", Some(Language::EnglishUnitedStates)),
            ("en-IE", Some(Language::EnglishUnitedKingdom)),
            ("fr-FR", None),
            ("ita", None),
            ("", None),
        ];
        for (tag, expected) in nearest {
            assert_eq!(Language::for_text(tag), expected, "{tag}");
        }
    }
}
