//! Property tests for the Markdown codec (MC-01).
//!
//! The two laws of spec 5.1.3 are checked on generated, mutated and exhaustively
//! enumerated input:
//!
//! 1. `parse_body(serialise_body(b)) == b` for every valid body `b`;
//! 2. `serialise_body(parse_body(s)) == s` for every string `s`.
//!
//! Two further suites cover the text-preservation guarantee (a short string put
//! in any text context is refused with a typed error or comes back as the same
//! visible text) and the closure of edits (an edit either fails with a typed error
//! and leaves the chapter unchanged, or yields a chapter that round-trips with the
//! expected visible text). Golden chapter files under
//! `tests/golden/chapters/` pin one modelled element or one preserved foreign
//! syntax each.
//!
//! # Reproducibility
//!
//! Every random stream derives from [`SEED`] plus a fixed stream number, so a
//! failure message that names the test and the case index is enough to replay it.
//! The suite is self-contained: no crate, no clock, no file system.
//!
//! # Time budget (NFR-02)
//!
//! Each test prints its elapsed time. Under `--release` it also asserts the 60 s
//! budget; a debug build only records it, because unoptimised code says nothing
//! about the budget.

use super::{parse_body, parse_chapter, serialise_body, serialise_chapter};
use crate::document::model::{
    AnchorId, Block, Body, ChapterDocument, Inline, LineEnding, Mark, Paragraph, ParagraphStyle,
    PlaceholderId, SceneId, UnknownBlock,
};
use crate::testing::{
    all_strings, mutate_delete, mutate_insert, mutate_swap, random_string, XorShift64,
    HOSTILE_ALPHABET,
};
use crate::Error;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The fixed seed of every random stream in this module. Stream `n` is
/// `XorShift64::new(SEED + n)`, so the streams are independent and a change to
/// one test never shifts the cases of another.
const SEED: u64 = 0x57E5_0000_C0DE_0001;

/// Number of generated cases per random suite (spec: at least 10,000).
const CASES: usize = 10_000;

/// Wall-clock budget of the whole suite under `--release` (NFR-02).
const RELEASE_BUDGET: Duration = Duration::from_secs(60);

const GOLDENS: &[(&str, &str)] = &[
    (
        "body_paragraphs.md",
        include_str!("../../tests/golden/chapters/body_paragraphs.md"),
    ),
    (
        "emphasis.md",
        include_str!("../../tests/golden/chapters/emphasis.md"),
    ),
    (
        "underline.md",
        include_str!("../../tests/golden/chapters/underline.md"),
    ),
    (
        "strike.md",
        include_str!("../../tests/golden/chapters/strike.md"),
    ),
    (
        "nested_marks.md",
        include_str!("../../tests/golden/chapters/nested_marks.md"),
    ),
    (
        "placeholder.md",
        include_str!("../../tests/golden/chapters/placeholder.md"),
    ),
    (
        "anchor.md",
        include_str!("../../tests/golden/chapters/anchor.md"),
    ),
    (
        "scene_break.md",
        include_str!("../../tests/golden/chapters/scene_break.md"),
    ),
    (
        "poetry.md",
        include_str!("../../tests/golden/chapters/poetry.md"),
    ),
    (
        "flush.md",
        include_str!("../../tests/golden/chapters/flush.md"),
    ),
    (
        "escaped_text.md",
        include_str!("../../tests/golden/chapters/escaped_text.md"),
    ),
    (
        "no_final_newline.md",
        include_str!("../../tests/golden/chapters/no_final_newline.md"),
    ),
    (
        "foreign_heading.md",
        include_str!("../../tests/golden/chapters/foreign_heading.md"),
    ),
    (
        "foreign_list.md",
        include_str!("../../tests/golden/chapters/foreign_list.md"),
    ),
    (
        "foreign_table.md",
        include_str!("../../tests/golden/chapters/foreign_table.md"),
    ),
    (
        "foreign_link.md",
        include_str!("../../tests/golden/chapters/foreign_link.md"),
    ),
    (
        "foreign_image.md",
        include_str!("../../tests/golden/chapters/foreign_image.md"),
    ),
    (
        "foreign_footnote.md",
        include_str!("../../tests/golden/chapters/foreign_footnote.md"),
    ),
    (
        "foreign_litrpg_fence.md",
        include_str!("../../tests/golden/chapters/foreign_litrpg_fence.md"),
    ),
    (
        "foreign_screenplay.md",
        include_str!("../../tests/golden/chapters/foreign_screenplay.md"),
    ),
    (
        "foreign_crlf.md",
        include_str!("../../tests/golden/chapters/foreign_crlf.md"),
    ),
    (
        "foreign_hand_wrapped.md",
        include_str!("../../tests/golden/chapters/foreign_hand_wrapped.md"),
    ),
    (
        "foreign_uppercase_uuid_anchor.md",
        include_str!("../../tests/golden/chapters/foreign_uppercase_uuid_anchor.md"),
    ),
];

/// Modelled goldens: the source is parsed without any unknown node and shows
/// the named node kind (see [`kinds`]).
const MODELLED: &[(&str, &str)] = &[
    ("body_paragraphs.md", "block:body"),
    ("emphasis.md", "inline:emphasis"),
    ("underline.md", "inline:underline"),
    ("strike.md", "inline:strike"),
    ("nested_marks.md", "inline:nested-mark"),
    ("placeholder.md", "inline:placeholder"),
    ("anchor.md", "inline:anchor"),
    ("scene_break.md", "block:scene"),
    ("poetry.md", "block:poetry"),
    ("flush.md", "block:flush"),
    ("escaped_text.md", "inline:text"),
    ("no_final_newline.md", "ending:none"),
];

/// Every node kind the generator must produce at least once.
const REQUIRED_KINDS: &[&str] = &[
    "block:body",
    "block:poetry",
    "block:flush",
    "block:scene",
    "block:unknown",
    "inline:text",
    "inline:emphasis",
    "inline:underline",
    "inline:strike",
    "inline:nested-mark",
    "inline:placeholder",
    "inline:anchor",
    "inline:unknown",
    "ending:none",
    "ending:newline",
];

/// Foreign syntax whose parse yields unknown nodes; seeds the pool of unknown
/// nodes the body generator draws from.
const FOREIGN_SNIPPETS: &[&str] = &[
    "# Heading",
    "- item\n- item",
    "> quote",
    "```\ncode\n```",
    "a | b\n--|--\n1 | 2",
    "see [t](https://example.org) now",
    "![alt](img.png)",
    "note[^1]",
    "a `code` span",
    "<b>html</b> inline",
    "**strong**",
    "_under_",
    "*unbalanced",
    "[]{#a-0B9F3A4E-6C1D-4A52-9D7E-3F8A1C2B4D5E}",
    "crlf\r\nline",
    "hand\nwrapped",
];

/// Fragments joined at random to reach the parser's structural branches, which
/// uniformly random characters almost never hit.
const TOKENS: &[&str] = &[
    "*",
    "~~",
    "[",
    "]",
    "]{.underline}",
    "]{.flush}",
    "[]{#p-",
    "[]{#a-",
    "*** {#s-",
    "}",
    "| ",
    "|",
    "\n",
    "\n\n",
    "\n\n\n",
    "\\",
    "&#32;",
    "&#9;",
    "# ",
    "- ",
    "1. ",
    "> ",
    "```",
    "`",
    "<",
    ">",
    "![",
    "](",
    "http://x",
    "a",
    "bc",
    " ",
    "\t",
    "é",
    "\r\n",
    "\u{FFFC}",
    "\0",
    "0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e",
    "0B9F3A4E-6C1D-4A52-9D7E-3F8A1C2B4D5E",
];

/// A random stream: stream `n` is independent of every other.
fn stream(n: u64) -> XorShift64 {
    XorShift64::new(SEED + n)
}

/// A fresh random version-4 identifier drawn from the stream.
fn random_uuid(rng: &mut XorShift64) -> Uuid {
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&rng.next_u64().to_le_bytes());
    bytes[8..].copy_from_slice(&rng.next_u64().to_le_bytes());
    uuid::Builder::from_random_bytes(bytes).into_uuid()
}

/// Asserts the NFR-02 budget under `--release` and records the time otherwise.
fn record_elapsed(test: &str, started: Instant) {
    let elapsed = started.elapsed();
    eprintln!("{test}: {elapsed:?}");
    if !cfg!(debug_assertions) {
        assert!(elapsed < RELEASE_BUDGET, "{test} took {elapsed:?}");
    }
}

/// Names the node kinds a body contains, for non-vacuity checks and goldens.
fn kinds(body: &Body) -> BTreeSet<&'static str> {
    let mut found = BTreeSet::new();
    found.insert(match body.ending() {
        LineEnding::None => "ending:none",
        LineEnding::Newline => "ending:newline",
    });
    for block in body.blocks() {
        match block {
            Block::Paragraph(paragraph) => {
                found.insert(match paragraph.style() {
                    ParagraphStyle::Body => "block:body",
                    ParagraphStyle::Poetry => "block:poetry",
                    ParagraphStyle::Flush => "block:flush",
                });
                collect_inline_kinds(paragraph.content(), 0, &mut found);
            }
            Block::SceneBreak(_) => {
                found.insert("block:scene");
            }
            Block::Unknown(_) => {
                found.insert("block:unknown");
            }
        }
    }
    found
}

/// Adds the kinds of sibling inlines; `mark_depth` is the number of enclosing marks.
fn collect_inline_kinds(content: &[Inline], mark_depth: usize, found: &mut BTreeSet<&'static str>) {
    for inline in content {
        match inline {
            Inline::Text(_) => {
                found.insert("inline:text");
            }
            Inline::Marked(mark, children) => {
                found.insert(match mark {
                    Mark::Emphasis => "inline:emphasis",
                    Mark::Underline => "inline:underline",
                    Mark::Strike => "inline:strike",
                });
                if mark_depth > 0 {
                    found.insert("inline:nested-mark");
                }
                collect_inline_kinds(children, mark_depth + 1, found);
            }
            Inline::Placeholder(_) => {
                found.insert("inline:placeholder");
            }
            Inline::Anchor(_) => {
                found.insert("inline:anchor");
            }
            Inline::Unknown(_) => {
                found.insert("inline:unknown");
            }
        }
    }
}

/// Unknown blocks obtained by parsing foreign and hostile text, never built by
/// hand. Only blocks are pooled: an unknown inline is delimited by its
/// neighbours' bytes, so it keeps its identity only where the parser found it
/// (see [`BodyGenerator::parsed_body`]).
fn harvest_unknown_blocks(rng: &mut XorShift64) -> Vec<UnknownBlock> {
    let mut sources: Vec<String> = FOREIGN_SNIPPETS.iter().map(|s| (*s).to_owned()).collect();
    sources.extend(all_strings(HOSTILE_ALPHABET, 2));
    sources.extend((0..500).map(|_| token_string(rng)));
    let mut blocks = Vec::new();
    for source in &sources {
        for block in parse_body(source).blocks() {
            // A raw that begins or ends with a newline merges with a neighbouring
            // separator, so such a block only round-trips in the one position
            // where the parser found it. Pooled blocks must be valid anywhere.
            if let Block::Unknown(unknown) = block {
                if !unknown.raw().starts_with('\n') && !unknown.raw().ends_with('\n') {
                    blocks.push(unknown.clone());
                }
            }
        }
    }
    blocks
}

/// Random concatenation of one to twelve [`TOKENS`].
fn token_string(rng: &mut XorShift64) -> String {
    let count = 1 + rng.below(12);
    (0..count)
        .map(|_| TOKENS[rng.below(TOKENS.len())])
        .collect()
}

/// Generator of valid [`Body`] values. Content is drawn at random and the
/// model's own constructors decide validity: a draw they refuse is discarded and
/// drawn again, so the generator can never produce a state the model forbids.
struct BodyGenerator<'a> {
    rng: &'a mut XorShift64,
    unknown_blocks: &'a [UnknownBlock],
}

impl BodyGenerator<'_> {
    /// Text without the characters the model reserves, one to six scalars.
    fn text(&mut self) -> String {
        let reserved = ['\n', '\r', '\0', '\u{FFFC}'];
        let allowed: Vec<char> = HOSTILE_ALPHABET
            .iter()
            .copied()
            .filter(|c| !reserved.contains(c))
            .collect();
        let len = 1 + self.rng.below(6);
        (0..len)
            .map(|_| allowed[self.rng.below(allowed.len())])
            .collect()
    }

    /// Up to four sibling inlines. `ancestors` are the enclosing marks: a mark is
    /// never nested in itself, and two adjacent marked siblings never share a mark.
    fn inlines(&mut self, ancestors: &[Mark]) -> Vec<Inline> {
        let mut content: Vec<Inline> = Vec::new();
        for _ in 0..self.rng.below(5) {
            let previous_is_text = matches!(content.last(), Some(Inline::Text(_)));
            let inline = match self.rng.below(8) {
                0..=3 if !previous_is_text => Inline::Text(self.text()),
                4..=5 if ancestors.len() < 3 => match self.marked(ancestors, content.last()) {
                    Some(marked) => marked,
                    None => continue,
                },
                6 => Inline::Placeholder(PlaceholderId::from_uuid(random_uuid(self.rng))),
                7 => Inline::Anchor(AnchorId::from_uuid(random_uuid(self.rng))),
                _ => continue,
            };
            content.push(inline);
        }
        content
    }

    /// A marked run whose mark is neither an ancestor nor the previous sibling's.
    fn marked(&mut self, ancestors: &[Mark], previous: Option<&Inline>) -> Option<Inline> {
        let candidates: Vec<Mark> = [Mark::Emphasis, Mark::Underline, Mark::Strike]
            .into_iter()
            .filter(|mark| !ancestors.contains(mark))
            .filter(|mark| !matches!(previous, Some(Inline::Marked(before, _)) if before == mark))
            .collect();
        if candidates.is_empty() {
            return None;
        }
        let mark = candidates[self.rng.below(candidates.len())];
        let mut inner_ancestors = ancestors.to_vec();
        inner_ancestors.push(mark);
        Some(Inline::Marked(mark, self.inlines(&inner_ancestors)))
    }

    /// One block; paragraphs the model refuses are drawn again.
    fn block(&mut self) -> Block {
        loop {
            match self.rng.below(10) {
                0..=5 => {
                    let style = match self.rng.below(4) {
                        0 => ParagraphStyle::Poetry,
                        1 => ParagraphStyle::Flush,
                        _ => ParagraphStyle::Body,
                    };
                    let content = self.inlines(&[]);
                    if let Ok(paragraph) = Paragraph::new(style, content) {
                        return Block::Paragraph(paragraph);
                    }
                }
                6..=7 => return Block::SceneBreak(SceneId::from_uuid(random_uuid(self.rng))),
                _ => {
                    let unknown = &self.unknown_blocks[self.rng.below(self.unknown_blocks.len())];
                    return Block::Unknown(unknown.clone());
                }
            }
        }
    }

    /// A typed body of one to six blocks and a random line ending: modelled
    /// content plus unknown blocks, but no unknown inline.
    fn typed_body(&mut self) -> Body {
        loop {
            let blocks: Vec<Block> = (0..1 + self.rng.below(6)).map(|_| self.block()).collect();
            let ending = if self.rng.below(2) == 0 {
                LineEnding::None
            } else {
                LineEnding::Newline
            };
            if let Ok(body) = Body::new(blocks, ending) {
                return body;
            }
        }
    }

    /// A body the parser produced from the serialisation of typed bodies mixed
    /// with foreign snippets and token strings. This is the only way to obtain
    /// unknown inlines in the positions where they are well defined.
    fn parsed_body(&mut self) -> Body {
        let mut source = String::new();
        for _ in 0..1 + self.rng.below(5) {
            let fragment = match self.rng.below(3) {
                0 => serialise_body(&self.typed_body()),
                1 => FOREIGN_SNIPPETS[self.rng.below(FOREIGN_SNIPPETS.len())].to_owned(),
                _ => token_string(self.rng),
            };
            source.push_str(&fragment);
            source.push_str(["\n\n", " ", "", "\n"][self.rng.below(4)]);
        }
        parse_body(&source)
    }

    /// A typed body two times in three, otherwise a parsed one.
    fn body(&mut self) -> Body {
        if self.rng.below(3) == 0 {
            self.parsed_body()
        } else {
            self.typed_body()
        }
    }
}

/// Collected counterexamples of one property: a suite reports how many cases
/// fail and the first few, instead of stopping at the first.
#[derive(Default)]
struct Counterexamples(Vec<String>);

impl Counterexamples {
    fn record(&mut self, description: String) {
        self.0.push(description);
    }

    /// Fails the test when any case failed; the message holds the count and the
    /// first five descriptions, each with its stream and case number.
    fn assert_none(&self, property: &str) {
        let shown: Vec<&String> = self.0.iter().take(5).collect();
        assert!(
            self.0.is_empty(),
            "{property}: {} counterexamples, first {} follow:\n{}",
            self.0.len(),
            shown.len(),
            shown
                .iter()
                .map(|d| d.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

/// Law 2 on one source; `context` names the case for a replayable message.
fn assert_serialises_back(source: &str, context: &str) {
    let written = serialise_body(&parse_body(source));
    assert_eq!(
        written, source,
        "law 2 failed: {context}, source {source:?}"
    );
}

#[test]
fn seed_is_fixed() {
    assert_eq!(SEED, 0x57E5_0000_C0DE_0001);
}

#[test]
fn law_1_parse_of_serialise_is_identity_for_generated_bodies() {
    let started = Instant::now();
    let mut rng = stream(1);
    let unknown_blocks = harvest_unknown_blocks(&mut stream(0));
    assert!(!unknown_blocks.is_empty());
    let mut seen: BTreeSet<&'static str> = BTreeSet::new();
    let mut failures = Counterexamples::default();
    for case in 0..CASES {
        let body = BodyGenerator {
            rng: &mut rng,
            unknown_blocks: &unknown_blocks,
        }
        .body();
        seen.extend(kinds(&body));
        let source = serialise_body(&body);
        if parse_body(&source) != body {
            failures.record(format!(
                "stream 1, case {case}: model {body:?}, serialised {source:?}, reparsed {:?}",
                parse_body(&source)
            ));
        }
    }
    let missing: Vec<&&str> = REQUIRED_KINDS
        .iter()
        .filter(|k| !seen.contains(**k))
        .collect();
    assert!(missing.is_empty(), "generator never produced {missing:?}");
    record_elapsed("law 1", started);
    failures.assert_none("law 1");
}

#[test]
fn law_2_serialise_of_parse_is_identity_for_random_hostile_strings() {
    let started = Instant::now();
    let mut rng = stream(2);
    for case in 0..CASES {
        let source = random_string(&mut rng, 40);
        assert_serialises_back(&source, &format!("stream 2, case {case}"));
    }
    record_elapsed("law 2 hostile", started);
}

#[test]
fn law_2_serialise_of_parse_is_identity_for_token_strings() {
    let started = Instant::now();
    let mut rng = stream(3);
    for case in 0..CASES {
        let source = token_string(&mut rng);
        assert_serialises_back(&source, &format!("stream 3, case {case}"));
    }
    record_elapsed("law 2 tokens", started);
}

#[test]
fn law_2_serialise_of_parse_is_identity_for_mutated_goldens() {
    let started = Instant::now();
    let mut rng = stream(4);
    for case in 0..CASES {
        let (name, golden) = GOLDENS[rng.below(GOLDENS.len())];
        let mut source = golden.to_owned();
        for _ in 0..1 + rng.below(3) {
            source = match rng.below(3) {
                0 => mutate_insert(&source, &mut rng),
                1 => mutate_delete(&source, &mut rng),
                _ => mutate_swap(&source, &mut rng),
            };
        }
        assert_serialises_back(&source, &format!("stream 4, case {case}, golden {name}"));
    }
    record_elapsed("law 2 mutated goldens", started);
}

#[test]
fn law_2_serialise_of_parse_is_identity_for_every_string_up_to_four_scalars() {
    let started = Instant::now();
    let strings = all_strings(HOSTILE_ALPHABET, 4);
    let expected: usize = (0..=4u32).map(|k| HOSTILE_ALPHABET.len().pow(k)).sum();
    assert_eq!(strings.len(), expected);
    for source in &strings {
        assert_serialises_back(source, "exhaustive enumeration");
    }
    record_elapsed("law 2 exhaustive", started);
}

/// The text contexts of the preservation enumeration: a paragraph style and the
/// mark (if any) wrapped around the text.
const TEXT_CONTEXTS: &[(ParagraphStyle, Option<Mark>)] = &[
    (ParagraphStyle::Body, None),
    (ParagraphStyle::Body, Some(Mark::Emphasis)),
    (ParagraphStyle::Body, Some(Mark::Underline)),
    (ParagraphStyle::Body, Some(Mark::Strike)),
    (ParagraphStyle::Poetry, None),
    (ParagraphStyle::Flush, None),
];

#[test]
fn every_short_string_is_refused_or_preserved_in_every_text_context() {
    let started = Instant::now();
    let (mut refused, mut preserved) = (0usize, 0usize);
    let mut failures = Counterexamples::default();
    for text in all_strings(HOSTILE_ALPHABET, 3) {
        for &(style, mark) in TEXT_CONTEXTS {
            let leaf = Inline::Text(text.clone());
            let content = match mark {
                Some(mark) => vec![Inline::Marked(mark, vec![leaf])],
                None => vec![leaf],
            };
            let Ok(paragraph) = Paragraph::new(style, content) else {
                refused += 1;
                continue;
            };
            preserved += 1;
            for ending in [LineEnding::None, LineEnding::Newline] {
                let body = Body::new(vec![Block::Paragraph(paragraph.clone())], ending)
                    .expect("a paragraph with non-empty text is a valid body");
                let source = serialise_body(&body);
                let reparsed = parse_body(&source);
                if reparsed != body {
                    failures.record(format!(
                        "text {text:?}, style {style:?}, mark {mark:?}, ending {ending:?}: serialised {source:?}, reparsed {reparsed:?}"
                    ));
                } else if body.visible_text() != text {
                    failures.record(format!(
                        "text {text:?}, style {style:?}, mark {mark:?}: visible text {:?}",
                        body.visible_text()
                    ));
                }
            }
        }
    }
    assert!(
        refused > 0 && preserved > 0,
        "refused {refused}, preserved {preserved}"
    );
    record_elapsed("text preservation", started);
    failures.assert_none("text preservation");
}

/// A random edit range over a visible text of `len` scalars. About one case in
/// eight is reversed and one in eight may end past the text.
fn edit_range(rng: &mut XorShift64, len: usize) -> (usize, usize) {
    let (a, b) = (rng.below(len + 2), rng.below(len + 2));
    if rng.below(8) == 0 {
        (a, b)
    } else {
        (a.min(b), a.max(b))
    }
}

/// A replacement of up to six scalars; half of them are free of the characters
/// `replace` refuses, so successful edits are common.
fn replacement(rng: &mut XorShift64) -> String {
    let text = random_string(rng, 6);
    if rng.below(2) == 0 {
        return text;
    }
    text.chars()
        .filter(|c| !['\r', '\0', '\u{FFFC}'].contains(c))
        .collect()
}

#[test]
fn edits_fail_without_change_or_round_trip_with_the_expected_text() {
    let started = Instant::now();
    let mut rng = stream(5);
    let unknown_blocks = harvest_unknown_blocks(&mut stream(0));
    let (mut succeeded, mut refused) = (0usize, 0usize);
    let mut failures = Counterexamples::default();
    for case in 0..CASES {
        let body = BodyGenerator {
            rng: &mut rng,
            unknown_blocks: &unknown_blocks,
        }
        .body();
        let original = ChapterDocument::new(random_uuid(&mut rng), None, body);
        let before: Vec<char> = original.body().visible_text().chars().collect();
        let (start, end) = edit_range(&mut rng, before.len());
        let inserted = replacement(&mut rng);
        let context = format!(
            "stream 5, case {case}, range {start}..{end}, replacement {inserted:?}, document {original:?}"
        );

        let mut edited = original.clone();
        match edited.replace(start..end, &inserted) {
            Err(error) => {
                refused += 1;
                if edited != original {
                    failures.record(format!("chapter changed by a failed edit: {context}"));
                }
                let located = start <= end && end <= before.len();
                if !located && !matches!(error, Error::InvalidLocation) {
                    failures.record(format!("{error:?} instead of InvalidLocation: {context}"));
                }
            }
            Ok(caret) => {
                succeeded += 1;
                let mut expected: String = before[..start].iter().collect();
                expected.push_str(&inserted);
                expected.extend(before[end..].iter());
                if edited.body().visible_text() != expected {
                    failures.record(format!(
                        "visible text {:?} instead of {expected:?}: {context}",
                        edited.body().visible_text()
                    ));
                }
                if caret != start + inserted.chars().count() {
                    failures.record(format!("caret {caret}: {context}"));
                }
                let reparsed = parse_chapter(edited.id(), None, &serialise_chapter(&edited));
                if reparsed != edited {
                    failures.record(format!("result does not round-trip, reparsed {reparsed:?}, edited {edited:?}: {context}"));
                }
            }
        }
    }
    assert!(
        succeeded > 0 && refused > 0,
        "succeeded {succeeded}, refused {refused}"
    );
    record_elapsed("edit closure", started);
    failures.assert_none("edit closure");
}

#[test]
fn modelled_goldens_parse_without_unknown_nodes_and_serialise_to_the_same_bytes() {
    for (name, expected_kind) in MODELLED {
        let source = GOLDENS
            .iter()
            .find(|(n, _)| n == name)
            .expect("golden listed")
            .1;
        let body = parse_body(source);
        let found = kinds(&body);
        assert!(found.contains(expected_kind), "{name}: kinds {found:?}");
        assert!(
            !found.contains("block:unknown") && !found.contains("inline:unknown"),
            "{name}: unexpected unknown node in {found:?}"
        );
        assert_eq!(serialise_body(&body), source, "{name}");
    }
}

#[test]
fn foreign_goldens_are_kept_byte_for_byte_in_unknown_nodes() {
    let foreign: Vec<&(&str, &str)> = GOLDENS
        .iter()
        .filter(|(n, _)| n.starts_with("foreign_"))
        .collect();
    assert_eq!(foreign.len(), 11);
    for (name, source) in foreign {
        let body = parse_body(source);
        let found = kinds(&body);
        assert!(
            found.contains("block:unknown") || found.contains("inline:unknown"),
            "{name}: foreign syntax was modelled: {found:?}"
        );
        assert_eq!(serialise_body(&body), *source, "{name}");
    }
}

#[test]
fn crlf_golden_really_holds_carriage_returns() {
    let source = GOLDENS
        .iter()
        .find(|(n, _)| *n == "foreign_crlf.md")
        .expect("golden listed")
        .1;
    assert!(source.contains("\r\n"), "the fixture was normalised to LF");
}

#[test]
fn every_golden_file_is_listed_once_and_each_modelled_kind_has_one() {
    let names: BTreeSet<&str> = GOLDENS.iter().map(|(n, _)| *n).collect();
    assert_eq!(names.len(), GOLDENS.len());
    assert_eq!(GOLDENS.len(), MODELLED.len() + 11);
}
