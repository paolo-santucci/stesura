# Stesura — Development

Technical memory of the project. Record approved architecture decisions, their validation status, and results of technical spikes here. Apply TDD, Clean Code, SOLID and SLAP; follow the GNOME Human Interface Guidelines.

## ADR-03 / ADR-05 — Native editing and typesetting architecture

- **Date:** 2026-12-07
- **Status:** Architecture approved by the project owner. Core feasibility experimentally demonstrated; full editor acceptance and production implementation pending.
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

- Branch: `spike/native-pagination`; PR #2, stacked on architecture PR #1. Both merged into main (2026-12-17).
- Prototype under `spikes/native-pagination/`: one GtkTextBuffer, Pango paragraph measurement cache, pure Rust paragraph packing, derived layout tags, local Typst CLI export. Deliberately approximate and disposable.
- See [validation log](spikes/native-pagination/RESULTS.md) for measured Pango-only results and blockers. The standalone runtime test passed; subsequent CI and owner-reported local evidence are recorded below. Do not mark the ADR validated or either spike complete.

### CI and next experiment

Initial CI run [47904540195](https://github.com/paolo-santucci/stesura/actions/runs/47904540195) passed Rust build/tests, GTK buffer smoke, measurement benchmark and Typst PDF smoke. Local GTK 3 geometry diagnostic confirmed paragraph-scoped padding, not arbitrary line gaps. Added a GTK 4 realized geometry diagnostic and a Pango/Rust line-level page-placement experiment; see RESULTS.md and VALIDATION.md in the spike. Neither is equivalent to an editable facing-page surface. Preserve the approved ADR, reject premature claims of full validation and keep SP-01/SP-05 open.

### Editable facing-page candidate

Third experiment uses a GtkTextBuffer shared with native continuous GtkTextView and a separate native PangoCairo drawing surface for editable facing pages. This tests the alternative to paragraph tags without committing to a production widget. See the spike README/VALIDATION and CI. Incomplete IME/Orca, input behavior and incremental layout remain blockers to production selection.

## Experimental recommendation — 2026-12-07

**Retain ADR-03/05.** For the editing surface, pursue a dedicated native GTK/Pango paginated widget sharing a single GtkTextBuffer with the standard continuous GtkTextView. Reject paragraph-padding GtkTextTag pagination as a production strategy: it cannot insert a physical gutter at an arbitrary visual line inside a paragraph. This is a recommended candidate, not an approved replacement ADR or a production-ready widget.

Confirmed CI evidence:
- [Geometry and line layout](https://github.com/paolo-santucci/stesura/actions/runs/47906240786): GTK4 visual-line gap diagnostic is negative; exact source coverage and facing page geometry pass.
- [Editable facing-page surface](https://github.com/paolo-santucci/stesura/actions/runs/47906915324): realized Pango drawing, hit testing, shared buffer/selection and undo/redo pass; IM commit signal only.
- [Real X11 keyboard/clipboard E2E](https://github.com/paolo-santucci/stesura/actions/runs/47907391261): keyboard selection, clipboard, view switch, typing, Undo/Redo pass. Typst one-page 6 × 9 in PDF, embedded font, literal text and refusal to overwrite pass.
- [Line-level reflow](https://github.com/paolo-santucci/stesura/actions/runs/47908032367): 15 unit tests pass; 150,043-word synthetic corpus (19,818 lines, 708 pages), 268.59 ms cold, 3.11 ms warm, 5.79/3.35/2.92 ms start/middle/end edit. Exact full-plan equivalence and one cache miss for each edit. No stable suffix for these particular mutations; stable suffix reuse is covered by targeted unit tests. Timings exclude GTK rendering.

The integrated bounded-viewport candidate at f2537141 retains shaped paragraphs, applies incremental line placement and paints visible page ranges. [Integrated CI](https://github.com/paolo-santucci/stesura/actions/runs/47909052258) subsequently passed, as did [run 47909356654](https://github.com/paolo-santucci/stesura/actions/runs/47909356654).

Production gates remain: real GNOME Wayland interaction; complete IME preedit/surrounding text and accessible text implementation tested with Orca; keyboard-complete navigation and selection including bidi/grapheme/word/drag behavior; rich semantic model and chapter boundaries, single-page mode, typographic features and style/context invalidation; realistic performance, memory and end-to-end frame timings; Typst multipage, preview/export identity, manuscript/screenplay/KDP and offline Flatpak. Do not equate basic native editing with accessibility parity. Do not mark SP-01/SP-05 or PAG-01–PAG-05 complete. No production code, runtime floor, library/CLI packaging decision or change to main has been approved by this experiment.

### Core feasibility checkpoint — 2026-12-07

The integrated viewport smoke passed: 150,043 words, 33,973 lines, 1,699 experimental pages, 516.78 ms initial construction/layout, 13.28/10.07/10.02 ms synchronous buffer mutation/reflow at start/middle/end, one paragraph cache miss per edit, 38–60 painted lines. The project owner also reported 6/6 manual checks PASS for the earlier facing-page candidate, including cross-page editing/selection, hit testing, view switching, Undo/Redo, scrolling and resizing. Backend and runtime versions were not confirmed. See [RESULTS.md](spikes/native-pagination/RESULTS.md) for precise scope and CI links.

Core feasibility is demonstrated; recommend proceeding with the dedicated paginated GTK widget and shared native buffer within the already approved hybrid ADR. This is not a full acceptance of SP-01/SP-05. Remaining engineering gates listed above are binding, especially native IME preedit/surrounding text and accessible text tested with Orca. No further manual verification of missing features is requested until their implementation exists. The latest integrated viewport has not been manually tested on the owner's workstation. Merged into main on 2026-12-17 with owner authorization; this does not change the validation status above.

## Application implementation — 2026-12-07

The project owner authorized autonomous application implementation after the positive core feasibility checkpoint. Branch `feature/application`, [PR #3](https://github.com/paolo-santucci/stesura/pull/3), was stacked on the spike branch and merged into main on 2026-12-17 with owner authorization. No release publication. The complete specification v0.4 is now versioned as [docs/SPECIFICATION.md](docs/SPECIFICATION.md). Both approved-as-candidates icon SVGs are preserved in design/icons; no final icon selection. [docs/IMPLEMENTATION.md](docs/IMPLEMENTATION.md) defines staged development and user-test readiness gates, distinct from full parity/release gates.

Initial application commits 34b3475 and 5b2f27d introduce a native library and one-chapter continuous prose editor, strict reversible Markdown subset, provisional TOML manifest, stable UUID paths, autosave and close-on-save-error protection, atomic file replacement and basic external-change detection, tests and application CI. Data is deliberately isolated from any future stable library; no real manuscript use yet. Full CommonMark AST, multi-chapter editing, conflict/journal recovery, paginated production surface, complete IME/Orca, Flatpak and further NEO features remain required. First [application CI run](https://github.com/paolo-santucci/stesura/actions/runs/47916622411) was in progress at this checkpoint; tests are authored, not yet claimed passing. The lockfile and toolchain must be pinned and committed, strict lint/fmt and automated keyboard tests must pass before readiness.

Autonomous scheduled development has been requested; each iteration should consult the branch head and actual CI evidence, make a bounded change with tests, and record its state. Notify the owner only at UAT readiness or a concrete blocker requiring owner intervention. Keep all approved requirements intact and use synthetic fixtures.

### Locked build checkpoint — 2026-12-07

[CI run 47916860904](https://github.com/paolo-santucci/stesura/actions/runs/47916860904), HEAD 40b3630f: domain tests 7/7, native tests 7/7, application smoke and strict Clippy passed; rustfmt failed and the committed-lock gate was skipped. Earlier run 47916622411 had the same outcome. Recovered identical Cargo.lock contents from both logs (exact output delimiters, timestamps/ANSI removed, package headers and registry checksums structurally checked); pinned the observed rustc 1.100.1 and applied the exact CI rustfmt hunks. Removed lock generation fallback; locked CI must validate this commit. GTK smoke warned about missing accessibility bus, so no accessibility acceptance claim. No UAT gate closed. Next: verify CI, then packaging and recovery/multi-chapter milestones.

### Desktop integration checkpoint — 2026-12-08

Both locked application runs [47928500454](https://github.com/paolo-santucci/stesura/actions/runs/47928500454) and [47928487003](https://github.com/paolo-santucci/stesura/actions/runs/47928487003) succeeded at b4ea63e. Job logs confirm rustc 1.100.1, 7/7 domain and 7/7 native tests, GTK smoke; Clippy and fmt gates succeeded. Accessibility bus unavailable, no accessibility acceptance.

PKG-02/07 and CI-05 partial increment: desktop entry, AppStream metadata, explicit staging installer and two packaging regression tests, CI desktop-file/AppStream validation. Reuse concept B provisionally for development packaging only; no final icon selection. No host install, network permission or publication. New tests and validators await CI. Next: resolve any validation errors, select compatible GNOME/Rust SDK and generate checksum-pinned vendored Cargo sources, offline Flatpak build/install/smoke. No UAT gate closed.

### Flatpak bootstrap — 2026-12-08

Desktop integration CI at 5ec51c2 succeeded in runs [47976972842](https://github.com/paolo-santucci/stesura/actions/runs/47976972842) and [47976964110](https://github.com/paolo-santucci/stesura/actions/runs/47976964110). Job logs confirm desktop integration gate, AppStream validation (one info and two pedantic notices), 7/7 domain and native tests, GTK smoke, Clippy and fmt. Accessibility bus still unavailable.

PKG-01/03/04/05 and CI-05 partial: development Flatpak manifest, locked cargo vendor preparation, offline frozen sandbox compilation, minimal Wayland/fallback-X11/IPC permissions, manifest regression tests, CI install/smoke and development bundle with checksum. GNOME 50 and rust-stable SDK extension are provisional compatibility candidates; exact extension compiler version is logged but not yet pinned to host 1.100.1. No network or broad filesystem grant. No release or owner installation. New tests/build await CI; portal integration, accessibility, update tests, SDK pinning and all UAT gates remain open. Next inspect Flatpak job logs and fix reproducible failures before proceeding to storage recovery/multi-chapter.

### Multi-chapter storage increment — 2026-12-08

CI at 393a236 completed successfully, including Flatpak build/sandbox smoke (runs [47981487213](https://github.com/paolo-santucci/stesura/actions/runs/47981487213) and related application/packaging runs). After several scheduled checks without new commits, resumed implementation of DOC-03, TIT-03, STO-01/02 in the storage layer. Ordered multi-chapter snapshots, per-chapter save, stable UUID paths, append, rename title and reorder operations; reject missing/duplicate/unsupported chapter files and observed external changes. Existing one-chapter UI fails closed on multi-chapter books rather than dropping content. New regression tests cover order, Unicode, unchanged mtime, conflict, missing files and duplicate IDs. Tests and fmt awaiting CI; no local Rust compiler. Append persists new content before manifest replacement, so interruption can leave an orphan retained on disk; full journal/recovery, snapshots, multi-file edits, structural undo, continuous multi-chapter projection and GUI remain open. No UAT gate closed. Next: resolve CI (including exact rustfmt output); add safe continuous manuscript projection and recovery protocol before exposing structural edits in the UI.

### Multi-chapter formatting correction — 2026-12-08

At e492571 both application runs failed formatting ([push](https://github.com/paolo-santucci/stesura/actions/runs/48033370641), [PR](https://github.com/paolo-santucci/stesura/actions/runs/48033379920)); both Flatpak runs succeeded. Push job 147363814232 confirms 11/11 domain and native tests, locked build, smoke and strict Clippy passed. Applied eight exact rustfmt hunks with unique source context checks. No semantic change; new CI pending, no local tests. Accessibility bus unavailable. Next: continuous chapter projection, journal/recovery and structural undo after green CI. No UAT readiness.

### Continuous manuscript projection — 2026-12-08

Application and Flatpak CI at ec12d4c succeeded ([application](https://github.com/paolo-santucci/stesura/actions/runs/48036217996), [Flatpak](https://github.com/paolo-santucci/stesura/actions/runs/48036217886)). Added a UI-independent manuscript projection with ordered chapter spans, Unicode scalar coordinates, virtual separators, cross-chapter prose replacement, caret mapping and changed-file detection. The interim policy deliberately preserves emptied chapters and titles; structural deletion/merge, scene markers, rich formatting and final editor semantics remain open. Five regression tests authored, including storage integration with a single changed chapter. New CI pending; no GTK integration or unsafe sequential batch-save path exposed. Next: durable recoverable batch journal for existing chapter files, interruption/conflict tests, structural undo and then GTK projection integration. No UAT gate closed.

### Recoverable batch-save implementation — 2026-12-08

Added a narrow roll-forward journal for text-only edits of existing chapters (STO-02 partial). Persist old/new Markdown and the exact manifest before changing chapter files; atomically replace changed files, sync directories, verify every destination before removing the journal. Explicit recovery is idempotent and stops on detected external conflicts; ordinary load/write/structural operations refuse a pending record. Per-book advisory lock coordinates cooperating Stesura processes. Five tests authored for injected interruption after each durable replacement, conflict preservation, refusal of ordinary writes, unchanged files and corrupt journal. This is not an automatic recovery UI, a structural transaction protocol, or protection against a noncooperating writer racing a rename. No physical power-loss or filesystem portal test has been performed. New combined CI pending. Next: verify and correct CI, introduce recovery UX, structural transaction/Undo, and integrate the shared projection in GTK. No UAT gate closed.

### Projection and journal formatting correction — 2026-12-08

At f6566d3 application CI failed only rustfmt ([push](https://github.com/paolo-santucci/stesura/actions/runs/48074626068), [PR](https://github.com/paolo-santucci/stesura/actions/runs/48074632485)); both Flatpak runs succeeded. Push job 147506350630 confirms 21/21 domain and native tests, locked build, smoke and strict Clippy passed. Applied 16 exact formatting hunks from the job log with unique context checks; no semantic change. Accessibility bus unavailable. New CI pending; no local tests. Next: recovery UX and structural undo after green CI. No UAT gate closed.

### Recovery UI — 2026-12-08

Application and Flatpak pipelines at 722849f passed ([application](https://github.com/paolo-santucci/stesura/actions/runs/48089363195), [Flatpak](https://github.com/paolo-santucci/stesura/actions/runs/48089363293)); logs of job 147558447902 confirm 21/21 domain and native tests, GTK smoke, strict Clippy and rustfmt. Added a contextual, keyboard-reachable library recovery prompt for pending text-only journal records, with explicit confirmation and cancel. Cancel writes nothing; detected conflicts retain the journal and block editor entry. Successful replay refreshes the shelf; opening is a separate action. GTK smoke extended with synthetic interrupted-save fixture exercising cancel, conflict and successful replay/reopen. New CI pending. This does not resolve structural transactions, full conflict UX, multi-chapter editor integration, real power-loss/portal behavior, IME or accessibility. No UAT gate closed.

### Text-edit Undo/Redo checkpoint — 2026-12-08

Verified branch HEAD before this increment: d24e6d9eb7e2fac876d53b5ee5b150db869f0a43. Application push CI [48099187889](https://github.com/paolo-santucci/stesura/actions/runs/48099187889) succeeded (logs: GTK recovery and application smoke, locked build, Clippy strict, rustfmt); corresponding Flatpak runs [48099188283](https://github.com/paolo-santucci/stesura/actions/runs/48099188283) and [48099205988](https://github.com/paolo-santucci/stesura/actions/runs/48099205988) were cancelled, not passed. No accessibility acceptance: GTK smoke lacked the accessibility bus.

DOC-07 partial: added domain-only text history recording complete immutable-by-clone manuscript checkpoints and clearing redo after a new successful edit. Two synthetic regression tests cover cross-chapter Unicode Undo/Redo, unchanged chapter identities, rejected edits, no-ops, and redo invalidation. The history is not connected to GTK, does not support structural Undo, does not persist across sessions, and does not provide production-grade bounded memory/coalescing. New CI and tests are **pending**; no local Rust compiler/test run was performed. No UAT gate is closed.

For local handoff: run `cargo test --locked --lib`, `cargo test --locked` with native GTK dependencies, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo fmt --all -- --check`. Flatpak packaging and sandbox smoke are prescribed in the repository CI workflows. Reconcile this candidate with the current branch HEAD and inspect the new exact-SHA Actions logs before accepting. Next: verify CI, fix any reproducible rustfmt/Clippy errors, add recoverable structural transactions and structural Undo, then integrate the multichapter projection with a fully accessible GTK/IME editing surface. Keep Markdown canonical, chapter UUID/title/order, and the complete v0.4 scope. UAT gates for pagination, accessibility, keyboard, Cards, notes, Italian spellcheck and Typst exports remain open.

### Undo/Redo test escape correction — 2026-12-08

CI at c76d2e5 failed the same domain test in [push run 48119395614](https://github.com/paolo-santucci/stesura/actions/runs/48119395614) and [PR run 48119408792](https://github.com/paolo-santucci/stesura/actions/runs/48119408792), both at `manuscript::tests::text_history_invalid_noop_and_new_edit_after_undo`: 22/23 tests passed. The test accidentally supplied literal `\\0` rather than the NUL character `\0`, so the strict Markdown validator correctly accepted the printable string. Replace only the test input with a genuine NUL to exercise its intended rejection. No production behavior changed. The PR Flatpak run [48119408890](https://github.com/paolo-santucci/stesura/actions/runs/48119408890) succeeded; push Flatpak run 48119395106 was in progress when checked. New tests, formatting and CI remain pending; no local validation claimed. UAT readiness unchanged. Next verify exact new SHA and CI before further work.

### Undo/Redo rustfmt correction — 2026-12-08

At 5270f9f the [application run 48121613084](https://github.com/paolo-santucci/stesura/actions/runs/48121613084), job 147673434691, confirmed 23/23 native tests including the corrected NUL regression, locked compilation, GTK application/recovery smoke and strict Clippy. Rustfmt alone failed on two history push expressions; applied both exact formatting hunks with unique context checks. [Flatpak run 48121612991](https://github.com/paolo-santucci/stesura/actions/runs/48121612991) concluded successfully. Accessibility bus still unavailable. No semantic change or local test run; new exact-SHA CI pending. DOC-07 remains partial; next implement recoverable structural transactions before structural Undo and GTK integration. All previously documented UAT gaps remain open.

### Recoverable chapter append — 2026-12-09

Verified starting HEAD cda4085d42c119160a31664971c133b37baf967b. Application [48156660334](https://github.com/paolo-santucci/stesura/actions/runs/48156660334), job 147797771393, confirms 23/23 domain and native tests, locked build, smoke, Clippy and fmt. Flatpak [48156660448](https://github.com/paolo-santucci/stesura/actions/runs/48156660448), job 147797767371, confirms offline build, sandbox smoke and development bundle. PR runs 48156671151 and 48156671200 also succeeded. Accessibility bus unavailable in both smoke logs.

DOC-03/STO-02 partial: append now stages a durable intent before writing the new chapter, uses atomic no-clobber publication of Markdown, then commits the manifest and clears the intent only after verification. Existing text-only journal records remain readable. The existing recovery entry point handles append replay. Two synthetic regression tests cover interruption after each durable destination and conflicting new path preservation. Existing append tests cover normal public API, title, ID, order and unchanged old files. New CI pending; no local test or formatter run claimed. Rename/reorder remain manifest-only atomic operations; split/merge/delete, structural Undo, backups, external writer race, power-loss and portal behavior remain open. Next verify exact new SHA and CI, then extend the structural journal for split with Unicode and fault injection before GTK integration. No UAT gate closed; DOC-07 text history only, editor remains single-chapter; all previously recorded accessibility/IME, Cards, notes, pagination, spelling, Typst and audit gaps remain. Handoff: cargo test --locked --lib; cargo test --locked; cargo clippy --locked --all-targets -- -D warnings; cargo fmt --all -- --check; follow existing Flatpak workflow for offline build/install/smoke.

### Recoverable chapter split — 2026-12-09

Starting HEAD e4d52b9fea7f926bcd0b4abcf2e7d08a9de94a10: application [48184042147](https://github.com/paolo-santucci/stesura/actions/runs/48184042147) job 147894260193 confirms 25/25 domain and native tests, GTK smoke, locked build, strict Clippy and rustfmt; Flatpak [48184041902](https://github.com/paolo-santucci/stesura/actions/runs/48184041902) and both PR runs 48184051543 / 48184051558 succeeded. Accessibility bus unavailable in application smoke.

DOC-03/STO-02 partial: split at a Unicode scalar offset retains the old chapter ID/title and inserts a new untitled chapter immediately after it. Extend the existing append intent with one validated original-file write: preserve exact decoded prose, publish the suffix first without clobbering, then shorten the original, then commit the manifest. Recovery validates both destinations and retains conflicting records; existing append/text intents remain compatible. Three regression tests authored before implementation: Unicode/order/identity, interruption at all three durable checkpoints, conflict and nonconserving journal rejection. New CI pending; no local tests or rustfmt claimed. Grapheme-aware UI, merge/delete, structural Undo, backups, real power-loss/portal behavior and GTK integration remain open. No UAT gate closed. Next verify exact new HEAD and CI, fix reproducible failures, then continue structural recovery and Undo. Progress metric (implemented storage operations in the five-operation DOC-03 subset: insert via append, reorder, split, merge, delete): 2/5 to 3/5 authored; only 2/5 previously CI-verified until new CI passes. UAT gates fully closed 0/6 to 0/6; not an overall feature percentage. Initial connector write attempt disconnected; branch HEAD was rechecked unchanged before retry using individual blobs.

### Chapter split rustfmt correction — 2026-12-09

At acf2c22af4c71690c61a2b4fe1231329dd353952 both application runs failed only formatting ([push](https://github.com/paolo-santucci/stesura/actions/runs/48185925615), [PR](https://github.com/paolo-santucci/stesura/actions/runs/48185933717)). Push job 147900827205 confirms 28/28 domain and native tests, locked build, application smoke and strict Clippy passed. Both Flatpak runs succeeded (48185925639 / 48185933694). Applied the sole exact rustfmt hunk to the split regression assertion in src/storage/journal.rs; no semantic change. Accessibility bus unavailable. New exact-SHA CI pending; no local test or formatter run claimed. DOC-03 storage subset remains 3/5 authored (60%), with the split tests passing but its full application gate pending; previous fully gated subset 2/5 (40%). UAT gates remain 0/6 closed. Next after green CI: recoverable merge, then delete, structural Undo and GTK integration; retain all previously recorded blockers.

### Recoverable merge subset — 2026-12-09

Starting HEAD abeed37538ebc9925c2cdce6c57fbd234209fda4: all four exact-HEAD runs succeeded ([application push](https://github.com/paolo-santucci/stesura/actions/runs/48233858653), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48233858728), [application PR](https://github.com/paolo-santucci/stesura/actions/runs/48233864618), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48233864712)). Application job 148064028474 logs confirm 28/28 domain and native tests; locked build, smoke, Clippy and fmt green. Accessibility bus unavailable.

DOC-03/STO-02 partial: journaled merge of adjacent chapters where the second is untitled, retaining the first ID/title and concatenating exact decoded prose (inverse of split, no inserted separator). Publish merged text before changing the manifest; retain detached Markdown at its existing UUID path, never delete it. Recovery verifies source, target, manifest and conservation of prose, rejects conflicts, and remains idempotent. Named second chapters are deliberately rejected until metadata-preserving structural Undo/restore is implemented. Detached file cleanup/restore and references, named merge, delete, structural Undo, GTK integration, backups, external writer race and real portal/power-loss validation are still required. Three regression tests authored first: Unicode/identity/retention and invalid adjacency/title, failure after both durable checkpoints, nonconserving intent and conflicting source. No local Rust toolchain or test/formatter execution; new exact-SHA CI pending. Progress metric: DOC-03 five-operation storage subset with an initial implementation (append, reorder, split, merge, delete) 3/5 (60%) to 4/5 (80%, restricted merge); CI-verified implementations 2/5 (40%, previous report) to 3/5 (60%); UAT gates fully closed 0/6 to 0/6. These are not whole-product percentages. Next verify CI, fix reproducible failures, then metadata-preserving structural recovery/delete and Undo. No UAT notification or merge.

### Chapter merge rustfmt correction — 2026-12-09

At 952b299cc5d4a4147c787bd05ace81821c5f8ec4 both application runs failed only formatting ([push](https://github.com/paolo-santucci/stesura/actions/runs/48235980618), [PR](https://github.com/paolo-santucci/stesura/actions/runs/48235985403)). Push job 148071065601 logs confirm 31/31 domain and native tests (including all three merge regressions), locked build, application/recovery smoke and strict Clippy passed. Both Flatpak runs succeeded (48235980670 / 48235985399). Applied both exact rustfmt hunks in src/storage/journal.rs with unique context checks; no semantic change. Accessibility bus unavailable. New exact-SHA CI pending; no local test or formatter run claimed. DOC-03 storage subset remains 4/5 authored (80%, restricted merge), 3/5 fully CI-gated (60%) until the new gate passes; UAT gates 0/6 closed. Next verify CI and then implement recoverable chapter deletion with title and content preservation, structural Undo, and GTK integration. All previously documented gaps remain binding. No merge or UAT notification.

### Recoverable chapter deletion subset — 2026-12-09

Starting HEAD c40f2b3ef6b034eb77102bbd5482a5b1a17ab65f: all four exact-HEAD runs succeeded ([application push](https://github.com/paolo-santucci/stesura/actions/runs/48250111408), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48250111252), [application PR](https://github.com/paolo-santucci/stesura/actions/runs/48250117599), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48250117575)). Application job 148118118193 logs confirm 31/31 domain and native tests; locked build, smoke, strict Clippy and rustfmt green. Accessibility bus unavailable.

DOC-03/STO-02 partial: journaled deletion detaches a chapter only after durable no-clobber publication of a metadata recovery record containing its original title, UUID, path and position. Original Markdown remains at its stable UUID path. Reject last-chapter deletion and observed source/archive conflicts; replay after either durable checkpoint. Three regression tests authored before implementation, covering identity/title retention and minimum chapter count, both interruption points, and conflicting source/archive preservation. Archive format is provisional internal recovery metadata; restoration UI/API, structural Undo, named merge, reference handling, backup/portal and external-writer race validation remain open. No local Rust toolchain; new tests/format await CI. Progress in the five-operation DOC-03 storage subset: 4/5 to 5/5 initial implementations (80% to 100%, both merge and delete restricted); fully CI-gated 3/5 to 4/5 (60% to 80%); UAT gates 0/6 to 0/6. These are not whole-product percentages. Next verify exact new HEAD and CI, then implement metadata-preserving restore/Undo before GTK integration. No merge or UAT notification.

### Recoverable chapter restoration subset — 2026-12-09

Starting HEAD bc7e0b8c274af47774ba639f20185eca00084954: all four exact-HEAD runs succeeded ([application push](https://github.com/paolo-santucci/stesura/actions/runs/48252961292), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48252961408), [application PR](https://github.com/paolo-santucci/stesura/actions/runs/48252969958), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48252969922)). Application job 148127617415 logs confirm 34/34 domain and native tests; locked build, smoke, strict Clippy and rustfmt green. Accessibility bus unavailable.

DOC-03/DOC-07/STO-10 partial: journaled restoration of a detached chapter preserves its recorded UUID, title, position and retained Markdown without rewriting other chapters; removes the archive only after the manifest is durable, retaining intent until verification. Reject duplicate identity, invalid archived position, malformed metadata and observed source/archive conflicts. Three regression tests authored before implementation: restoration and subsequent deletion/restoration, interruption at both durable checkpoints, conflict preservation. This is a storage primitive, not complete structural Undo/Redo; the earlier archive has no original content digest, so explicitly restoring the current retained valid Markdown does not establish that it was unchanged since deletion. Position is an absolute archived index, not a reconstruction of historical neighbors. External-writer races, named merge, reference handling, later-edit preservation for other structural operations, history, UI, backup/portal and physical crash validation remain open. No local test or formatter run claimed; new exact-SHA CI pending. Five-operation DOC-03 storage subset remains 5/5 initial implementations (100%, restricted); fully CI-gated subset increases from 4/5 to 5/5 (80% to 100%) on evidence for the preceding deletion. UAT gates 0/6 to 0/6. Next verify CI and implement further structural Undo foundations. No merge or UAT notification.

### Chapter restoration rustfmt correction — 2026-12-09

At a29988ba59740375c5b5239285178c9e53bb0c90 both application runs failed only formatting ([push](https://github.com/paolo-santucci/stesura/actions/runs/48254776491), [PR](https://github.com/paolo-santucci/stesura/actions/runs/48254783464)); both Flatpak runs succeeded ([push](https://github.com/paolo-santucci/stesura/actions/runs/48254776495), [PR](https://github.com/paolo-santucci/stesura/actions/runs/48254783517)). Push job 148133665616 confirms 37/37 domain and native tests including restoration regressions, locked build, application smoke and strict Clippy passed. Rustfmt exited 1. Applied the three exact formatting hunks in src/storage/journal/deletion.rs with unique source-context checks. No semantic change, new test or local Rust execution claimed. GTK accessibility bus unavailable; no accessibility acceptance. New exact-SHA CI pending. Five-operation DOC-03 storage subset remains 5/5 initial implementations and 5/5 previously fully CI-gated (100%, restricted scope); restoration tests pass but its full application gate is not yet verified. UAT gates remain 0/6 closed. Next verify CI, then continue structural Undo foundations, preserving all previously documented limitations. No merge or UAT notification.

### Reversible chapter metadata commands — 2026-12-09

Starting HEAD 7104a2f79b2272415701a96b1fed6d14d29a38a9: exact-HEAD application PR [48273298060](https://github.com/paolo-santucci/stesura/actions/runs/48273298060), job 148196426860, confirms 37/37 domain and native tests, build, smoke, strict Clippy and rustfmt. Flatpak push 48273285631 and PR 48273298184 succeeded. No application push run returned for this documentation-only HEAD; not counted as passed. Accessibility bus unavailable.

DOC-03/DOC-07/TIT-05 partial: introduce a dedicated reversible, book-bound metadata command for chapter rename/reorder and route existing storage APIs through it. Apply/revert compare the expected manifest, use the existing locked atomic manifest commit, and retain latest saved Markdown by stable ID without rewriting chapter files. Three synthetic tests authored first cover rename/move undo-redo with later Unicode prose and unchanged mtime, stale metadata and external file conflicts, and invalid input/cross-book rejection. No local cargo or rustfmt available; new exact-SHA CI pending. This is not a unified or persistent history: split/merge/delete history, named merge, reference preservation, real accessibility/IME, portal and power-loss validation, and GTK integration remain open. Five-operation DOC-03 storage subset remains 5/5 initial implementations and 5/5 previously CI-gated (100%, restricted). UAT gates remain 0/6. Next verify exact new SHA and CI, then continue structural Undo foundations before enabling GTK operations. No merge or UAT notification.

Follow-up review: the invalid-title test now uses an embedded newline rather than a trailing newline, because the existing approved title normalization trims surrounding whitespace before validating control characters. No production semantic change. CI for the initial metadata command commit was in progress; this is a targeted test correction discovered by source inspection, not an observed CI failure. New exact-candidate CI pending.

### Metadata command rustfmt correction — 2026-12-09

Starting HEAD bb6d6fa387aa5cd2deae882f1329f84e43882966: application [push](https://github.com/paolo-santucci/stesura/actions/runs/48278709320) and [PR](https://github.com/paolo-santucci/stesura/actions/runs/48278722390) failed only the formatting gate (exit 1). Both jobs 148215284608 and 148215417103 report 40/40 domain and native tests, build, smoke and strict Clippy passed. Flatpak [push](https://github.com/paolo-santucci/stesura/actions/runs/48278709314) and [PR](https://github.com/paolo-santucci/stesura/actions/runs/48278722443) succeeded. Applied both identical rustfmt hunks in src/storage/metadata_change.rs to the existing regressions, with unique source-context checks. No semantic change or new test; no new local execution claimed. GTK accessibility bus unavailable. New exact-candidate CI pending; do not advance dependent structural Undo work until green. DOC-03 five-operation restricted storage subset remains 5/5 implemented and 5/5 previously CI-gated (100%); UAT gates remain 0/6. Metadata-command regressions passed, but the complete candidate gate is still open. No merge or UAT notification.

### Desktop icon packaging regression — 2026-12-09

Starting HEAD cd392d6b94eaf74c875408c15bab731addcb105e replaced both concept icons with design/icons/stesura.svg. Exact-HEAD [application PR](https://github.com/paolo-santucci/stesura/actions/runs/48305386487), job 148308319729, failed at desktop integration tests with `install: cannot stat .../design/icons/concept-b.svg: No such file or directory` (exit 1). Both [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48305374319) and [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48305386363) failed on the same missing file during offline build/install. Rust tests, Clippy, formatting and smoke were skipped on the application run; no application push run returned for this SHA.

PKG-02/PKG-07/CI-05 correction: update the staged-install regression to require the exact current SVG bytes and a valid SVG root, then install the existing new artwork at the unchanged application ID's icon path. Include icon changes in application CI path filters for pushes and PRs. Do not restore or alter the removed icon concepts, change the application ID or claim final artwork/release approval. No local test run; red evidence is from the prior CI, and all new gates are pending. The five-operation restricted DOC-03 storage subset remains 5/5 authored and 5/5 previously CI-verified (100%); UAT gates remain 0/6. No new structural feature or UAT gate closed. Next verify exact new HEAD and both CI workflows before continuing structural Undo. No merge or release.

### Reversible chapter deletion command — 2026-12-09

Starting HEAD 7b3f0d985e4bf98c4d77ce82a2a520db76716931: all four exact-HEAD runs succeeded ([application push](https://github.com/paolo-santucci/stesura/actions/runs/48306493274), [application PR](https://github.com/paolo-santucci/stesura/actions/runs/48306506073), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48306493281), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48306506061)). Application job 148312131453 confirms 40/40 domain and native tests, desktop integration, smoke, strict Clippy and rustfmt green. Accessibility bus unavailable.

DOC-03/DOC-07/STO-10 partial: add a book-bound reversible deletion command using the existing recoverable delete/restore paths. Apply and revert require the expected metadata state; revert checks the reconstructed manifest against the command's original manifest while holding the book lock, before staging intent. Redo retains the latest saved prose; other chapters are never rewritten. Three tests authored first cover later edits through undo/redo, a tampered archive rejected before staging, and stale/cross-book or invalid targets. No local Rust toolchain or formatter available; new tests and exact-HEAD CI pending. Retained detached prose is still accepted as current valid Markdown, not proven identical to its original bytes. Unified history, at least 50 actions, split/merge inverses, Darlings, references, GTK integration, real portal/crash/accessibility validation remain open. Five-operation DOC-03 storage subset remains 5/5 authored and 5/5 previously CI-gated (100%, restricted); reversible structural command coverage (rename, reorder, delete) advances from 2/5 to 3/5 of the selected five command families (rename, reorder, delete, split, merge), with 2/5 previously gated; UAT gates 0/6. This is not a product completion percentage. No merge or release.

### Reversible deletion command formatting correction — 2026-12-09

At d72b3e2d207441b5b2bb7fd17cbbbda111baacb7, application [push](https://github.com/paolo-santucci/stesura/actions/runs/48408205853) and [PR](https://github.com/paolo-santucci/stesura/actions/runs/48408220207) failed exclusively at formatting (exit 1). Jobs 148676225861 and 148676277319 confirm 43/43 domain and native tests, desktop integration, locked build, smoke and strict Clippy succeeded. Flatpak [push](https://github.com/paolo-santucci/stesura/actions/runs/48408205851) and [PR](https://github.com/paolo-santucci/stesura/actions/runs/48408220197) succeeded. GTK accessibility bus unavailable.

DOC-03/DOC-07/STO-10/CI-03: applied the sole exact rustfmt hunk in src/storage/journal/deletion.rs with unique source-context verification. No semantic change or new regression test; the three existing deletion-command regressions passed in prior CI. New exact-candidate CI is not yet verified. No local test or formatter run claimed. Five-operation restricted storage subset remains 5/5 authored and 5/5 previously fully gated (100%); reversible command families remain 3/5 authored (60%), 2/5 fully gated (40%) pending the correction's CI; UAT gates 0/6. These metrics are not whole-product completion. Next verify green exact-SHA CI before implementing split/merge inverses and unified structural history. Existing data-safety, accessibility and UAT blockers remain binding. No merge or release.

### Reversible merge command (nondivergent subset) — 2026-12-10

Starting HEAD d3ceb16ba777fd279c0ee88bedfc4168939dd9dd: all four exact-HEAD runs succeeded ([application push](https://github.com/paolo-santucci/stesura/actions/runs/48415063571), [application PR](https://github.com/paolo-santucci/stesura/actions/runs/48415077302), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48415063688), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48415077283)). Application job 148700780132 logs confirm 43/43 domain and native tests, smoke, Clippy and rustfmt success; accessibility bus unavailable.

DOC-03/DOC-07/STO-10 partial: add a book-bound reversible merge primitive for adjacent chapters with an untitled second chapter. Reuse the existing recoverable merge/split journals to reattach the exact detached Markdown with its original UUID and restore the original manifest. Verify the archive and conservation before staging; unrelated saved prose survives. Participating prose and metadata must match the command snapshots: divergence is rejected without writes rather than guessed or discarded. Three regression tests authored first cover Unicode, stable identity, redo, unrelated edits, divergent prose, changed archive and cross-book rejection. No local cargo or rustfmt available; new exact-candidate CI pending. This is a conservative primitive, not complete merge Undo acceptance: divergent prose/Darlings, split inverse, unified >=50-action history, GUI integration, reference restoration and real recovery/accessibility validation remain open. Five-operation restricted storage subset remains 5/5 authored and 5/5 gated (100%); reversible command families with a primitive authored advance 3/5 (60%) to 4/5 (80%, merge restricted), 3/5 (60%) previously fully CI-gated on the initial HEAD; UAT gates 0/6. These are not whole-product percentages. Next verify CI, then implement the split inverse and divergence-preserving history. No merge to main or release.

### Reversible merge formatting correction — 2026-12-10

Starting HEAD fc3ccf29ae5c1cfe1d91d3acb2e99ae2dec7e786: application [push](https://github.com/paolo-santucci/stesura/actions/runs/48477876548) and [PR](https://github.com/paolo-santucci/stesura/actions/runs/48477881560) failed exclusively at rustfmt (exit 1). Both jobs 148917816432 and 148917833677 confirm 46/46 domain and native tests (including the three merge regressions), desktop integration, locked build, smoke and strict Clippy passed. Flatpak [push](https://github.com/paolo-santucci/stesura/actions/runs/48477876533) and [PR](https://github.com/paolo-santucci/stesura/actions/runs/48477881594) succeeded. GTK accessibility bus unavailable; checkout Node.js 20 deprecation warning observed.

DOC-03/DOC-07/STO-10/CI-03: apply the sole identical rustfmt hunk in src/storage/journal.rs, moving the private deletion import ahead of the merge re-export with unique source-context verification. No semantic change or new regression test; no new local test/formatter execution claimed. Five-operation restricted storage subset remains 5/5 authored and previously fully gated (100%); reversible command families remain 4/5 authored (80%, merge restricted), 3/5 previously fully gated (60%) until exact-candidate CI is green. UAT gates 0/6. Next verify exact new HEAD and both CI workflows before implementing split inverse and unified structural history. Existing divergence, Darlings, reference, GTK and recovery limitations remain binding. No merge or release.


### Reversible split command (nondivergent subset) — 2026-12-10

Starting HEAD 8c0ce2076cef2917d66909e952cf87307ef4be3d: all four exact-HEAD runs succeeded ([application push](https://github.com/paolo-santucci/stesura/actions/runs/48483788620), [application PR](https://github.com/paolo-santucci/stesura/actions/runs/48483794934), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48483788601), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48483794969)). Application job 148937593743 confirms 46/46 domain and native tests, build, smoke, Clippy and rustfmt; GTK accessibility bus unavailable.

DOC-03/DOC-07/STO-02/STO-10 partial: prepare a reversible split at a Unicode scalar offset, reserve a stable UUID, reuse the existing inverse merge command and split/merge journal conservation checks. Apply/redo may create a missing suffix file from captured Markdown; an existing destination must match exactly. Undo refuses divergent participating prose or metadata. Unrelated saved prose survives. Three regression tests authored first cover Unicode and stable identity, later unrelated edits, divergence and changed archive, boundaries and book identity. No cargo or rustfmt available locally; new CI pending, no red/green execution claimed. Five-operation restricted storage subset 5/5 authored and 5/5 previously CI-gated (100%); reversible command families with a primitive authored 4/5 to 5/5 (80% to 100%, split and merge restricted), 3/5 to 4/5 previously fully gated (60% to 80%) after confirming the prior HEAD. UAT gates 0/6. These are not whole-product percentages. Unified >=50-action history, divergence-preserving Undo/Darlings, references, GTK integration, accessibility and real crash/portal tests remain open. Next verify exact new SHA and CI, then unified structural history. No merge or release.

### Bounded structural history — 2026-12-10

Starting HEAD 30a07499cf141f00d9c8991fbdb22860c1af42e4: all four exact-HEAD runs succeeded ([application push](https://github.com/paolo-santucci/stesura/actions/runs/48486118545), [application PR](https://github.com/paolo-santucci/stesura/actions/runs/48486127634), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48486118565), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48486127707)). Application job 148945299440 confirms 49/49 domain and native tests, build, smoke, strict Clippy and rustfmt; GTK accessibility bus unavailable.

DOC-03/DOC-07/STO-10 partial: add a session-local, book-bound structural history module composing existing rename/reorder/delete/split/merge commands. Retain the latest 50 successful structural changes, truncate redo only after a new manifest change, reject out-of-band metadata, and move the cursor only after successful storage operations. Four regressions authored first cover mixed command ordering and later unrelated prose, capacity and redo branching/no-op, divergent inverse failure/retry, and cross-book/out-of-band rejection. No local cargo or rustfmt available; new exact-candidate CI pending, no red/green execution claimed. After interrupted transaction recovery, reopen and establish a new history; do not replay stale commands. Text and structural history are not yet unified with each other or the GTK editor. Divergent split/merge, Darlings, references, persistent history/recovery reconciliation, real crash/portal and accessibility gates remain open. Five-operation restricted storage subset remains 5/5 authored and gated (100%); reversible primitive families remain 5/5 authored (100%) and advance from 4/5 to 5/5 fully CI-gated (80% to 100%, split/merge restricted). UAT 0/6. Next verify exact new SHA and CI, then integrate divergence-preserving structural undo and unified text/structure orchestration. No merge or release.


### Structural history formatting correction — 2026-12-10

Starting HEAD b509d615f9519d6a032f09255d07a1fd50a55a40: application [push](https://github.com/paolo-santucci/stesura/actions/runs/48490691420) and [PR](https://github.com/paolo-santucci/stesura/actions/runs/48490700380) failed exclusively at rustfmt (exit 1). Both jobs 148960561567 and 148960590501 confirm 53/53 domain and native tests, including all four bounded history regressions, desktop integration, locked build, smoke and strict Clippy succeeded. Flatpak [push](https://github.com/paolo-santucci/stesura/actions/runs/48490691353) and [PR](https://github.com/paolo-santucci/stesura/actions/runs/48490700332) succeeded. GTK accessibility bus unavailable.

DOC-03/DOC-07/STO-10/CI-03: apply all six identical rustfmt hunks in src/storage/structural_history.rs after checking unique source context at the exact starting SHA. No semantic change or new regression test; existing history tests passed in both previous jobs. No local test or formatter run claimed; new exact-candidate CI pending. Five-operation restricted storage and reversible primitive families remain 5/5 authored and previously fully gated (100%); bounded structural history regressions advance from 0/4 observed passing to 4/4 (100%), but its full candidate gate remains open. UAT gates 0/6. Roadmap contains seven increments without an approved weighted progress model or complete acceptance ledger; no whole-product percentage asserted. Next verify exact new HEAD and both CI workflows before divergence-preserving structural undo and unified text/structure orchestration. No merge or release.

### Unified durable editing session — 2026-12-10

Starting HEAD de763e49ef1cd3d4f56535643831211c3ec9e8e3: all four exact-HEAD runs succeeded ([application push](https://github.com/paolo-santucci/stesura/actions/runs/48492522221), [application PR](https://github.com/paolo-santucci/stesura/actions/runs/48492530758), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48492522245), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48492530481)). Application job 148966672347 confirms 53/53 tests in both configurations, strict Clippy and rustfmt; accessibility bus unavailable.

DOC-01/DOC-07/STO-02/STO-10 partial: add an application-level EditingSession owning the opened book and one chronological 50-action history, using existing manuscript replacements, recoverable text journal and structural primitives. Record only successful changes, discard redo on a new edit, preserve redo on no-ops, and invalidate the session on storage failure because a failed write may already have published data. Three synthetic tests authored first cover interleaved Unicode split/text Undo/Redo with stable UUID and persisted content, invalid/no-op and redo branching, and external conflict/reopen. No local cargo or rustfmt available; new exact-candidate CI pending. This synchronous domain composition is not GTK integration or an autosave policy; full divergence preservation through Darlings, references, scene/rich text, recovery reconciliation, realistic memory and input/accessibility acceptance remain open. Five-operation storage subset and reversible primitive families remain 5/5 authored and previously fully gated (100%, restricted). Bounded structural history regressions 4/4 observed and fully gated on starting HEAD; new unified regressions 0/3 executed. UAT 0/6. Roadmap seven increments, none fully closed against all stated criteria; no weighted product completion model. Next verify CI, then continue unified history safety/GTK integration and divergence preservation. No merge or release.

### Prebuilt development container — 2026-12-10

CI-01/02/03/05/06 and NFR-06 partial: add an Ubuntu 24.04 amd64 development image aligned with the application, Flatpak and pagination spike workflows; consume the pinned Rust toolchain and committed Cargo.lock, include native GNOME development packages, Typst 0.13.1, headless/keyboard/PDF/desktop tools and the GNOME 50 SDK, Platform and Freedesktop 25.08 Rust extension. Validate the built image with network disabled using application tests, smoke, Clippy, rustfmt and metadata checks; publish successful trusted-branch builds to GHCR as latest and commit tags. PRs cannot publish; no application release or main merge. Document editor and CLI usage, private registry authentication, local fallback, and limitations in README. Existing application and Flatpak gates remain unchanged. No privileged container or nested Flatpak acceptance claim. OS packages, Rust installer, Typst download and Flatpak branches are not digest-pinned; optional related Flatpak runtimes and spike-only unlocked crates may need further downloads. Local Docker build and new exact-SHA CI not executed here; first publication and registry visibility remain unverified.

Starting HEAD 30c3e3283dc9990b173899ca295d90628a36943b: application push [48494343756](https://github.com/paolo-santucci/stesura/actions/runs/48494343756) and PR [48494349620](https://github.com/paolo-santucci/stesura/actions/runs/48494349620) failed formatting; Flatpak push and PR succeeded. Application job 148972765498 shows domain/native tests, application smoke, desktop checks and Clippy passed. Apply only the two observed rustfmt hunks in editing_session.rs without semantic changes; new CI pending. This infrastructure increment does not change product/UAT completion or close the prior development gaps.

Static follow-up: account for the Ubuntu base image's optional UID 1000 user and explicitly create the dependency staging directory with developer ownership; perform the Flatpak installation in a private D-Bus session. The initial workflow was observed running, not green; no successful build or publication claimed.

### Dedicated development container guide — 2026-12-10

CI-01/NFR-06 documentation increment: move the complete container usage instructions from README.md into docs/DEV_CONTAINER.md; retain a README entry point. Document Docker and rootless Podman CLI and VS Code attach, private registry login, explicit developer UID/GID mapping, SELinux mount labels, offline verification, updates and local builds. No application, image definition or workflow changes. Podman execution and VS Code attachment not tested locally; commands reviewed against official Podman and VS Code documentation. Existing GNOME Wayland, accessibility, nested Flatpak and UAT limitations unchanged.

Starting HEAD 4e02a0b4a51720322988c02044f1d820fe3466c7: development container [push](https://github.com/paolo-santucci/stesura/actions/runs/48498974995) succeeded; publish job 148988247880 confirms image build, offline verification and GHCR publication all succeeded. Development container PR 48498981941, application PR 48498981964, Flatpak push 48498974988 and Flatpak PR 48498981881 succeeded. No application push run at this SHA (path filters). Package visibility and Podman runtime compatibility have not been independently checked. No product completion change, no release or main merge.

### Development container CLI tools — 2026-12-10

CI-01/NFR-06: retain the existing git package and explicitly install vim, gh, git-filter-repo and ripgrep from Ubuntu 24.04 repositories. Extend the existing offline non-root image verification to execute the version commands for all five tools before publication; document their command names in docs/DEV_CONTAINER.md. No authentication or history-rewriting operations performed. Starting HEAD b4ea70522e97a667fb2baf93cfbe4b1f870b44bc: Flatpak push 48511329417 and PR 48511337847, application PR 48511337828 and development container PR 48511337849 all report success. Application and container push runs absent by path filters. New check authored before package change; local Docker/Podman execution not performed, no observed red/green result for the new checks yet. New exact-candidate CI and GHCR publication pending. No change to product/UAT completion or existing CI gates; no merge or release.

### Unified history action availability and capacity — 2026-12-10

Starting HEAD bae086f804a34a519a18279c9db8a129560347fa: all five exact-HEAD runs succeeded ([application PR](https://github.com/paolo-santucci/stesura/actions/runs/48523144353), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48523134494), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48523144296), [container push](https://github.com/paolo-santucci/stesura/actions/runs/48523134645), [container PR](https://github.com/paolo-santucci/stesura/actions/runs/48523144406)). Application job 149070833097 confirms 56/56 domain and native tests, build, smoke, Clippy and formatting. Container job 149070798868 confirms offline checks and GHCR publication. Accessibility bus unavailable.

DOC-07/STO-10/KEY-06 partial: expose read-only Undo/Redo availability and recovery-required state from the unified EditingSession so future GTK actions can be enabled consistently and disabled after storage failure, rather than duplicating history logic in the UI. Author two regressions first: availability through edit/no-op/undo/branch/conflict; exactly 50 retained mixed text/metadata actions after 51 successful edits, with persisted Unicode and metadata checked after undo and redo. No local execution or observed red/green result for the new tests; exact-candidate CI pending. Restricted structural primitives remain 5/5 authored and gated; unified history regressions advance from 3/3 authored and gated to 5/5 authored, 3/5 previously gated. No UAT gate closed (0/6); no fully accepted roadmap increment (0/7), an unweighted closure metric rather than an estimate of effort. GTK integration, divergent prose/Darlings, references, real recovery and accessibility remain open. No merge or release.


### Guarded projected editing — 2026-12-10

Starting HEAD 32a88da15e6e1a652244c60b60057a9ddcd8aadf: exact-SHA application [push](https://github.com/paolo-santucci/stesura/actions/runs/48546633013) and [PR](https://github.com/paolo-santucci/stesura/actions/runs/48546647880), Flatpak [push](https://github.com/paolo-santucci/stesura/actions/runs/48546632965) and [PR](https://github.com/paolo-santucci/stesura/actions/runs/48546647749), and development container [PR](https://github.com/paolo-santucci/stesura/actions/runs/48546647772) all succeeded. Application job 149152459640 logs confirm 58/58 domain and native tests, all five unified history regressions, build, smoke, strict Clippy and formatting. Accessibility bus unavailable. No container push run observed for this SHA.

DOC-01/DOC-07/STO-10 partial: prepare the safe GTK-to-domain editing boundary without enabling multi-chapter editing prematurely. Add two regression tests first for cross-chapter Unicode scalar offsets, stable IDs and durable Undo/Redo, and rejection of an outdated projection after reordering identical chapter text (including invalid/reversed offsets). Add EditingSession::replace_projected, validating the full projection including stable chapter spans before resolving offsets and sharing the existing durable replacement/history implementation. No UI, autosave or structural merge policy change; virtual separators remain protected under the interim policy. Cargo/rustfmt unavailable locally; tests authored first, but no observed red/green execution of the two new tests. Exact-candidate CI pending. Restricted storage subset 5/5 previously gated; existing unified regressions 5/5 now gated (previously 3/5); expanded set 5/7 verified, 7/7 authored. UAT 0/6; roadmap increments fully accepted 0/7 (unweighted closure, not effort). Next verify candidate CI, then integrate the projection and history with GTK without compromising autosave, IME, conflict handling or undo. Divergent prose/Darlings and references remain open. No merge or release.

### Plain development container — 2026-12-10

CI-01/NFR-06: replace the VS Code dev container with a plain image, `ghcr.io/paolo-santucci/stesura`, built from `container/Containerfile` and usable with rootless Podman (keep-id, `:Z`, SELinux on), airtight-box or Docker. Starting HEAD 8f53d45ea9da9cb4830660ea1f70ad3d5b4bd811 (`feature/application`). Same Ubuntu 24.04 package set (GTK 4, libadwaita, Pango, gdb, desktop/AppStream validators, poppler-utils, Xvfb, D-Bus, xdotool, flatpak-builder, git, git-filter-repo, vim, ripgrep), `gh` now from GitHub's apt repository, Typst 0.13.1 now checksum-verified, rustup and the `rust-toolchain.toml` channel in `/opt/rustup`, GNOME 50 Platform/SDK and the Freedesktop 25.08 Rust extension installed system-wide from the manifest, crate cache seed for `Cargo.lock` copied into `~/.cargo` by the bootstrap; user `dev` (uid 1000) without sudo. New `stesura-bootstrap` (git identity, gh, checkout discovery or clone of `feature/application`, safe.directory, pinned toolchain, crate cache, host report, smoke test) and `stesura-smoke-test` (image level; `--project` with the packaging/Flatpak contract tests, desktop/AppStream validation and domain tests; `--full` with the native tests, headless smoke run, strict Clippy and rustfmt), replacing `.devcontainer/verify.sh`. `.github/workflows/container.yml` replaces `devcontainer.yml`: shellcheck, image smoke test offline, bootstrap into a home volume, then the full smoke test with the network disabled; publication only from pushes to `main` or `feature/application`. `CONTAINER.md` replaces `docs/DEV_CONTAINER.md`. `CARGO_BUILD_JOBS`/`CARGO_PROFILE_DEV_DEBUG` are no longer image defaults (application.yml keeps them). Verified at authoring: `bash -n` on the three scripts and runs of both scripts outside the image (flow and options only; host lacks the image's packages). Not run at authoring: shellcheck, image build, smoke tests in the image; the new workflow on the pull request must provide that evidence. Application, Flatpak and pagination workflows unchanged; no product completion change, no release, no merge to main.

### Grouped projected text edits — 2026-12-11

Starting HEAD 8f53d45ea9da9cb4830660ea1f70ad3d5b4bd811: all five returned exact-HEAD runs succeeded ([application PR](https://github.com/paolo-santucci/stesura/actions/runs/48612751420), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48612738231), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48612751621), [container push](https://github.com/paolo-santucci/stesura/actions/runs/48612737947), [container PR](https://github.com/paolo-santucci/stesura/actions/runs/48612751333)). Application job 149389259816 confirms 60/60 tests in both configurations, desktop checks, native build, smoke, strict Clippy and rustfmt. Application push absent by path filters; accessibility bus unavailable.

DOC-01/DOC-07/STO-02 partial: add an explicit projected edit group at the application editing-session boundary. Each range uses Unicode scalar offsets in the logical projection after preceding edits; virtual chapter separators remain protected. Validate the complete group before storage, persist through the existing recoverable text journal, and record one chronological Undo/Redo action. Empty and net-no-op groups preserve redo; invalid intermediate ranges do not publish earlier edits. Three regressions authored first for grouped cross-chapter Unicode replacements with durable Undo/Redo, invalid later edits preserving disk and redo, and empty/net-no-op batches. No local cargo or rustfmt available; no observed red/green execution of these new tests, exact-candidate CI pending. This is a synchronous domain API, not actual GTK user-action grouping, IME handling, autosave, or final structural merge policy. No changes to the enabled GUI. Existing unified history tests now 7/7 CI-verified (previous checkpoint 5/7); new grouped regressions 3/3 authored, 0/3 verified. Restricted structural primitives remain 5/5 CI-gated; UAT 0/6; fully accepted roadmap increments 0/7 (unweighted closure, not overall effort). Next verify candidate CI, then integrate buffered GTK actions with the projection and history while preserving recovery, IME and caret behavior. Divergent prose/Darlings and references remain open. No merge or release.

### Grouped editing formatting gate repair — 2026-12-11

Starting HEAD 10a6b8119c3c13e61f3b767f15743185e853f810: application [push](https://github.com/paolo-santucci/stesura/actions/runs/48677145602) and [PR](https://github.com/paolo-santucci/stesura/actions/runs/48677152310) and development container [PR](https://github.com/paolo-santucci/stesura/actions/runs/48677152269) failed solely at the observed formatting check; Flatpak [push](https://github.com/paolo-santucci/stesura/actions/runs/48677145413) and [PR](https://github.com/paolo-santucci/stesura/actions/runs/48677152294) succeeded. Application job 149618079975 and container job 149618102067 confirm 63/63 tests in both configurations, including all three grouped editing regressions, native build, smoke and strict Clippy. Accessibility bus unavailable. Apply the exact four rustfmt hunks in src/editing_session.rs; no semantic change or weakened gates. New exact-candidate CI pending; no new tests necessary for a formatting-only repair. Unified history regression execution advances from 7/10 to 10/10 (70% to 100%, fixed current suite; full candidate gate remains pending). Restricted structural primitives remain 5/5 previously gated; UAT 0/6; fully accepted roadmap increments 0/7 (unweighted closure, not overall effort). Next verify candidate CI before integrating GTK user actions, preserving autosave, IME, conflict handling and caret behavior. No merge or release.

### Container on common-container — 2026-12-11

CI-01/NFR-06: the container is rebuilt on `paolo-santucci/common-container`, included as the `container/common` submodule (common-container `main`, 0d76d46). Starting HEAD 15e2490 (`claude/container-restructure`, PR #4 into `feature/application`). From the common parts: base packages (`install/base-ubuntu.sh`, which adds `just`), user `dev` without sudo (`install/user.sh`), profile installation, the bootstrap and smoke-test frameworks and the Rust stack (`stacks/rust/install.sh`, `cargo-seed.sh`; the toolchain pin is now recorded in `/opt/rustup/cc-toolchain`). `container/bootstrap.sh` and `container/smoke-test.sh` keep only Stesura's steps and checks; `--clone` still checks out `feature/application`. The bootstrap's host report moved to the smoke test's warnings; the `USERNAME`/`USER_UID`/`USER_GID` build arguments are gone. Package set, Typst pin, Flatpak runtimes and image name are unchanged. `.github/dependabot.yml` (`gitsubmodule`, target `feature/application`) only takes effect once it reaches `main`, where Dependabot reads its configuration. Verified at authoring: `bash -n` on the container scripts and runs of both scripts outside the image against the submodule (flow and options only). Not run at authoring: shellcheck, image build, smoke tests in the image; the Container image workflow on PR #4 must provide that evidence.

### Staged projected user actions — 2026-12-11

Starting HEAD 085bd7b4f69550220db29242450dbbd72a7a028e: all five exact-HEAD runs succeeded ([application push](https://github.com/paolo-santucci/stesura/actions/runs/48688964710), [application PR](https://github.com/paolo-santucci/stesura/actions/runs/48688968712), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48688964720), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48688968683), [container PR](https://github.com/paolo-santucci/stesura/actions/runs/48688968676)). Application job 149659101211 logs confirm 63/63 tests in both configurations and successful native smoke, Clippy and formatting. Accessibility bus unavailable; no container push run observed.

DOC-01/DOC-07/STO-02/STO-10 partial: introduce a staged projected user action with no disk or history changes before commit. Preview uses Unicode scalar positions and protected virtual separators; invalid replacements poison the group, discard is side-effect-free, and commit revalidates book identity and the full manuscript baseline before reusing durable journal/history. Existing batch API delegates to this single implementation. Four domain regression tests authored first cover preview/atomic Undo, discard and poisoned group preserving redo, reorder with identical text, and cross-book/changed-prose rejection. Add a native GtkTextBuffer smoke probe exercising actual Unicode iterator offsets and a delete/insert user action, preview, save and Undo/Redo on a synthetic single chapter. This is not a production signal adapter: existing GUI and autosave remain unchanged; multi-chapter input, IME, conflict/caret UX, divergent prose/Darlings and references remain open. No local cargo or rustfmt available; no observed red/green execution of new tests, exact-candidate CI pending. Unified history regression suite previously 10/10 CI-verified; now 14 authored, 10 previously verified (new staged tests 0/4 observed); native staged probe 1/1 authored, 0/1 verified. Restricted structural primitives remain 5/5 CI-gated, UAT 0/6 and fully accepted roadmap increments 0/7 (unweighted closure, not overall effort). Next verify candidate CI, then connect production GTK user-action signals and buffer reconciliation without sacrificing recovery/IME. No merge or release.

### Native projected user-action signal adapter — 2026-12-11

Starting HEAD f237222252904334e4655128832bffbeeb23c82c: all five exact-HEAD runs succeeded ([application push](https://github.com/paolo-santucci/stesura/actions/runs/48730688156), [application PR](https://github.com/paolo-santucci/stesura/actions/runs/48730696780), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48730688220), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48730696932), [container PR](https://github.com/paolo-santucci/stesura/actions/runs/48730696759)). Application job 149799009425 logs confirm 67/67 tests in both configurations, all four staged regressions, GTK offset smoke, Clippy and formatting. Accessibility bus unavailable; no container push run observed.

DOC-01/DOC-07/STO-02 partial: replace the manually mirrored native smoke with a reusable GTK signal adapter capturing the outermost begin/end-user-action and pre-default insert/delete offsets. Reconcile the projection at begin, after each changed signal and at end; reject and discard the candidate on the first mismatch, including a protected virtual separator deletion even if subsequently restored. The adapter does not write or alter the GTK buffer. Three synthetic smoke scenarios authored first: nested Unicode replacement with durable Undo/Redo, divergence that cannot be rehabilitated by restoring visible text, and stale initial buffer. Live Workspace, native Undo ownership, autosave, IME, conflict/caret reconciliation, ungrouped edits and multichapter input remain deliberately unconnected; no UAT exposure. No local execution or observed red/green result for the modified smoke; exact-candidate CI pending. Unified history tests advance from 10/14 to 14/14 verified; previous native probe 1/1 verified; expanded native signal scenarios 0/3 verified, 3/3 authored. Restricted structural primitives remain 5/5 CI-gated, UAT 0/6 and fully accepted roadmap increments 0/7 (unweighted closure, not overall effort). Next verify candidate gates before connecting the live workspace, including safe rollback/reconciliation and autosave. No merge or release.

### Formatting repair after projected user actions — 2026-12-11

Starting HEAD cf2b86a (`feature/application`). `cargo fmt --all -- --check` failed on `src/ui/projected_group_smoke.rs` (from ae1c372): the application workflow's Formatting step and the Container image workflow's full offline smoke failed on that diff alone. Applied rustfmt's formatting to that file only; no behavioural change. Verified at authoring: rustfmt 1.9.0 (local stable, the pinned 1.100.1 toolchain was not downloadable here) reports the whole module tree from `src/main.rs` formatted. Not run at authoring: build, tests; the workflows on the pull request must provide that evidence.

### Selection checkpoint for rejected projected actions — 2026-12-11

Starting HEAD 1eeb96ae92e189c0d54d5378916d439ff48bc53b: all five exact-HEAD runs succeeded ([application push](https://github.com/paolo-santucci/stesura/actions/runs/48740601100), [application PR](https://github.com/paolo-santucci/stesura/actions/runs/48740609814), [Flatpak push](https://github.com/paolo-santucci/stesura/actions/runs/48740601121), [Flatpak PR](https://github.com/paolo-santucci/stesura/actions/runs/48740609721), [container PR](https://github.com/paolo-santucci/stesura/actions/runs/48740609675)). Application job 149831637655 logs confirm 67/67 tests in both configurations, all three native projected signal scenarios, strict Clippy and formatting. Accessibility bus unavailable.

DOC-01/DOC-07 partial: capture the native insertion and selection-bound offsets at the start of the outermost GTK user action, return them with the candidate or rejection, and provide explicit selection restoration with bounds checks after the owner reconciles the original projection. This preserves backwards selection direction without letting the signal adapter replace text or save. One synthetic native regression authored first: protected separator deletion rejects the action, restoration refuses an incompatible short buffer, and after explicit synthetic text reset restores the original backwards Unicode selection without disk/history mutation. No automatic rollback or real workspace connection; the owner must still resolve conflicts without discarding prose, handle native undo ownership, ungrouped edits, IME and autosave. No local cargo/rustfmt or observed red/green execution of the new scenario; exact-candidate CI pending. Unified history remains 14/14 previously verified; native signal scenarios advance from 0/3 to 3/3 verified at starting HEAD, now 4 authored with 3 previously verified. Restricted structural primitives remain 5/5 CI-gated, UAT 0/6, fully accepted roadmap increments 0/7 (unweighted closure, not overall effort). No merge or release.

## Stack merged into main — 2026-12-17

With the project owner's authorization, the stacked pull requests were merged into main in order with merge commits: [#2](https://github.com/paolo-santucci/stesura/pull/2) (`spike/native-pagination`), [#3](https://github.com/paolo-santucci/stesura/pull/3) (`feature/application`), [#6](https://github.com/paolo-santucci/stesura/pull/6) (`docs/specification-v0.5`) and [#7](https://github.com/paolo-santucci/stesura/pull/7) (`docs/ux-reference-wiki`). Before merging #3, a rustfmt-only repair of `src/ui/projected_group_smoke.rs` (the `Outcome` type alias) was pushed to `feature/application` as 70770dc; its exact-SHA application checks, Flatpak sandbox and container build-test-publish runs succeeded. #6 and #7 had no new CI after their base changed to main; a local merge of both onto main passed `cargo fmt --all -- --check`, and its only source difference from the `docs/specification-v0.5` head (whose Clippy and tests had passed) was that repair. Development now branches from main: Dependabot targets main, the application, Flatpak and container workflows run on pushes to main only (the pagination spike workflow likewise, instead of its retired branch), only main publishes the container image, and `stesura-bootstrap --clone` checks out main. `feature/application` and the other merged branches are retired. No release, no change to UAT or validation status.

## ADR: GTK 4.22 / Libadwaita 1.9 floor (OQ-12)

- **Date:** 2026-12-20
- **Status:** Approved by the project owner; implemented in 6769cf0 (draft [PR #12](https://github.com/paolo-santucci/stesura/pull/12), not merged).
- **Requirements:** FR-19, FR-20, NFR-07; parent FR-01.

### Decision

Raise the GTK/Libadwaita floor to the GNOME 50 runtime level that the Flatpak already uses:

- The application requires GTK 4.22 and Libadwaita 1.9 (`gtk4` 0.11 with `v4_22`, `libadwaita` 0.9 with `v1_9`).
- The application workflow runs on `ubuntu-26.04`.
- The development image is built from `ubuntu:26.04`, and its smoke test fails below GTK 4.22 or Libadwaita 1.9.
- The `ubuntu:26.04` base is a project deviation from `container/common/RULES.md` §4. `container/common/` is not edited.

### Rationale

Native CI and the development image provided GTK 4.14 and Libadwaita 1.5 (Ubuntu 24.04), while the Flatpak used the GNOME 50 runtime. Native gates did not prove what ships, and the floor that later work needs was absent.

### Consequences

A host with older libraries can still build and test `stesura-core`, but not the application: use the development image for application gates. `docs/SPECIFICATION.md` (ADR-08, provisional GNOME 50) is not edited in M1; this entry is the recorded write-back for OQ-12.

## M1 checkpoint: core crate split, typed errors and GNOME 50 floor (2026-12-20)

Starting HEAD 98056ac (`main`). Branch `feature/m1-core-crate`, draft [PR #12](https://github.com/paolo-santucci/stesura/pull/12). Commits: 0249f83 (workspace split), ecb3352 (unused histories removed), 3f014a2 (owned library handle), 7dceace (typed core errors), 6769cf0 (library floor).

FR-01 to FR-21, NFR-01 to NFR-07 (parent FR-01, FR-02):

- Layout: the root package `stesura` is the GTK application; the GTK-free library is the workspace member `crates/stesura-core`. The `gui` feature and the non-GUI `main` stub are removed. `spikes/native-pagination` stays outside the workspace.
- `TextHistory` and `StructuralHistory` are removed; the `EditingSession` history is the only Undo history and `StructuralCommand` is retained. `EditingSession` owns a cloned `Library` handle.
- Core operations return `stesura_core::Error`. `src/ui/error_text.rs` maps every variant to an English and Italian message with no wildcard arm, so raw internal error text is not shown.
- CI, path filters, the development image, its smoke test and the command documentation cover every workspace member. CI also counts core tests, checks that the core dependency tree is GTK-free and builds the core for Android.
- The GTK floor follows the ADR above.

Commands, from the application workflow: `cargo test --locked -p stesura-core`, `cargo build --locked -p stesura-core --target aarch64-linux-android`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `python3 tests/test_packaging.py`.

Tests, authored and executed: core tests went from 67 to 92 (net, after removing the 6 tests of the old histories); 3 application tests were added. In CI on 6769cf0 the core ran 92 passed, 0 ignored, the application 3 passed, and the smoke lines were printed. On the authoring host, `cargo test --locked -p stesura-core` ran 92 passed, 0 failed, 0 ignored and `python3 tests/test_packaging.py` ran 2/2. That host has GTK 4.14.5 and Libadwaita 1.5.0, so application gates were not run there for this entry.

CI evidence:

- 7dceace (before the floor raise): [application](https://github.com/paolo-santucci/stesura/actions/runs/50660777640) and [Flatpak](https://github.com/paolo-santucci/stesura/actions/runs/50660777623) succeeded.
- 6769cf0: [application](https://github.com/paolo-santucci/stesura/actions/runs/50661477761) succeeded (`ubuntu-26.04`, GTK 4.22.4, Libadwaita 1.9.1, including the Android aarch64 build step) and [Flatpak](https://github.com/paolo-santucci/stesura/actions/runs/50661477967) succeeded.
- 6769cf0: [container image](https://github.com/paolo-santucci/stesura/actions/runs/50661552172) succeeded as a manual `workflow_dispatch` run, including `stesura-smoke-test --full` inside the image (68 passed, 4 warnings, 0 failed). The workflow is normally disabled manually and was enabled for this PR with the owner's approval.

Remaining gaps: Android runtime behaviour is not verified (the core is only compiled for that target). Orca, IME and real GNOME Wayland are not verified, and CI smoke has no accessibility bus; UAT gates are unchanged at 0/6. The live editor still does not use `EditingSession`. CI for the documentation commit that carries this entry is not yet observed.

Next step: commit the documentation, observe the CI runs on that exact SHA, and leave PR #12 in draft until the owner authorizes a merge.

## ADR-15 — Book format: Pandoc Markdown chapters, in-text identifiers, one TOML-headed file per item (OQ-19)

Status: Approved by the owner on 2026-12-22 (first text: 2026-12-20, revised 2026-12-22).
This closes OQ-19 and M4 MC-03. The M4 code still implements the first text: M5 starts after
the rework listed under Consequences.

Owner decisions of 2026-12-22 recorded here: Markdown stays the canonical format (Org and
AsciiDoc rejected); TOML is the only metadata syntax; italic `*x*`, bold `**x**`, bold
plus italic `***x***`, one spelling each; underline stays `[x]{.underline}`; no version 1
handling; library sync between machines is expected; a Darling leaves no mark in the text;
the amendments of `docs/reports/Novel file format evaluation.md` are accepted as listed
under "Source of each change".

Context: M4 freezes the content model before the editing session (M5) and the editor (M6)
(risks R-04, R-13). No real writing exists, so the format may change without migration
until the 1.0 plan completes (D-08). Review of the first text found these faults:
`*** {#s-<uuid>}` is not a rule in Pandoc or CommonMark; the first section of a chapter
had no identity; bold was missing; shared index files collect sync conflicts; a span with
an unknown attribute froze its text; one unknown TOML key stopped a book from opening.

Decision:
1. Versions. Every TOML document of a book (`book.toml` and every item-file header)
   carries `schema_version = 2`. A document with another version is refused before any
   write. There is no version 1 handling and no migration: until the 1.0 plan completes
   the format may change without a version bump, and development libraries are discarded.
   Unknown keys are preserved on rewrite and reported, not refused. TOML documents are
   read and rewritten with a format-preserving editor (`toml_edit`); the strict
   unknown-key check is removed only together with that move.
2. Dialect. Chapter, note, Darling and section bodies are Pandoc Markdown as read by
   `pandoc -f markdown` (reference: Pandoc 3.15, `docs/references/pandoc/`), limited to
   this subset. Everything Stesura writes is valid for that reader; not every valid Pandoc
   file is editable (item 3).
   - Paragraphs are one line each, separated by one blank line; a single final newline is
     preserved.
   - Italic `*x*`, bold `**x**`, bold plus italic `***x***`. Underscore emphasis
     (`_x_`, `__x__`) is not canonical and loads as an unknown node.
   - Underline `[x]{.underline}`, strike `~~x~~`, flush paragraph `[x]{.flush}`.
   - Verse: one stanza is one block of consecutive `| ` lines (Pandoc line block).
   - Section break: a line `***` alone.
   - Section marker, note anchor and placeholder: items 5 and 6.
3. Canonical or unknown. A construct is typed only when its bytes are its canonical form;
   everything else is an unknown node holding its raw bytes, so parse then serialise is
   the identity on every UTF-8 source and unchanged files are never rewritten. Unknown
   nodes cannot be split or altered by edits. One refinement: a bracketed span
   `[text]{attributes}` whose attributes are not known is a typed span that keeps its
   attribute bytes verbatim and whose inner text stays editable, so a later Stesura can
   add an inline mark without freezing text in an older one.
4. Offsets. Unicode scalar positions over visible text; one U+FFFC per atomic node
   (section break, note anchor, placeholder, unknown block). A placeholder's own text is
   not visible manuscript text. Markup, section markers and chapter titles are excluded.
   One virtual newline between chapters.
5. Sections. A section is the text between breaks. Its identity is a marker paragraph
   `[]{#s-<uuid>}`, alone in its block, at the start of the section. The first section
   of a chapter has a marker and no `***`.
   - Stesura writes a marker for every section of a chapter that has a break, and for a
     sole section only when something refers to it (a card note, a tag, a note target).
   - A marker is typed only at the start of a chapter or directly after a `***`.
     Anywhere else, or as a second marker in the same section, it is an unknown block.
   - A bare `***` is a normal boundary. Its section gets an identifier at the next edit
     of that chapter, never on opening.
   - A section with a marker and no other block is an empty section (a card with no prose
     yet).
   - Duplicate identifier: both boundaries stay; the first keeps the identifier, the other
     gets a new one and a copy of the section data at the first edit, with a notice. This
     waits while a sync conflict copy of that chapter exists.
   - Section data whose marker is missing is kept and listed, never deleted.
   - Sections have no title, as in NEO. Where one is listed or searched (Outline, Go to,
     UX-17) it is shown by its card note or, without one, by its first line. Screenplay
     scenes keep their headings.
6. Identifiers and inline items. Chapter UUIDs live in `book.toml`. Section, note-anchor
   and placeholder UUIDs live in the text. Note and Darling UUIDs are their file names.
   - Note anchor: `[]{#a-<uuid>}`.
   - Placeholder: `[reminder text]{#p-<uuid> .placeholder}`. The reminder is stored
     inline, is one paragraph at most, and is escaped like prose. Resolving a placeholder
     removes the span (undoable). There is no `annotations.toml`.
   - A Darling leaves no mark in the text. Its header stores its origin: chapter, section
     and nearby words. Restore is a best-effort match on that origin (owner decision,
     accepted against NOT-05's "stable references").
   - Owner reading of DAT-03: a placeholder's reminder is text the author typed and may
     live in the chapter; ghost notes, highlights, computed values and caches may not.
7. Layout: one file per item. Shared index files are dropped and `outline.toml` is not
   introduced. File names are a typed kind plus UUIDs only and never contain a title.

   ```
   books/<book-uuid>/
     book.toml                        title, chapter titles and order
     manuscript/<chapter-uuid>.md     chapter body, no header
     sections/<section-uuid>.md       header: section data; body: the card note
     notes/<note-uuid>.md             header: target and order; body: the note
     darlings/<darling-uuid>.md       header: origin; body: the cut text
     loose/<section-uuid>.md          header: kind, order; body: the parked prose
     loose/<chapter-uuid>.md          the same for a chapter, with its title in the header
     .deleted-<chapter-uuid>.toml     deletion record
     conflicts/<intent-uuid>/         retained copies and their record (item 9)
   ```

   - An item file starts with a TOML header between two `+++` lines, then a blank line,
     then a body in the dialect of item 2.
   - A section file exists only for a section that has something to store. Its identifier
     is the file name and is not repeated inside.
   - A note targets the book, a chapter, a section or an anchor. Lists are ordered by a
     stored value in each header, since no index holds the order.
   - Loose cards (OUT-07): parking a section moves its prose from the chapter to
     `loose/<section-uuid>.md` with `kind = "section"`; the identifier does not change, so
     its file in `sections/` stays as it is. The marker is not repeated in the body.
     Placing it again writes the prose and its marker into a chapter and removes the loose
     file. Each direction is one journaled operation. A card with no prose is a loose file
     with an empty body and its note in `sections/`. A parked chapter has
     `kind = "chapter"` and keeps its section markers in the body. Word counts and exports
     ignore `loose/`. A deleted loose card becomes a Darling (MOD-06). When sync leaves an
     identifier both in a chapter and in `loose/`, both are shown and neither is deleted.
     This ADR fixes the format only; the loose card feature belongs to its own milestone.
   - A new kind of item (for example characters) is a new folder of item files; this ADR
     adds none.
   - Deliberate differences from SPECIFICATION §14.1: no index files; note bodies named by
     note UUID; `sections/`, `loose/` and `conflicts/` are new.
8. Journal: one intent shape, an operation tag plus ordered file writes (before, after),
   manifest last, used by every multi-file and manifest operation. The file kinds it names
   follow item 7.
9. Recovery conflicts keep both versions: when any destination holds neither the recorded
   old nor new bytes, recovery keeps every on-disk file, writes Stesura's intended bytes to
   `conflicts/<intent-uuid>/` with a record, clears the intent and reports "kept both".
   The core never deletes a retained copy. This differs from STO-05's adjacent conflict
   chapter, which needs the reconcile UI of M5/M6; it is the data-safe minimum.
10. API breaks accepted under D-08: `Library::list` returns a listing with damaged entries;
    `recover_pending` returns a typed outcome; `Error::Conflict` becomes `ExternalChange`;
    `UnsupportedText` is narrowed; `markdown::encode`/`decode` and `ChapterText` are
    removed; the sidecar index types are replaced by item files; the placeholder record
    moves into the document model.

Open points: none. The owner settled the last two on 2026-12-22: no section titles (item 5)
and loose cards in `loose/` (item 7).

Recorded for later work (not part of this decision):
- Tolerant loading for synced folders (STO-11): open incomplete books with a notice, never
  treat an empty or missing file as deleted, list sync conflict copies.
- Keep the recovery journal, the lock and caches outside the synced folder.
- Run every sample file of the format through real Pandoc in the tests; this needs Pandoc
  in the development container image.
- Open a newer book read-only instead of refusing it, and an optional `requires` list in
  `book.toml`; both before the first real use, not now.
- Merge by identifier from a proven common ancestor; until then both versions are kept.
- Add a `README.txt` to each book folder. The reader's description of the format is
  `docs/FILE-FORMAT.md`; it changes in the same commit as this ADR or the codec.

Alternatives considered: Org (rejected: emphasis next to `’`, `«`, `»` and `—` is not
recognised, no general escape for prose); AsciiDoc (rejected: no released specification,
would replace the canonical format and the M4 codec); `_x_` for italic (rejected: it
cannot mark part of a word, so a second spelling would be needed); section identity on
the break, `*** {#s-<uuid>}` (rejected: not a rule in Pandoc, first section without
identity); a fenced div per section (rejected: a lost fence changes the structure);
section identity by position in a sidecar (rejected: sync and external edits re-associate
identities, DAT-04); shared index files (rejected: unrelated additions on two machines
conflict); YAML front matter (rejected: a second metadata syntax, no Rust editor as mature
as `toml_edit`; accepted cost: another Markdown tool shows the `+++` header of a note or
Darling as text); a title in file names (rejected: AGENTS.md section 3, stale after a
retitle); `==x==` or `<u>` for underline (rejected: wrong meaning in Pandoc, or HTML in
the source); in-text identifiers as HTML comments (rejected: hidden HTML, §14.2); an
anchor per Darling (rejected: permanent marks in the prose).

Consequences:
- Rework of the M4 code: the inline scanner (bold, `***x***`, generic span), the block
  rules (section marker, bare `***`, verse stanzas), the document model (bold mark,
  section identity, placeholder text), the sidecar module (item files with TOML headers,
  `toml_edit`), the journal file kinds, and the golden, property and EC-10 tests.
- Hand-wrapped paragraphs, CRLF files and headings still load as read-only unknown blocks
  until an explicit conversion exists. A bare `***` is no longer one of them.
- A plain Pandoc export shows an empty paragraph for each section marker and prints
  placeholder text; Stesura's own exporters remove both.
- A placeholder reminder cannot contain a line break, and editing it rewrites the chapter
  file.
- Listing notes or Darlings scans a folder.
- `docs/SPECIFICATION.md` §14.1 and §14.2, the SP-spec M4 grammar and
  `docs/references/pandoc.md` are updated in the same commits as the code.
- The M4 code merged as 208dcf8 implements the first text, not this one.

Verified by hand on 2026-12-22 with `pandoc -f markdown -t html` 3.15: italic beside `«`,
`»`, `’` and `—`, inside a word and in `Dell’*«altro»*che`; bold; bold plus italic;
underline; strike; the flush span; a two-line verse stanza; the marker paragraph, with and
without a preceding `***`; the inline placeholder. The first text's `*** {#s-…}` came out as
literal text. Not yet verified: an automated test of these samples, and sync behaviour,
which comes from documentation and a simulation; no sync tool was run.

Source of each change (report amendment, then where it is here): 1 section marker and
named reader, items 2 and 5 with rules for a misplaced marker; 2 bold, item 2; 3 one file
per item, item 7 with TOML headers instead of YAML; 4 inline placeholder text, item 6;
5 unknown attributes editable, item 3; 6 versions and unknown keys, item 1 keeps unknown
keys and the rest is later work; 7 verse as consecutive lines, item 2; 8, 9, 10 and 12,
later work; 11 merge by identifier, deferred.

## M4 checkpoint: versioned book format and lossless round trip (2026-12-21)

Requirement IDs: NFR-01, NFR-02, NFR-03, NFR-04, NFR-05, NFR-07, NFR-09, NFR-10, FR-12 (SP-spec M4), built on ADR-15 (format version 2, OQ-19).

Changes (branch feature/m4-document-format, base f1b3729, 12 commits up to e616d12):

- A typed document model (`document`) and a canonical-or-unknown Markdown codec (`markdown`: parse, serialise, escape table, inline scanner) where parse then serialise is the identity on every UTF-8 source.
- Format version 2 for every TOML file of a book, damage-tolerant listing, baseline verification, sidecar schemas, retained recovery copies.
- One generalised journal (operation tag plus ordered file writes, manifest last) used by every multi-file operation; the legacy journal and `recover_intent` are removed.
- `Manuscript` reads shared chapter documents; `EditingSession` signatures are unchanged.
- GUI smoke flows for damaged, recoverable and recovered books.

Deliberate contract changes (accepted under D-08, listed in ADR-15 item 8): `Library::list` returns a listing with damaged entries; `recover_pending` returns a typed outcome; `Error::Conflict` becomes `ExternalChange`; `UnsupportedText` is narrowed; `markdown::encode`, `markdown::decode` and `ChapterText` are removed; format version 1 books are listed as damaged and not migrated.

Tests, authored and executed on this host (counts from `cargo test --locked -p stesura-core -- --list`). The assessment baseline was counted, not run: markdown 2, manuscript 6, journal 19, storage 15. After M1 the core had 92 tests. Now: 402 passed, 0 failed, 0 ignored, in debug and in `--release`. By module prefix: document 59, editing_session 30, error 5, manuscript 11, markdown 60, storage 231 (of which 116 in `storage::journal`, 5 `fault_matrix`, 28 `storage::acceptance`), testing 6. The application crate tests were not run here.

Gates run on the authoring host (rustc 1.100.1, cargo 1.100.1, pinned by rust-toolchain.toml; Linux x86_64):

| Gate | Result |
| --- | --- |
| `cargo test --locked -p stesura-core` | exit 0, 402 passed |
| `cargo test --locked -p stesura-core --release` | exit 0, 402 passed |
| `cargo test --locked -p stesura-core --release markdown::properties` | exit 0, 12 passed (suite 0.24 s) |
| `cargo clippy --locked -p stesura-core --all-targets -- -D warnings` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo build --locked -p stesura-core --no-default-features` | exit 0 |
| `cargo tree -p stesura-core --no-default-features` | 39 lines, no GTK, GIO, GLib or Adwaita crate |
| `git diff --exit-code Cargo.lock` | exit 0 |
| `python3 tests/test_packaging.py` | 2 tests OK |
| `cargo doc --no-deps -p stesura-core` | exit 0 but **18 warnings, not 0** (see below) |
| `cargo test --locked --workspace`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `--smoke` | not run: host has GTK 4.14, the floor is 4.22. CI pending until the exact-SHA run is observed |
| Flatpak, `desktop-file-validate`, `appstreamcli`, `tests/test_flatpak.py` | not run for this entry |

The rustdoc gate does not meet its target: 18 warnings, all "public documentation links to private item" (for example `Library::apply_intent`, `LineEnding::Newline`, `classify`, `build_split`). They need the links turned into plain code spans in the owning files; this entry changes no source, so they are recorded and not fixed.

Measurements (NFR-03, NFR-04; `cargo test --locked -p stesura-core --release markdown::performance -- --nocapture`; rustc 1.100.1, release profile, no extra flags, no `target-cpu`; Intel Core i7-11850H 2.50 GHz, 4 logical CPUs as reported by nproc, Linux x86_64; synthetic fixture of 100 chapters and 150,000 words, seed 0x05EED0150000, one run on a possibly shared host):

- Parse plus serialise of the whole fixture: 55.0 ms, best of 3, bound 500 ms (met).
- Retained size: pre-M4 String baseline 870,374 B; document model 1,196,970 B (1.375x); model plus one clone 1,197,866 B (1.376x); bound 1.5x (met).
- After an edit of one chapter, 99 of 100 chapter allocations are shared; unchanged chapters cause zero re-encodes.
- Property suite (MC-01) under release: 0.24 s in total, well within the 60 s budget of NFR-02.

Complexity disclosure: no complexity tool is available on this host (scc, tokei, lizard and rust-code-analysis-cli are absent), so the AGENTS.md section 2.6 limit of 500 per file is unmeasured. By line count the largest files are `editing_session.rs` (1,433), `storage.rs` (1,326), `document/edit.rs` (955), `markdown/properties.rs` (808) and `storage/acceptance.rs` (784); a large share of these lines is test code, which does not establish compliance.

Remaining gaps: exact-SHA CI for the branch is not observed; the workspace gates, `--smoke`, Flatpak and the accessibility, IME and GNOME Wayland checks are unverified; UAT gates are unchanged at 0/6; the live editor still does not use `EditingSession`; the 18 rustdoc warnings above.

ADR-15 status: Proposed, owner approval pending. Approval is requested here and is not assumed. (Update 2026-12-22: the owner approved a revised ADR-15; this checkpoint describes code written for the first text.)

Next step: the owner decides on ADR-15; M5 is blocked until approval. Meanwhile, observe CI on the exact SHA of the branch and fix the rustdoc links.

## M3 checkpoint: risk experiments, verdicts pending (2026-12-21)

Starting HEAD f1b3729 (`main`). The three experiments are separate Cargo projects under `spikes/`, each with its own `[workspace]` table, and are now also listed in the root `[workspace].exclude`. No file under `src/` or `crates/` and no `Cargo.lock` of the root was changed. The experiments are not committed, there is no pushed draft PR and no exact-SHA run of their workflows, so every verdict is still **PENDING** and no CI link is cited: the links stay "pending" until the owner authorizes pushing the draft PR (section 4 of AGENTS.md).

Spec FR-13, FR-26, FR-27, FR-28, NFR-06. Verdict files: [chapter-sheets](../spikes/chapter-sheets/VERDICT.md), [publish-offline](../spikes/publish-offline/VERDICT.md), [text-input-a11y](../spikes/text-input-a11y/VERDICT.md); shared tooling in `spikes/m3-common/`.

Outcomes, local evidence only (Xvfb, no IBus, no Orca, no Wayland; not CI-verified):

- (a) chapter sheets on `GtkTextView` (MC-01): PENDING. Strategy S1 passes every automated Must criterion this host could run (A-BUILD to A-IME-AUTO, three runs each; scroll, resize, zoom, boundary, empty and trailing chapter, 150,000-word load, titles; large-document latency p95 about 20 ms against the 50 ms threshold). A-ORCA-ATSPI could not run here (AT-SPI registry unreachable, exit 69), and A-IME-MANUAL and A-ORCA-MANUAL were not performed by a person. The three canon gaps (empty chapter, drop cap, pad-top versus chapter head) are recorded under A-CANON as decisions awaiting the owner. S1 used 3 of 3 fix attempts; S2 was not needed.
- (b) offline Typst PDF and Italian spelling in the Flatpak (MC-02): PENDING. The sandbox smoke has not run: the real run stopped at `bwrap: Can't mount proc` while flatpak-builder built the Typst module, so criteria B-OFFLINE to B-PERMISSIONS are "not tested". Recorded without a run: Typst 0.13.1 as a controlled process, spellbook 0.3.5, aarch64 untested (OQ-10).
- (c) custom widget with preedit, surrounding text and accessible text (MC-03): PENDING. C-PREEDIT and C-SURROUNDING pass locally (3 identical runs each, scripted context and `gtk-im-context-simple`); gtk4-rs 0.11.5 provides `AccessibleTextImpl` and `IMContextImpl` without `unsafe`. C-ATEXT (AT-SPI readback) and C-MANUAL are "not tested".

ADRs and plan section 8: none written. No outcome is FAIL or ALTERNATIVE, so FR-13 and FR-26 do not apply yet. Prepared text for an (a) FAIL (ADR-15 custom-widget fallback and its plan section 8 line) is in the chapter-sheets verdict; an (c) ALTERNATIVE needs an ADR approved by the owner.

History, not evidence: the 2026-12-07 native-pagination run found paragraph-padding tags unfit for physical gutters. It was a different spike and is cited by none of the verdicts.

Remaining gaps: push the draft PR (owner authorization) and observe the three spike workflows on the exact SHA; run the AT-SPI readback where `at-spi2-core` and `python3-gi` exist; perform the manual IBus, Orca and GNOME 50 Wayland sessions; run the Flatpak sandbox smoke; set each Outcome and run `verdict_lint.py --final`. No M3 milestone is complete until then; UAT gates unchanged at 0/6.

Next step: TASK-24 (diff guard and final lint), then the owner decision on pushing the draft PR.

## Container checkpoint: AT-SPI accessibility bus (2026-12-21)

Requirements: UX-09 and NFR-04 (automated accessibility checks), as an environment prerequisite only. No application code changed.

Every GTK smoke in this repository, in CI and in the development container, ran without the AT-SPI accessibility bus. The container and `application.yml` lacked `at-spi2-core`, the package whose D-Bus service file lets a session bus start the accessibility bus when GTK asks for it. Without it GTK 4 reports `org.a11y.Bus was not provided by any .service files` and `Couldn't connect to accessibility bus`, and can abort, so no accessibility tree could be inspected.

Changes:
- `container/Containerfile`: adds `at-spi2-core` and `python3-pyatspi`.
- `container/smoke-test.sh`: a new image-level check runs a GTK 4 window with one button under `xvfb-run -a dbus-run-session` and requires `pyatspi` to find the button by role and name on the accessibility bus.
- `.github/workflows/application.yml`: installs `at-spi2-core`, so the application smoke runs with the accessibility bus.
- `CONTAINER.md`, `README.md`: how to run accessibility checks under `dbus-run-session`, and the troubleshooting row.

Evidence: outside the image, on Ubuntu 24.04 with GTK 4.14, the same probe and check passed in about one second with the accessibility bus. With the bus's service file hidden they failed, and GTK aborted with the error above. The image itself (Ubuntu 26.04, GTK ≥ 4.22) and the application smoke with the bus are verified only by exact-SHA CI on the pull request, not yet observed.

Remaining gaps: this enables automated checks of names, roles, states and focus order; no such check of Stesura's own window exists yet. Orca, IME and real GNOME Wayland acceptance remain local UAT. UAT gates unchanged at 0/6.

Next step: once the container and application CI are green, add an accessibility check of Stesura's main window (names, roles and keyboard focus order) under `dbus-run-session`.

## M3 checkpoint: risk experiments decided from CI (2026-12-21)

Supersedes the outcomes of the earlier M3 checkpoint ("verdicts pending"). Exact SHA eba5c14ec4f5b0cbf259bf55f44fc639c84d6bcd (PR #14): application, Flatpak, container and the three spike workflows passed.

- (a) chapter sheets, MC-01: **PASS** ([run](https://github.com/paolo-santucci/stesura/actions/runs/50792423184)). A-BUILD to A-IME-AUTO three runs each, large-document latency p95 about 7.3 ms (threshold 50 ms, Xvfb), AT-SPI readback 26/26. The title heading roles were read by a local run only, because the CI driver discards the probe record.
- (b) offline Typst PDF and Italian spelling, MC-02: **PASS** ([run](https://github.com/paolo-santucci/stesura/actions/runs/50792423227)). Typst 0.13.1 as a controlled process, spellbook 0.3.5 with the runtime it_IT dictionary (OQ-14). aarch64 untested (OQ-10).
- (c) custom widget, MC-03: **PASS** ([run](https://github.com/paolo-santucci/stesura/actions/runs/50792423249)). Preedit, surrounding text and AT-SPI readback; no ADR needed.

Outstanding manual work, not performed: IBus composition (A-IME-MANUAL, C-MANUAL) and Orca on GNOME Wayland (A-ORCA-MANUAL, C-MANUAL). The verdict rules let these stay "not tested"; they are not UAT evidence. UAT gates unchanged at 0/6.

Gaps: owner decisions on the three canon gaps (empty chapter, drop cap, pad-top versus chapter head); the production manifest has no Typst module (phase 11); the sheet view must not keep the frame clock busy, or it may never register with AT-SPI.

Next step: run the manual sessions; close the M3 short plan.

## M3 correction: probe widget crashed under Orca (2026-12-21)

Requirements: FR-25, NFR-04. The owner reports all chapter-sheet Orca checks passing, and a segmentation fault starting the custom widget probe. Cause and fix are in the text-input verdict: `AccessibleTextImpl` must answer every method and never return empty attributes. The readback now requests an attribute run. Local evidence only: unit tests 14 and 6 passed, readback 13/13 (text probe) and 26/26 (chapter sheets); exact-SHA CI not run. The owner then reported all widget Orca checks OK on the fixed build (session versions not recorded). Still not performed: the IBus checks. Next step: commit the fix and confirm it in CI.

## M2 checkpoint: translatable, modular shell (2026-12-21)

Requirements: FR-03, FR-04, FR-05, FR-30 (milestone MC-01 to MC-03 of the spec `sp-20261220-translatable-shell`), NFR-02. Branch `feature/m2-translatable-shell`, draft PR #17 into `main`; not merged, not marked ready.

What changed: `src/ui.rs` is split into modules by responsibility; the core has a GTK-free registry of optional features and a library state file; every inline English/Italian `tr()` pair moved to gettext (`gettext-rs`), with `po/` holding the template, `it.po` and `en.po`; the shell registers only the actions of offered features; the application workflow gained a feature matrix, a counted test floor, a golden smoke diff, a catalog gate, an Italian-locale smoke, a keyboard smoke and a cargo-deny audit; the Flatpak workflow proves the installed catalogs and an Italian smoke inside the sandbox.

Exact-SHA CI evidence, all on pull request runs of the branch:

- Gate 4, SHA cfbc1f1af43df436a20b5798283865f36f6bd7fc: Stesura application [run 50895310653](https://github.com/paolo-santucci/stesura/actions/runs/50895310653) succeeded in attempts 1 to 11 (each attempt read through the run attempts API, all `completed` and `success` on cfbc1f1); Stesura Flatpak [run 50895310679](https://github.com/paolo-santucci/stesura/actions/runs/50895310679) success; Container image [run 50895310632](https://github.com/paolo-santucci/stesura/actions/runs/50895310632) success; Publish offline spike [run 50895310607](https://github.com/paolo-santucci/stesura/actions/runs/50895310607) success.
- Application run 50895310653, job `checks`, attempt 11, read from the log: core tests 429 passed, 0 ignored (floor in the workflow: 428); core with `fixture` 430 passed; workspace tests 429 and 22 (no optional feature) and 430 and 22 (all features); `tests/test_catalogs.py` "Ran 48 tests ... OK"; Italian smoke "Locale smoke: it, 10 strings and plural forms match"; keyboard smoke "all shell actions respond (7.2 s)", also with `--features fixture`. The keyboard smoke therefore has 11 green attempts on one SHA, above the 10 required by NFR-09 before it may become a required check; making it required is a repository setting and is not done here.
- cargo-deny: the step `Dependency audit` of the job `checks` in the same run (cargo-deny 0.22.3, `cargo deny --locked check advisories bans licenses sources`) succeeded and printed "advisories ok, bans ok, licenses ok, sources ok". The log also shows warnings (duplicate `serde_spanned` and `toml` entries, three yanked `serde` crates) that do not fail the policy, and the expected failures of the two negative proofs (a banned `toml` and a removed MIT licence), which the step requires to be rejected. The warnings are recorded, not resolved.
- Flatpak run 50895310679: steps "Sandbox translation catalogs" and "Sandbox Italian smoke" succeeded; the first checks `stesura.mo` for `it` and `en` under `/app/share/locale` and that `gettext` returns "I tuoi libri" with `LANGUAGE=it`. This replaced the S0 spike as the catalog proof. Only the job and step conclusions were read for this run, not the whole log.
- Earlier gates, exact SHA each, all four workflows success: db588e6 (application [50860198290](https://github.com/paolo-santucci/stesura/actions/runs/50860198290), Flatpak [50860198392](https://github.com/paolo-santucci/stesura/actions/runs/50860198392), container [50860198343](https://github.com/paolo-santucci/stesura/actions/runs/50860198343), spike [50860198718](https://github.com/paolo-santucci/stesura/actions/runs/50860198718)); b918145 (application [50873180406](https://github.com/paolo-santucci/stesura/actions/runs/50873180406), Flatpak [50873180479](https://github.com/paolo-santucci/stesura/actions/runs/50873180479), container [50873180391](https://github.com/paolo-santucci/stesura/actions/runs/50873180391), spike [50873180515](https://github.com/paolo-santucci/stesura/actions/runs/50873180515)); 3d65c32 (application [50885029355](https://github.com/paolo-santucci/stesura/actions/runs/50885029355), Flatpak [50885029332](https://github.com/paolo-santucci/stesura/actions/runs/50885029332), container [50885029375](https://github.com/paolo-santucci/stesura/actions/runs/50885029375), spike [50885029369](https://github.com/paolo-santucci/stesura/actions/runs/50885029369)).
- Red run, not hidden: Stesura application [run 50879740255](https://github.com/paolo-santucci/stesura/actions/runs/50879740255) on f2c88e6 failed in "Workspace tests, all features": 428 passed, 1 failed, `storage::library_state::tests::a_failed_write_keeps_the_old_file_and_the_retry_succeeds` panicked at `library_state.rs:585` on `assert!(lock_is_free(...))`. The cause was a race between the lock probe and a spawned child; the fix is test-only (3d65c32, "let the lock probe wait out a spawning child") and run 50885029355 on 3d65c32 was green. Its Flatpak, container and spike runs on f2c88e6 succeeded.

Local evidence on this host is separate: no `msgfmt`, `xgettext`, `cargo-deny` or Italian locale exists here, so those results exist only as the CI runs above.

Assumptions: OQ-01 to OQ-31 of the spec are accepted as written. OQ-16 (the `CLAUDE.md` text about the `gui` feature, which no longer exists) is applied to the working tree only.

Remaining gaps:
- UAT gates unchanged at 0/6. Orca, IME and real GNOME Wayland behaviour are unproven; Xvfb and the AT-SPI bus establish none of them.
- The Features page and the shortcuts window are deferred to M6 to M8.
- Mnemonic uniqueness per view in Italian is not checked (OQ-28).
- R-18 is recorded, not resolved.
- Complexity of `storage.rs` and `editing_session.rs` is unmeasured.
- The keyboard smoke is not yet a required check (see above).
Rollback: close PR #17; nothing is merged or released.

Next step: the owner reviews PR #17 and decides on merging and on making the keyboard smoke a required check; then the next milestone of the plan in dependency order.

## Container checkpoint: Pandoc (2026-12-22)

Purpose: ADR-15 names `pandoc -f markdown` as the reference reader of the book format, so the development image needs that reader to check samples.

Changes:
- `container/Containerfile`: Pandoc 3.15, the release copied in `docs/references/pandoc/`, from the upstream static binary, pinned and checksum-verified. It adds about 176 MB uncompressed.
- `container/smoke-test.sh`: `pandoc` is a required tool, and an image-level check converts a sample with a rule, an identifier on an empty span, emphasis and underline.
- `CONTAINER.md`, `README.md`, `docs/references/pandoc.md`: updated to match.

Evidence: locally, the release archive matched the pinned checksum, its binary ran and the new check function passed with it; `shellcheck -x` against the pinned `container/common` commit and `bash -n` were run. The image itself has not been built: there is no container engine on this host, and the `Container image` workflow has not run on this change.

Next step: the `Container image` workflow green on a pull request, then a test that runs the format samples through Pandoc.
