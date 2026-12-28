//! Pandoc conformance oracle (test only).
//!
//! Everything Stesura writes must be valid Pandoc 3.15 Markdown that Pandoc
//! reads as the model says (spec FR-58, NFR-03, MR-14). The oracle runs
//! `pandoc -f markdown -t tests/pandoc/structure.lua`, which prints one line per
//! block, and compares those lines with the same notation rendered from the
//! model. The notation is described in `structure.lua`. Smart typography is
//! not markup: both sides fold the glyphs Pandoc produces back to ASCII.
//!
//! Environment rules (FR-60, OQ-12), decided by [check_environment]:
//!
//! - `CI` set and non-empty: a missing Pandoc, or a version other than 3.15,
//!   is an error naming Pandoc.
//! - `CI` unset or empty: a missing Pandoc is a counted pass that prints
//!   [SKIP_MESSAGE]; the test is never `#[ignore]`. Another version is still an
//!   error, never a skip.
//!
//! Known limits of the notation, shared by both sides: a word that is spelled
//! exactly like a token (`Space`) is not told apart from it; a non-breaking
//! space is part of a word (Pandoc glues the words of known abbreviations such as
//! `Mr.` with one); an unknown block matches exactly one Pandoc block of any
//! kind; a paragraph that holds an unknown inline is compared as a paragraph only.

use crate::document::model::{Block, Body, Inline, Mark, ParagraphStyle, SectionId, SectionMark};
use crate::markdown::attributes;
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// The first line of `pandoc --version` the oracle accepts.
const PANDOC_VERSION_LINE: &str = "pandoc 3.15";

/// Printed when Pandoc is absent outside CI.
const SKIP_MESSAGE: &str = "pandoc 3.15 not found: conformance check not performed";

/// Glyphs Pandoc's `smart` extension produces and the text they fold to.
const SMART_GLYPHS: [(char, &str); 7] = [
    ('\u{2019}', "'"),
    ('\u{2018}', "'"),
    ('\u{201C}', "\""),
    ('\u{201D}', "\""),
    ('\u{2014}', "---"),
    ('\u{2013}', "--"),
    ('\u{2026}', "..."),
];

/// What the oracle reads from the process: the `CI` value and the Pandoc program.
///
/// Injected so that tests exercise every rule without touching the real `PATH`.
pub(crate) struct Environment {
    /// The value of `CI`; `None` when unset.
    pub(crate) ci: Option<String>,
    /// The program to run, looked up on `PATH` unless it is a path.
    pub(crate) pandoc: OsString,
}

impl Environment {
    /// The real environment: `CI` from the process and `pandoc` from `PATH`.
    pub(crate) fn from_process() -> Self {
        Self {
            ci: std::env::var("CI").ok(),
            pandoc: OsString::from("pandoc"),
        }
    }
}

/// Whether the oracle can run.
#[derive(Debug)]
pub(crate) enum Availability {
    /// Pandoc 3.15 answered; the program to run.
    Ready(OsString),
    /// Pandoc is absent outside CI; the message to print before returning.
    Skipped(&'static str),
}

/// What `pandoc --version` produced, before the rules judge it.
enum Probe {
    /// The program could not be started; the reason.
    NotRunnable(String),
    /// The first line of its output.
    Version(String),
}

/// Applies the environment rules to a probe result.
///
/// # Errors
///
/// A message naming Pandoc when it is required and absent, or when its version
/// is not 3.15 (also outside CI). `Ok(true)` means run, `Ok(false)` means skip.
fn judge(ci: Option<&str>, probe: Probe) -> Result<bool, String> {
    let in_ci = ci.is_some_and(|value| !value.is_empty());
    match probe {
        Probe::Version(line) if line == PANDOC_VERSION_LINE => Ok(true),
        Probe::Version(line) => Err(format!(
            "Pandoc 3.15 is required for the conformance check, found \"{line}\""
        )),
        Probe::NotRunnable(reason) if in_ci => Err(format!(
            "Pandoc 3.15 is required in CI and could not be started: {reason}"
        )),
        Probe::NotRunnable(_) => Ok(false),
    }
}

/// Probes `environment.pandoc` and decides whether the oracle runs.
///
/// # Errors
///
/// See [judge].
pub(crate) fn check_environment(environment: &Environment) -> Result<Availability, String> {
    let output = match Command::new(&environment.pandoc).arg("--version").output() {
        Ok(output) => output,
        Err(error) => {
            let probe = Probe::NotRunnable(error.to_string());
            judge(environment.ci.as_deref(), probe)?;
            return Ok(Availability::Skipped(SKIP_MESSAGE));
        }
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let first_line = text.lines().next().unwrap_or_default().to_owned();
    if !output.status.success() {
        return Err(format!(
            "Pandoc --version failed with {}: {first_line}",
            output.status
        ));
    }
    judge(environment.ci.as_deref(), Probe::Version(first_line))?;
    Ok(Availability::Ready(environment.pandoc.clone()))
}

/// The Pandoc program to use, or `None` after printing [SKIP_MESSAGE].
///
/// This is the entry point of every test that needs Pandoc: it returns early when
/// the tool is absent outside CI.
///
/// # Panics
///
/// When the environment rules say the check must fail (see [check_environment]).
pub(crate) fn require_pandoc() -> Option<OsString> {
    match check_environment(&Environment::from_process()) {
        Ok(Availability::Ready(pandoc)) => Some(pandoc),
        Ok(Availability::Skipped(message)) => {
            println!("{message}");
            None
        }
        Err(message) => panic!("{message}"),
    }
}

/// What the model expects of one Pandoc block line.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Expected {
    /// This exact line.
    Exact(String),
    /// A paragraph, whatever its content (it holds an unknown inline). Pandoc
    /// reads a paragraph that is only an image as a `Figure`, which counts too.
    AnyPara,
    /// One block of any kind (an unknown block).
    AnyBlock,
}

impl Expected {
    fn matches(&self, line: &str) -> bool {
        match self {
            Self::Exact(text) => text == line,
            Self::AnyPara => line.starts_with("Para[") || line == "Figure",
            Self::AnyBlock => true,
        }
    }
}

/// Renders every block of `body` in the notation of `structure.lua`.
///
/// # Errors
///
/// A message when a block holds a construct the oracle does not model yet (an
/// empty paragraph). Samples must not use it.
///
/// A stanza is a `LineBlock`: the structure writer prints that block by its tag
/// alone, so the lines are not compared.
///
/// A section break is a `HorizontalRule`, and a section marker is a paragraph that
/// holds one empty span with the identifier (`Para[Span(#s-<uuid>)[]]`): the
/// marker of the first section comes first, the marker of any other section right
/// after its break.
pub(crate) fn expected_lines(body: &Body) -> Result<Vec<Expected>, String> {
    let mut lines = Vec::with_capacity(body.blocks().len());
    if let SectionMark::Marked(id) = body.first_section() {
        lines.push(Expected::Exact(marker_line(id)));
    }
    for block in body.blocks() {
        let line = match block {
            Block::Unknown(_) => Expected::AnyBlock,
            Block::Verse(_) => Expected::Exact("LineBlock".to_owned()),
            Block::Litrpg(_) => Expected::Exact("CodeBlock".to_owned()),
            Block::SectionBreak(mark) => {
                lines.push(Expected::Exact("HorizontalRule".to_owned()));
                match mark {
                    SectionMark::Unmarked => continue,
                    SectionMark::Marked(id) => Expected::Exact(marker_line(*id)),
                }
            }
            Block::Paragraph(paragraph) => {
                let mut tokens = Vec::new();
                let mut has_unknown = false;
                render_inlines(paragraph.content(), &mut tokens, &mut has_unknown, true)?;
                // Pandoc trims the spaces at both ends of a paragraph.
                while tokens.first().is_some_and(|token| token == "Space") {
                    tokens.remove(0);
                }
                while tokens.last().is_some_and(|token| token == "Space") {
                    tokens.pop();
                }
                if tokens.is_empty() && !has_unknown {
                    return Err("an empty paragraph is not covered yet".to_owned());
                }
                let inner = tokens.join(" ");
                match (paragraph.style(), has_unknown) {
                    (_, true) => Expected::AnyPara,
                    (ParagraphStyle::Body, false) => Expected::Exact(format!("Para[{inner}]")),
                    (ParagraphStyle::Script(_), false) => unreachable!("prose has no element"),
                    (ParagraphStyle::Flush, false) => {
                        Expected::Exact(format!("Para[Span(.flush)[{inner}]]"))
                    }
                    (ParagraphStyle::Aligned(alignment), false) => {
                        Expected::Exact(format!("Para[Span(.{})[{inner}]]", alignment.word()))
                    }
                }
            }
        };
        lines.push(line);
    }
    Ok(lines)
}

/// The Pandoc line of a section marker.
fn marker_line(id: SectionId) -> String {
    format!("Para[Span(#s-{})[]]", id.uuid().hyphenated())
}

/// Appends the tokens of `content` to `tokens`: words, `Space` and one token for
/// each mark or anchor. Sets `has_unknown` when an unknown inline is met.
/// `top_level` says that `content` is the whole paragraph content, whose first and
/// last text run touch the paragraph edges.
fn render_inlines(
    content: &[Inline],
    tokens: &mut Vec<String>,
    has_unknown: &mut bool,
    top_level: bool,
) -> Result<(), String> {
    for (index, inline) in content.iter().enumerate() {
        match inline {
            Inline::Text(text) => push_text_tokens(
                &fold_smart_glyphs(text),
                tokens,
                top_level && index == 0,
                top_level && index + 1 == content.len(),
            ),
            Inline::Marked(mark, children) => {
                let name = match mark {
                    Mark::Emphasis => "Emph",
                    Mark::Strong => "Strong",
                    Mark::Underline => "Span(.underline)",
                    Mark::Strike => "Strikeout",
                };
                let mut inner = Vec::new();
                render_inlines(children, &mut inner, has_unknown, false)?;
                tokens.push(format!("{name}[{}]", inner.join(" ")));
            }
            Inline::Span(attributes, children) => {
                let mut inner = Vec::new();
                render_inlines(children, &mut inner, has_unknown, false)?;
                tokens.push(format!(
                    "Span({})[{}]",
                    pandoc_attributes(attributes.as_str()),
                    inner.join(" ")
                ));
            }
            Inline::Anchor(id) => tokens.push(format!("Span(#a-{})[]", id.uuid().hyphenated())),
            Inline::Placeholder { id, reminder } => {
                // The reminder is plain text inside the span, so it is never at a
                // paragraph edge.
                let mut inner = Vec::new();
                push_text_tokens(&fold_smart_glyphs(reminder), &mut inner, false, false);
                tokens.push(format!(
                    "Span(#p-{} .placeholder)[{}]",
                    id.uuid().hyphenated(),
                    inner.join(" ")
                ));
            }
            Inline::Footnote(words) => {
                let mut inner = Vec::new();
                render_inlines(words, &mut inner, has_unknown, false)?;
                // The words are a paragraph for Pandoc, which trims its ends.
                if inner.first().is_some_and(|token| token == "Space") {
                    inner.remove(0);
                }
                if inner.last().is_some_and(|token| token == "Space") {
                    inner.pop();
                }
                tokens.push(format!("Note[{}]", inner.join(" ")));
            }
            Inline::Unknown(_) => *has_unknown = true,
        }
    }
    Ok(())
}

/// Spells a generic attribute list in the order `structure.lua` prints it: the
/// identifier, the classes, then the key-value pairs, each in source order. A
/// quoted value is printed without its quotes.
fn pandoc_attributes(list: &str) -> String {
    let tokens = attributes::tokens(list).expect("a SpanAttributes list always tokenises");
    let mut identifier = None;
    let mut classes = Vec::new();
    let mut pairs = Vec::new();
    for token in tokens {
        match token {
            attributes::Token::Id(name) => identifier = Some(format!("#{name}")),
            attributes::Token::Class(name) => classes.push(format!(".{name}")),
            attributes::Token::Pair { key, value } => pairs.push(format!("{key}={value}")),
        }
    }
    let parts: Vec<String> = identifier.into_iter().chain(classes).chain(pairs).collect();
    parts.join(" ")
}

/// Splits text into words and `Space` tokens. Pandoc reads a run of spaces as one
/// space; any other character, a non-breaking space included, belongs to a word.
///
/// The serialiser spells a tab, and a space at either end of the paragraph, as a
/// numeric reference, which Pandoc reads as a character of a word, not as a space.
/// `leading` and `trailing` say that this text begins or ends the paragraph content.
fn push_text_tokens(text: &str, tokens: &mut Vec<String>, leading: bool, trailing: bool) {
    let chars: Vec<char> = text.chars().collect();
    let mut start = 0;
    let mut end = chars.len();
    let mut word = String::new();
    if leading {
        while start < end && chars[start] == ' ' {
            word.push(' ');
            start += 1;
        }
    }
    let mut trailing_spaces = 0;
    if trailing {
        while end > start && chars[end - 1] == ' ' {
            trailing_spaces += 1;
            end -= 1;
        }
    }
    for ch in &chars[start..end] {
        if *ch != ' ' {
            word.push(*ch);
            continue;
        }
        if !word.is_empty() {
            tokens.push(std::mem::take(&mut word));
        }
        if tokens.last().is_none_or(|token| token != "Space") {
            tokens.push("Space".to_owned());
        }
    }
    word.push_str(&" ".repeat(trailing_spaces));
    if !word.is_empty() {
        tokens.push(word);
    }
}

/// Replaces the glyphs of Pandoc's `smart` extension by their ASCII spelling,
/// as `structure.lua` does on the Pandoc side.
fn fold_smart_glyphs(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for ch in text.chars() {
        match SMART_GLYPHS.iter().find(|(glyph, _)| *glyph == ch) {
            Some((_, ascii)) => folded.push_str(ascii),
            None => folded.push(ch),
        }
    }
    folded
}

/// Runs Pandoc with `structure.lua` on `source` and returns its block lines.
///
/// # Errors
///
/// A message naming `sample` when Pandoc cannot start, exits non-zero (its
/// standard error is included, so Lua errors show) or prints invalid UTF-8.
pub(crate) fn run_pandoc(
    pandoc: &OsStr,
    sample: &str,
    source: &str,
) -> Result<Vec<String>, String> {
    let writer = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pandoc/structure.lua");
    let mut child = Command::new(pandoc)
        .args(["-f", "markdown", "-t"])
        .arg(&writer)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("sample {sample}: Pandoc could not start: {error}"))?;
    let mut stdin = child.stdin.take().expect("stdin was piped");
    let input = source.to_owned();
    // A thread feeds the input so that a large sample cannot block on a full pipe
    // while Pandoc waits for us to read its output.
    let feeder = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child
        .wait_with_output()
        .map_err(|error| format!("sample {sample}: Pandoc did not finish: {error}"))?;
    // A write error means Pandoc stopped reading; its exit status reports why.
    let _ = feeder.join();
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "sample {sample}: Pandoc exited with {}: {stderr}",
            output.status
        ));
    }
    let text = String::from_utf8(output.stdout)
        .map_err(|_| format!("sample {sample}: Pandoc printed invalid UTF-8"))?;
    Ok(text.lines().map(str::to_owned).collect())
}

/// Checks that Pandoc reads `source` as `body` says.
///
/// # Errors
///
/// A message naming `sample` with the first differing block (expected and read
/// lines), or the failure of [run_pandoc], or a construct [expected_lines] cannot render.
pub(crate) fn check_model(
    pandoc: &OsStr,
    sample: &str,
    source: &str,
    body: &Body,
) -> Result<(), String> {
    let expected = expected_lines(body).map_err(|reason| format!("sample {sample}: {reason}"))?;
    let actual = run_pandoc(pandoc, sample, source)?;
    for (index, (want, got)) in expected.iter().zip(&actual).enumerate() {
        if !want.matches(got) {
            return Err(format!(
                "sample {sample}: block {index} differs\n  model:  {want:?}\n  pandoc: {got}"
            ));
        }
    }
    if expected.len() != actual.len() {
        return Err(format!(
            "sample {sample}: the model has {} blocks and Pandoc read {}",
            expected.len(),
            actual.len()
        ));
    }
    Ok(())
}

/// Checks that Pandoc reads `source` as `body` says, where each unknown block
/// stands for any number of Pandoc blocks, none included.
///
/// For the few goldens whose foreign syntax Pandoc cuts into blocks differently
/// from the codec (see `REGION_GOLDENS` in the tests). Typed blocks must still
/// match, in order, between the regions.
///
/// # Errors
///
/// A message naming `sample` when the blocks cannot be aligned, or the failure of
/// [run_pandoc], or a construct [expected_lines] cannot render.
pub(crate) fn check_model_regions(
    pandoc: &OsStr,
    sample: &str,
    source: &str,
    body: &Body,
) -> Result<(), String> {
    let expected = expected_lines(body).map_err(|reason| format!("sample {sample}: {reason}"))?;
    let actual = run_pandoc(pandoc, sample, source)?;
    if aligns(&expected, &actual) {
        return Ok(());
    }
    Err(format!(
        "sample {sample}: the blocks cannot be aligned\n  model:  {expected:?}\n  pandoc: {actual:?}"
    ))
}

/// Whether `actual` is read from `expected` when each `AnyBlock` takes any
/// number of lines. A backtracking walk: the lists of a sample are a few entries
/// long, so the search is cheap.
fn aligns(expected: &[Expected], actual: &[String]) -> bool {
    match expected.split_first() {
        None => actual.is_empty(),
        Some((Expected::AnyBlock, rest)) => {
            (0..=actual.len()).any(|taken| aligns(rest, &actual[taken..]))
        }
        Some((first, rest)) => match actual.split_first() {
            Some((line, remaining)) => first.matches(line) && aligns(rest, remaining),
            None => false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_pandoc(ci: Option<&str>) -> Environment {
        Environment {
            ci: ci.map(str::to_owned),
            pandoc: "stesura-test-no-such-pandoc".into(),
        }
    }

    #[test]
    fn oracle_reports_missing_pandoc_in_ci() {
        let error = check_environment(&no_pandoc(Some("1"))).unwrap_err();
        assert!(error.contains("Pandoc"), "{error}");
    }

    #[test]
    fn oracle_skips_locally_with_message() {
        let outcome = check_environment(&no_pandoc(None)).unwrap();
        assert!(matches!(
            outcome,
            Availability::Skipped("pandoc 3.15 not found: conformance check not performed")
        ));
    }

    #[test]
    fn oracle_renders_model_in_lua_notation() {
        let source = "*a* [b]{.underline}\n";
        let expected = "Para[Emph[a] Space Span(.underline)[b]]";
        let lines = expected_lines(&crate::markdown::parse_body(source)).unwrap();
        assert_eq!(lines, vec![Expected::Exact(expected.to_owned())]);
        let environment = Environment::from_process();
        let Availability::Ready(pandoc) = check_environment(&environment).unwrap() else {
            return;
        };
        assert_eq!(
            run_pandoc(&pandoc, "sample", source).unwrap(),
            vec![expected]
        );
    }

    use crate::document::model::{
        Alignment, AnchorId, Block, Paragraph, ParagraphStyle, PlaceholderId, SectionId,
        SectionMark, SpanAttributes, Verse,
    };
    use crate::markdown::{parse_body, serialise_body};
    use std::fs;
    use uuid::Uuid;

    /// Chapter goldens whose unknown blocks Pandoc segments differently from the
    /// codec, with the reason. The codec cuts blocks at a blank line and keeps what
    /// it does not understand whole; Pandoc reads a footnote definition into the
    /// note, an indented line as code and a CRLF blank
    /// line as two paragraphs. Their typed blocks are still compared in order, and
    /// each unknown block stands for any number of Pandoc blocks
    /// ([check_model_regions]). [region_goldens_differ_under_the_strict_rule] fails
    /// when an entry conforms block for block, so the list cannot go stale.
    const REGION_GOLDENS: [(&str, &str); 3] = [
        (
            "foreign_crlf",
            "Pandoc splits a CRLF blank line into two paragraphs, the codec keeps one unknown block",
        ),
        (
            "foreign_footnote",
            "a footnote definition is not a Pandoc block, it becomes the note of the paragraph",
        ),
        (
            "foreign_screenplay",
            "an indented line is a Pandoc code block, the codec splits on blank lines only",
        ),
    ];

    fn chapter_goldens() -> Vec<(String, String)> {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/chapters");
        let mut goldens = Vec::new();
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            goldens.push((name, fs::read_to_string(&path).unwrap()));
        }
        goldens.sort();
        goldens
    }

    fn is_region_golden(name: &str) -> bool {
        REGION_GOLDENS.iter().any(|(region, _)| *region == name)
    }

    #[test]
    fn every_chapter_golden_is_compared_with_pandoc() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let goldens = chapter_goldens();
        let mut strict = 0;
        let mut by_region = 0;
        for (name, source) in &goldens {
            let body = parse_body(source);
            if is_region_golden(name) {
                check_model_regions(&pandoc, name, source, &body).unwrap();
                by_region += 1;
            } else {
                check_model(&pandoc, name, source, &body).unwrap();
                strict += 1;
            }
        }
        assert_eq!(strict + by_region, goldens.len());
        assert_eq!(by_region, REGION_GOLDENS.len());
        assert!(strict >= 25, "only {strict} goldens were compared strictly");
    }

    /// The body of every item file in the golden books, with its relative path:
    /// the text after the closing `+++` fence and the one blank line.
    fn golden_item_bodies() -> Vec<(String, String)> {
        let books = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/books");
        let mut bodies = Vec::new();
        // Every item folder of every golden book is listed; a missing folder is empty.
        for book in fs::read_dir(books).unwrap() {
            let book = book.unwrap().path();
            for folder in ["sections", "notes", "darlings", "loose"] {
                let Ok(entries) = fs::read_dir(book.join(folder)) else {
                    continue;
                };
                for entry in entries {
                    let path = entry.unwrap().path();
                    let text = fs::read_to_string(&path).unwrap();
                    let name = format!(
                        "{}/{folder}/{}",
                        book.file_name().unwrap().to_string_lossy(),
                        path.file_name().unwrap().to_string_lossy()
                    );
                    let after_opening = text
                        .strip_prefix("+++\n")
                        .unwrap_or_else(|| panic!("{name} has no opening fence"));
                    let (_, after_closing) = after_opening
                        .split_once("\n+++\n")
                        .unwrap_or_else(|| panic!("{name} has no closing fence"));
                    let body = after_closing.strip_prefix('\n').unwrap_or(after_closing);
                    bodies.push((name, body.to_owned()));
                }
            }
        }
        bodies.sort();
        bodies
    }

    #[test]
    fn every_golden_item_body_is_compared_with_pandoc() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let bodies = golden_item_bodies();
        assert!(bodies.len() >= 6, "only {} item bodies found", bodies.len());
        for (name, source) in &bodies {
            let body = crate::markdown::parse_item_body(source);
            check_model(&pandoc, name, source, &body).unwrap();
        }
    }

    #[test]
    fn region_goldens_differ_under_the_strict_rule() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        for (name, source) in chapter_goldens() {
            if is_region_golden(&name) {
                let result = check_model(&pandoc, &name, &source, &parse_body(&source));
                assert!(
                    result.is_err(),
                    "{name} conforms now: remove it from REGION_GOLDENS"
                );
            }
        }
    }

    #[test]
    fn a_typed_block_between_regions_must_still_match() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let source = "> quote\n\nTyped.\n\n> quote\n";
        let wrong = Body::new(
            SectionMark::Unmarked,
            vec![
                parse_body("> quote").into_single_block(),
                Block::Paragraph(
                    Paragraph::new(
                        ParagraphStyle::Body,
                        vec![Inline::Text("Other.".to_owned())],
                    )
                    .unwrap(),
                ),
                parse_body("> quote").into_single_block(),
            ],
            crate::document::model::LineEnding::Newline,
        )
        .unwrap();
        let error =
            check_model_regions(&pandoc, "typed between regions", source, &wrong).unwrap_err();
        assert!(error.contains("typed between regions"), "{error}");
    }

    #[test]
    fn a_lone_image_is_a_figure_and_matches_an_unknown_inline_paragraph() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let source = "![A cover](cover.png)\n";
        check_model(&pandoc, "lone image", source, &parse_body(source)).unwrap();
    }

    #[test]
    fn bold_samples_match_pandoc() {
        let rows = [
            ("**a**", "Para[Strong[a]]"),
            ("***x***", "Para[Strong[Emph[x]]]"),
            ("**a *b***", "Para[Strong[a Space Emph[b]]]"),
            ("*a **b***", "Para[Emph[a Space Strong[b]]]"),
            ("***a* b**", "Para[Strong[Emph[a] Space b]]"),
            ("***a** b*", "Para[Emph[Strong[a] Space b]]"),
            (
                "x **a** y *b*",
                "Para[x Space Strong[a] Space y Space Emph[b]]",
            ),
            ("**a***b*", "Para[Strong[a] Emph[b]]"),
            ("*a***b**", "Para[Emph[a] Strong[b]]"),
        ];
        for (source, notation) in rows {
            let body = parse_body(source);
            let lines = expected_lines(&body).unwrap();
            assert_eq!(
                lines,
                vec![Expected::Exact(notation.to_owned())],
                "{source}"
            );
        }
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        for (source, _) in rows {
            check_model(&pandoc, source, source, &parse_body(source)).unwrap();
        }
    }

    /// FR-04, FR-58: a stanza is one Pandoc line block, and a block with a line
    /// the codec keeps unknown is still one Pandoc block. The structure writer
    /// prints a line block as its tag alone, so the lines are not compared.
    #[test]
    fn stanza_samples_match_pandoc() {
        let stanzas = [
            ("one line", "| a", 1),
            ("two lines", "| a\n| b", 1),
            ("marks", "| *a* **b**\n| ~~c~~ [d]{.underline}", 1),
            ("two stanzas", "| a\n| b\n\n| c", 2),
        ];
        for (name, source, count) in stanzas {
            let body = parse_body(source);
            assert!(body
                .blocks()
                .iter()
                .all(|block| matches!(block, Block::Verse(_))));
            assert_eq!(
                expected_lines(&body).unwrap(),
                (0..count)
                    .map(|_| Expected::Exact("LineBlock".to_owned()))
                    .collect::<Vec<_>>(),
                "{name}"
            );
        }
        let not_canonical = [
            ("bare bar", "|"),
            ("bare bar last", "| a\n|"),
            ("two spaces", "|  a"),
            ("tab-led", "| \ta"),
        ];
        for (name, source) in not_canonical {
            let body = parse_body(source);
            assert!(matches!(body.blocks(), [Block::Unknown(_)]), "{name}");
            assert_eq!(
                expected_lines(&body).unwrap(),
                vec![Expected::AnyBlock],
                "{name}"
            );
        }
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        for (name, source, _) in stanzas {
            check_model(&pandoc, name, source, &parse_body(source)).unwrap();
        }
        for (name, source) in not_canonical {
            check_model(&pandoc, name, source, &parse_body(source)).unwrap();
        }
    }

    /// FR-06, FR-07, FR-58: the break and marker structure the codec types is the
    /// one Pandoc reads, and a misplaced marker is one block of any kind.
    #[test]
    fn section_samples_match_pandoc() {
        let first = "[]{#s-0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e}";
        let second = "[]{#s-7c1e5d20-9a34-4b8f-8e61-2d4f6a8b0c13}";
        let rule = "HorizontalRule";
        let marker = |id: &str| format!("Para[Span(#s-{id})[]]");
        let (a, b) = (
            "0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e",
            "7c1e5d20-9a34-4b8f-8e61-2d4f6a8b0c13",
        );
        let rows: Vec<(String, Vec<String>)> = vec![
            (
                "a\n\n***\n\nb".into(),
                vec!["Para[a]".into(), rule.into(), "Para[b]".into()],
            ),
            (format!("{first}\n\na"), vec![marker(a), "Para[a]".into()]),
            (first.to_owned(), vec![marker(a)]),
            (
                format!("a\n\n***\n\n{first}\n\nb"),
                vec!["Para[a]".into(), rule.into(), marker(a), "Para[b]".into()],
            ),
            (
                format!("a\n\n***\n\n{first}"),
                vec!["Para[a]".into(), rule.into(), marker(a)],
            ),
            ("a\n\n***".into(), vec!["Para[a]".into(), rule.into()]),
            (
                "a\n\n***\n\n***\n\nb".into(),
                vec!["Para[a]".into(), rule.into(), rule.into(), "Para[b]".into()],
            ),
            (
                format!("***\n\n{first}\n\n***\n\n{second}"),
                vec![rule.into(), marker(a), rule.into(), marker(b)],
            ),
        ];
        for (source, notation) in &rows {
            let lines = expected_lines(&parse_body(source)).unwrap();
            let want: Vec<Expected> = notation.iter().cloned().map(Expected::Exact).collect();
            assert_eq!(lines, want, "{source:?}");
        }
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        for (source, _) in &rows {
            check_model(&pandoc, source, source, &parse_body(source)).unwrap();
        }
        // Unknown blocks stand for whatever Pandoc reads there.
        for source in [
            format!("a\n\n{first}\n\nb"),
            format!("{first}\n\n{second}"),
            format!("*** {{#s-{a}}}"),
            format!("***\n\n[]{{#s-{}}}", a.to_uppercase()),
        ] {
            check_model(&pandoc, &source, &source, &parse_body(&source)).unwrap();
        }
    }

    #[test]
    fn span_samples_match_pandoc() {
        let rows = [
            ("[Ciao]{.nuovo}", "Para[Span(.nuovo)[Ciao]]"),
            ("[a]{#ref}", "Para[Span(#ref)[a]]"),
            // Pandoc prints the identifier first, then the classes, then the pairs.
            ("[a]{k=v .x #y}", "Para[Span(#y .x k=v)[a]]"),
            ("[a]{k=\"two words\"}", "Para[Span(k=two words)[a]]"),
            ("[a]{.p .q}", "Para[Span(.p .q)[a]]"),
            (
                "x [**b** *i*]{.x} y",
                "Para[x Space Span(.x)[Strong[b] Space Emph[i]] Space y]",
            ),
            (
                "*[a]{.x}* [*b*]{.y #z}",
                "Para[Emph[Span(.x)[a]] Space Span(#z .y)[Emph[b]]]",
            ),
            ("[a]{.x}[b]{.y}", "Para[Span(.x)[a] Span(.y)[b]]"),
        ];
        for (source, notation) in rows {
            let body = parse_body(source);
            let lines = expected_lines(&body).unwrap();
            assert_eq!(
                lines,
                vec![Expected::Exact(notation.to_owned())],
                "{source}"
            );
        }
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        for (source, _) in rows {
            check_model(&pandoc, source, source, &parse_body(source)).unwrap();
        }
    }

    #[test]
    fn placeholder_samples_match_pandoc() {
        const ID: &str = "0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e";
        let rows = [
            (
                format!("x [note]{{#p-{ID} .placeholder}} y"),
                Some(format!(
                    "Para[x Space Span(#p-{ID} .placeholder)[note] Space y]"
                )),
            ),
            (
                format!("[two words]{{#p-{ID} .placeholder}}"),
                Some(format!("Para[Span(#p-{ID} .placeholder)[two Space words]]")),
            ),
            (
                format!("[]{{#p-{ID} .placeholder}}"),
                Some(format!("Para[Span(#p-{ID} .placeholder)[]]")),
            ),
            // Every character the escape table spells for a reminder, and non-ASCII text.
            (
                format!("[a\\*b\\[c\\]\\\\\\\u{60}d\u{ab}\u{bb}]{{#p-{ID} .placeholder}}"),
                None,
            ),
        ];
        for (source, notation) in &rows {
            let body = parse_body(source);
            let lines = expected_lines(&body).unwrap();
            if let Some(notation) = notation {
                assert_eq!(lines, vec![Expected::Exact(notation.clone())], "{source}");
            }
            assert_eq!(crate::markdown::serialise_body(&body), *source);
        }
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        for (source, _) in &rows {
            check_model(&pandoc, source, source, &parse_body(source)).unwrap();
        }
    }

    #[test]
    fn footnote_samples_match_pandoc() {
        let rows = [
            (
                "a^[b *c*, **d**]e",
                "Para[a Note[b Space Emph[c] , Space Strong[d]] e]",
            ),
            ("a^[]", "Para[a Note[]]"),
            ("a^[x]^[y].", "Para[a Note[x] Note[y] .]"),
            ("*a^[*b*]*", "Para[Emph[a Note[Emph[b]]]]"),
            (
                "[^[x]y z]{.underline}",
                "Para[Span(.underline)[Note[x] y Space z]]",
            ),
            ("[^[x] y]{.flush}", "Para[Span(.flush)[Note[x] Space y]]"),
            ("a^[x]\\(b)", "Para[a Note[x] (b)]"),
            ("a^[x]\\{.b}", "Para[a Note[x] {.b}]"),
            ("a^[\\[1\\]]", "Para[a Note[[1]]]"),
        ];
        for (source, notation) in rows {
            let body = parse_body(source);
            assert_eq!(serialise_body(&body), source);
            let expected = vec![Expected::Exact(notation.to_owned())];
            assert_eq!(expected_lines(&body).unwrap(), expected, "{source}");
        }
        for (_, _, text) in AFTER_NOTE_SAMPLES {
            assert!(rows
                .iter()
                .any(|(source, _)| source.ends_with(&format!("]\\{text}"))));
        }
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        for (source, _) in rows {
            check_model(&pandoc, source, source, &parse_body(source)).unwrap();
        }
    }

    #[test]
    fn a_wrong_span_attribute_fails_the_comparison() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let model = parse_body("[a]{.x}\n");
        let error = check_model(&pandoc, "scratch", "[a]{.y}\n", &model).unwrap_err();
        assert!(error.contains("block 0 differs"), "{error}");
        let error = check_model(&pandoc, "scratch", "[a]{#y}\n", &model).unwrap_err();
        assert!(error.contains("block 0 differs"), "{error}");
    }

    #[test]
    fn a_wrong_model_fails_and_names_the_sample() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let plain = parse_body("a b\n");
        let error = check_model(&pandoc, "scratch", "*a* b\n", &plain).unwrap_err();
        assert!(error.contains("sample scratch"), "{error}");
        assert!(error.contains("block 0 differs"), "{error}");
    }

    #[test]
    fn a_block_count_mismatch_fails() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let one = parse_body("a\n");
        let error = check_model(&pandoc, "scratch", "a\n\nb\n", &one).unwrap_err();
        assert!(
            error.contains("the model has 1 blocks and Pandoc read 2"),
            "{error}"
        );
    }

    #[test]
    fn an_unknown_block_matches_any_single_block() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let source = "- one\n- two\n\nafter\n";
        check_model(&pandoc, "list", source, &parse_body(source)).unwrap();
    }

    #[test]
    fn a_paragraph_with_an_unknown_inline_is_compared_by_kind() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let source = "see [a link](http://x) here\n";
        check_model(&pandoc, "link", source, &parse_body(source)).unwrap();
    }

    #[test]
    fn smart_typography_is_folded_on_both_sides() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let source = "Don't \"say\" it -- or... \u{201C}so\u{201D} --- fin\n";
        check_model(&pandoc, "smart", source, &parse_body(source)).unwrap();
    }

    #[test]
    fn a_failing_pandoc_is_an_error_naming_the_sample() {
        let error = run_pandoc(OsStr::new("false"), "scratch", "a\n").unwrap_err();
        assert!(error.contains("sample scratch"), "{error}");
    }

    #[test]
    fn pandoc_that_cannot_start_is_an_error_naming_the_sample() {
        let error =
            run_pandoc(OsStr::new("stesura-test-no-such-pandoc"), "scratch", "a\n").unwrap_err();
        assert!(error.contains("sample scratch"), "{error}");
    }

    #[test]
    fn ci_and_another_version_fails_naming_the_version() {
        let error = judge(Some("true"), Probe::Version("pandoc 3.14".to_owned())).unwrap_err();
        assert!(
            error.contains("Pandoc") && error.contains("pandoc 3.14"),
            "{error}"
        );
    }

    #[test]
    fn locally_another_version_fails_and_does_not_skip() {
        let error = judge(None, Probe::Version("pandoc 3.14".to_owned())).unwrap_err();
        assert!(error.contains("pandoc 3.14"), "{error}");
    }

    #[test]
    fn an_empty_ci_value_behaves_as_unset() {
        assert_eq!(
            judge(Some(""), Probe::NotRunnable("absent".to_owned())),
            Ok(false)
        );
        assert!(judge(Some("1"), Probe::NotRunnable("absent".to_owned())).is_err());
    }

    #[test]
    fn version_3_15_runs() {
        assert_eq!(
            judge(Some("1"), Probe::Version("pandoc 3.15".to_owned())),
            Ok(true)
        );
    }

    /// One paragraph of plain text as a body.
    fn plain_body(texts: &[&str]) -> Body {
        let blocks = texts
            .iter()
            .map(|text| {
                Block::Paragraph(
                    Paragraph::new(ParagraphStyle::Body, vec![Inline::Text((*text).to_owned())])
                        .unwrap(),
                )
            })
            .collect();
        Body::new(
            SectionMark::Unmarked,
            blocks,
            crate::document::model::LineEnding::Newline,
        )
        .unwrap()
    }

    /// Prose that Pandoc 3.15 reads as markup unless it is escaped. Each sample is
    /// serialised, read by Pandoc as the visible text, and parsed back equal.
    /// One sample for every character of every row of the escape table: the row id,
    /// the character the sample exercises and a paragraph that holds it.
    const RULE_SAMPLES: [(&str, char, &str); 28] = [
        ("always", '\\', "a \\ b"),
        ("always", '*', "a * b"),
        ("always", '_', "snake_case"),
        ("always", '[', "a [b"),
        ("always", ']', "a b]"),
        ("always", '<', "a <b>"),
        ("always", '`', "a `b"),
        ("adjacent-same", '~', "a~~b"),
        ("adjacent-same", '+', "a++b"),
        ("ampersand", '&', "AT&T"),
        ("opener", '~', "a ~x~ b"),
        ("opener", '^', "a ^x^ b"),
        ("opener", '$', "a $x$ b"),
        ("citation", '@', "a @name b"),
        ("paragraph-start", '#', "# x"),
        ("paragraph-start", '>', "> x"),
        ("paragraph-start", '-', "- x"),
        ("paragraph-start", '+', "+ x"),
        ("paragraph-start", '=', "= x"),
        ("paragraph-start", '|', "| x"),
        ("paragraph-start", ':', ": x"),
        ("paragraph-start", '%', "%x"),
        ("list-marker", '.', "1. x"),
        ("list-marker", ')', "a) x"),
        ("space-edge", ' ', " x "),
        ("tab", '\t', "a\tb"),
        ("opener", '^', "a ^[x] b"),
        ("opener", '$', "$$ x $$"),
    ];

    /// The same for the row that needs a footnote before the text.
    const AFTER_NOTE_SAMPLES: [(&str, char, &str); 2] =
        [("after-note", '(', "(b)"), ("after-note", '{', "{.b}")];

    /// More prose Pandoc reads as markup unless it is escaped: the rest of the
    /// candidates of MR-22.
    const EXTRA_ESCAPED_PROSE: [&str; 10] = [
        "(i) x", "(1) x", "(@) x", "(#) x", "mix. x", "IV) x", "A.", "---", "___", "***",
    ];

    #[test]
    fn every_character_of_the_escape_table_has_an_oracle_sample() {
        let samples = RULE_SAMPLES.iter().chain(&AFTER_NOTE_SAMPLES);
        let mut covered: Vec<(&str, char)> = samples.map(|s| (s.0, s.1)).collect();
        let mut table = crate::markdown::escape::rule_coverage();
        covered.sort_unstable();
        covered.dedup();
        table.sort_unstable();
        assert_eq!(covered, table);
    }

    #[test]
    fn the_parser_reads_the_table_the_serialiser_writes() {
        let samples = RULE_SAMPLES.iter().map(|s| s.2).chain(EXTRA_ESCAPED_PROSE);
        for text in samples {
            let body = plain_body(&[text]);
            let source = serialise_body(&body);
            assert_ne!(source, format!("{text}\n"), "{text} is escaped");
            assert_eq!(parse_body(&source), body, "{text}");
            // Without its first backslash the source is not the table's spelling, so
            // the parser keeps it as unknown bytes instead of reading the same text.
            if source.contains('\\') {
                let bare = source.replacen('\\', "", 1);
                assert_ne!(parse_body(&bare), body, "{text}");
            }
        }
    }

    #[test]
    fn escaped_prose_is_read_by_pandoc_as_text() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let samples = RULE_SAMPLES.iter().map(|s| s.2).chain(EXTRA_ESCAPED_PROSE);
        for text in samples {
            let body = plain_body(&[text]);
            let source = serialise_body(&body);
            check_model(&pandoc, text, &source, &body).unwrap();
        }
    }

    #[test]
    fn body_initial_and_item_fence_prose_is_read_as_text() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        for texts in [&["%x"][..], &["a", "%x"], &["a", "+++", "b"], &["+++"]] {
            let body = plain_body(texts);
            let source = serialise_body(&body);
            check_model(&pandoc, &texts.join(" / "), &source, &body).unwrap();
            assert_eq!(parse_body(&source), body, "{texts:?}");
        }
    }

    #[test]
    fn candidates_pandoc_does_not_require_are_not_escaped() {
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let plain = [
            "it's -- \"ok\"...",
            "a ~ b ~ c",
            "a ^ b ^ c",
            "a $ b $ c",
            "mail a@b.c",
            "a | b",
            "ab. x",
            "x:::y",
            "a #b",
            "a=b",
        ];
        for text in plain {
            let body = plain_body(&[text]);
            let source = serialise_body(&body);
            assert_eq!(source, format!("{text}\n"), "{text}");
            check_model(&pandoc, text, &source, &body).unwrap();
            assert_eq!(parse_body(&source), body, "{text}");
        }
    }

    /// A seeded xorshift generator: the corpus is the same on every run.
    struct Seed(u64);

    impl Seed {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, bound: usize) -> usize {
            usize::try_from(self.next() % bound as u64).unwrap()
        }
    }

    /// One word: letters, sometimes an apostrophe, a quoted word, a dash or an
    /// ellipsis. The first character is a letter, so no word opens a block.
    fn word(seed: &mut Seed) -> String {
        const SYLLABLES: [&str; 8] = ["ka", "ro", "mi", "tu", "ne", "\u{e9}l", "sa", "b\u{fc}n"];
        let mut word = String::new();
        for _ in 0..=seed.below(3) {
            word.push_str(SYLLABLES[seed.below(SYLLABLES.len())]);
        }
        match seed.below(8) {
            0 => word = format!("ka'{word}"),
            1 => word = format!("\"{word}\""),
            2 => word.push_str("..."),
            3 => word.push_str("--end"),
            4 => word.push(','),
            _ => {}
        }
        word
    }

    fn words(seed: &mut Seed, minimum: usize, spread: usize) -> String {
        let count = minimum + seed.below(spread);
        let list: Vec<String> = (0..count).map(|_| word(seed)).collect();
        list.join(" ")
    }

    /// Fresh identifiers for the generated anchors and placeholders.
    struct Serials {
        anchor: u128,
        placeholder: u128,
        section: u128,
    }

    /// Attribute lists of the generated spans.
    const SPAN_LISTS: [&str; 3] = [".dialogue", "lang=it", ".a .b"];

    /// A span of the generated corpus.
    fn generated_span(seed: &mut Seed) -> Inline {
        let attributes = SPAN_LISTS[seed.below(SPAN_LISTS.len())].to_owned();
        Inline::Span(
            SpanAttributes::new(attributes).expect("the list is generic"),
            vec![Inline::Text(words(seed, 1, 3))],
        )
    }

    /// Text, then alternately a marked run, an anchor, a placeholder or a span and
    /// more text, always separated by spaces so that no two marked siblings touch.
    fn generated_paragraph(seed: &mut Seed, serials: &mut Serials) -> Block {
        const MARKS: [Mark; 4] = [Mark::Emphasis, Mark::Strong, Mark::Underline, Mark::Strike];
        let mut content = vec![Inline::Text(words(seed, 1, 4) + " ")];
        for _ in 0..seed.below(4) {
            let inline = match seed.below(9) {
                0 => {
                    serials.anchor += 1;
                    Inline::Anchor(AnchorId::from_uuid(Uuid::from_u128(serials.anchor)))
                }
                1 | 2 => {
                    serials.placeholder += 1;
                    let reminder = if seed.below(4) == 0 {
                        String::new()
                    } else {
                        words(seed, 1, 3)
                    };
                    Inline::Placeholder {
                        id: PlaceholderId::from_uuid(Uuid::from_u128(serials.placeholder)),
                        reminder: reminder.into(),
                    }
                }
                3 => generated_span(seed),
                4 => Inline::Marked(
                    Mark::Strong,
                    vec![Inline::Marked(
                        Mark::Emphasis,
                        vec![Inline::Text(words(seed, 1, 3))],
                    )],
                ),
                5 => {
                    let mut words = vec![Inline::Text(words(seed, 1, 4) + " ")];
                    let mark = MARKS[seed.below(MARKS.len())];
                    words.push(Inline::Marked(mark, vec![Inline::Text(word(seed))]));
                    Inline::Footnote(words)
                }
                _ => {
                    let mark = MARKS[seed.below(MARKS.len())];
                    Inline::Marked(mark, vec![Inline::Text(words(seed, 1, 3))])
                }
            };
            content.push(inline);
            content.push(Inline::Text(format!(" {} ", words(seed, 1, 3))));
        }
        if let Some(Inline::Text(last)) = content.last_mut() {
            last.truncate(last.trim_end().len());
        }
        let style = match seed.below(6) {
            0 => ParagraphStyle::Flush,
            1 => ParagraphStyle::Aligned(Alignment::ALL[seed.below(4)]),
            _ => ParagraphStyle::Body,
        };
        Block::Paragraph(Paragraph::new(style, content).unwrap())
    }

    /// A stanza of one to three lines of words.
    fn generated_stanza(seed: &mut Seed) -> Block {
        let lines = (0..=seed.below(3))
            .map(|_| vec![Inline::Text(words(seed, 1, 4))])
            .collect();
        Block::Verse(Verse::new(lines).unwrap())
    }

    /// A section break, marked or not.
    fn generated_break(seed: &mut Seed, serials: &mut Serials) -> Block {
        if seed.below(2) == 0 {
            return Block::SectionBreak(SectionMark::Unmarked);
        }
        serials.section += 1;
        Block::SectionBreak(SectionMark::Marked(SectionId::from_uuid(Uuid::from_u128(
            serials.section,
        ))))
    }

    /// Names the kinds of typed node a list of inlines holds.
    fn note_inline_kinds(content: &[Inline], found: &mut std::collections::BTreeSet<&'static str>) {
        for inline in content {
            match inline {
                Inline::Text(_) => {}
                Inline::Marked(mark, children) => {
                    found.insert(match mark {
                        Mark::Emphasis => "emphasis",
                        Mark::Strong => "strong",
                        Mark::Underline => "underline",
                        Mark::Strike => "strike",
                    });
                    note_inline_kinds(children, found);
                }
                Inline::Span(_, children) => {
                    found.insert("span");
                    note_inline_kinds(children, found);
                }
                Inline::Placeholder { reminder, .. } => {
                    found.insert(if reminder.is_empty() {
                        "placeholder without text"
                    } else {
                        "placeholder with text"
                    });
                }
                Inline::Anchor(_) => {
                    found.insert("anchor");
                }
                Inline::Footnote(_) => {
                    found.insert("footnote");
                }
                Inline::Unknown(_) => {}
            }
        }
    }

    #[test]
    fn generated_corpus_matches_pandoc() {
        const BATCHES: usize = 10;
        const PARAGRAPHS_PER_BATCH: usize = 100;
        let Some(pandoc) = require_pandoc() else {
            return;
        };
        let mut seed = Seed(0x05EE_D0A1_5EED);
        let mut serials = Serials {
            anchor: 0,
            placeholder: 1 << 64,
            section: 2 << 64,
        };
        let mut paragraphs = 0;
        let mut found = std::collections::BTreeSet::new();
        for batch in 0..BATCHES {
            let mut blocks: Vec<Block> = Vec::new();
            for _ in 0..PARAGRAPHS_PER_BATCH {
                let paragraph = generated_paragraph(&mut seed, &mut serials);
                if let Block::Paragraph(inner) = &paragraph {
                    match inner.style() {
                        ParagraphStyle::Flush => drop(found.insert("flush")),
                        ParagraphStyle::Aligned(_) => drop(found.insert("aligned")),
                        ParagraphStyle::Body | ParagraphStyle::Script(_) => {}
                    }
                    note_inline_kinds(inner.content(), &mut found);
                }
                blocks.push(paragraph);
                paragraphs += 1;
                match seed.below(12) {
                    0 => {
                        blocks.push(generated_stanza(&mut seed));
                        found.insert("stanza");
                    }
                    1 => {
                        let section_break = generated_break(&mut seed, &mut serials);
                        found.insert(match section_break {
                            Block::SectionBreak(SectionMark::Marked(_)) => "marked break",
                            _ => "unmarked break",
                        });
                        blocks.push(section_break);
                    }
                    _ => {}
                }
            }
            let first_section = if batch == 0 {
                serials.section += 1;
                found.insert("first section marker");
                SectionMark::Marked(SectionId::from_uuid(Uuid::from_u128(serials.section)))
            } else {
                SectionMark::Unmarked
            };
            let body = Body::new(
                first_section,
                blocks,
                crate::document::model::LineEnding::Newline,
            )
            .unwrap();
            let source = serialise_body(&body);
            check_model(&pandoc, &format!("generated batch {batch}"), &source, &body).unwrap();
            assert_eq!(parse_body(&source), body, "generated batch {batch}");
        }
        assert_eq!(paragraphs, BATCHES * PARAGRAPHS_PER_BATCH);
        for kind in [
            "emphasis",
            "strong",
            "underline",
            "strike",
            "span",
            "anchor",
            "footnote",
            "placeholder with text",
            "placeholder without text",
            "flush",
            "aligned",
            "stanza",
            "marked break",
            "unmarked break",
            "first section marker",
        ] {
            assert!(
                found.contains(kind),
                "the corpus never held {kind}: {found:?}"
            );
        }
    }
}
