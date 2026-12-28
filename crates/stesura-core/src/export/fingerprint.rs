//! A fingerprint of the words of a book or a screenplay, for the draft that an author
//! sends to themselves (EXP-07).

use super::publication::Publication;
use super::script::ScriptPublication;
use super::text;
use crate::fountain;
use sha2::{Digest, Sha256};

/// The SHA-256 of the Plain Text of `publication`, as 64 hexadecimal digits.
///
/// It is that of the file which the Plain Text export writes from the same text, so the
/// author can check it years later with `sha256sum` and nothing of Stesura. It shows that
/// a text is the same, not when it was written.
#[must_use]
pub fn fingerprint(publication: &Publication) -> String {
    hexadecimal(&text::write(publication))
}

/// The SHA-256 of the Fountain file of `script`, as 64 hexadecimal digits: a screenplay
/// has no Plain Text export. See [`fingerprint`].
#[must_use]
pub fn script_fingerprint(script: &ScriptPublication) -> String {
    hexadecimal(&fountain::published(&script.body))
}

fn hexadecimal(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::super::printed::tests::{heading, publication, rich_book};
    use super::*;
    use crate::page_kind::ChapterKind;

    #[test]
    fn the_fingerprint_is_that_of_the_plain_text() {
        let book = publication(&[(ChapterKind::Chapter, heading(Some("Uno"), None), "Testo.\n")]);
        let text = "Il ponte & l'\"acqua\"\nAnna <Rossi>\n\n\nUno\n\nTesto.\n";
        assert_eq!(text::write(&book), text);
        // printf %s "$text" | sha256sum
        assert_eq!(
            fingerprint(&book),
            "0f445483ae04656042e8750601d99d2a9059c96e554eb06e7d7021c21ba7a230"
        );
    }

    #[test]
    fn another_word_gives_another_fingerprint() {
        let mut book = rich_book();
        let before = fingerprint(&book);
        assert_eq!(before, fingerprint(&book));
        book.title.push('!');
        assert_ne!(before, fingerprint(&book));
    }
}
