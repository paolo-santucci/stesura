//! The one demotion walk: a repeated in-text identifier becomes an unknown node.
//!
//! A section break, anchor or placeholder identifier is unique across the text of
//! a book. Stored text may nevertheless repeat one, and it must survive byte for
//! byte, so the first occurrence in reading order stays typed and every later
//! one becomes an unknown node holding its canonical spelling. The parser (one
//! body) and the book assembly (all bodies, in reading order) both walk through
//! this module, so the rule exists once.
//!
//! A [`Seen`] carries the identifiers already typed. [`Seen::every`] has none
//! typed: it demotes every identifier, which is what an item body needs, because
//! an item owns no identifier of the text.

use super::serialise::placeholder_source;
use crate::document::model::{
    AnchorId, Block, Body, Inline, Paragraph, PlaceholderId, SectionId, SectionMark, UnknownBlock,
    UnknownInline, Verse,
};
use crate::Result;
use std::collections::HashSet;

/// An in-text identifier together with its kind. The kinds are independent
/// namespaces, so the same UUID as a section and as an anchor is not a clash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum InTextId {
    Section(SectionId),
    Anchor(AnchorId),
    Placeholder(PlaceholderId),
}

/// The identifiers already typed in the bodies walked so far.
pub(crate) struct Seen {
    ids: HashSet<InTextId>,
    every: bool,
}

impl Seen {
    /// Nothing typed yet: the first occurrence of each identifier stays typed.
    pub(crate) fn new() -> Self {
        Self {
            ids: HashSet::new(),
            every: false,
        }
    }

    /// Demotes every identifier, the first occurrence included.
    pub(crate) fn every() -> Self {
        Self {
            ids: HashSet::new(),
            every: true,
        }
    }

    /// Records `id` and tells whether it stays typed (it is its first use).
    fn keeps(&mut self, id: InTextId) -> bool {
        !self.every && self.ids.insert(id)
    }
}

/// The unknown block that keeps a repeated section break, or `None` when this is
/// the first use of `id` and the section break stays typed.
pub(crate) fn demote_section_break(id: SectionId, seen: &mut Seen) -> Option<Block> {
    if seen.keeps(InTextId::Section(id)) {
        return None;
    }
    // Spelling of serialise.rs for a section break; a test pins it to the original bytes.
    let raw = format!("*** {{#s-{}}}", id.uuid().hyphenated());
    Some(Block::Unknown(UnknownBlock::new(raw)))
}

/// Walks one sibling list and demotes the repeats. Takes the list and gives it
/// back whole, rebuilt only if something changed.
pub(crate) fn demote_inlines(content: Vec<Inline>, seen: &mut Seen) -> Vec<Inline> {
    match demote_inline_list(&content, seen) {
        Some(rebuilt) => rebuilt,
        None => content,
    }
}

/// Walks the blocks of `body` in reading order and returns a rebuilt body where
/// every repeated identifier is an unknown node, or `None` when there was no
/// repeat (so an unchanged body is never cloned).
///
/// # Errors
///
/// Fails only if a rebuilt paragraph or body breaks a model invariant, which a
/// valid input cannot cause: demotion never adds text or an identifier.
pub(crate) fn demote_body(body: &Body, seen: &mut Seen) -> Result<Option<Body>> {
    let mut rebuilt: Option<Vec<Block>> = None;
    for (index, block) in body.blocks().iter().enumerate() {
        let replacement = demote_block(block, seen)?;
        match (replacement, rebuilt.as_mut()) {
            (Some(new), Some(blocks)) => blocks.push(new),
            (Some(new), None) => {
                let mut blocks = body.blocks()[..index].to_vec();
                blocks.push(new);
                rebuilt = Some(blocks);
            }
            (None, Some(blocks)) => blocks.push(block.clone()),
            (None, None) => {}
        }
    }
    rebuilt
        .map(|blocks| Body::new(body.first_section(), blocks, body.ending()))
        .transpose()
}

/// The replacement for `block` when it, or an inline inside it, is a repeat.
fn demote_block(block: &Block, seen: &mut Seen) -> Result<Option<Block>> {
    match block {
        Block::SectionBreak(SectionMark::Marked(id)) => Ok(demote_section_break(*id, seen)),
        Block::SectionBreak(SectionMark::Unmarked) => Ok(None),
        Block::Paragraph(paragraph) => match demote_inline_list(paragraph.content(), seen) {
            Some(content) => Ok(Some(Block::Paragraph(Paragraph::new(
                paragraph.style(),
                content,
            )?))),
            None => Ok(None),
        },
        Block::Verse(verse) => {
            // Every line is walked, in order, so the first occurrence stays typed.
            let demoted: Vec<Option<Vec<Inline>>> = verse
                .lines()
                .iter()
                .map(|line| demote_inline_list(line, seen))
                .collect();
            if demoted.iter().all(Option::is_none) {
                return Ok(None);
            }
            let lines = demoted
                .into_iter()
                .zip(verse.lines())
                .map(|(changed, line)| changed.unwrap_or_else(|| line.clone()))
                .collect();
            Ok(Some(Block::Verse(Verse::new(lines)?)))
        }
        Block::Litrpg(_) | Block::Unknown(_) => Ok(None),
    }
}

/// Like [`demote_body`] for one sibling list: `None` when nothing changed.
fn demote_inline_list(content: &[Inline], seen: &mut Seen) -> Option<Vec<Inline>> {
    let mut rebuilt: Option<Vec<Inline>> = None;
    // Each inline is either kept as it is or replaced; the first replacement
    // copies the untouched prefix, so a list without a repeat is never cloned.
    for (index, inline) in content.iter().enumerate() {
        // Spellings of serialise.rs for an anchor and a placeholder.
        let replacement = match inline {
            Inline::Anchor(id) if !seen.keeps(InTextId::Anchor(*id)) => Some(Inline::Unknown(
                UnknownInline::new(format!("[]{{#a-{}}}", id.uuid().hyphenated())),
            )),
            Inline::Placeholder { id, reminder } if !seen.keeps(InTextId::Placeholder(*id)) => {
                Some(Inline::Unknown(UnknownInline::new(placeholder_source(
                    *id, reminder,
                ))))
            }
            Inline::Marked(mark, children) => {
                demote_inline_list(children, seen).map(|children| Inline::Marked(*mark, children))
            }
            Inline::Span(attributes, children) => demote_inline_list(children, seen)
                .map(|children| Inline::Span(attributes.clone(), children)),
            Inline::Text(_)
            | Inline::Anchor(_)
            | Inline::Footnote(_)
            | Inline::Placeholder { .. }
            | Inline::Unknown(_) => None,
        };
        match (replacement, rebuilt.as_mut()) {
            (Some(new), Some(inlines)) => push_merging_unknown(inlines, new),
            (Some(new), None) => {
                let mut inlines = content[..index].to_vec();
                push_merging_unknown(&mut inlines, new);
                rebuilt = Some(inlines);
            }
            (None, Some(inlines)) => push_merging_unknown(inlines, inline.clone()),
            (None, None) => {}
        }
    }
    rebuilt
}

/// Appends `inline`, joining two neighbouring unknown inlines into one the way
/// the inline scanner reads adjacent unmodelled source.
fn push_merging_unknown(inlines: &mut Vec<Inline>, inline: Inline) {
    if let (Some(Inline::Unknown(previous)), Inline::Unknown(next)) = (inlines.last_mut(), &inline)
    {
        *previous = UnknownInline::new(format!("{}{}", previous.raw(), next.raw()));
        return;
    }
    inlines.push(inline);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{
        AnchorId, Block, Body, Inline, LineEnding, Mark, Paragraph, ParagraphStyle, PlaceholderId,
        SectionId, SectionMark, UnknownBlock, UnknownInline,
    };

    fn anchor_spelling(id: AnchorId) -> String {
        format!("[]{{#a-{}}}", id.uuid().hyphenated())
    }

    fn placeholder(id: PlaceholderId, reminder: &str) -> Inline {
        Inline::Placeholder {
            id,
            reminder: reminder.into(),
        }
    }

    fn paragraph(content: Vec<Inline>) -> Block {
        Block::Paragraph(Paragraph::new(ParagraphStyle::Body, content).unwrap())
    }

    #[test]
    fn a_repeated_anchor_and_placeholder_become_unknown_with_their_canonical_bytes() {
        let (anchor, id) = (AnchorId::new(), PlaceholderId::new());
        let mut seen = Seen::new();
        let first = demote_inlines(
            vec![Inline::Anchor(anchor), placeholder(id, "x")],
            &mut seen,
        );
        assert_eq!(first, [Inline::Anchor(anchor), placeholder(id, "x")]);

        let again = demote_inlines(
            vec![Inline::Anchor(anchor), placeholder(id, "x")],
            &mut seen,
        );

        let spelled = format!(
            "{}[x]{{#p-{} .placeholder}}",
            anchor_spelling(anchor),
            id.uuid().hyphenated()
        );
        assert_eq!(again, [Inline::Unknown(UnknownInline::new(spelled))]);
    }

    #[test]
    fn a_demoted_inline_inside_marks_and_spans_is_found() {
        let anchor = AnchorId::new();
        let mut seen = Seen::new();
        demote_inlines(vec![Inline::Anchor(anchor)], &mut seen);

        let again = demote_inlines(
            vec![Inline::Marked(
                Mark::Strong,
                vec![Inline::Text("a".to_owned()), Inline::Anchor(anchor)],
            )],
            &mut seen,
        );

        let unknown = Inline::Unknown(UnknownInline::new(anchor_spelling(anchor)));
        assert_eq!(
            again,
            [Inline::Marked(
                Mark::Strong,
                vec![Inline::Text("a".to_owned()), unknown]
            )]
        );
    }

    #[test]
    fn a_repeated_scene_break_becomes_an_unknown_block() {
        let scene = SectionId::new();
        let mut seen = Seen::new();
        let first = Body::new(
            SectionMark::Unmarked,
            vec![Block::SectionBreak(SectionMark::Marked(scene))],
            LineEnding::None,
        )
        .unwrap();
        assert!(demote_body(&first, &mut seen).unwrap().is_none());

        let demoted = demote_body(&first, &mut seen).unwrap().unwrap();

        let raw = format!("*** {{#s-{}}}", scene.uuid().hyphenated());
        assert_eq!(demoted.blocks(), [Block::Unknown(UnknownBlock::new(raw))]);
    }

    #[test]
    fn a_body_without_a_repeat_is_not_rebuilt() {
        let body = Body::new(
            SectionMark::Unmarked,
            vec![paragraph(vec![Inline::Anchor(AnchorId::new())])],
            LineEnding::Newline,
        )
        .unwrap();
        assert!(demote_body(&body, &mut Seen::new()).unwrap().is_none());
    }

    #[test]
    fn every_demotes_the_first_occurrence_too() {
        let (anchor, id, scene) = (AnchorId::new(), PlaceholderId::new(), SectionId::new());
        let body = Body::new(
            SectionMark::Unmarked,
            vec![
                Block::SectionBreak(SectionMark::Marked(scene)),
                paragraph(vec![
                    Inline::Anchor(anchor),
                    Inline::Text(" ".to_owned()),
                    placeholder(id, ""),
                ]),
            ],
            LineEnding::None,
        )
        .unwrap();

        let demoted = demote_body(&body, &mut Seen::every()).unwrap().unwrap();

        let Block::Paragraph(second) = &demoted.blocks()[1] else {
            panic!("paragraph expected");
        };
        assert!(matches!(demoted.blocks()[0], Block::Unknown(_)));
        assert!(matches!(
            second.content(),
            [Inline::Unknown(_), Inline::Text(_), Inline::Unknown(_)]
        ));
    }

    #[test]
    fn neighbouring_unknown_inlines_merge_into_one() {
        let anchor = AnchorId::new();
        let mut seen = Seen::new();
        demote_inlines(vec![Inline::Anchor(anchor)], &mut seen);

        let again = demote_inlines(
            vec![
                Inline::Unknown(UnknownInline::new("<b>".to_owned())),
                Inline::Anchor(anchor),
            ],
            &mut seen,
        );

        let merged = format!("<b>{}", anchor_spelling(anchor));
        assert_eq!(again, [Inline::Unknown(UnknownInline::new(merged))]);
    }
}
