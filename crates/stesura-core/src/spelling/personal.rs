//! The words the author added.

use std::collections::HashSet;

/// The words the author added, in their lookup form.
#[derive(Default)]
pub(super) struct PersonalWords {
    words: HashSet<String>,
    /// The words in capitals, for a title or a cry.
    capitals: HashSet<String>,
}

impl PersonalWords {
    pub(super) fn new(words: impl IntoIterator<Item = String>) -> Self {
        let words: HashSet<String> = words.into_iter().collect();
        let capitals = words.iter().map(|word| word.to_uppercase()).collect();
        Self { words, capitals }
    }

    /// Whether `form` is one of the words: as it was added, in capitals, or
    /// with a capital at the start of a sentence. A name added with a capital is
    /// not accepted without it.
    pub(super) fn accepts(&self, form: &str) -> bool {
        self.words.contains(form)
            || self.capitals.contains(form)
            || uncapitalised(form).is_some_and(|form| self.words.contains(&form))
    }

    /// The added word that [`PersonalWords::accepts`] found for `form`.
    pub(super) fn matching(&self, form: &str) -> Option<&str> {
        let uncapitalised = uncapitalised(form);
        self.words
            .iter()
            .find(|word| {
                *word == form
                    || Some(*word) == uncapitalised.as_ref()
                    || word.to_uppercase() == form
            })
            .map(String::as_str)
    }
}

/// `form` with a small first letter; `None` when it has one already.
fn uncapitalised(form: &str) -> Option<String> {
    let mut rest = form.chars();
    let first = rest.next().filter(|first| first.is_uppercase())?;
    Some(first.to_lowercase().chain(rest).collect())
}

#[cfg(test)]
mod tests {
    use super::PersonalWords;

    #[test]
    fn a_word_is_accepted_with_the_capitals_a_sentence_gives_it() {
        let words = PersonalWords::new(["Zefirolda".to_owned(), "grammofonare".to_owned()]);
        for form in [
            "Zefirolda",
            "ZEFIROLDA",
            "grammofonare",
            "Grammofonare",
            "GRAMMOFONARE",
        ] {
            assert!(words.accepts(form), "{form}");
        }
        for form in ["zefirolda", "ZeFirolda", "Zefirold", ""] {
            assert!(!words.accepts(form), "{form}");
            assert_eq!(words.matching(form), None, "{form}");
        }
        assert_eq!(words.matching("Grammofonare"), Some("grammofonare"));
        assert_eq!(words.matching("ZEFIROLDA"), Some("Zefirolda"));
    }
}
