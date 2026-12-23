# Pandoc

Source: Pandoc User's Guide, release 3.15, copied in full with its license
in [`pandoc/`](pandoc/) (GPL-2.0-or-later; see [`pandoc/SOURCE.md`](pandoc/SOURCE.md)).
Kind: open source, copied. Checked on 2026-12-22 by searching the manual text.

## Why Stesura cares

ADR-15 (book format) uses a Pandoc-compatible Markdown subset, so that
Pandoc-based tools can read a manuscript. Read the manual when you change the
grammar, the escape table or an export.

## What the manual says about our constructs

- **Underline:** the manual documents `[text]{.underline}` (extension
  `bracketed_spans`), or `<span class="underline">` with `native_spans`.
  It does not mention `<u>` and has no `==highlight==` syntax.
- **Strike:** `~~text~~` (extension `strikeout`).
- **Attributes:** `{#id .class}` after headings (`header_attributes`),
  on spans, divs (`fenced_divs`) and code. This is the origin of our
  `[]{#a-<uuid>}` anchors.
- **Raw HTML:** the `raw_html` extension keeps HTML in the source and
  passes it only to HTML output. This is why Stesura avoids HTML in the
  manuscript (spec line 92).
- **Footnotes:** extension `footnotes`.
- **Not documented:** Obsidian block IDs (`^id`) are not Pandoc syntax.
  Pandoc would read them as plain text.

## Reading tips

- Search `MANUAL.md` for `### Extension:` to find each syntax rule.
- Extensions can be switched per format (`markdown+ext-ext`), so always
  check which extension a construct belongs to.
- The development container has the same Pandoc release (`PANDOC_VERSION` in
  `container/Containerfile`; change it together with this copy). Containers
  created from an older image lack it. Check any behaviour the manual does not
  state with a real run: `pandoc -f markdown -t html sample.md`.

## The conformance oracle

`crates/stesura-core/src/markdown/pandoc_oracle.rs` (test only) checks that
Pandoc reads what Stesura writes as the model says (spec FR-58, MR-14). It runs
`pandoc -f markdown -t crates/stesura-core/tests/pandoc/structure.lua` and
compares the output with the same notation rendered from the model.

- **Lua writer.** `structure.lua` prints one line per top-level block:
  `Para[...]` for a paragraph, the Pandoc tag alone for any other block. Inside
  a paragraph it prints tokens joined by one space: a word, `Space`,
  `Tag[...]` for a formatted run (`Emph`, `Strikeout`), and
  `Span(#id .class)[...]` for a span (an anchor is `Span(#a-<uuid>)[]`; Pandoc's
  `Underline` is written `Span(.underline)[...]`). Example:
  `*a* [b]{.underline}` reads as `Para[Emph[a] Space Span(.underline)[b]]`.
- **Smart typography.** Pandoc's `smart` extension is on in `markdown`: it
  turns `"`, `'`, `--`, `---` and `...` into typographic glyphs and makes
  `Quoted` nodes. These are not markup. The Lua writer folds the glyphs back
  to ASCII and writes `Quoted` as its quote characters glued to the words; the
  Rust side folds the model text the same way, so the escape table never
  escapes quotes, dashes or dots. Pandoc also glues the words after known
  abbreviations (`Mr.`) with a non-breaking space; the oracle keeps that space
  inside the word, so samples must not use such abbreviations.
- **Comparison rules.** An unknown block matches exactly one Pandoc block of any
  kind. A paragraph that holds an unknown inline is compared as a paragraph only.
  A link-reference or footnote definition is not a Pandoc block, and a lone image
  is a `Figure`, so goldens with those stay in `DEFERRED_GOLDENS` until the
  model and Pandoc agree. A deferred golden that starts to conform fails a test,
  so the list shrinks and never goes stale.
- **Skip rules (FR-60, OQ-12).** The oracle needs the first line of
  `pandoc --version` to be `pandoc 3.15`. With `CI` set and non-empty, a missing
  Pandoc fails with a message naming Pandoc. With `CI` unset or empty, a missing
  Pandoc prints `pandoc 3.15 not found: conformance check not performed` and the
  test returns; it is counted as passed and never `#[ignore]`. Another version
  fails in both cases and names the version.
- **Escape table (FR-24, MR-22).** The candidates were run through Pandoc 3.15
  with `structure.lua`. Pandoc reads these as markup, so `RULES` escapes them:
  `~x~`, `^x^`, `$x$` and `$$ x $$`, `^[x]`, `@name` and `-@name` (also `_@b`),
  a first-paragraph `%x` (a title block that Pandoc swallows), a paragraph that is
  `---`, `___` or `***` (a rule), `| x` (a line block), `1.`, `a)`, `(i)`, `(1)`,
  `(@)`, `(#)`, `mix.`, `IV)` and `A.` or `A.  x` (list markers). `&#32;` and
  `&#9;` are read as characters of a word, not as spaces, so the model side
  of the oracle does the same for them. Pandoc did **not** require, and the
  table does not escape: quotes, apostrophes, `--`, `---` and `...` inside a
  line (smart typography); `a ~ b ~ c`, `a ^ b ^ c`, `a $ b $ c` and `$5` as a lone
  closer or opener without a partner (still escaped when a non-space follows,
  because the table sees one run and not its partner); `a@b.c` and `1@b`
  (an e-mail address is not a citation); `a | b`; `|x`, `-x` (the table still
  escapes these first characters: it does not look at the next one); `x:::y`;
  `a #b`; `a=b`; `+++` inside a paragraph (a body paragraph that is exactly
  `+++` is escaped by the first-character rule, so the item file fence stays
  unique); `Mix. x`, `civil. x` and `ab. x` (not valid list markers, except
  that `civil.` is escaped like a Roman numeral because the table matches
  Roman letters without validating them); `1.2`; and a `%` that does not begin the
  body (the table escapes every paragraph-initial `%`: it does not know which
  paragraph is first).
- **CI step (OQ-30, OQ-33).** The `checks` job installs Pandoc 3.15 from the release
  archive, verified against a pinned SHA-256, before the counted core tests. A later
  step runs `markdown::pandoc_oracle` and fails if the log shows
  `conformance check not performed`, because FR-60 lets the oracle pass silently
  when Pandoc is missing and `CI` is unset. The workflow never sets or unsets
  `CI` (a contract test checks it). The end-to-end run of this step on GitHub is
  PENDING until the owner authorizes a push; locally the oracle ran against a real
  Pandoc 3.15 (31 oracle tests).
- **Process layout (OQ-19).** Each golden runs in its own Pandoc process. The
  generated corpus runs in batches of 100 paragraphs. Document-start rules
  (a leading `%`, `---`) run as single samples.
