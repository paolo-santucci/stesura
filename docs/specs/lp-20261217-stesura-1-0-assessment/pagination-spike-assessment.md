# [LP-ASSESS] pagination-spike
(Saved by the orchestrator from the code-reviewer's reply, condensed.) Static reading; verdict: approve with notes, reuse layout core, rewrite widget.
Path: spikes/native-pagination/

## Findings
Reusable: line_pages.rs:21-57 (packing), incremental.rs:31-88 (stable-suffix reflow), surface.rs:74-106 (shaping cache), :146-149,372-435 (viewport paint), :112-118 (char/byte mapping). 15 unit tests.
Continuous sheets: pixels-above-lines at paragraph start works (RESULTS.md:74-81), fails only mid-paragraph. Drawing sheets BEHIND text never tested (only opaque overlay, ui.rs:66-72,234-263); try TextView snapshot_layer. No scroll/resize test. Lazy line validation may move iter_location off screen. Do not copy width polling.
Widget gaps: no preedit/surrounding text (:232-233), no accessible text, single click only, no word movement/PageUp/preferred column, fixed 400x520 Serif 18, no styles/chapters/forced break/single page, native buffer undo.
Defects not to carry: expect panic on oversized line (:100-103); full recompute per change (:74-106,340-345); cache key is text only (:82-89); reuse compares only source and height (incremental.rs:37-42); soft-wrap End affinity (inferred).
Evidence limits: timings exclude frame latency and memory; 6/6 manual checks on older surface; Wayland, IME, Orca, Flatpak unverified.

## Affected files
line_pages.rs, incremental.rs (move to core/layout crate); surface.rs (reference, rewrite in modules); line_probe.rs:5-19 (Pango adapter, PORT-04); publication.rs, publication.typ (PDF seed: no chapters, fonts, cancel or timeout; needs typst in Flatpak); tools/keyboard_smoke.py.

## Risks
High: IME and accessible text unbuilt, required for first user test; GtkAccessibleText likely needs GTK 4.14 while crates target v4_8 (Cargo.toml:13). High: pointer/keyboard behaviour must be rebuilt; own milestone. Medium: two layout engines may disagree on wrapping; widget must route edits/Undo through the session; chapter rules absent from packing model; memory unmeasured.

## Tech debt
No committed Cargo.lock, unpinned toolchain, lax clippy/fmt in spike CI; superseded pagination.rs and tag experiment; surface.rs mixes concerns; stale README/VALIDATION.

## Suggested order
Sheet experiment; continuous editor fixing Undo/offset contracts; early IME+accessibility spike for widget; move layout core with break rules; build widget; owner check.
