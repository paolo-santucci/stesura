# Stesura — Development

Technical memory of the project. Record approved architecture decisions, their validation status, and results of technical spikes here. Apply TDD, Clean Code, SOLID and SLAP; follow the GNOME Human Interface Guidelines.

## ADR-03 / ADR-05 — Native editing and typesetting architecture

- **Date:** 2026-12-07
- **Status:** Architecture approved by the project owner. Implementation and feasibility validation pending.
- **Specification:** v0.4, section 16.2 (PAG-01–PAG-05), SP-01, SP-05.

### Decision

Use a hybrid architecture with a shared Rust semantic document model and Markdown as the canonical persistent content:

- GTK 4 / Libadwaita for the UI, GTK and Pango for interactive editing and text layout.
- A dedicated Rust pagination engine with incremental reflow, independent of graphical rendering where feasible; render on screen through GTK/GSK.
- Continuous, single-page and facing-page manuscript views must all remain editable. Page boundaries are derived layout, not document boundaries. Preserve caret, selection, Undo/Redo, IME, accessibility and keyboard-only operation across views and chapters.
- Typst is the approved typesetting engine for publication preview and PDF exports, including manuscript format, screenplay and KDP. Preview and export share the same composition and parameters. Typst source, if generated, is intermediate, not a second canonical format.
- Editing must not invoke the Typst compiler on every keystroke. Narrative editing pagination may differ from publication pagination; screenplay consistency requirements remain binding.
- No Electron, WebView or HTML-based layout engine for the editor. Offline operation in Flatpak is required.

### Rationale

GTK/Pango is aligned with the native GNOME editing experience; Typst avoids implementing an entire professional typesetting system from scratch. Separation of the semantic model, interactive layout, rendering and publication composition keeps responsibilities testable and distinct.

### Remaining questions and required validation

- SP-01/SP-05: validate GtkTextView versus GtkSourceView 5 as the editing surface; evaluate a custom widget only if required. Do not sacrifice IME, Orca, keyboard operation, cross-page selection or Undo/Redo.
- Validate source/coordinate mapping, drop caps, footnotes, reflow stability and responsiveness with a realistic 150,000-word manuscript. Compare incremental and full layouts; record hardware, measured results and justified thresholds.
- Validate Typst integration mode (library or controlled process), pinned version, font embedding/licences, exact PDF geometry, preview/PDF consistency, screenplay and KDP output, and offline Flatpak packaging.
- Incorporate automated regression tests and manual GNOME accessibility checks into the CI/CD release gates.

No spike, benchmark or implementation is claimed complete. If feasibility tests fail, document the results and obtain approval for any architectural change before replacing this decision.

## SP-01 / SP-05 — first prototype

- Branch: `spike/native-pagination`; draft PR #2, stacked on architecture PR #1.
- Prototype under `spikes/native-pagination/`: one GtkTextBuffer, Pango paragraph measurement cache, pure Rust paragraph packing, derived layout tags, local Typst CLI export. Deliberately approximate and disposable.
- See [validation log](spikes/native-pagination/RESULTS.md) for measured Pango-only results and blockers. The standalone runtime test passed; Rust/GTK/Typst compilation and UI validation remain pending. Do not mark the ADR validated or either spike complete.

### CI and next experiment

Initial CI run [47904540195](https://github.com/paolo-santucci/stesura/actions/runs/47904540195) passed Rust build/tests, GTK buffer smoke, measurement benchmark and Typst PDF smoke. Local GTK 3 geometry diagnostic confirmed paragraph-scoped padding, not arbitrary line gaps. Added a GTK 4 realized geometry diagnostic and a Pango/Rust line-level page-placement experiment; see RESULTS.md and VALIDATION.md in the spike. Neither is equivalent to an editable facing-page surface. Preserve the approved ADR, reject premature claims of full validation and keep SP-01/SP-05 open.

### Editable facing-page candidate

Third experiment uses a GtkTextBuffer shared with native continuous GtkTextView and a separate native PangoCairo drawing surface for editable facing pages. This tests the alternative to paragraph tags without committing to a production widget. See the spike README/VALIDATION and CI. Incomplete IME/Orca, input behavior and incremental layout remain blockers to production selection.
