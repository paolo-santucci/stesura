//! Spell-checking probe (experiment (b), criterion B-SPELL), built on `spellbook`.
//!
//! Offsets are Unicode scalar values (not bytes, not UTF-16 units).

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A flagged word with scalar (Unicode scalar value) offsets into the checked text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misspelling {
    pub word: String,
    pub start: usize,
    pub end: usize,
}

/// Author-supplied words, matched exactly after normalising ’ to `'`.
#[derive(Debug, Clone, Default)]
pub struct PersonalWords(pub HashSet<String>);

#[derive(Debug)]
pub enum SpellError {
    DictionaryMissing(PathBuf),
    DictionaryInvalid { path: PathBuf, reason: String },
    Io { path: PathBuf, source: io::Error },
}

/// Loads `<stem>.aff` and `<stem>.dic`.
///
/// # Errors
/// `DictionaryMissing` when either file is absent, `DictionaryInvalid` when the checker
/// refuses them, `Io` for any other filesystem failure.
pub fn load_dictionary(stem: &Path) -> Result<spellbook::Dictionary, SpellError> {
    let aff_path = stem.with_extension("aff");
    let dic_path = stem.with_extension("dic");
    let aff = read_dictionary_file(&aff_path)?;
    let dic = read_dictionary_file(&dic_path)?;
    spellbook::Dictionary::new(&aff, &dic).map_err(|error| SpellError::DictionaryInvalid {
        path: stem.to_path_buf(),
        reason: error.to_string(),
    })
}

/// Reads one dictionary file. Non-UTF-8 content is reported as invalid, not as an I/O fault.
fn read_dictionary_file(path: &Path) -> Result<String, SpellError> {
    match fs::read_to_string(path) {
        Ok(content) => Ok(content),
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            Err(SpellError::DictionaryMissing(path.to_path_buf()))
        }
        Err(source) if source.kind() == io::ErrorKind::InvalidData => {
            Err(SpellError::DictionaryInvalid {
                path: path.to_path_buf(),
                reason: "file is not valid UTF-8".to_string(),
            })
        }
        Err(source) => Err(SpellError::Io { path: path.to_path_buf(), source }),
    }
}

/// Words are maximal runs of alphabetic scalars joined by internal `'` or `’`. An elided
/// token is accepted if the whole token is correct, or if its prefix up to and including the
/// apostrophe and its remainder are each correct. Returns the misspellings and the word count.
pub fn check(
    text: &str,
    dictionary: &spellbook::Dictionary,
    personal: &PersonalWords,
) -> (Vec<Misspelling>, usize) {
    let scalars: Vec<char> = text.chars().collect();
    let mut misspellings = Vec::new();
    let mut words_checked = 0;
    let mut index = 0;
    while index < scalars.len() {
        if !scalars[index].is_alphabetic() {
            index += 1;
            continue;
        }
        // Extend over letters; an apostrophe belongs to the word only between two letters.
        let start = index;
        while index < scalars.len() {
            let joins_letters = is_apostrophe(scalars[index])
                && index > start
                && scalars.get(index + 1).is_some_and(|next| next.is_alphabetic());
            if !scalars[index].is_alphabetic() && !joins_letters {
                break;
            }
            index += 1;
        }
        words_checked += 1;
        let word: String = scalars[start..index].iter().collect();
        if !is_accepted(&word, dictionary, personal) {
            misspellings.push(Misspelling { word, start, end: index });
        }
    }
    (misspellings, words_checked)
}

fn is_apostrophe(scalar: char) -> bool {
    scalar == '\'' || scalar == '\u{2019}'
}

/// Lookup form of a token: typographic apostrophes become `'`. Offsets and reported words keep
/// the original text.
fn lookup_form(token: &str) -> String {
    token.replace('\u{2019}', "'")
}

fn is_known(lookup: &str, dictionary: &spellbook::Dictionary, personal: &PersonalWords) -> bool {
    personal.0.contains(lookup) || dictionary.check(lookup)
}

/// Whole token first; otherwise an elided token passes when the part up to and including its
/// first apostrophe and the remainder are each known.
fn is_accepted(word: &str, dictionary: &spellbook::Dictionary, personal: &PersonalWords) -> bool {
    let lookup = lookup_form(word);
    if is_known(&lookup, dictionary, personal) {
        return true;
    }
    match lookup.split_once('\'') {
        Some((head, rest)) => {
            let elided_prefix = format!("{head}'");
            is_known(&elided_prefix, dictionary, personal) && is_accepted(rest, dictionary, personal)
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const SYNTHETIC_AFF: &str = "SET UTF-8\n";
    const SYNTHETIC_WORDS: &[&str] = &[
        "il", "giardino", "è", "bello", "disse", "Marta", "perché", "la", "primavera", "arriva",
        "e", "resta", "aperto", "l'", "un'", "età", "ora", "di", "così", "casa", "Aragona",
    ];

    fn synthetic_dictionary() -> spellbook::Dictionary {
        let dic = format!("{}\n{}\n", SYNTHETIC_WORDS.len(), SYNTHETIC_WORDS.join("\n"));
        spellbook::Dictionary::new(SYNTHETIC_AFF, &dic).expect("synthetic dictionary parses")
    }

    fn flagged(text: &str, personal: &PersonalWords) -> (Vec<String>, usize) {
        let (found, count) = check(text, &synthetic_dictionary(), personal);
        (found.into_iter().map(|m| m.word).collect(), count)
    }

    fn fixture(name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures").join(name);
        fs::read_to_string(path).expect("fixture readable")
    }

    fn personal(words: &[&str]) -> PersonalWords {
        PersonalWords(words.iter().map(|w| w.to_string()).collect())
    }

    #[test]
    fn single_unknown_word_has_scalar_offsets_that_slice_back() {
        let text = fixture("spell-mixed.txt");
        let (found, count) = check(&text, &synthetic_dictionary(), &PersonalWords::default());
        assert_eq!(found.len(), 1);
        assert_eq!(count, 15);
        let scalars: Vec<char> = text.chars().collect();
        let slice: String = scalars[found[0].start..found[0].end].iter().collect();
        assert_eq!(slice, "cancelo");
        assert_eq!(found[0].word, "cancelo");
        // The leading « and the emoji precede the word, so scalar and byte offsets differ.
        assert_ne!(text.find("cancelo").unwrap(), found[0].start);
    }

    #[test]
    fn elisions_accents_and_guillemets_are_accepted() {
        for text in ["l’età", "l'età", "perché", "un’ora", "L’età", "«così»"] {
            assert_eq!(flagged(text, &PersonalWords::default()), (vec![], 1), "{text}");
        }
        assert_eq!(flagged(&fixture("spell-correct.txt"), &PersonalWords::default()), (vec![], 9));
    }

    #[test]
    fn misspelled_remainder_after_elision_is_flagged_with_offsets() {
        let text = "casa l’etàx";
        let (found, count) = check(text, &synthetic_dictionary(), &PersonalWords::default());
        assert_eq!(count, 2);
        assert_eq!(found, vec![Misspelling { word: "l’etàx".into(), start: 5, end: 11 }]);
    }

    #[test]
    fn personal_words_match_exactly_including_curly_apostrophe() {
        let words = personal(&["Zefirolda", "d'Aragona"]);
        assert_eq!(flagged("Zefirolda d’Aragona d'Aragona", &words), (vec![], 3));
        assert_eq!(flagged("stesura", &words).0, vec!["stesura"]);
        assert_eq!(flagged("Stesur", &words).0, vec!["Stesur"]);
        assert_eq!(flagged("Zefirolda", &PersonalWords::default()).0, vec!["Zefirolda"]);
    }

    #[test]
    fn text_without_words_yields_nothing() {
        for text in ["", "   \n\t", "12345", "«» 🌱 ' ’ 42"] {
            assert_eq!(flagged(text, &PersonalWords::default()), (vec![], 0), "{text:?}");
        }
    }

    #[test]
    fn expected_json_matches_fixture_results() {
        let dictionary = synthetic_dictionary();
        let mut entries = Vec::new();
        for name in ["spell-correct.txt", "spell-mixed.txt"] {
            let (found, count) = check(&fixture(name), &dictionary, &PersonalWords::default());
            let words: Vec<String> = found.iter().map(|m| format!("\"{}\"", m.word)).collect();
            entries.push(format!(
                "  \"{name}\": {{ \"flagged\": [{}], \"words_checked\": {count} }}",
                words.join(", ")
            ));
        }
        let rendered = format!("{{\n{}\n}}\n", entries.join(",\n"));
        assert_eq!(rendered, fixture("spell-expected.json"));
    }

    #[test]
    fn personal_words_fixture_loads_as_lines() {
        let lines: HashSet<String> = fixture("personal-words.txt").lines().map(str::to_string).collect();
        assert!(lines.contains("d'Aragona") && lines.contains("Zefirolda"));
    }

    #[test]
    fn load_dictionary_reports_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        let stem = dir.path().join("it_IT");
        match load_dictionary(&stem) {
            Err(SpellError::DictionaryMissing(p)) => assert!(p.starts_with(dir.path())),
            other => panic!("unexpected {other:?}"),
        }
        fs::write(stem.with_extension("aff"), SYNTHETIC_AFF).unwrap();
        match load_dictionary(&stem) {
            Err(SpellError::DictionaryMissing(p)) => assert_eq!(p, stem.with_extension("dic")),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn load_dictionary_accepts_valid_pair() {
        let dir = tempfile::tempdir().unwrap();
        let stem = dir.path().join("it_IT");
        fs::write(stem.with_extension("aff"), SYNTHETIC_AFF).unwrap();
        fs::write(stem.with_extension("dic"), "1\ncasa\n").unwrap();
        let dictionary = load_dictionary(&stem).expect("valid pair loads");
        assert!(dictionary.check("casa"));
    }

    #[test]
    fn load_dictionary_rejects_garbage_aff_and_truncated_dic() {
        let dir = tempfile::tempdir().unwrap();
        let stem = dir.path().join("it_IT");
        fs::write(stem.with_extension("aff"), "PFX\nSFX x y z w v\nFLAG bogus\n\u{0}\u{1}").unwrap();
        fs::write(stem.with_extension("dic"), "1\ncasa\n").unwrap();
        match load_dictionary(&stem) {
            Err(SpellError::DictionaryInvalid { reason, .. }) => assert!(!reason.is_empty()),
            other => panic!("garbage aff: {other:?}"),
        }
        fs::write(stem.with_extension("aff"), SYNTHETIC_AFF).unwrap();
        fs::write(stem.with_extension("dic"), "five\ncasa\n").unwrap();
        match load_dictionary(&stem) {
            Err(SpellError::DictionaryInvalid { reason, .. }) => assert!(!reason.is_empty()),
            other => panic!("truncated dic: {other:?}"),
        }
    }
}
