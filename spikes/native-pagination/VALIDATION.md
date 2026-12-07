# Local validation (GNOME session)

Only use the synthetic fixture. No manuscript file is modified. Commands are run from spikes/native-pagination on branch spike/native-pagination.

## Automated diagnostics

    cargo test --no-default-features
    cargo test
    cargo run -- --smoke
    cargo run -- --geometry
    cargo run -- --line-probe
    cargo run --release -- --benchmark

CI can run these without a real GNOME session; only run locally if CI is unavailable or to compare platform geometry. `--geometry` reports whether a single physical gap is possible with the tested tags. A false result is informative. `--line-probe` is layout-only. Record exact versions and terminal output.

## Manual GNOME checks

Run `cargo run --release` in a GNOME Wayland session. This is the original paragraph-tag editor; no expectation that a long paragraph splits or that facing pages exist.

| ID | Action | Expected for this experiment |
| --- | --- | --- |
| M1 | Type at a displayed gutter; Backspace; Undo/Redo | No missing or duplicated text; cursor remains logical. |
| M2 | Shift+Down repeatedly across a gutter; copy/paste | Entire text selection, no synthetic page characters. |
| M3 | Select text, Ctrl+Shift+P twice | Selection and cursor preserved; keyboard focus returns/remains usable. |
| M4 | Resize window with caret near a gutter | Text remains readable; record jump, overlap or mismatch. |
| M5 | IME compose accented/decomposed text (or configured Japanese IME) | Preedit and commit work; undo does not corrupt text. |
| M6 | With Orca enabled, navigate and select across a gutter | Correct text and caret announcements; record issues. |
| M7 | Run cargo run --release -- --large; type near start/middle/end | Report perceived stalls and status timings; these are not frame-latency measurements. |

Return PASS/FAIL/NOT RUN for M1-M7 and notes, especially if selection, focus or layout break. Record OS, GNOME/GTK versions, display backend, machine and scale; no private manuscript or screenshot necessary.

## Required next candidate before architecture closure

The line placement experiment proves only text coverage, line breaks and facing-page coordinates. A native paginated surface must be compared with the paragraph-tag candidate. It needs one logical selection/caret, line-level layout including hit testing, native IME and clipboard, keyboard navigation, Undo/Redo, accessible text, and incremental reflow. Prototype and test those independently before choosing the production editing surface. Typst needs multipage, font embedding, exact preview/PDF consistency, screenplay and Flatpak offline tests.

## Editable facing-page experiment (preferred local manual target after green CI)

    cargo run --release -- --surface

Run in GNOME Wayland, with synthetic content only. Page one is right-hand; page two and three form a spread. Test typing at a within-paragraph page break, Backspace/Delete, Shift+arrows across pages, Ctrl+C/X/V, Ctrl+Z/Shift+Z, Ctrl+Shift+P to continuous and back. Confirm no loss of text or selection and caret visibility. Test composing accented letters. Full IME preedit and Orca are intentionally missing; do not score them PASS just because simple commits work. Record exact failed actions or a short screen recording. This is not a candidate for use on an actual book.

The automated X11 keyboard smoke (tools/keyboard_smoke.py) supersedes manual testing of the same basic key sequence when green. Local tests should target real Wayland rendering, native selection/scroll behavior, IME and accessibility rather than duplicating CI. The custom candidate deliberately lacks full preedit/Orca support; those are engineering blockers, not tests to burden the user with yet.

Performance diagnostic: run cargo run --release -- --line-benchmark to compare line-level cached and full plans. The visible prototype still reshapes the small fixture synchronously. Do not feed real long manuscripts into it until viewport virtualization and incremental layout integration are implemented.

Integrated candidate: `cargo run --release -- --surface-large` opens a synthetic 150k-word manuscript. Try a short insertion at Ctrl+Home, after scrolling to the middle, and Ctrl+End. Check the visible page and scroll position, not a millisecond threshold. The automated large smoke checks bounded drawing and source coverage separately.
