//! What an earlier text of a chapter has that the book has no more (STO-09).
//!
//! Words are compared, not characters: a changed comma marks nothing, and a
//! changed word is one that went. The comparison is for reading. It never decides
//! what is written, so where a text is too long to compare exactly it may settle
//! for less: a word that only moved inside a rewritten passage counts as kept.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::ops::Range;

/// The largest table an exact comparison fills: a text with 2000 changed words on
/// each side. Past it, only how often each word occurs is compared.
const TABLE: usize = 4_000_000;

/// The scalar ranges of `before` whose words `now` no longer has, in order. Words
/// next to each other share a range, with what is between them.
///
/// `before` and `now` are two texts of one chapter. A paragraph that `elsewhere`
/// holds, the paragraphs of the other chapters, was moved and not removed.
#[must_use]
pub fn removed_words(before: &str, now: &str, elsewhere: &HashSet<&str>) -> Vec<Range<usize>> {
    let (old, new): (Vec<&str>, Vec<&str>) =
        (before.split('\n').collect(), now.split('\n').collect());
    let (old_kept, new_kept) = kept(&old, &new);
    let mut old_words = Vec::new();
    let mut start = 0;
    for (paragraph, kept) in old.iter().zip(&old_kept) {
        if !kept && !elsewhere.contains(paragraph) {
            old_words.extend(words(paragraph, start));
        }
        start += paragraph.chars().count() + 1;
    }
    let new_words: Vec<&str> = new
        .iter()
        .zip(&new_kept)
        .filter(|(_, kept)| !**kept)
        .flat_map(|(paragraph, _)| words(paragraph, 0))
        .map(|word| word.text)
        .collect();
    let old_text: Vec<&str> = old_words.iter().map(|word| word.text).collect();
    let (still_there, _) = kept(&old_text, &new_words);

    let mut removed: Vec<Range<usize>> = Vec::new();
    let mut previous_removed = false;
    for (word, kept) in old_words.iter().zip(still_there) {
        match removed.last_mut() {
            Some(last) if !kept && previous_removed && !word.opens => {
                last.end = word.range.end;
            }
            _ if !kept => removed.push(word.range.clone()),
            _ => {}
        }
        previous_removed = !kept;
    }
    removed
}

/// A word and where it is.
struct Word<'a> {
    text: &'a str,
    range: Range<usize>,
    /// Whether it is the first of its paragraph.
    opens: bool,
}

/// The runs of letters and digits of `paragraph`, which starts at `start`.
fn words(paragraph: &str, start: usize) -> Vec<Word<'_>> {
    let mut words = Vec::new();
    let mut open: Option<(usize, usize)> = None;
    let end = (paragraph.len(), ' ');
    for (scalar, (byte, c)) in paragraph.char_indices().chain([end]).enumerate() {
        match (open, c.is_alphanumeric()) {
            (None, true) => open = Some((scalar, byte)),
            (Some((from, from_byte)), false) => {
                words.push(Word {
                    text: &paragraph[from_byte..byte],
                    range: start + from..start + scalar,
                    opens: words.is_empty(),
                });
                open = None;
            }
            _ => {}
        }
    }
    words
}

/// Which items of `a` and of `b` belong to a longest sequence that both have.
fn kept<T: Eq + Hash + Copy>(a: &[T], b: &[T]) -> (Vec<bool>, Vec<bool>) {
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (rest_a, rest_b) = (&a[head..], &b[head..]);
    let tail = rest_a
        .iter()
        .rev()
        .zip(rest_b.iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (mid_a, mid_b) = (
        &rest_a[..rest_a.len() - tail],
        &rest_b[..rest_b.len() - tail],
    );
    let (mut in_a, mut in_b) = (vec![true; a.len()], vec![true; b.len()]);
    let (kept_a, kept_b) = if mid_a.len().saturating_mul(mid_b.len()) <= TABLE {
        common_sequence(mid_a, mid_b)
    } else {
        common_items(mid_a, mid_b)
    };
    in_a[head..head + mid_a.len()].copy_from_slice(&kept_a);
    in_b[head..head + mid_b.len()].copy_from_slice(&kept_b);
    (in_a, in_b)
}

/// The longest common subsequence, by the usual table of the lengths for every
/// pair of remainders.
fn common_sequence<T: Eq>(a: &[T], b: &[T]) -> (Vec<bool>, Vec<bool>) {
    let (mut in_a, mut in_b) = (vec![false; a.len()], vec![false; b.len()]);
    let width = b.len() + 1;
    // A length is at most the shorter side, which TABLE keeps far below u32.
    let mut lengths = vec![0_u32; (a.len() + 1) * width];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lengths[i * width + j] = if a[i] == b[j] {
                lengths[(i + 1) * width + j + 1] + 1
            } else {
                lengths[(i + 1) * width + j].max(lengths[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            (in_a[i], in_b[j]) = (true, true);
            (i, j) = (i + 1, j + 1);
        } else if lengths[(i + 1) * width + j] >= lengths[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    (in_a, in_b)
}

/// The items both have, as many times as both have them, in any order.
fn common_items<T: Eq + Hash + Copy>(a: &[T], b: &[T]) -> (Vec<bool>, Vec<bool>) {
    let take = |from: &[T], of: &[T]| {
        let mut left: HashMap<T, usize> = HashMap::new();
        for item in of {
            *left.entry(*item).or_default() += 1;
        }
        let mut taken = Vec::with_capacity(from.len());
        for item in from {
            let count = left.get_mut(item).filter(|count| **count > 0);
            taken.push(count.is_some());
            if let Some(count) = count {
                *count -= 1;
            }
        }
        taken
    };
    (take(a, b), take(b, a))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn removed(before: &str, now: &str) -> Vec<String> {
        removed_beside(before, now, &[])
    }

    fn removed_beside(before: &str, now: &str, elsewhere: &[&str]) -> Vec<String> {
        let scalars: Vec<char> = before.chars().collect();
        removed_words(before, now, &elsewhere.iter().copied().collect())
            .into_iter()
            .map(|range| scalars[range].iter().collect())
            .collect()
    }

    #[test]
    fn the_same_text_has_lost_nothing() {
        assert!(removed("", "").is_empty());
        assert!(removed("a\nb c", "a\nb c").is_empty());
        assert!(removed("one two", "one new two\nmore").is_empty());
    }

    #[test]
    fn removed_words_next_to_each_other_are_one_range() {
        assert_eq!(removed("the old grey cat sat", "the cat sat"), ["old grey"]);
        assert_eq!(removed("a b c d", "b d"), ["a", "c"]);
        assert_eq!(removed("one\ntwo", ""), ["one", "two"]);
    }

    #[test]
    fn offsets_count_scalars_past_accents_and_paragraphs() {
        assert_eq!(
            removed("Perché no?\n«Così», disse.", "Perché no?\ndisse"),
            ["Così"]
        );
    }

    #[test]
    fn punctuation_alone_marks_nothing() {
        assert!(removed("Yes, he said.", "Yes he said!").is_empty());
        assert_eq!(removed("Yes", "yes"), ["Yes"]);
    }

    #[test]
    fn a_paragraph_that_moved_was_not_removed() {
        let before = "first\nsecond one\nthird";
        assert_eq!(removed(before, "first\nthird"), ["second one"]);
        assert!(removed_beside(before, "first\nthird", &["second one"]).is_empty());
    }

    #[test]
    fn a_long_rewritten_text_is_compared_by_its_words() {
        let words = |step: usize| {
            let words: Vec<String> = (0..3001).map(|n| (n * step % 3001).to_string()).collect();
            words.join(" ")
        };
        // The same words in another order, but for the one that is not there.
        let before = format!("gone {}", words(1));
        assert_eq!(removed(&before, &words(7)), ["gone"]);
    }
}
