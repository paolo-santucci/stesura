//! The words that say what a heading opens: "Chapter 3", "Parte prima", "Prologue".
//!
//! They are those of the interface languages (LNG-01), as in the import of NEO.

use crate::page_kind::ChapterKind;

/// What a heading says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Label {
    pub(super) kind: ChapterKind,
    /// What follows the label: the title of a page that can have one.
    pub(super) title: Option<String>,
}

/// How sure a line has to be to be a label.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Trust {
    /// It is marked as a heading.
    Heading,
    /// It is a paragraph like the others, so it can be the start of a sentence.
    Line,
}

/// Longer paragraphs are prose.
const LONGEST_LINE: usize = 100;

const CHAPTER: &[&str] = &[
    "chapter",
    "capitolo",
    "chapitre",
    "capítulo",
    "capitulo",
    "kapitel",
    "hoofdstuk",
    "rozdział",
    "capitolul",
    "глава",
    "розділ",
    "fejezet",
    "chương",
];
const PART: &[&str] = &[
    "part",
    "parte",
    "partie",
    "teil",
    "deel",
    "część",
    "partea",
    "часть",
    "частина",
    "rész",
    "phần",
    "book",
    "libro",
    "livre",
    "buch",
];
const PROLOGUE: &[&str] = &[
    "prologue",
    "prologo",
    "prólogo",
    "prolog",
    "proloog",
    "пролог",
    "prológus",
    "프롤로그",
    "mở đầu",
];
const EPILOGUE: &[&str] = &[
    "epilogue",
    "epilogo",
    "épilogue",
    "epílogo",
    "epilog",
    "epiloog",
    "эпилог",
    "епілог",
    "epilógus",
    "에필로그",
    "vĩ thanh",
];
/// Pages with a title of their own that are told or read like a chapter.
const UNNUMBERED: &[&str] = &[
    "preface",
    "foreword",
    "introduction",
    "interlude",
    "afterword",
    "author's note",
    "prefazione",
    "introduzione",
    "premessa",
    "interludio",
    "postfazione",
    "nota dell'autore",
    "préface",
    "avant-propos",
    "postface",
    "prefacio",
    "prefácio",
    "introducción",
    "introdução",
    "interlúdio",
    "vorwort",
    "einleitung",
    "nachwort",
    "zwischenspiel",
    "voorwoord",
    "inleiding",
    "nawoord",
    "przedmowa",
    "wstęp",
    "posłowie",
    "prefață",
    "introducere",
    "предисловие",
    "послесловие",
    "передмова",
    "післямова",
    "előszó",
    "utószó",
    "머리말",
    "lời nói đầu",
];
/// The pages whose name is all their heading says.
const NAMED: &[(ChapterKind, &[&str])] = &[
    (
        ChapterKind::Dedication,
        &[
            "dedication",
            "dedica",
            "dédicace",
            "dedicatoria",
            "dedicatória",
            "widmung",
            "opdracht",
            "dedykacja",
            "dedicație",
            "посвящение",
            "присвята",
            "ajánlás",
            "헌사",
            "lời đề tặng",
        ],
    ),
    (
        ChapterKind::Epigraph,
        &[
            "epigraph",
            "epigrafe",
            "épigraphe",
            "epígrafe",
            "motto",
            "эпиграф",
            "епіграф",
            "mottó",
        ],
    ),
    (
        ChapterKind::Contents,
        &[
            "contents",
            "table of contents",
            "indice",
            "sommario",
            "table des matières",
            "sommaire",
            "índice",
            "contenido",
            "sumário",
            "inhalt",
            "inhaltsverzeichnis",
            "inhoud",
            "inhoudsopgave",
            "spis treści",
            "cuprins",
            "содержание",
            "оглавление",
            "зміст",
            "tartalom",
            "tartalomjegyzék",
            "목차",
            "차례",
            "mục lục",
        ],
    ),
    (
        ChapterKind::Acknowledgments,
        &[
            "acknowledgments",
            "acknowledgements",
            "ringraziamenti",
            "remerciements",
            "agradecimientos",
            "agradecimentos",
            "danksagung",
            "dankwoord",
            "podziękowania",
            "mulțumiri",
            "благодарности",
            "подяки",
            "köszönetnyilvánítás",
            "감사의 말",
            "lời cảm ơn",
        ],
    ),
    (
        ChapterKind::AboutTheAuthor,
        &[
            "about the author",
            "l'autore",
            "l'autrice",
            "sull'autore",
            "sull'autrice",
            "nota sull'autore",
            "à propos de l'auteur",
            "sobre el autor",
            "sobre la autora",
            "sobre o autor",
            "sobre a autora",
            "über den autor",
            "über die autorin",
            "over de auteur",
            "o autorze",
            "o autorce",
            "despre autor",
            "об авторе",
            "про автора",
            "a szerzőről",
            "작가 소개",
            "về tác giả",
        ],
    ),
    (
        ChapterKind::Copyright,
        &["copyright", "colophon", "colofon"],
    ),
];

/// Numbers as words, whole or as the start of longer ones, in the languages that write
/// chapters so most often. A word after "Chapter" is taken for a number in any language.
const NUMBER_WORDS: &[&str] = &[
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "first",
    "second",
    "third",
    "fifth",
    "ninth",
    "twelfth",
    "uno",
    "una",
    "due",
    "tre",
    "quattro",
    "cinque",
    "sei",
    "sette",
    "otto",
    "nove",
    "dieci",
    "undici",
    "dodici",
    "tredici",
    "quattordici",
    "quindici",
    "sedici",
    "primo",
    "prima",
    "secondo",
    "seconda",
    "terzo",
    "terza",
    "quarto",
    "quarta",
    "quinto",
    "quinta",
    "sesto",
    "sesta",
    "settimo",
    "settima",
    "ottavo",
    "ottava",
    "nono",
    "nona",
    "decimo",
    "decima",
    "un",
    "deux",
    "trois",
    "quatre",
    "cinq",
    "sept",
    "huit",
    "neuf",
    "dix",
    "onze",
    "douze",
    "treize",
    "quatorze",
    "quinze",
    "seize",
    "premier",
    "première",
    "deuxième",
    "seconde",
    "troisième",
    "quatrième",
    "cinquième",
    "sixième",
    "septième",
    "huitième",
    "neuvième",
    "dixième",
    "dos",
    "tres",
    "cuatro",
    "cinco",
    "seis",
    "siete",
    "ocho",
    "nueve",
    "diez",
    "once",
    "doce",
    "trece",
    "catorce",
    "quince",
    "primero",
    "primera",
    "segundo",
    "segunda",
    "tercero",
    "tercera",
    "cuarto",
    "cuarta",
    "sexto",
    "sexta",
    "séptimo",
    "séptima",
    "octavo",
    "octava",
    "noveno",
    "novena",
    "décimo",
    "décima",
    "um",
    "uma",
    "dois",
    "duas",
    "três",
    "quatro",
    "sete",
    "oito",
    "dez",
    "doze",
    "treze",
    "quinze",
    "primeiro",
    "primeira",
    "terceiro",
    "terceira",
    "eins",
    "zwei",
    "drei",
    "vier",
    "fünf",
    "sechs",
    "sieben",
    "acht",
    "neun",
    "zehn",
    "elf",
    "zwölf",
    "erster",
    "erste",
    "erstes",
    "zweiter",
    "zweite",
    "zweites",
    "dritter",
    "dritte",
    "drittes",
    "vierter",
    "vierte",
    "viertes",
    "fünfter",
    "fünfte",
    "fünftes",
    "első",
    "második",
    "harmadik",
    "negyedik",
    "ötödik",
    "hatodik",
    "hetedik",
    "nyolcadik",
    "kilencedik",
    "tizedik",
    "pierwsza",
    "druga",
    "trzecia",
    "первая",
    "вторая",
    "третья",
    "перша",
    "друга",
    "третя",
    "întâi",
    "doua",
    "treia",
    "nhất",
    "một",
    "hai",
];
const NUMBER_STARTS: &[&str] = &[
    "thirteen",
    "fourt",
    "fifteen",
    "sixt",
    "sevent",
    "eighteen",
    "eighth",
    "ninet",
    "tenth",
    "twent",
    "thirt",
    "fort",
    "fift",
    "eight",
    "hundred",
    "dicia",
    "dicio",
    "undicesim",
    "dodicesim",
    "tredicesim",
    "quattordicesim",
    "quindicesim",
    "sedicesim",
    "vent",
    "trent",
    "quarant",
    "cinquant",
    "sessant",
    "settant",
    "ottant",
    "novant",
    "cent",
    "vingt",
    "soixant",
    "dieci",
    "veint",
    "trein",
    "cuarent",
    "cincuent",
    "sesent",
    "setent",
    "ochent",
    "novent",
    "vint",
    "trint",
    "quarent",
    "cinquent",
    "sessent",
    "oitent",
    "dezes",
    "dezoit",
    "dezan",
];
/// Words between two number words: "vingt et un".
const JOINING: &[&str] = &["y", "e", "et", "and", "und", "of"];

/// The signs that stand between a label and its title.
const SEPARATORS: &[char] = &[
    ':', '.', '-', '–', '—', '―', '|', ')', '·', ',', ' ', '\u{A0}',
];

/// What the line `text` says it opens; `None` when it does not say it.
pub(super) fn read(text: &str, trust: Trust) -> Option<Label> {
    let text = text.trim();
    let is_line = trust == Trust::Line;
    if text.is_empty() || (is_line && text.chars().count() > LONGEST_LINE) {
        return None;
    }
    named(text)
        .or_else(|| korean(text))
        .or_else(|| numbered(text, trust))
        .or_else(|| prefixed(text))
        // The end of a sentence is no title.
        .filter(|label| {
            let title = label.title.as_deref().unwrap_or_default();
            !(is_line && title.ends_with(['.', ',', ';', ':']))
        })
}

fn lowered(text: &str) -> String {
    text.to_lowercase().replace('’', "'")
}

fn title_of(rest: &str) -> Option<String> {
    let title = rest.trim_matches(|c| SEPARATORS.contains(&c));
    // The point that ends an abbreviation or a question stays.
    let end = rest.trim_end_matches([' ', '\u{A0}']);
    let title = match end.strip_suffix('.') {
        Some(_) if !title.is_empty() => end.trim_start_matches(|c| SEPARATORS.contains(&c)),
        _ => title,
    };
    (!title.is_empty()).then(|| title.to_owned())
}

/// A heading that is the name of a page and nothing else.
fn named(text: &str) -> Option<Label> {
    let name = lowered(text.trim_matches(|c| SEPARATORS.contains(&c)));
    let is_name = |names: &&[&str]| names.contains(&name.as_str());
    let kind = NAMED.iter().find(|(_, names)| is_name(names));
    if let Some((kind, _)) = kind {
        return Some(Label {
            kind: *kind,
            title: None,
        });
    }
    is_name(&UNNUMBERED).then(|| Label {
        kind: ChapterKind::UnnumberedChapter,
        title: Some(text.to_owned()),
    })
}

/// "Prologue", alone or with a title after a sign.
fn prefixed(text: &str) -> Option<Label> {
    let kinds = [
        (ChapterKind::Prologue, PROLOGUE),
        (ChapterKind::Epilogue, EPILOGUE),
    ];
    for (kind, names) in kinds {
        for name in names {
            let Some(rest) = after_word(text, name) else {
                continue;
            };
            let sign = rest.trim_start_matches([' ', '\u{A0}']).chars().next();
            if sign.is_none_or(|sign| SEPARATORS.contains(&sign)) {
                return Some(Label {
                    kind,
                    title: title_of(rest),
                });
            }
        }
    }
    None
}

/// What follows `word` at the start of `text`, whatever the case of its letters.
fn after_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let letters = word.chars().count();
    let end = text
        .char_indices()
        .nth(letters)
        .map_or(text.len(), |(at, _)| at);
    let (start, rest) = text.split_at(end);
    let is_whole = !rest.starts_with(char::is_alphanumeric);
    (is_whole && lowered(start) == word).then_some(rest)
}

/// The first word of `text`, without the signs after it, and what follows, signs
/// included.
fn first_word(text: &str) -> (&str, &str) {
    let text = text.trim_start_matches([' ', '\u{A0}']);
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '\'' | '’');
    let end = text.find(|c| !is_part(c)).unwrap_or(text.len());
    let word = text[..end].trim_end_matches('-');
    (word, &text[word.len()..])
}

/// "Chapter 3: The bridge", "Parte prima", "1. Kapitel", "Primo capitolo".
fn numbered(text: &str, trust: Trust) -> Option<Label> {
    let kind_of = |word: &str| {
        let word = lowered(word);
        if CHAPTER.contains(&word.as_str()) {
            Some(ChapterKind::Chapter)
        } else if PART.contains(&word.as_str()) {
            Some(ChapterKind::Part)
        } else {
            None
        }
    };
    let (first, rest) = first_word(text);
    if let Some(kind) = kind_of(first) {
        let (_, rest) = (
            first,
            rest.trim_start_matches(['.', ':', '-', '–', '—', ' ', '\u{A0}']),
        );
        let (number, after) = first_word(rest);
        if number.is_empty() {
            return None;
        }
        if is_figure(number) || is_roman(number) {
            let is_prose = trust == Trust::Line
                && !after.trim().is_empty()
                && !after.trim_start().starts_with(SEPARATORS);
            return (!is_prose).then(|| Label {
                kind,
                title: title_of(after),
            });
        }
        let after = after_number_words(rest);
        let is_sign = |after: &str| {
            let after = after.trim();
            after.is_empty() || after.starts_with(SEPARATORS)
        };
        return match after {
            Some(after) if trust == Trust::Heading || is_sign(after) => Some(Label {
                kind,
                title: title_of(after),
            }),
            // Any single word after "Chapter" is a number in a language not listed.
            None if kind == ChapterKind::Chapter && first_word(rest).1.trim().is_empty() => {
                Some(Label { kind, title: None })
            }
            _ => None,
        };
    }
    // The number first.
    let after = if is_figure(first) || is_roman(first) {
        rest.strip_prefix(['.', 'º', 'ª', '°'])?
    } else {
        after_number_words(text)?
    };
    let (word, rest) = first_word(after);
    let kind = kind_of(word)?;
    let is_prose = !rest.trim().is_empty() && !rest.trim_start().starts_with(SEPARATORS);
    (!is_prose).then(|| Label {
        kind,
        title: title_of(rest),
    })
}

/// What follows the number words `text` starts with; `None` when it starts with none.
fn after_number_words(text: &str) -> Option<&str> {
    let is_number = |word: &str| {
        let word = lowered(word);
        let parts = || word.split('-').filter(|part| !part.is_empty());
        let is_word = |part: &str| {
            NUMBER_WORDS.contains(&part)
                || NUMBER_STARTS.iter().any(|start| part.starts_with(start))
                // The tens of German: zwanzig, einunddreißigstes.
                || part.contains("zig")
                || part.contains("ßig")
        };
        parts().next().is_some() && parts().all(is_word)
    };
    let (word, mut rest) = first_word(text);
    if !is_number(word) {
        return None;
    }
    // Each turn takes one more word of the number, with the word that joins it.
    loop {
        if !rest.starts_with([' ', '\u{A0}']) {
            return Some(rest);
        }
        let (mut word, mut after) = first_word(rest);
        if JOINING.contains(&lowered(word).as_str()) {
            (word, after) = first_word(after);
        }
        if !is_number(word) {
            return Some(rest);
        }
        rest = after;
    }
}

/// "제3장 다리", "3장", "제1부".
fn korean(text: &str) -> Option<Label> {
    let rest = text.strip_prefix('제').unwrap_or(text).trim_start();
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let rest = rest[digits..].trim_start();
    let kinds = [('장', ChapterKind::Chapter), ('부', ChapterKind::Part)];
    let (rest, kind) = kinds
        .iter()
        .find_map(|(sign, kind)| Some((rest.strip_prefix(*sign)?, *kind)))?;
    let is_whole = !rest.starts_with(char::is_alphanumeric);
    (digits > 0 && is_whole).then(|| Label {
        kind,
        title: title_of(rest),
    })
}

fn is_figure(word: &str) -> bool {
    (1..=4).contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_roman(word: &str) -> bool {
    roman(word).is_some()
}

/// The value of a Roman number, all of its letters in one case and in the usual form.
fn roman(word: &str) -> Option<u32> {
    let is_one_case = word.bytes().all(|b| b.is_ascii_uppercase())
        || word.bytes().all(|b| b.is_ascii_lowercase());
    if word.is_empty() || !is_one_case {
        return None;
    }
    let steps = [
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let upper = word.to_ascii_uppercase();
    let (mut rest, mut value) = (upper.as_str(), 0);
    for (step, letters) in steps {
        let most = if letters.len() == 1 && !matches!(letters, "L" | "V") {
            3
        } else {
            1
        };
        for _ in 0..most {
            let Some(after) = rest.strip_prefix(letters) else {
                break;
            };
            rest = after;
            value += step;
        }
    }
    rest.is_empty().then_some(value)
}

/// The number a line is, when it is nothing else: "3", "III.", "– 3 –".
pub(super) fn bare_number(text: &str) -> Option<u32> {
    let is_sign = |c: char| c.is_whitespace() || "-–—*~.()[]".contains(c);
    let word = text.trim_matches(is_sign);
    if is_figure(word) && word.len() <= 3 {
        return word.parse().ok();
    }
    roman(word).filter(|_| word.bytes().all(|b| b.is_ascii_uppercase()))
}

/// The number at the start of a heading and the title after it: "3. The bridge".
pub(super) fn leading_number(text: &str) -> Option<(u32, String)> {
    let (word, rest) = first_word(text);
    let number = if is_figure(word) && word.len() <= 3 {
        word.parse().ok()
    } else {
        // Without a sign after it "I" is a word.
        let has_sign =
            rest.starts_with(['.', ')', ':']) || rest.trim_start().starts_with(['-', '–', '—']);
        roman(word).filter(|_| has_sign && word.bytes().all(|b| b.is_ascii_uppercase()))
    }?;
    Some((number, title_of(rest)?))
}

/// Whether a line is only a sign that divides two scenes: `***`, `* * *`, `#`, `⁂`.
pub(super) fn is_break(text: &str) -> bool {
    let mut signs = text.chars().filter(|c| !c.is_whitespace());
    let Some(sign) = signs.next() else {
        return false;
    };
    let count = 1 + signs.clone().count();
    let least = match sign {
        '*' | '#' | '~' | '⁂' | '❦' | '❧' | '§' | '•' | '●' | '∗' | '◆' | '■' => 1,
        '-' | '–' | '—' | '_' | '=' | '+' | '·' | 'o' | 'O' | '°' => 3,
        _ => return false,
    };
    // Three letters in a row are a cry, with spaces between them a sign.
    let is_letter = sign.is_alphabetic() && !text.trim().contains(' ');
    count >= least && !is_letter && signs.all(|c| c == sign)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ChapterKind::*;

    #[track_caller]
    fn is(text: &str, kind: ChapterKind, title: Option<&str>) {
        for trust in [Trust::Heading, Trust::Line] {
            let expected = Label {
                kind,
                title: title.map(str::to_owned),
            };
            assert_eq!(read(text, trust), Some(expected), "{text}");
        }
    }

    #[test]
    fn numbered_chapters_and_parts_in_the_interface_languages() {
        for text in [
            "Chapter 1",
            "CHAPTER ONE",
            "Chapter Twenty-Three",
            "Chapter twenty three",
            "Capitolo 12",
            "CAPITOLO IV",
            "Capitolo primo",
            "Capitolo ventitreesimo",
            "Primo capitolo",
            "Chapitre premier",
            "Chapitre vingt et un",
            "Capítulo treinta y uno",
            "Capítulo 3",
            "Kapitel 7",
            "7. Kapitel",
            "Erstes Kapitel",
            "Hoofdstuk 2",
            "Rozdział pierwszy",
            "Capitolul 5",
            "Глава первая",
            "Глава 1.",
            "Розділ 1",
            "1. fejezet",
            "Első fejezet",
            "제3장",
            "3장",
            "Chương 2",
            "Chapter 1:",
        ] {
            is(text, Chapter, None);
        }
        for text in [
            "Part One",
            "PARTE PRIMA",
            "Parte II",
            "Teil 1",
            "Erster Teil",
            "Book Two",
            "제1부",
        ] {
            is(text, Part, None);
        }
    }

    #[test]
    fn a_title_follows_the_label() {
        is("Chapter 1: The Bridge", Chapter, Some("The Bridge"));
        is("Capitolo 3 – Il ponte?", Chapter, Some("Il ponte?"));
        is("Capitolo primo. Il ponte", Chapter, Some("Il ponte"));
        is("Parte prima – L’acqua", Part, Some("L’acqua"));
        is("Prologo: cenere", Prologue, Some("cenere"));
        is("EPILOGO", Epilogue, None);
        is("제3장 다리", Chapter, Some("다리"));
        // Without a sign only a heading is trusted.
        let bridge = read("Chapter 1 The Bridge", Trust::Heading).unwrap();
        assert_eq!(bridge.title.as_deref(), Some("The Bridge"));
        assert_eq!(read("Chapter 1 The Bridge", Trust::Line), None);
    }

    #[test]
    fn pages_with_a_name() {
        is("Ringraziamenti", Acknowledgments, None);
        is("L’autore", AboutTheAuthor, None);
        is("TABLE OF CONTENTS", Contents, None);
        is("Author’s Note", UnnumberedChapter, Some("Author’s Note"));
    }

    #[test]
    fn sentences_are_no_labels() {
        for text in [
            "Chapter 3 was the best one.",
            "Part of me wanted to stay.",
            "Part one of the plan was simple.",
            "Parte del pubblico rise.",
            "Prologues bored him.",
            "Prologue to a disaster",
            "One chapter remained.",
            "Il ponte",
            "3 men",
            "Chapter",
            "",
        ] {
            assert_eq!(read(text, Trust::Line), None, "{text}");
        }
        let long = format!("Chapter 1: {}", "very ".repeat(30));
        assert_eq!(read(&long, Trust::Line), None);
    }

    #[test]
    fn numbers_alone_and_before_a_title() {
        for (text, number) in [
            ("3", 3),
            ("III.", 3),
            ("– 12 –", 12),
            ("XLIX", 49),
            ("[1]", 1),
        ] {
            assert_eq!(bare_number(text), Some(number), "{text}");
        }
        for text in ["1984", "mix", "IIII", "VX", "3 men", "", "iv"] {
            assert_eq!(bare_number(text), None, "{text}");
        }
        let read = |text| leading_number(text).map(|(n, title)| format!("{n}|{title}"));
        assert_eq!(read("3. Il ponte").as_deref(), Some("3|Il ponte"));
        assert_eq!(read("3 Il ponte").as_deref(), Some("3|Il ponte"));
        assert_eq!(read("IV – Il ponte").as_deref(), Some("4|Il ponte"));
        assert_eq!(read("I ponti"), None);
        assert_eq!(read("1984. L’anno"), None);
    }

    #[test]
    fn the_signs_between_scenes() {
        for text in [
            "***",
            "* * *",
            "*",
            "#",
            "###",
            "⁂",
            "---",
            "— — —",
            "•",
            "~",
            "o o o",
        ] {
            assert!(is_break(text), "{text}");
        }
        for text in ["—", "-", "...", "…", "ooo", "* a", "", "–*–", "1"] {
            assert!(!is_break(text), "{text}");
        }
    }
}
