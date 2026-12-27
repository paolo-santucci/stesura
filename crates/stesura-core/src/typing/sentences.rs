//! The capital at the start of a sentence.
//!
//! The rule prefers to do nothing: after an abbreviation, an initial, a number, an
//! ellipsis or speech that a sentence goes on after, the letter stays as typed.

use super::{parts, quotes, Correction};

/// The capital of `typed` when it opens a sentence after `rest` of its paragraph.
pub(super) fn capital(rest: &str, typed: char, language: &str) -> Option<Correction> {
    let mut upper = typed.to_uppercase();
    let capital = upper.next().filter(|c| *c != typed)?;
    // A letter whose capital is two, such as ß, opens no sentence.
    if upper.next().is_some() {
        return None;
    }
    let is_dash = |c: char| matches!(c, '—' | '–');
    let sentence = rest.trim_end_matches(quotes::opens);
    let ended = sentence.trim_end();
    // At the start of the paragraph, or after the dash that opens a line of speech.
    if ended.trim_start_matches(is_dash).trim_start().is_empty() {
        return Correction::new(1, capital);
    }
    // A mark with no space after it ends no sentence: `v1.a`.
    let is_end = ended.len() < sentence.len()
        && match ended.chars().next_back() {
            Some('!' | '?') => true,
            Some('.') => !stops_no_sentence(ended, language),
            _ => false,
        };
    is_end.then(|| Correction::new(1, capital)).flatten()
}

/// Whether the full stop at the end of `text` belongs to its last word.
fn stops_no_sentence(text: &str, language: &str) -> bool {
    let word = text.rsplit(char::is_whitespace).next().unwrap_or_default();
    let word = word.trim_start_matches(|c: char| !c.is_alphanumeric());
    let word = word.trim_end_matches('.').to_lowercase();
    // An initial, the last letter of `z.B.` and an ordinal such as `3.`.
    let last = word.rsplit('.').next().unwrap_or_default();
    let is_short = last.chars().count() <= 1;
    let is_number = last.chars().all(|c| c.is_ascii_digit());
    is_short || is_number || is_abbreviation(&word, language)
}

/// Whether `word`, in lower case and without its last full stop, is an abbreviation
/// that a sentence commonly goes on after.
pub(crate) fn is_abbreviation(word: &str, language: &str) -> bool {
    abbreviations(language).contains(&word)
}

/// The abbreviations of a language that a sentence commonly goes on after, in lower
/// case and without the last full stop.
fn abbreviations(language: &str) -> &'static [&'static str] {
    match parts(language).0.as_str() {
        "it" => &[
            "sig", "sigg", "sig.ra", "sig.na", "dott", "dott.ssa", "dr", "prof", "prof.ssa", "avv",
            "ing", "arch", "geom", "rag", "on", "sen", "gen", "col", "cap", "mons", "ecc", "es",
            "cfr", "pag", "pagg", "vol", "art", "tel", "sec", "nr", "ca", "ss",
        ],
        "en" => &[
            "mr", "mrs", "ms", "dr", "prof", "st", "jr", "sr", "vs", "etc", "no", "vol", "fig",
            "pp", "gen", "col", "sgt", "lt", "capt", "rev", "hon", "mt", "approx",
        ],
        "fr" => &[
            "mm", "mme", "mlle", "dr", "pr", "ex", "etc", "cf", "env", "chap", "vol", "av", "apr",
            "st", "ste", "art",
        ],
        "de" => &[
            "usw", "bzw", "ca", "dr", "prof", "hr", "fr", "str", "nr", "bd", "st", "vgl", "evtl",
            "ggf", "etc", "sog", "inkl", "geb", "gest",
        ],
        "es" => &[
            "sr", "sra", "srta", "dr", "dra", "ud", "uds", "vd", "vds", "etc", "ej", "pág", "núm",
            "gral", "cap",
        ],
        "pt" => &[
            "sr", "sra", "dr", "dra", "prof", "etc", "pág", "núm", "ex", "gen", "cap",
        ],
        "nl" => &[
            "dhr", "mevr", "mw", "dr", "prof", "bijv", "enz", "nr", "blz", "ca", "vgl",
        ],
        "pl" => &[
            "np", "itd", "itp", "tzn", "dr", "prof", "ul", "godz", "tj", "nr", "św",
        ],
        "ro" => &["dl", "dna", "dr", "prof", "etc", "nr", "str", "ing"],
        "ru" => &["гг", "ул", "др", "проф", "стр", "им", "св", "тыс", "руб"],
        "uk" => &["рр", "вул", "др", "проф", "ст", "ім", "св", "тис", "грн"],
        "hu" => &["dr", "stb", "pl", "kb", "ill", "ún", "sz", "id", "ifj"],
        "sv" => &["t.ex", "bl.a", "dr", "osv", "kl", "nr", "ca", "prof"],
        "da" => &["f.eks", "bl.a", "dr", "osv", "kl", "nr", "ca", "prof"],
        "el" => &["κα", "κλπ", "αρ", "σελ"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::write;

    #[test]
    fn a_sentence_opens_with_a_capital() {
        assert_eq!(write("it-IT", "era sera. poi è"), "Era sera. Poi è");
        assert_eq!(write("it-IT", "chi? io! ecco"), "Chi? Io! Ecco");
        assert_eq!(write("it-IT", "\"ciao"), "«Ciao");
        assert_eq!(write("it-IT", "— è lui"), "— È lui");
        assert_eq!(write("ru-RU", "да. нет"), "Да. Нет");
    }

    #[test]
    fn a_sentence_that_goes_on_has_none() {
        for (language, text) in [
            ("it-IT", "Il sig. rossi"),
            ("it-IT", "La sig.ra rossi"),
            ("it-IT", "Il 3. piano"),
            ("en-US", "Mr. smith and J. doe"),
            ("de-DE", "Wie z.B. hier"),
            ("fr-FR", "Et M. dupont"),
            ("en-US", "Version 1.a"),
        ] {
            assert_eq!(write(language, text), text, "{language}");
        }
        assert_eq!(write("it-IT", "\"Chi?\" chiese"), "«Chi?» chiese");
        assert_eq!(write("it-IT", "Beh... forse"), "Beh… forse");
        assert_eq!(write("it-IT", "Disse: \"ciao"), "Disse: «ciao");
        assert_eq!(write("de-DE", "ß"), "ß");
    }
}
