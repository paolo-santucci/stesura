//! Shared test fixtures: a seeded PRNG, a hostile alphabet, scalar-level
//! mutations and an exhaustive short-string enumerator. No external crate.

pub(crate) mod book_fixture;

/// Replacement state for a zero seed; xorshift64 never leaves state zero.
const ZERO_SEED_STATE: u64 = 0x9E37_79B9_7F4A_7C15;

/// Deterministic xorshift64 generator (Marsaglia 13/7/17 variant).
pub(crate) struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    /// Builds a generator from a fixed seed; seed 0 is mapped to a non-zero
    /// state because an all-zero state would produce only zeros.
    pub(crate) fn new(seed: u64) -> Self {
        let state = if seed == 0 { ZERO_SEED_STATE } else { seed };
        Self { state }
    }

    /// Advances the state and returns the next pseudo-random value.
    pub(crate) fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    /// Returns a value in `0..bound`. `bound` must be non-zero.
    /// The modulo bias is irrelevant for test generation.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        (self.next_u64() % bound as u64) as usize
    }
}

/// Characters that stress a Markdown codec: line endings, NUL, the object
/// replacement character, a combining mark, an astral emoji, whitespace,
/// Markdown, Pandoc and HTML-significant punctuation (including the attribute
/// braces, the item-file fence `+`, and the characters Pandoc reads as
/// subscript, superscript, math, citation and title block), and plain
/// letters/digits.
pub(crate) const HOSTILE_ALPHABET: &[char] = &[
    '\r',
    '\n',
    '\0',
    '\u{FFFC}',
    '\u{0301}',
    '\u{1F600}',
    '\t',
    ' ',
    '\\',
    '*',
    '_',
    '[',
    ']',
    '~',
    '&',
    '|',
    '#',
    '<',
    '>',
    '`',
    '{',
    '}',
    '+',
    '.',
    '-',
    '^',
    '$',
    '@',
    '%',
    'a',
    'Z',
    '0',
    'é',
];

/// Returns every string over `alphabet` with length `0..=max_len`
/// (`sum of n^k` strings), shortest first.
pub(crate) fn all_strings(alphabet: &[char], max_len: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    // Each pass extends the strings of the previous length by one scalar.
    let mut previous_layer = vec![String::new()];
    for _ in 0..max_len {
        let mut layer = Vec::with_capacity(previous_layer.len() * alphabet.len());
        for prefix in &previous_layer {
            for &c in alphabet {
                let mut s = prefix.clone();
                s.push(c);
                layer.push(s);
            }
        }
        all.extend(layer.iter().cloned());
        previous_layer = layer;
    }
    all
}

/// Random string of `0..=max_len` scalars drawn from [`HOSTILE_ALPHABET`].
pub(crate) fn random_string(rng: &mut XorShift64, max_len: usize) -> String {
    let len = rng.below(max_len + 1);
    (0..len)
        .map(|_| HOSTILE_ALPHABET[rng.below(HOSTILE_ALPHABET.len())])
        .collect()
}

/// Inserts one random alphabet scalar at a random scalar position.
pub(crate) fn mutate_insert(s: &str, rng: &mut XorShift64) -> String {
    let mut chars: Vec<char> = s.chars().collect();
    let at = rng.below(chars.len() + 1);
    chars.insert(at, HOSTILE_ALPHABET[rng.below(HOSTILE_ALPHABET.len())]);
    chars.into_iter().collect()
}

/// Deletes one random scalar; the empty string is returned unchanged.
pub(crate) fn mutate_delete(s: &str, rng: &mut XorShift64) -> String {
    let mut chars: Vec<char> = s.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    chars.remove(rng.below(chars.len()));
    chars.into_iter().collect()
}

/// Swaps two random scalar positions; fewer than two scalars are unchanged.
pub(crate) fn mutate_swap(s: &str, rng: &mut XorShift64) -> String {
    let mut chars: Vec<char> = s.chars().collect();
    if chars.len() < 2 {
        return s.to_string();
    }
    let (i, j) = (rng.below(chars.len()), rng.below(chars.len()));
    chars.swap(i, j);
    chars.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn same_seed_same_first_1000_values() {
        let mut a = XorShift64::new(42);
        let mut b = XorShift64::new(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn zero_seed_does_not_stick() {
        let mut rng = XorShift64::new(0);
        let draws: HashSet<u64> = (0..1000).map(|_| rng.next_u64()).collect();
        assert!(draws.len() > 1);
    }

    #[test]
    fn alphabet_has_at_least_20_distinct_chars_and_required_members() {
        let distinct: HashSet<char> = HOSTILE_ALPHABET.iter().copied().collect();
        assert!(distinct.len() >= 20);
        for required in [
            '\r',
            '\0',
            '\u{FFFC}',
            '\u{0301}',
            '\u{1F600}',
            '\t',
            '\\',
            '*',
            '_',
            '[',
            ']',
            '~',
            '&',
            '|',
            '#',
            '{',
            '}',
            '+',
            '.',
            '-',
            '^',
            '$',
            '@',
            '%',
        ] {
            assert!(distinct.contains(&required), "missing {required:?}");
        }
    }

    #[test]
    fn enumerator_yields_sum_n_pow_k_strings_without_duplicates() {
        let small = all_strings(&['a', 'b', 'c'], 4);
        assert_eq!(small.len(), 121);
        assert_eq!(small.iter().collect::<HashSet<_>>().len(), 121);

        let n = HOSTILE_ALPHABET.len();
        let expected: usize = (0..=4u32).map(|k| n.pow(k)).sum();
        let all = all_strings(HOSTILE_ALPHABET, 4);
        assert_eq!(all.len(), expected);
        assert_eq!(all.iter().collect::<HashSet<_>>().len(), expected);
    }

    #[test]
    fn random_string_respects_bound_and_alphabet() {
        let mut rng = XorShift64::new(7);
        for _ in 0..200 {
            let s = random_string(&mut rng, 12);
            assert!(s.chars().count() <= 12);
            assert!(s.chars().all(|c| HOSTILE_ALPHABET.contains(&c)));
        }
    }

    #[test]
    fn mutations_change_length_by_expected_amount() {
        let mut rng = XorShift64::new(9);
        let base = "abcd";
        assert_eq!(mutate_insert(base, &mut rng).chars().count(), 5);
        assert_eq!(mutate_delete(base, &mut rng).chars().count(), 3);
        assert_eq!(mutate_swap(base, &mut rng).chars().count(), 4);
        assert_eq!(mutate_delete("", &mut rng), "");
        assert_eq!(mutate_swap("a", &mut rng), "a");
    }
}
