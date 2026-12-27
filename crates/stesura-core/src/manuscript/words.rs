//! Word counting of visible text.

/// Whether a scalar is a joining mark that continues the word before it: the
/// zero-width joiner and non-joiner, variation selectors and the combining
/// mark blocks. The standard library has no general-category lookup, and most
/// scripts' combining marks are already `char::is_alphabetic`.
pub(super) fn is_joining_mark(c: char) -> bool {
    matches!(
        c,
        '\u{200C}'
            | '\u{200D}'
            | '\u{0300}'..='\u{036F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FE20}'..='\u{FE2F}'
    )
}

/// Whether a scalar is an apostrophe, straight or curly.
fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}')
}

/// Words of body text (requirements TIT-05 and RIT-05): maximal runs of letters,
/// digits and joining marks. An apostrophe with a letter or digit on both sides
/// stays inside the word, so an elision is one word (`l'amico` is 1). U+FFFC and
/// every other scalar count as separators. A run of joining marks with no letter
/// or digit is not a word.
///
/// The count is additive over a space: `count_words(x) + count_words(y)` equals
/// `count_words(&format!("{x} {y}"))`.
#[must_use]
pub fn count_words(text: &str) -> usize {
    let mut words = 0;
    // Whether the run being read already holds a letter or digit.
    let mut in_word = false;
    let mut following = text.chars();
    while let Some(c) = following.next() {
        if c.is_alphanumeric() {
            if !in_word {
                words += 1;
                in_word = true;
            }
        } else if is_apostrophe(c) {
            in_word &= following.clone().next().is_some_and(char::is_alphanumeric);
        } else if !is_joining_mark(c) {
            in_word = false;
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use super::count_words;

    #[test]
    fn an_elision_is_one_word() {
        assert_eq!(count_words("l'amico è qui"), 3);
        assert_eq!(count_words("l\u{2019}amico dell\u{2019}800"), 2);
    }

    #[test]
    fn an_apostrophe_at_the_edge_of_a_word_does_not_join_two_words() {
        assert_eq!(count_words("un po' di 'sto pane"), 5);
        assert_eq!(count_words("'"), 0);
        assert_eq!(count_words("a''b"), 2);
    }

    #[test]
    fn a_placeholder_character_separates_and_counts_none() {
        assert_eq!(count_words("a\u{FFFC}b"), 2);
        assert_eq!(count_words("\u{FFFC}"), 0);
    }

    #[test]
    fn empty_and_punctuation_only_text_has_no_words() {
        assert_eq!(count_words(""), 0);
        assert_eq!(count_words(" \n — … "), 0);
    }

    #[test]
    fn digits_and_joining_marks_stay_inside_one_word() {
        assert_eq!(count_words("42 e\u{0301}te\u{0301} 3,5"), 4);
        assert_eq!(count_words("\u{0301}"), 0);
    }

    #[test]
    fn counting_is_additive_over_a_space() {
        for (x, y) in [
            ("a b", "c"),
            ("", "x"),
            ("l'a", "\u{0301}z"),
            ("po'", "di"),
            ("a", "'b"),
            ("end.", "42"),
        ] {
            assert_eq!(
                count_words(x) + count_words(y),
                count_words(&format!("{x} {y}")),
                "{x:?} + {y:?}"
            );
        }
    }
}
