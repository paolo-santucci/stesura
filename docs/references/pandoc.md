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
