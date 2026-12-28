//! What the application does to a character just typed (requirements EDT-01 and
//! EDT-02): typographic quotation marks, dashes, ellipses and capitals in the
//! language of the book, and Markdown emphasis.
//!
//! The rules are pure: they look at the paragraph up to the caret and propose a
//! [`Correction`]. They never see text that was pasted, imported or already there,
//! so none of it changes. [`EditingSession::finish_typing`] applies the proposal as
//! a history entry of its own, so one Undo gives back what was typed.
//!
//! [`EditingSession::finish_typing`]: crate::editing_session::EditingSession::finish_typing

pub(crate) mod emphasis;
mod quotes;
mod sentences;

pub(crate) use quotes::Habit;
#[cfg(any(feature = "focus-mode", feature = "read-aloud", feature = "vim-keys"))]
pub(crate) use sentences::is_abbreviation;

/// A space that does not break the line, as wide as a word space.
const NO_BREAK_SPACE: char = '\u{A0}';
/// The narrow one, which French sets before tall punctuation.
const NARROW_NO_BREAK_SPACE: char = '\u{202F}';

/// Which kinds of help the author has on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypingHelp {
    /// Quotation marks, apostrophes, dashes, ellipses and capitals.
    pub typography: bool,
    /// `*word*` and `**word**`.
    pub emphasis: bool,
}

impl TypingHelp {
    /// Whether `typed`, written after `previous` in its paragraph, can ask for a
    /// correction. It costs nothing, so that the other keys pay nothing.
    #[must_use]
    pub fn concerns(self, previous: Option<char>, typed: char) -> bool {
        let starts_word = previous.is_none_or(|c| c.is_whitespace() || quotes::opens(c));
        let typography = match typed {
            '"' | '\'' | '-' | '.' | ';' | ':' | '!' | '?' => true,
            _ => typed.is_lowercase() && starts_word,
        };
        self.typography && typography || self.emphasis && matches!(typed, '*' | '_')
    }
}

/// The characters before the caret to take away, and what to write there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Correction {
    pub(crate) removed: usize,
    pub(crate) text: String,
}

impl Correction {
    fn new(removed: usize, text: impl Into<String>) -> Option<Self> {
        let text = text.into();
        Some(Self { removed, text })
    }
}

/// The typography of the last character of `before`, which is the paragraph up to
/// the caret. `next` is the character after the caret, `language` the tag of the
/// book's language and `habit` what the book does already. `prose` is false in a
/// stanza, whose lines need no capital.
pub(crate) fn typography(
    before: &str,
    next: Option<char>,
    language: &str,
    habit: impl FnOnce() -> Habit,
    prose: bool,
) -> Option<Correction> {
    let mut rest = before.chars();
    let typed = rest.next_back()?;
    let rest = rest.as_str();
    match typed {
        '"' | '\'' => quotes::mark(rest, typed, language, &habit()),
        '-' if rest.ends_with('-') && !rest.ends_with("--") => Correction::new(2, "—"),
        '.' if rest.ends_with("..") && !rest.ends_with("...") => Correction::new(3, "…"),
        ';' | ':' | '!' | '?' => french_space(rest, typed, language),
        _ if prose && !next.is_some_and(char::is_alphanumeric) => {
            sentences::capital(rest, typed, language)
        }
        _ => None,
    }
}

/// The space typed before a tall punctuation mark never breaks in French. None is
/// added where the author typed none. Canadian French has one before the colon only.
fn french_space(rest: &str, typed: char, language: &str) -> Option<Correction> {
    let (primary, region) = parts(language);
    if primary != "fr" || !rest.ends_with(' ') || rest.ends_with("  ") || rest == " " {
        return None;
    }
    match typed {
        ':' => Correction::new(2, format!("{NO_BREAK_SPACE}{typed}")),
        _ if region == "CA" => None,
        _ => Correction::new(2, format!("{NARROW_NO_BREAK_SPACE}{typed}")),
    }
}

/// The language and the region of a tag such as `pt-PT`; an absent region is empty.
fn parts(tag: &str) -> (String, String) {
    let mut parts = tag.split(['-', '_']);
    let primary = parts.next().unwrap_or_default().to_lowercase();
    // A region has two letters; a script, such as `Latn`, has four.
    let region = parts.find(|part| part.len() == 2).unwrap_or_default();
    (primary, region.to_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What stands in a paragraph after `keys` are typed one by one.
    pub(super) fn write(language: &str, keys: &str) -> String {
        write_in(language, "", keys)
    }

    /// As [`write`], in a book that already holds `book`.
    pub(super) fn write_in(language: &str, book: &str, keys: &str) -> String {
        let mut text = String::new();
        for key in keys.chars() {
            text.push(key);
            let habit = || Habit::of(&format!("{book}\n{text}"));
            let Some(correction) = typography(&text, None, language, habit, true) else {
                continue;
            };
            let kept = text.chars().count() - correction.removed;
            text = text.chars().take(kept).collect::<String>() + &correction.text;
        }
        text
    }

    #[test]
    fn two_hyphens_are_a_dash_and_three_dots_an_ellipsis() {
        assert_eq!(write("it-IT", "A--b"), "A—b");
        assert_eq!(write("it-IT", "A---"), "A—-");
        assert_eq!(write("en-US", "So..."), "So…");
        assert_eq!(write("en-US", "So...."), "So….");
        assert_eq!(write("xx", "A--b..."), "A—b…");
    }

    #[test]
    fn french_punctuation_keeps_its_space_on_the_line() {
        assert_eq!(write("fr-FR", "Quoi ?"), "Quoi\u{202F}?");
        assert_eq!(write("fr-FR", "Voici :"), "Voici\u{A0}:");
        assert_eq!(write("fr-FR", "Quoi?"), "Quoi?");
        assert_eq!(write("fr-CA", "Quoi ?"), "Quoi ?");
        assert_eq!(write("fr-CA", "Voici :"), "Voici\u{A0}:");
        assert_eq!(write("it-IT", "Cosa ?"), "Cosa ?");
    }

    #[test]
    fn only_some_keys_ask_for_a_correction() {
        let all = TypingHelp {
            typography: true,
            emphasis: true,
        };
        assert!(all.concerns(Some('a'), '"'));
        assert!(all.concerns(None, 'a') && all.concerns(Some(' '), 'à'));
        assert!(all.concerns(Some('«'), 'a'));
        assert!(!all.concerns(Some('b'), 'a') && !all.concerns(Some(' '), 'A'));
        assert!(!all.concerns(Some('a'), ' '));
        assert!(all.concerns(Some('a'), '*'));
        let none = TypingHelp {
            typography: false,
            emphasis: false,
        };
        assert!(!none.concerns(None, '"') && !none.concerns(None, '*'));
    }

    #[test]
    fn a_tag_has_a_language_and_a_region() {
        let of = |tag| parts(tag);
        assert_eq!(of("pt_pt"), ("pt".to_owned(), "PT".to_owned()));
        assert_eq!(of("de"), ("de".to_owned(), String::new()));
        assert_eq!(of("sr-Latn-RS"), ("sr".to_owned(), "RS".to_owned()));
    }
}
