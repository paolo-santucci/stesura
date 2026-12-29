//! The languages of the interface, and taking the chosen one into use (LNG-01).
//!
//! Gettext and GTK read the variable `LANGUAGE` when they start, so a choice shows at
//! the next start. Dates and numbers stay those of the system.

use gtk::glib;

/// A language the interface is there in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct InterfaceLanguage {
    /// What the settings file has. It never changes.
    pub(super) tag: &'static str,
    /// Its name for those who speak it, never translated.
    pub(super) name: &'static str,
    /// The locale of the most speakers, for a system in another language.
    locale: &'static str,
}

/// Every language with a catalog, English first: the words in the source are its own.
/// A test keeps this list and the catalogs the same.
pub(super) const LANGUAGES: &[InterfaceLanguage] = &[
    InterfaceLanguage {
        tag: "en",
        name: "English",
        locale: "en_US",
    },
    InterfaceLanguage {
        tag: "it",
        name: "Italiano",
        locale: "it_IT",
    },
];

/// The locale for the language with `tag`, on a system that prefers
/// `system`, locale names with the first one first. It keeps the country of the author
/// where the system says one: a book begun in English is then British for a Briton.
/// `None` for a language this build does not have.
fn locale_for(tag: &str, system: &[String]) -> Option<String> {
    let language = LANGUAGES.iter().find(|language| language.tag == tag)?;
    let own = system.iter().find(|name| {
        let rest = name.strip_prefix(tag);
        rest.is_some_and(|rest| rest.starts_with('_') && !rest.contains(['.', '@']))
    });
    let locale = own.map_or(language.locale, String::as_str);
    Some(locale.to_owned())
}

/// Takes the language with `tag` into use for this run and returns the name of its locale.
/// A language this build does not have leaves that of the system, with `None`.
///
/// # Safety
/// The caller is the only thread: it changes the environment.
pub(super) unsafe fn take_into_use(tag: &str) -> Option<String> {
    let system: Vec<String> = glib::language_names()
        .iter()
        .map(ToString::to_string)
        .collect();
    let locale = locale_for(tag, &system)?;
    // SAFETY: the contract of this function.
    let set = unsafe { glib::setenv("LANGUAGE", format!("{locale}:{tag}"), true) };
    if let Err(error) = set {
        eprintln!("The language of the interface cannot be used: {error}");
    }
    Some(format!("{locale}.UTF-8"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_country_is_that_of_the_system_where_it_speaks_the_language() {
        let names = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        let british = names(&["en_GB.UTF-8", "en_GB", "en.UTF-8", "en", "C"]);
        assert_eq!(locale_for("en", &british).as_deref(), Some("en_GB"));
        assert_eq!(locale_for("it", &british).as_deref(), Some("it_IT"));
        assert_eq!(locale_for("en", &names(&["C"])).as_deref(), Some("en_US"));
        assert_eq!(locale_for("tlh", &british), None);
    }

    #[test]
    fn every_catalog_can_be_chosen() {
        let catalogs = include_str!("../../po/LINGUAS");
        let catalogs = catalogs.lines().map(str::trim);
        let mut catalogs: Vec<_> = catalogs.filter(|line| !line.is_empty()).collect();
        catalogs.sort_unstable();
        let mut offered: Vec<_> = LANGUAGES.iter().map(|language| language.tag).collect();
        offered.sort_unstable();
        assert_eq!(offered, catalogs);
    }
}
