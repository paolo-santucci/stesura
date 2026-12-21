//! Gettext start-up binding, the language of a new book, and the inline
//! English/Italian selection that the catalogs are replacing.

use super::error_text::Message;
use gettextrs::LocaleCategory;
use gtk::glib;
use std::fmt;
use std::path::PathBuf;

/// The gettext domain of the application catalogs.
pub(crate) const TEXT_DOMAIN: &str = "stesura";

/// Why the catalogs are not bound. Printed to stderr in English, because the
/// catalog may be what is missing; the application continues with the msgids.
#[derive(Debug)]
pub(crate) enum I18nError {
    /// `setlocale(LC_ALL, "")` failed: the locale named by the environment is
    /// not installed.
    LocaleUnavailable,
    /// The executable path, and so the locale directory, is unknown.
    ExecutableUnknown(std::io::Error),
    /// `bindtextdomain`, `bind_textdomain_codeset` or `textdomain` failed.
    Bind(std::io::Error),
}

impl fmt::Display for I18nError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LocaleUnavailable => f.write_str(
                "Translations unavailable: the locale of this session is not installed.",
            ),
            Self::ExecutableUnknown(error) => write!(
                f,
                "Translations unavailable: the executable path is unknown: {error}"
            ),
            Self::Bind(error) => write!(
                f,
                "Translations unavailable: the text domain cannot be bound: {error}"
            ),
        }
    }
}

/// Sets the process locale from the environment, then binds [`TEXT_DOMAIN`] to
/// `<directory of the executable>/../share/locale` with UTF-8 output, and
/// returns that directory.
///
/// Call it once, as the first statement of `main`.
///
/// # Errors
/// [`I18nError::LocaleUnavailable`] when the environment names a locale that is
/// not installed; nothing is bound then. The other variants report an unknown
/// executable path or a failed gettext binding call.
pub(crate) fn init() -> Result<PathBuf, I18nError> {
    // SAFETY: setlocale mutates process-global locale state and reads the
    // environment unsynchronised. init is the first statement of main and
    // runs once, before GTK, GLib or any other thread starts and before any
    // signal handler exists; no other Stesura code calls setlocale.
    let locale = unsafe { gettextrs::setlocale(LocaleCategory::LcAll, "") };
    if locale.is_none() {
        return Err(I18nError::LocaleUnavailable);
    }
    let directory = std::env::current_exe()
        .map_err(I18nError::ExecutableUnknown)?
        .with_file_name("../share/locale");
    gettextrs::bindtextdomain(TEXT_DOMAIN, directory.clone()).map_err(I18nError::Bind)?;
    gettextrs::bind_textdomain_codeset(TEXT_DOMAIN, "UTF-8").map_err(I18nError::Bind)?;
    gettextrs::textdomain(TEXT_DOMAIN).map_err(I18nError::Bind)?;
    Ok(directory)
}

pub(super) fn italian() -> bool {
    glib::language_names()
        .first()
        .is_some_and(|language| language.starts_with("it"))
}

pub(super) fn tr(english: &'static str, italian_text: &'static str) -> &'static str {
    if italian() {
        italian_text
    } else {
        english
    }
}

pub(super) fn tr_message(message: Message) -> &'static str {
    tr(message.english, message.italian)
}

/// Turns a POSIX locale name into a BCP 47-style tag: `it_IT.UTF-8` becomes
/// `it-IT`. The codeset and modifier are dropped. A name without a usable
/// language (and territory, when it has a separator) gives `en`, as do `C` and
/// `POSIX`.
pub(crate) fn language_tag(locale_name: &str) -> String {
    let name = locale_name
        .split_once(['.', '@'])
        .map_or(locale_name, |(name, _)| name);
    let (language, territory) = match name.split_once('_') {
        Some((language, territory)) => (language, Some(territory)),
        None => (name, None),
    };
    // ISO 639 codes have two or three letters, which also excludes C and POSIX.
    let language_is_code =
        (2..=3).contains(&language.len()) && language.bytes().all(|b| b.is_ascii_alphabetic());
    let territory_is_code = territory.is_none_or(|territory| {
        !territory.is_empty() && territory.bytes().all(|b| b.is_ascii_alphanumeric())
    });
    if !language_is_code || !territory_is_code {
        return "en".into();
    }
    match territory {
        Some(territory) => format!("{language}-{territory}"),
        None => language.into(),
    }
}

/// The language recorded for a new book: [`language_tag`] of the first
/// `glib::language_names` entry. No translated string is compared.
// The library view still picks the tag itself until its strings move to gettext.
#[allow(dead_code)]
pub(super) fn book_language() -> String {
    glib::language_names()
        .first()
        .map_or_else(|| "en".into(), |name| language_tag(name))
}

#[cfg(test)]
mod tests {
    use super::language_tag;

    #[test]
    fn language_tag_keeps_language_and_territory() {
        for (locale, tag) in [
            ("it_IT.UTF-8", "it-IT"),
            ("en", "en"),
            ("en_US.UTF-8", "en-US"),
            ("de_DE.UTF-8", "de-DE"),
            ("sr_RS@latin", "sr-RS"),
        ] {
            assert_eq!(language_tag(locale), tag, "{locale:?}");
        }
    }

    #[test]
    fn language_tag_falls_back_to_english_for_unusable_names() {
        for locale in [
            "C", "POSIX", "", "C.UTF-8", "_", "it_", "_IT", "ìt_IT", "it_ÌT", "€",
        ] {
            assert_eq!(language_tag(locale), "en", "{locale:?}");
        }
    }
}
