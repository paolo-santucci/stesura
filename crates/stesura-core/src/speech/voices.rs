//! The voices of the computer, and the one that reads a book.

/// A voice as Speech Dispatcher names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voice {
    /// The program that has the voice, such as `espeak-ng`.
    pub module: String,
    /// The name of the voice inside that program.
    pub name: String,
    /// The tag of its language, such as `it` or `en-GB`.
    pub language: String,
}

/// How fast a voice reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Speed {
    Slower,
    #[default]
    Normal,
    Faster,
    Fastest,
}

impl Speed {
    /// Every speed, in the order the author sees them.
    pub const ALL: [Self; 4] = [Self::Slower, Self::Normal, Self::Faster, Self::Fastest];

    /// The name of the speed in a settings file. It never changes.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Slower => "slower",
            Self::Normal => "normal",
            Self::Faster => "faster",
            Self::Fastest => "fastest",
        }
    }

    /// The speed with this [`Speed::id`]; `None` for one this build does not have.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|speed| speed.id() == id)
    }

    /// The rate of the service, from -100 to 100.
    pub(super) fn rate(self) -> i8 {
        match self {
            Self::Slower => -25,
            Self::Normal => 0,
            Self::Faster => 25,
            Self::Fastest => 50,
        }
    }
}

/// The language of a tag without its country, in lower case. Norwegian has one tag of
/// its own and one for each of its written forms: they are read by the same voices.
fn primary(tag: &str) -> String {
    let language = tag.split(['-', '_']).next().unwrap_or_default();
    match language.to_lowercase().as_str() {
        "no" | "nn" => "nb".to_owned(),
        language => language.to_owned(),
    }
}

/// The voice that reads a book in `language`: the one the author `preferred` where it
/// speaks that language, or else the first of the country of the book, or else the first
/// of the language. `None` when the computer has no voice for it.
#[must_use]
pub fn voice_for<'a>(
    voices: &'a [Voice],
    language: &str,
    preferred: Option<&Voice>,
) -> Option<&'a Voice> {
    let mut speaking = voices
        .iter()
        .filter(|voice| primary(&voice.language) == primary(language));
    let chosen = speaking
        .clone()
        .find(|voice| preferred.is_some_and(|own| own == *voice));
    chosen
        .or_else(|| {
            speaking
                .clone()
                .find(|voice| voice.language.eq_ignore_ascii_case(language))
        })
        .or_else(|| speaking.next())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(name: &str, language: &str) -> Voice {
        Voice {
            module: "espeak-ng".to_owned(),
            name: name.to_owned(),
            language: language.to_owned(),
        }
    }

    #[test]
    fn a_book_is_read_in_its_own_language() {
        let voices = [
            voice("Adam", "en-US"),
            voice("Giulia", "it"),
            voice("Luca", "it"),
            voice("Brian", "en-GB"),
            voice("Kari", "nb"),
        ];
        let name = |language, preferred: Option<&Voice>| {
            voice_for(&voices, language, preferred).map(|voice| voice.name.as_str())
        };
        assert_eq!(name("it-IT", None), Some("Giulia"));
        assert_eq!(name("it-IT", Some(&voices[2])), Some("Luca"));
        assert_eq!(name("en-GB", None), Some("Brian"));
        assert_eq!(name("en-AU", None), Some("Adam"));
        assert_eq!(name("no", None), Some("Kari"));
        // The choice of the author is for another language, or gone from the computer.
        assert_eq!(name("en-GB", Some(&voices[1])), Some("Brian"));
        assert_eq!(name("it", Some(&voice("Gone", "it"))), Some("Giulia"));
        assert_eq!(name("fr-FR", None), None);
    }

    #[test]
    fn every_speed_is_found_by_its_id_and_the_rates_grow() {
        for speed in Speed::ALL {
            assert_eq!(Speed::from_id(speed.id()), Some(speed));
        }
        assert!(Speed::ALL
            .windows(2)
            .all(|pair| pair[0].rate() < pair[1].rate()));
        assert_eq!((Speed::default().rate(), Speed::from_id("warp")), (0, None));
    }
}
