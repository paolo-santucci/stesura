//! The names of the languages a voice can speak, for the author to read.
//!
//! The languages a dictionary is there for have theirs in the General page of
//! Preferences, with their countries. A voice can speak any language, so this has the
//! common ones, and none for another: the caller then shows what the system says.

use gettextrs::gettext;

/// The tag of a language without its country, its name in English and the name shown.
type Known = (&'static str, &'static str, fn() -> String);

const NAMES: &[Known] = &[
    ("ar", "Arabic", || gettext("Arabic")),
    ("bg", "Bulgarian", || gettext("Bulgarian")),
    ("ca", "Catalan", || gettext("Catalan")),
    ("cs", "Czech", || gettext("Czech")),
    ("da", "Danish", || gettext("Danish")),
    ("de", "German", || gettext("German")),
    ("el", "Greek", || gettext("Greek")),
    ("en", "English", || gettext("English")),
    ("es", "Spanish", || gettext("Spanish")),
    ("et", "Estonian", || gettext("Estonian")),
    ("eu", "Basque", || gettext("Basque")),
    ("fi", "Finnish", || gettext("Finnish")),
    ("fr", "French", || gettext("French")),
    ("gl", "Galician", || gettext("Galician")),
    ("he", "Hebrew", || gettext("Hebrew")),
    ("hi", "Hindi", || gettext("Hindi")),
    ("hr", "Croatian", || gettext("Croatian")),
    ("hu", "Hungarian", || gettext("Hungarian")),
    ("it", "Italian", || gettext("Italian")),
    ("ja", "Japanese", || gettext("Japanese")),
    ("ko", "Korean", || gettext("Korean")),
    ("lt", "Lithuanian", || gettext("Lithuanian")),
    ("lv", "Latvian", || gettext("Latvian")),
    ("nb", "Norwegian", || gettext("Norwegian")),
    ("nl", "Dutch", || gettext("Dutch")),
    ("no", "Norwegian", || gettext("Norwegian")),
    ("pl", "Polish", || gettext("Polish")),
    ("pt", "Portuguese", || gettext("Portuguese")),
    ("ro", "Romanian", || gettext("Romanian")),
    ("ru", "Russian", || gettext("Russian")),
    ("sk", "Slovak", || gettext("Slovak")),
    ("sl", "Slovenian", || gettext("Slovenian")),
    ("sr", "Serbian", || gettext("Serbian")),
    ("sv", "Swedish", || gettext("Swedish")),
    ("tr", "Turkish", || gettext("Turkish")),
    ("uk", "Ukrainian", || gettext("Ukrainian")),
    ("vi", "Vietnamese", || gettext("Vietnamese")),
    ("zh", "Chinese", || gettext("Chinese")),
];

fn known(tag: &str) -> Option<&'static Known> {
    let language = tag.split(['-', '_']).next()?.to_lowercase();
    NAMES.iter().find(|(own, _, _)| *own == language)
}

/// The name of the language of `tag`, or the tag itself for one that has none here.
pub(super) fn language_name(tag: &str) -> String {
    known(tag).map_or_else(|| tag.to_owned(), |(_, _, name)| name())
}

/// How a voice called `voice` that speaks the language of `tag` is shown: `Italian,
/// Giulia`. Many voices are called after their language, in English and with a country,
/// and then that is not said twice.
pub(super) fn voice_name(tag: &str, voice: &str) -> String {
    let Some((_, english, name)) = known(tag) else {
        return voice.to_owned();
    };
    match voice.strip_prefix(english) {
        Some("") => name(),
        Some(rest) if rest.starts_with(' ') => format!("{}{rest}", name()),
        _ => format!("{}, {voice}", name()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_has_its_name_whatever_the_country() {
        assert_eq!(language_name("en-GB"), "English");
        assert_eq!(language_name("IT"), "Italian");
        assert_eq!(language_name("tlh"), "tlh");
    }

    #[test]
    fn a_voice_is_named_with_its_language_once() {
        for (tag, voice, shown) in [
            ("it", "Giulia", "Italian, Giulia"),
            ("it", "Italian", "Italian"),
            ("en-US", "English (America)", "English (America)"),
            ("en-GB", "Englishman", "English, Englishman"),
            ("nci", "Nahuatl (Classical)", "Nahuatl (Classical)"),
        ] {
            assert_eq!(voice_name(tag, voice), shown);
        }
    }
}
