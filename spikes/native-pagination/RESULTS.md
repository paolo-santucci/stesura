# Validation log — 2026-12-07

## Status

Partial experimental evidence only; SP-01 and SP-05 remain open. The table immediately below records the current confirmed status, superseding historical entries.

| Check | Result |
| --- | --- |
| Native Pango runtime (standalone measurement probe) | PASS |
| Cold/warm measurement equivalence | PASS |
| Unicode insertion, one new measurement | PASS |
| Cached edited measurements vs full recomputation | PASS |
| Rust compilation, 15 unit tests, GTK smoke and Rust benchmarks | PASS in CI |
| True visual-line gaps with GtkTextTag padding | Unsupported by tested GTK4 geometry |
| Editable facing pages, shared buffer, X11 keyboard/clipboard E2E | PASS in CI (limited scope) |
| Typst export, 6 × 9 in, embedded font, extracted text | PASS in CI (one page) |
| Integrated long editable viewport | CI in progress at f2537141 |
| GNOME Wayland, Orca, IME, Flatpak | Not run |

The execution container is Debian 13, x86_64, AMD EPYC 9V74, five visible CPUs, Pango 1.56.3, Noto Serif. It has no rustc, cargo, GTK 4/libadwaita development libraries or Typst; external network DNS failed. GitHub Actions reported zero runs for both push and pull_request for the initial prototype commit fedb69fb06f70b27316df47122af08819a37d5ae. No claim is made that CI succeeded.

## Actual Pango-only probe

One run of the standalone Python ctypes probe against libpango and libpangocairo (same font size, width, wrapping and paragraph spacing as the prototype, but outside GTK). The corpus is synthetic, intentionally repetitive with unique numeric prefixes; timings are exploratory, not a performance threshold.

| Metric | Observed |
| --- | ---: |
| Words | 150,043 |
| Logical paragraphs including blanks | 5,663 |
| Width / font | 592 px / 18 px |
| Cold unique measurements | 2,832 |
| Cold measurement pass | 501.97 ms |
| Warm measurement pass | 0.96 ms |
| Warm cache misses | 0 |
| Edited measurement pass | 11.92 ms |
| Edited cache misses | 1 |
| Full measurement after edit | 492.24 ms |
| Independent reference page count | 809 -> 810 |

The cached measurement output exactly matched the full recomputation. This establishes that paragraph measurement reuse is promising, not that GtkTextView's geometry is accurate or editing is responsive. The probe's reference paginator is independent Python code, not the Rust implementation. Timings exclude GTK tags, GTK layout, input, painting and frame latency.

Reproduce on Linux with Python 3 and the Pango/PangoCairo runtime libraries:

    python3 tools/pango_probe.py

The Rust benchmark in the workflow checks the prototype's own measurement path separately. Neither the Rust benchmark nor the GTK smoke test was executed locally.

## CI evidence — prototype commit b100361

[GitHub Actions run 47904540195](https://github.com/paolo-santucci/stesura/actions/runs/47904540195), job 146925652520, completed successfully. This supersedes the earlier missing-CI status, not the local environment limitations.

- Seven Rust unit tests passed with and without GUI; native GTK buffer smoke passed; Clippy step succeeded.
- Rust/Pango release benchmark: 150,043 words; 2,832 initial measurements; 208.76 ms cold, 2.43 ms warm, 4.05 ms edited; one newly measured paragraph; 708 -> 709 estimated pages. Different fonts/environment explain why estimated counts need not match the earlier Python probe. These are not end-to-end UI timings.
- Typst 0.13.1 generated a one-page 432 x 648 pt PDF. Extracted text contains the expected Italian prose and literal Typst-like input. Existing-output refusal check passed. No claim about KDP certification, all fonts or preview consistency.
- Xvfb job logged missing accessibility bus and software rendering warnings. Orca, IME and real GNOME session remain unverified.

## Local GTK 3 diagnostic (not a GTK 4 result)

Realized GtkTextView with seven wrapped rows in one paragraph plus a second paragraph; y positions initially 0, 19, 38, 57, 76, 95, 114, 133 px. Applying 90 px pixels-above-lines to the third wrapped row left every position unchanged. Applying it at the paragraph start moved every row by 90 px. pixels-inside-wrap at the third wrapped row did nothing; at the paragraph start it increased every wrapped-line gap by 90 px. None produced the required single gap after the second row. Tag removal restored geometry. GTK 3 is only corroboration; the GTK 4 realized diagnostic is the decisive version-specific experiment.

## Decision boundary

GTK/Pango and Typst remain the approved architecture. Paragraph-tag pagination is not a production candidate for true within-paragraph page breaks or facing pages. Do not select a custom editing widget solely from a layout-only test: native editing, IME, accessibility, clipboard, selection, undo, keyboard navigation and a performance comparison must be demonstrated first. See VALIDATION.md. SP-01 and SP-05 remain open.

## Third experiment

Native GTK drawing surface shares a GtkTextBuffer with a standard GtkTextView; Pango visual lines are drawn on facing pages and the smoke exercises cross-page hit/selection, IM commit signal and undo. CI results must be checked before scoring this experiment. No full IME, accessibility, incremental reshaping or full keyboard behavior is claimed.

## CI evidence — geometry and line placement, commit 336424c

[GitHub Actions run 47906240786](https://github.com/paolo-santucci/stesura/actions/runs/47906240786), job 146931417954, completed successfully. 11 unit tests passed (both feature sets), GTK buffer smoke and Pango/Rust line-level probe passed. Clippy succeeded with a style warning (subsequently addressed).

Realized GTK 4 geometry: first six visual-line y positions 0,17,34,51,68,85 px. Desired gap after the second row: 0,17,124,141,158,175. Results:

| Tag application | Observed y positions |
| --- | --- |
| pixels-above-lines on third row | 0,17,34,51,68,85 |
| pixels-above-lines on paragraph start | 90,107,124,141,158,175 |
| pixels-inside-wrap on third row | 0,17,34,51,68,85 |
| pixels-inside-wrap on paragraph start | 0,107,214,321,428,535 |

None produced the required single gap. GtkTextView paragraph padding tags are rejected as the final implementation of within-paragraph pagination. This is not a rejection of GtkTextView for the continuous view or GtkTextBuffer for shared editing state.

Line-level Rust/Pango probe: 3,808 UTF-8 bytes, 63 shaped lines, 11 pages; edited 3,822 bytes, 63 lines, 11 pages. Both had exact source coverage and a break inside the long paragraph; facing-page coordinate tests passed. This validates layout placement, not editing or bidi caret movement.

A separate real-keyboard X11 E2E script has been added for the facing-page candidate; its results are pending.

## CI evidence — editable facing surface, commit f9b63a5

[GitHub Actions run 47906915324](https://github.com/paolo-santucci/stesura/actions/runs/47906915324), job 146933759837, succeeded. The realized facing surface smoke passed: cross-page Pango hit/selection, shared native buffer, IM commit signal, Undo/Redo, exact source coverage. The publication PDF checks now verify 432 x 648 pt geometry and font embedding via pdffonts. Clippy had style warnings; these are not test failures. Full IME preedit, AT-SPI/Orca and real keyboard E2E are distinct checks; only the synthetic commit signal was exercised in this run.

Added the line-level incremental reference benchmark; results pending. This is not yet wired into the visible facing-page surface.

## CI evidence — keyboard and line-level incremental layout

- [Geometry and line layout](https://github.com/paolo-santucci/stesura/actions/runs/47906240786): GTK4 visual-line gap diagnostic is negative; exact source coverage and facing page geometry pass.
- [Editable facing-page surface](https://github.com/paolo-santucci/stesura/actions/runs/47906915324): realized Pango drawing, hit testing, shared buffer/selection and undo/redo pass; IM commit signal only.
- [Real X11 keyboard/clipboard E2E](https://github.com/paolo-santucci/stesura/actions/runs/47907391261): keyboard selection, clipboard, view switch, typing, Undo/Redo pass. Typst one-page 6 × 9 in PDF, embedded font, literal text and refusal to overwrite pass.
- [Line-level reflow](https://github.com/paolo-santucci/stesura/actions/runs/47908032367): 15 unit tests pass; 150,043-word synthetic corpus (19,818 lines, 708 pages), 268.59 ms cold, 3.11 ms warm, 5.79/3.35/2.92 ms start/middle/end edit. Exact full-plan equivalence and one cache miss for each edit. No stable suffix for these particular mutations; stable suffix reuse is covered by targeted unit tests. Timings exclude GTK rendering.

The local standalone test's page count and time cannot be directly compared with CI due to different fonts, environments and layout stages. The line-level benchmark's timings are not a responsiveness guarantee.

## Integrated candidate

The integrated viewport smoke and latest CI are pending at f2537141. See [run 47909052258](https://github.com/paolo-santucci/stesura/actions/runs/47909052258). The viewport uses GtkDrawingArea, GTK adjustments/scrollbars and PangoCairo, not a fully compliant custom GTK text widget. It retains all shaped paragraph layouts and scans metadata on edit; no complete IME or AT-SPI support. See DEVELOPMENT.md for the recommendation and gates.
