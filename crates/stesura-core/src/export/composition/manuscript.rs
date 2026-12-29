//! Manuscript Format as Typst source (EXP-03, PAG-04).

use super::super::manuscript_format::{is_kept, plain, ManuscriptFormat};
use super::{language_arguments, literal, Composition};
use crate::page_style::DropCap;

const TEMPLATE: &str = include_str!("manuscript.typ");

impl Composition {
    /// The title page of `manuscript` and the pages of its story.
    pub(in crate::export) fn manuscript(manuscript: &ManuscriptFormat) -> Self {
        let publication = plain(&manuscript.publication);
        let short_story = manuscript.short_story();
        let contact: String = manuscript
            .contact
            .iter()
            .map(|line| format!("{}, ", literal(line)))
            .collect();
        let mut composition = Self::from_source(TEMPLATE.to_owned());
        composition.source.push_str(&format!(
            "\n#show: book.with(title: {}, contact: ({contact}), words: {}, byline: {}, \
             header: {}, first: {}, paper: {}, font: {}{})\n",
            literal(&publication.title),
            literal(&manuscript.words),
            manuscript
                .byline
                .as_deref()
                .map_or_else(|| "none".to_owned(), literal),
            literal(&manuscript.header()),
            if short_story.is_some() { 1 } else { 0 },
            literal(if publication.is_for_letter_paper() {
                "us-letter"
            } else {
                "a4"
            }),
            literal(manuscript.font.own_family()),
            language_arguments(&publication.language),
        ));
        match short_story.and_then(|index| publication.manuscript.chapters().get(index)) {
            Some(story) => {
                composition.body(story, publication.manuscript.alignment(), DropCap::Off);
            }
            None => composition.pages(&publication, false, |_, kind| is_kept(kind)),
        }
        if let Some(end) = &manuscript.end {
            let end = literal(end);
            composition.source.push_str(&format!("#the-end({end})\n"));
        }
        composition
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::manuscript_format::tests::{manuscript, short_story};
    use super::super::super::printed::tests::rich_book;
    use super::*;

    /// The calls after the template.
    fn calls(manuscript: &ManuscriptFormat) -> String {
        let composition = Composition::manuscript(manuscript);
        let source = composition.source().strip_prefix(TEMPLATE).unwrap();
        source.trim().to_owned()
    }

    #[test]
    fn the_pages_of_the_publisher_stay_out() {
        let calls = calls(&manuscript(rich_book()));
        assert!(
            calls.starts_with(
                "#show: book.with(title: \"Il ponte & l'\\\"acqua\\\"\", \
                 contact: (\"Anna <Rossi>\", \"anna@example.org\", ), words: \"circa 48.000 parole\", \
                 byline: \"di A. Rossi\", header: \"Rossi / IL PONTE & L'\\\"ACQUA\\\" / \", first: 0, \
                 paper: \"a4\", font: \"Liberation Serif\", lang: \"it\", region: \"IT\")"
            ),
            "{calls}"
        );
        for absent in ["#contents()", "A \"", "#opening(", "chi parla"] {
            assert!(!calls.contains(absent), "{absent} in {calls}");
        }
        assert_eq!(calls.matches("#chapter(").count(), 4);
        assert_eq!(calls.matches("#part(").count(), 1);
        assert!(calls.ends_with("#the-end(\"FINE\")"));
    }

    #[test]
    fn a_short_story_starts_under_its_title() {
        let mut own = manuscript(short_story());
        own.end = None;
        own.publication.language = "en-US".to_owned();
        let calls = calls(&own);
        assert!(calls.contains("first: 1, paper: \"us-letter\""), "{calls}");
        assert!(
            calls.ends_with("\n#flush[#\"Uno.\"]\n#prose[#\"Due.\"]"),
            "{calls}"
        );
    }
}
