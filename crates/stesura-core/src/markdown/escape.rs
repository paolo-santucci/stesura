//! Escaping of Markdown-significant characters.
//!
//! [RULES] is the single canonical escape table of the format (spec 5.2.3).
//! The serialiser spells text through [escape_text]; the parser decides
//! whether a source escape is the canonical spelling through
//! [is_canonical_escape]. Both reach the table only through [escape_at], so
//! they cannot drift apart. Any escape the table does not prescribe is
//! non-canonical and the parser keeps it byte for byte as an unknown inline.
//!
//! The table is run-local: it sees the characters of one text run and where
//! that run sits in its paragraph, not the neighbouring runs. The reserved
//! characters (line feed, carriage return, NUL, U+FFFC) have no rule: model
//! text never holds them, and in a source they belong to unknown nodes.

/// Where a text run sits inside its paragraph, and what the source holds
/// directly around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Position {
    /// The run begins the paragraph content, so its first character begins a source line.
    pub starts_paragraph: bool,
    /// The run ends the paragraph content.
    pub ends_paragraph: bool,
    /// The source character directly before the run inside the paragraph content
    /// (the last character of an opening delimiter or of a sibling), if any.
    pub previous: Option<char>,
    /// The source character directly after the run inside the paragraph content
    /// (the first character of a closing delimiter or of a sibling), if any.
    pub next: Option<char>,
}

/// How the table spells a character that needs escaping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Escape {
    /// A backslash before the character.
    Backslash,
    /// The numeric reference `&#32;`.
    Space,
    /// The numeric reference `&#9;`.
    Tab,
}

impl Escape {
    /// The canonical source spelling of `ch` under this escape.
    fn spelling(self, ch: char) -> String {
        match self {
            Escape::Backslash => format!("\\{ch}"),
            Escape::Space => "&#32;".to_string(),
            Escape::Tab => "&#9;".to_string(),
        }
    }
}

/// The context in which a rule applies to a character of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Condition {
    /// Every occurrence.
    Always,
    /// The character before or after it in the source is the same character, whether
    /// that neighbour belongs to the run or to a delimiter or sibling around it. A
    /// `~` next to a `~~` delimiter would otherwise lengthen or end the delimiter.
    AdjacentSame,
    /// The next character of the run is an ASCII letter or a hash.
    BeforeLetterOrHash,
    /// The character is the first of the paragraph content.
    FirstChar,
    /// The next character, in the run or just after it, exists and is not a space. It
    /// is how Pandoc recognises the opener of subscript, superscript, math and an inline
    /// note; the table cannot see a closing partner, so every possible opener is escaped.
    BeforeNonSpace,
    /// The next character can start a citation key (a letter, a digit, `_` or `{`) and
    /// the previous one is not a letter or a digit, so the `@` is not inside a word.
    CitationStart,
    /// The character follows a list enumerator that begins the paragraph content: digits,
    /// one letter, Roman numeral letters, or `#` or `@` inside parentheses, with an
    /// optional `(` before it, and a space or the end of the paragraph comes next.
    AfterEnumerator,
    /// The character is the first of its run and follows a `]`, as after an inline note:
    /// Pandoc would read a link destination or an attribute list there.
    AfterClosingBracket,
    /// A space with only spaces between it and the paragraph start or end.
    LeadingOrTrailingSpace,
}

/// One row of the escape table.
struct Rule {
    /// The name of the row, which the oracle samples refer to.
    #[cfg(test)]
    id: &'static str,
    /// The characters the row covers.
    chars: &'static str,
    when: Condition,
    escape: Escape,
}

impl Rule {
    /// A run, its position and a character index at which this row applies to `ch`.
    #[cfg(test)]
    fn sample(&self, ch: char) -> (String, Position, usize) {
        let mid = Position {
            starts_paragraph: false,
            ends_paragraph: false,
            previous: None,
            next: None,
        };
        let start = Position {
            starts_paragraph: true,
            ends_paragraph: false,
            previous: None,
            next: None,
        };
        match self.when {
            Condition::Always => (format!("a{ch}b"), mid, 1),
            Condition::AdjacentSame => (format!("a{ch}{ch}b"), mid, 1),
            Condition::BeforeLetterOrHash => (format!("a{ch}b"), mid, 1),
            Condition::FirstChar => (format!("{ch}x"), start, 0),
            Condition::BeforeNonSpace => (format!("a{ch}b"), mid, 1),
            Condition::CitationStart => (format!("{ch}b"), mid, 0),
            Condition::AfterEnumerator => (format!("a{ch} x"), start, 1),
            Condition::AfterClosingBracket => {
                let previous = Some(']');
                (format!("{ch}x"), Position { previous, ..mid }, 0)
            }
            Condition::LeadingOrTrailingSpace => (format!("{ch}x"), start, 0),
        }
    }
}

/// The canonical escape table (spec 5.2.3, MR-22). The first matching row wins. Each
/// row is a construct that Pandoc 3.15 reads as markup unless the character is
/// escaped; the oracle tests in `pandoc_oracle` hold one sample per row and character.
/// Quotes, apostrophes, dashes and dots are not here: Pandoc's smart typography
/// changes their glyphs, not their meaning.
const RULES: &[Rule] = &[
    Rule {
        #[cfg(test)]
        id: "always",
        chars: "\\*_[]<\u{60}",
        when: Condition::Always,
        escape: Escape::Backslash,
    },
    Rule {
        #[cfg(test)]
        id: "adjacent-same",
        chars: "~+",
        when: Condition::AdjacentSame,
        escape: Escape::Backslash,
    },
    Rule {
        #[cfg(test)]
        id: "ampersand",
        chars: "&",
        when: Condition::BeforeLetterOrHash,
        escape: Escape::Backslash,
    },
    Rule {
        #[cfg(test)]
        id: "opener",
        chars: "~^$",
        when: Condition::BeforeNonSpace,
        escape: Escape::Backslash,
    },
    Rule {
        #[cfg(test)]
        id: "citation",
        chars: "@",
        when: Condition::CitationStart,
        escape: Escape::Backslash,
    },
    Rule {
        #[cfg(test)]
        id: "paragraph-start",
        chars: "#>-+=|:%",
        when: Condition::FirstChar,
        escape: Escape::Backslash,
    },
    Rule {
        #[cfg(test)]
        id: "list-marker",
        chars: ".)",
        when: Condition::AfterEnumerator,
        escape: Escape::Backslash,
    },
    Rule {
        #[cfg(test)]
        id: "after-note",
        chars: "({",
        when: Condition::AfterClosingBracket,
        escape: Escape::Backslash,
    },
    Rule {
        #[cfg(test)]
        id: "space-edge",
        chars: " ",
        when: Condition::LeadingOrTrailingSpace,
        escape: Escape::Space,
    },
    Rule {
        #[cfg(test)]
        id: "tab",
        chars: "\t",
        when: Condition::Always,
        escape: Escape::Tab,
    },
];

impl Condition {
    /// Whether the condition holds for `chars[index]` in a run at `position`.
    fn holds(self, chars: &[char], index: usize, position: Position) -> bool {
        let ch = chars[index];
        let before = &chars[..index];
        let after = &chars[index + 1..];
        match self {
            Condition::Always => true,
            Condition::AdjacentSame => {
                let previous = before.last().copied().or(position.previous);
                let next = after.first().copied().or(position.next);
                previous == Some(ch) || next == Some(ch)
            }
            Condition::BeforeLetterOrHash => {
                matches!(after.first(), Some(next) if next.is_ascii_alphabetic() || *next == '#')
            }
            Condition::FirstChar => index == 0 && position.starts_paragraph,
            Condition::BeforeNonSpace => after
                .first()
                .copied()
                .or(position.next)
                .is_some_and(|next| next != ' '),
            Condition::CitationStart => {
                let next = after.first().copied().or(position.next);
                let previous = before.last().copied().or(position.previous);
                next.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '{')
                    && !previous.is_some_and(char::is_alphanumeric)
            }
            Condition::AfterEnumerator => {
                let marker_ends_here = match after.first() {
                    Some(next) => *next == ' ',
                    None => position.ends_paragraph,
                };
                position.starts_paragraph && marker_ends_here && is_list_enumerator(before)
            }
            Condition::AfterClosingBracket => index == 0 && position.previous == Some(']'),
            Condition::LeadingOrTrailingSpace => {
                (position.starts_paragraph && before.iter().all(|c| *c == ' '))
                    || (position.ends_paragraph && after.iter().all(|c| *c == ' '))
            }
        }
    }
}

/// Whether `before`, the characters that precede a `.` or `)` at the start of a
/// paragraph, spell a list enumerator Pandoc reads: an optional `(`, then digits, one
/// letter, Roman numeral letters of one case, or (only after `(`) `#` or `@`.
/// Roman numerals are matched by their letters, not validated, so a word such as
/// `civil.` is escaped although Pandoc reads it as text: the extra backslash is safe.
fn is_list_enumerator(before: &[char]) -> bool {
    let (parenthesised, name) = match before.split_first() {
        Some(('(', rest)) => (true, rest),
        _ => (false, before),
    };
    match name {
        [] => false,
        [only] if parenthesised && (*only == '#' || *only == '@') => true,
        [only] => only.is_ascii_alphabetic() || only.is_ascii_digit(),
        _ => {
            name.iter().all(|c| c.is_ascii_digit())
                || name.iter().all(|c| "ivxlcdm".contains(*c))
                || name.iter().all(|c| "IVXLCDM".contains(*c))
        }
    }
}

/// The (row id, character) pairs of [RULES]: what the oracle samples must cover.
#[cfg(test)]
pub(super) fn rule_coverage() -> Vec<(&'static str, char)> {
    RULES
        .iter()
        .flat_map(|rule| rule.chars.chars().map(|ch| (rule.id, ch)))
        .collect()
}

/// The escape the table prescribes for `chars[index]`, or `None` when the
/// character is written as itself. The only reader of [RULES].
///
/// # Panics
///
/// Panics if `index` is out of range, a caller programming error.
fn escape_at(chars: &[char], index: usize, position: Position) -> Option<Escape> {
    let ch = chars[index];
    RULES
        .iter()
        .find(|rule| rule.chars.contains(ch) && rule.when.holds(chars, index, position))
        .map(|rule| rule.escape)
}

/// Spells one text run in its canonical source form.
///
/// Characters the table does not list, including the reserved ones, are
/// copied unchanged; rejecting reserved characters is the model's job.
pub(super) fn escape_text(text: &str, position: Position) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut escaped = String::with_capacity(text.len());
    for (index, ch) in chars.iter().enumerate() {
        match escape_at(&chars, index, position) {
            Some(escape) => escaped.push_str(&escape.spelling(*ch)),
            None => escaped.push(*ch),
        }
    }
    escaped
}

/// Whether `spelling`, an escape found in a source for the character at
/// `index` (a character index) of the decoded run `text`, is exactly the
/// spelling the table prescribes there.
///
/// Returns `false` when the table prescribes no escape for that character,
/// when the spelling differs, and when `index` is out of range, so the caller
/// keeps the source unchanged as an unknown inline.
#[cfg(test)]
pub(super) fn is_canonical_escape(
    text: &str,
    index: usize,
    spelling: &str,
    position: Position,
) -> bool {
    let chars: Vec<char> = text.chars().collect();
    if index >= chars.len() {
        return false;
    }
    match escape_at(&chars, index, position) {
        Some(escape) => escape.spelling(chars[index]) == spelling,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MID: Position = Position {
        starts_paragraph: false,
        ends_paragraph: false,
        previous: None,
        next: None,
    };
    const START: Position = Position {
        starts_paragraph: true,
        ends_paragraph: false,
        previous: None,
        next: None,
    };
    const END: Position = Position {
        starts_paragraph: false,
        ends_paragraph: true,
        previous: None,
        next: None,
    };
    const WHOLE: Position = Position {
        starts_paragraph: true,
        ends_paragraph: true,
        previous: None,
        next: None,
    };

    #[test]
    fn escape_text_follows_every_row_of_the_table() {
        let rows: &[(&str, Position, &str)] = &[
            // Always escaped.
            ("a\\b", MID, "a\\\\b"),
            ("a*b", MID, "a\\*b"),
            ("a_b", MID, "a\\_b"),
            ("a[b", MID, "a\\[b"),
            ("a]b", MID, "a\\]b"),
            ("a<b", MID, "a\\<b"),
            ("a\u{60}b", MID, "a\\\u{60}b"),
            // Doubled characters only.
            ("a~~b", MID, "a\\~\\~b"),
            ("a+b", MID, "a+b"),
            ("a++b", MID, "a\\+\\+b"),
            ("a~~~b", MID, "a\\~\\~\\~b"),
            // An opener of subscript, superscript, math or a note: next character is not a space.
            ("a~b", MID, "a\\~b"),
            ("a ~x~ b", MID, "a \\~x~ b"),
            ("H~2~O", MID, "H\\~2\\~O"),
            ("a ^x^ b", MID, "a \\^x^ b"),
            ("a^[x]", MID, "a\\^\\[x\\]"),
            ("a $x$ b", MID, "a \\$x$ b"),
            ("$$ x $$", START, "\\$$ x \\$$"),
            ("a ~ b ~ c", MID, "a ~ b ~ c"),
            ("a ^ b ^ c", MID, "a ^ b ^ c"),
            ("a $ b $ c", MID, "a $ b $ c"),
            ("x~ ^", MID, "x~ ^"),
            ("x~", MID, "x~"),
            // A citation: @ before a word character, not after a letter or a digit.
            ("a @name b", MID, "a \\@name b"),
            ("-@name", MID, "-\\@name"),
            ("@\u{e9}t\u{e9}", START, "\\@\u{e9}t\u{e9}"),
            ("see @{key}", MID, "see \\@{key}"),
            ("mail a@b.c", MID, "mail a@b.c"),
            ("a @ b", MID, "a @ b"),
            ("1@b", MID, "1@b"),
            // Ampersand before a letter or a hash.
            ("AT&T", MID, "AT\\&T"),
            ("a & b", MID, "a & b"),
            ("a &#x b", MID, "a \\&#x b"),
            ("a&", MID, "a&"),
            ("a&1", MID, "a&1"),
            // First character of paragraph content.
            ("# x", START, "\\# x"),
            ("> x", START, "\\> x"),
            ("- x", START, "\\- x"),
            ("+ x", START, "\\+ x"),
            ("= x", START, "\\= x"),
            ("%x", START, "\\%x"),
            ("%x", MID, "%x"),
            ("a%", START, "a%"),
            // A paragraph that is a rule, or the fence of an item file.
            ("---", START, "\\---"),
            ("___", START, "\\_\\_\\_"),
            ("***", START, "\\*\\*\\*"),
            ("+++", START, "\\+\\+\\+"),
            ("| x", START, "\\| x"),
            (": x", START, "\\: x"),
            ("# x", MID, "# x"),
            ("a#", START, "a#"),
            // Digits then a dot or a parenthesis.
            ("1. x", START, "1\\. x"),
            ("12) x", START, "12\\) x"),
            ("1. x", MID, "1. x"),
            ("a1. x", START, "a1. x"),
            (". x", START, ". x"),
            ("1.2", START, "1.2"),
            ("1.", WHOLE, "1\\."),
            ("1.", START, "1."),
            ("1.", MID, "1."),
            ("a) x", START, "a\\) x"),
            ("a. x", START, "a\\. x"),
            ("A.", WHOLE, "A\\."),
            ("(i) x", START, "(i\\) x"),
            ("(1) x", START, "(1\\) x"),
            ("(@) x", START, "(@\\) x"),
            ("(#) x", START, "(#\\) x"),
            ("mix. x", START, "mix\\. x"),
            ("IV) x", START, "IV\\) x"),
            ("a) x", MID, "a) x"),
            ("ab. x", START, "ab. x"),
            ("(ab) x", START, "(ab) x"),
            ("(. x", START, "(. x"),
            // Leading and trailing spaces of a paragraph.
            (" x ", WHOLE, "&#32;x&#32;"),
            (" x ", MID, " x "),
            (" x ", START, "&#32;x "),
            (" x ", END, " x&#32;"),
            ("  ", WHOLE, "&#32;&#32;"),
            ("a b", WHOLE, "a b"),
            // Tab anywhere.
            ("a\tb", MID, "a&#9;b"),
            ("\t", WHOLE, "&#9;"),
            // Unlisted characters are never escaped.
            ("a.b!\"", MID, "a.b!\""),
            ("it's -- \"ok\"...", WHOLE, "it's -- \"ok\"..."),
            ("é—“x”…", WHOLE, "é—“x”…"),
            ("a-b=c|d:e#f>g", MID, "a-b=c|d:e#f>g"),
            ("", WHOLE, ""),
        ];
        for (text, position, expected) in rows {
            assert_eq!(
                escape_text(text, *position),
                *expected,
                "text {text:?} at {position:?}"
            );
        }
    }

    #[test]
    fn reserved_characters_are_never_escapable() {
        for reserved in ['\n', '\r', '\0', '\u{FFFC}'] {
            let text = format!("a{reserved}b");
            assert_eq!(escape_text(&text, WHOLE), text);
            let spelling = format!("\\{reserved}");
            assert!(
                !is_canonical_escape(&text, 1, &spelling, WHOLE),
                "{reserved:?}"
            );
        }
    }

    #[test]
    fn canonicality_of_fixed_spellings() {
        // (text, char index, source spelling of that character, position, canonical?)
        let rows: &[(&str, usize, &str, Position, bool)] = &[
            ("a\\b", 1, "\\\\", MID, true),
            ("a*b", 1, "\\*", MID, true),
            ("a_b", 1, "\\_", MID, true),
            ("a[b", 1, "\\[", MID, true),
            ("a]b", 1, "\\]", MID, true),
            ("a<b", 1, "\\<", MID, true),
            ("a\u{60}b", 1, "\\\u{60}", MID, true),
            ("a~~b", 1, "\\~", MID, true),
            ("a~~b", 2, "\\~", MID, true),
            ("a++b", 2, "\\+", MID, true),
            ("a&b", 1, "\\&", MID, true),
            ("#x", 0, "\\#", START, true),
            (">x", 0, "\\>", START, true),
            ("1. x", 1, "\\.", START, true),
            ("2) x", 1, "\\)", START, true),
            (" a", 0, "&#32;", START, true),
            ("a ", 1, "&#32;", END, true),
            (" ", 0, "&#32;", WHOLE, true),
            ("\t", 0, "&#9;", MID, true),
            ("a\tb", 1, "&#9;", WHOLE, true),
            // A backslash before a character the table does not escape here.
            ("a.b", 1, "\\.", MID, false),
            ("1. x", 1, "\\.", MID, false),
            ("a", 0, "\\a", MID, false),
            ("é", 0, "\\é", MID, false),
            ("a~b", 1, "\\~", MID, true),
            ("a ~ b", 2, "\\~", MID, false),
            ("a $ b", 2, "\\$", MID, false),
            ("a ^ b", 2, "\\^", MID, false),
            ("a $x$", 2, "\\$", MID, true),
            ("a^x", 1, "\\^", MID, true),
            ("a @n", 2, "\\@", MID, true),
            ("a@n", 1, "\\@", MID, false),
            ("%x", 0, "\\%", START, true),
            ("%x", 0, "\\%", MID, false),
            ("a) x", 1, "\\)", START, true),
            ("(i) x", 2, "\\)", START, true),
            ("a)b", 1, "\\)", START, false),
            ("a+b", 1, "\\+", MID, false),
            ("a & b", 2, "\\&", MID, false),
            ("#x", 0, "\\#", MID, false),
            ("a#", 1, "\\#", START, false),
            ("a1. x", 2, "\\.", START, false),
            ("a!", 1, "\\!", MID, false),
            // A numeric reference in the wrong place or the wrong spelling.
            ("a b", 1, "&#32;", MID, false),
            ("a b", 1, "&#32;", WHOLE, false),
            (" a", 0, "&#32;", MID, false),
            (" ", 0, "&#x20;", WHOLE, false),
            (" ", 0, "&#032;", WHOLE, false),
            ("\t", 0, "&#09;", MID, false),
            ("\t", 0, "&#x9;", MID, false),
            ("\t", 0, "\\\t", MID, false),
            // A named reference for a character the table spells otherwise.
            ("a&b", 1, "&amp;", MID, false),
            ("a & b", 2, "&amp;", MID, false),
            ("a<b", 1, "&lt;", MID, false),
            // An escape that spells a different character than the one it decodes to.
            ("a*b", 1, "\\_", MID, false),
            ("a*b", 1, "*", MID, false),
        ];
        assert!(rows.len() >= 30);
        for (text, index, spelling, position, expected) in rows {
            assert_eq!(
                is_canonical_escape(text, *index, spelling, *position),
                *expected,
                "{spelling:?} for char {index} of {text:?} at {position:?}"
            );
        }
    }

    #[test]
    fn every_escape_text_output_is_canonical_and_decodes_back() {
        let alphabet = [
            '\\', '*', 'a', '~', '+', '&', '#', '1', '.', ')', ' ', '\t', 'é', '<', '>', '-', '|',
            '$', '@', '^', '%', '(', 'i',
        ];
        let mut texts = vec![String::new()];
        let mut layer = vec![String::new()];
        for _ in 0..4 {
            let mut next = Vec::new();
            for prefix in &layer {
                for ch in alphabet {
                    next.push(format!("{prefix}{ch}"));
                }
            }
            texts.extend(next.iter().cloned());
            layer = next;
        }
        for text in &texts {
            for position in [MID, START, END, WHOLE] {
                let escaped = escape_text(text, position);
                let mut decoded = String::new();
                let mut rest = escaped.as_str();
                let mut index = 0;
                while let Some(ch) = rest.chars().next() {
                    let original = text
                        .chars()
                        .nth(index)
                        .expect("one source char per decoded char");
                    let spelling_len = if let Some(after) = rest.strip_prefix('\\') {
                        1 + after
                            .chars()
                            .next()
                            .expect("escape has a character")
                            .len_utf8()
                    } else if rest.starts_with("&#32;") {
                        5
                    } else if rest.starts_with("&#9;") {
                        4
                    } else {
                        ch.len_utf8()
                    };
                    let spelling = &rest[..spelling_len];
                    if spelling.chars().count() > 1 {
                        assert!(
                            is_canonical_escape(text, index, spelling, position),
                            "{spelling:?} for char {index} of {text:?} at {position:?}"
                        );
                    }
                    decoded.push(original);
                    rest = &rest[spelling_len..];
                    index += 1;
                }
                assert_eq!(&decoded, text);
                assert_eq!(index, text.chars().count());
            }
        }
    }

    #[test]
    fn parser_and_serialiser_read_the_same_table() {
        // Every rule of the one table is honoured by escape_text and by
        // is_canonical_escape, through the single lookup both call.
        let mut ids: Vec<&str> = RULES.iter().map(|rule| rule.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), RULES.len(), "a row id is used twice");
        for rule in RULES {
            for ch in rule.chars.chars() {
                let (text, position, index) = rule.sample(ch);
                let escape = escape_at(&text.chars().collect::<Vec<_>>(), index, position);
                assert_eq!(escape, Some(rule.escape), "rule for {ch:?}");
                let spelling = rule.escape.spelling(ch);
                assert!(
                    is_canonical_escape(&text, index, &spelling, position),
                    "{ch:?}"
                );
                assert!(escape_text(&text, position).contains(&spelling), "{ch:?}");
            }
        }
    }
}
