//! Plain text: the encoding, the paragraphs and the empty lines between them.

use super::notices::Notice;
use super::source::{plain_line, Look, Piece, Source, Text};
use super::ImportError;

/// Windows-1252 from 0x80 to 0x9F; the other bytes are the code points of Latin-1.
const WINDOWS_1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];

/// The longest line of a text that was cut into lines of one width.
const WIDEST_CUT: usize = 120;
/// The shortest one: below it the lines are short paragraphs, such as a dialogue.
const NARROWEST_CUT: usize = 36;

/// The text in `bytes`, and whether its encoding had to be guessed.
///
/// UTF-8, and UTF-16 when it starts with its mark, are known for sure. Anything else is
/// read as Windows-1252, the usual one of old files, unless it is no text at all.
///
/// # Errors
/// [`ImportError::NotText`].
pub(super) fn decode(bytes: &[u8]) -> Result<(String, bool), ImportError> {
    let wide = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let (pairs, odd) = rest.as_chunks::<2>();
        if !odd.is_empty() {
            return Err(ImportError::NotText);
        }
        let units: Vec<u16> = pairs.iter().map(|pair| unit(*pair)).collect();
        String::from_utf16(&units).map_err(|_| ImportError::NotText)
    };
    let text = match bytes {
        [0xFF, 0xFE, rest @ ..] => (wide(rest, u16::from_le_bytes)?, false),
        [0xFE, 0xFF, rest @ ..] => (wide(rest, u16::from_be_bytes)?, false),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => (text.trim_start_matches('\u{FEFF}').to_owned(), false),
            Err(_) => {
                let letter = |byte: &u8| match byte {
                    0x80..=0x9F => WINDOWS_1252[usize::from(byte - 0x80)],
                    _ => char::from(*byte),
                };
                (bytes.iter().map(letter).collect(), true)
            }
        },
    };
    // No text has this character, and nearly every other file does.
    if text.0.contains('\0') {
        return Err(ImportError::NotText);
    }
    Ok(text)
}

/// Reads plain text. Its characters are taken as they are: no marks are looked for.
///
/// # Errors
/// [`ImportError::NotText`].
pub(super) fn read(bytes: &[u8]) -> Result<Source, ImportError> {
    let (text, is_guessed) = decode(bytes)?;
    let text = text.replace("\r\n", "\n");
    let mut source = Source::default();
    if is_guessed {
        source.notices.add(Notice::OldEncoding);
    }
    for (index, page) in text.split('\u{C}').enumerate() {
        if index > 0 {
            source.pieces.push(Piece::PageBreak);
        }
        let lines: Vec<&str> = page.split(['\n', '\r', '\u{2028}', '\u{2029}']).collect();
        let width = cut_width(&lines);
        // The paragraph that goes on while lines are joined to it.
        let mut open = String::new();
        for (index, line) in lines.iter().enumerate() {
            let words = line.trim();
            if words.is_empty() {
                source.pieces.push(Piece::Blank);
                continue;
            }
            open.push_str(words);
            let next = lines.get(index + 1).copied().unwrap_or_default();
            if width.is_some_and(|width| goes_on(line, next, width)) {
                // A word divided at its own hyphen has no space there.
                let is_divided = words.ends_with('-')
                    && !words.ends_with("--")
                    && next.starts_with(char::is_lowercase);
                if !is_divided {
                    open.push(' ');
                }
                continue;
            }
            let line = plain_line(&std::mem::take(&mut open));
            let text = Text::new(Look::Prose, None, vec![line]);
            source.pieces.extend(text.map(Piece::Text));
        }
    }
    Ok(source)
}

/// Whether the paragraph of `line` goes on in `next`, in a text cut at `width`: the
/// first word of `next` had no room, and `next` is not set in as a new paragraph is.
fn goes_on(line: &str, next: &str, width: usize) -> bool {
    let indent = |line: &str| line.chars().take_while(|c| c.is_whitespace()).count();
    let Some(word) = next.split_whitespace().next() else {
        return false;
    };
    let is_set_in = indent(next) > indent(line);
    !is_set_in && line.trim_end().chars().count() + 1 + word.chars().count() > width
}

/// The width at which the lines were cut, when the text was cut at one; `None` when
/// each line is a paragraph.
fn cut_width(lines: &[&str]) -> Option<usize> {
    let lengths = lines.iter().map(|line| line.trim_end().chars().count());
    let width = lengths
        .max()
        .filter(|width| (NARROWEST_CUT..=WIDEST_CUT).contains(width))?;
    let (mut followed, mut full) = (0, 0);
    for pair in lines.windows(2) {
        if pair.iter().all(|line| !line.trim().is_empty()) {
            followed += 1;
            full += usize::from(goes_on(pair[0], pair[1], width));
        }
    }
    // A few short paragraphs can look full by chance; most lines of a cut text are.
    (full >= 3 && full * 2 >= followed).then_some(width)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The paragraphs, an empty line as "", a page break as "\f".
    fn paragraphs(text: &str) -> Vec<String> {
        let pieces = read(text.as_bytes()).unwrap().pieces;
        let show = |piece: &Piece| match piece {
            Piece::Text(text) => text.single_line().unwrap(),
            Piece::Blank => String::new(),
            Piece::PageBreak => "\u{C}".to_owned(),
            other => panic!("{other:?}"),
        };
        pieces.iter().map(show).collect()
    }

    #[test]
    fn the_encodings_of_text_files_are_read() {
        let words = "Perché «no»… 日本";
        let mut little = vec![0xFF, 0xFE];
        let mut big = vec![0xFE, 0xFF];
        for unit in words.encode_utf16() {
            little.extend(unit.to_le_bytes());
            big.extend(unit.to_be_bytes());
        }
        let marked = [&[0xEF, 0xBB, 0xBF], words.as_bytes()].concat();
        for bytes in [words.as_bytes().to_vec(), marked, little, big] {
            assert_eq!(decode(&bytes).unwrap(), (words.to_owned(), false));
        }
        let old = b"Perch\xE9 \xABno\xBB \x96 \x93s\xEC\x94\x85";
        let read_as = ("Perché «no» – “sì”…".to_owned(), true);
        assert_eq!(decode(old).unwrap(), read_as);
        assert_eq!(read(old).unwrap().notices.iter().count(), 1);
    }

    #[test]
    fn what_is_no_text_is_refused() {
        for bytes in [
            &b"PK\x03\x04\x00\x00"[..],
            b"\xFF\xD8\xFF\xE0\x00\x10JFIF",
            b"\xFF\xFEa",
            b"\xFF\xFE\x00\xD8",
        ] {
            assert!(matches!(decode(bytes), Err(ImportError::NotText)));
        }
    }

    #[test]
    fn a_line_is_a_paragraph_whatever_ends_it() {
        let expected = ["Uno.", "Due.", "", "Tre."];
        for end in ["\n", "\r\n", "\r"] {
            let text = ["Uno.", "\tDue. ", "  ", "Tre."].join(end);
            assert_eq!(paragraphs(&text), expected, "{end:?}");
        }
        assert_eq!(paragraphs("Uno.\u{C}Due."), ["Uno.", "\u{C}", "Due."]);
    }

    #[test]
    fn lines_cut_at_a_width_are_joined() {
        let text = "\
The harbour lamp had gone out again, and\n\
nobody in the village had the heart to\n\
climb the stairs a second time to light\n\
it.\n\
\n\
   He went by himself, with an old-\n\
fashioned lantern and a box of matches\n\
in his pocket.\n\
   “Well,” he said.\n\
   “Well,” said the sea, as it had always\n\
said.";
        assert_eq!(
            paragraphs(text),
            [
                "The harbour lamp had gone out again, and nobody in the village had the heart to \
                 climb the stairs a second time to light it.",
                "",
                "He went by himself, with an old-fashioned lantern and a box of matches in his \
                 pocket.",
                "“Well,” he said.",
                "“Well,” said the sea, as it had always said.",
            ]
        );
    }

    #[test]
    fn short_paragraphs_are_not_joined() {
        let text = "«Vieni?»\n«No.»\n«Perché?»\n«Perché piove.»\n«Ah.»";
        assert_eq!(paragraphs(text).len(), 5);
    }
}
