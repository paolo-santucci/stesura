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
This closes OQ-19 and M4 MC-03. The code on the rework branch `feature/m4-rework-adr15`
implements this revised text and passes its local gates (see the M4 rework checkpoint); the
code of the first M4 checkpoint implemented the first text. Exact-SHA CI of the rework is
PENDING, and M5 starts after it.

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

### ADR-15, first amendment: footnotes, alignment, LitRPG boxes and page kinds (accepted 2026-12-26)

Status: Accepted. The owner approved the three forms in the project thread on 2026-12-26
("Approve all three"). It closes T-5 of the clarification of 2026-12-26
and is a condition of the format freeze (Milestone 13, MC-04).

Context. The format is frozen when Milestone 13 closes, but footnotes, alignment and
LitRPG boxes are features of Milestone 14. Their syntax is fixed now, so that a book
written with them needs no conversion. Until each feature arrives, Stesura keeps these
constructs byte for byte (item 3); only page kinds are read and written today.

Decision.
1. Footnote: `^[text of the note]`, Pandoc's inline note, at the place of the reference.
   The text is one paragraph with the marks of the prose, and `[` and `]` in it are
   escaped. The number is never stored (NOT-03). The note is inside the sentence, so it
   follows every move, split, cut and paste, and no reference can lose its note.
2. Alignment: a span around the whole paragraph, as `.flush` is today: `[text]{.left}`,
   `[text]{.center}`, `[text]{.right}` or `[text]{.justify}`. A paragraph has one of these
   or `.flush`, never two. The alignment of the prose of the whole book is one key,
   `alignment`, under `[book]` in `book.toml` with the same four words; absent means
   `justify`. A paragraph with a span keeps its own (EDT-05).
3. LitRPG box: a fenced code block with the class `litrpg`. It opens with three backticks,
   a space and `litrpg`, and closes with three backticks. The text between is literal:
   spaces, columns and blank lines stay, and nothing is escaped. A box with a line that
   starts with three or more backticks has a fence one backtick longer than that line.
4. Page kind: `kind` in the `[[chapters]]` entry of `book.toml`, with the eleven values of
   `docs/FILE-FORMAT.md`, and `restart_numbering_by_part` under `[book]`.

Alternatives. Reference notes (`[^1]` with the text at the end of the chapter) read better
in long notes, but a move or a cut between chapters has to carry two pieces, and an
external edit can part them. Fenced divs (`::: center`) for alignment take three lines for
one paragraph and are a second way to say what `.flush` says with a span.

Consequences. A footnote cannot have two paragraphs. The dialect stays a subset of
`pandoc -f markdown`: the reference version 3.15 reads the samples of points 1 to 3 as a
note, a span with a class and a code block with the class `litrpg`.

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

## M4 rework checkpoint: ADR-15 grammar, layout and journal (2026-12-23)

Requirement IDs: FR-01 to FR-67 and NFR-01 to NFR-13 of the rework spec (`docs/specs/sp-20261222-m4-adr15-rework-spec.md`), closing here FR-62, FR-63, FR-67, NFR-07, NFR-13 with OQ-28 to OQ-36. Built on ADR-15 as revised and approved on 2026-12-22. Worktree `/home/stesura-dev/stesura-m4rework`, branch `feature/m4-rework-adr15`, created from `origin/main` at 467ab0a. Nothing is pushed: 0 pushes, 0 pull requests, 0 workflow dispatches (NFR-13).

Candidate SHA (output of `git rev-parse HEAD` at evidence time): **fa316b4455c35daa188ddf2947e888f92c8bfa5a**. The evidence below was gathered on that commit plus two uncommitted files that belong to the checkpoint commit (TASK-36): `.github/workflows/application.yml` (the counted core floor raised from 428 to 690) and `tests/test_packaging.py` (the matching contract floor and a test that compares the floor with a recorded count). The documents edited by this checkpoint change no source file. The gates are re-run at the final SHA by TASK-36; this entry does not claim them for it.

Changes (3 group commits, each building the workspace; see the plan's section 6 for the deviation from the finer commit list of spec 4.0):

- 3fd0b85 `feat(core): rework the chapter codec and document model for ADR-15` (FR-01 to FR-25 and FR-58 to FR-61): Pandoc Markdown dialect (bold, stanza, `[x]{.flush}`, typed bare `***`, in-text section marker `[]{#s-<uuid>}`, attribute scanner, demotion, canonical-shape refusals with `ProtectedContent`), the Pandoc oracle test, the MC-01 laws and the regenerated goldens.
- 9edbf49 `feat(core): rework the book storage layout and manifest for ADR-15` (FR-26 to FR-43, FR-61 for books, FR-64): one TOML-headed file per item (`sections/`, `notes/`, `darlings/`), no index files, `toml_edit` documents that keep unknown keys, load report, damage-tolerant listing, baselines over the item folders.
- fa316b4 `feat(core): gate the journal and recovery on the ADR-15 formats` (FR-44 to FR-57 and FR-65): strict journal records for the new file kinds, keep-both recovery of every diverged destination, item operations in the fault matrix, the `fixture` feature helper and the shell smoke for it.
- Documents (FR-67), in the same commits as the contracts they describe: `docs/FILE-FORMAT.md`, `docs/SPECIFICATION.md` (14.1, 14.2, STO-02), `docs/references/pandoc.md`, ADR-15 status. In this checkpoint they were re-read against the code and corrected where they still described the first text: the status banner of FILE-FORMAT.md (it said "not yet implemented"), the 14.1 layout tree and its `schema_version` (the tree still listed `notes/book.md`, `outline.toml`, `annotations.toml`, `darlings/index.toml`; `schema_version` was 1), the 14.2 dialect paragraph, the `loose/` note, the optional chapter title in `book.toml`, the CI step of pandoc.md and the ADR-15 status line.

Local evidence (Linux x86_64, rustc 1.100.1 and cargo 1.100.1 pinned by rust-toolchain.toml, Pandoc 3.15, GTK 4.22.4, libadwaita 1.9.1; all commands from the worktree root, all with `--locked`):

| Gate | Result |
| --- | --- |
| `cargo test --locked -p stesura-core` | exit 0, 690 passed, 0 failed, 0 ignored |
| `cargo test --locked -p stesura-core -- markdown::properties storage::journal::fault_matrix` | exit 0, 29 passed (21 properties, 8 fault matrix) |
| `cargo test --locked -p stesura-core --release markdown::properties` | exit 0, 21 passed, 1.41 s (NFR-02 budget 60 s) |
| `CI=1 cargo test --locked -p stesura-core -- markdown::pandoc_oracle` | exit 0, 31 passed, with a real Pandoc 3.15 |
| `cargo test --locked -p stesura-core --all-features` | exit 0, 694 passed |
| `cargo test --locked --workspace --no-default-features` | exit 0, 22 (application) + 690 (core) passed |
| `cargo test --locked --workspace --all-features` | exit 0, 22 + 694 passed |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |
| `git diff --exit-code Cargo.lock` | exit 0 |
| `cargo doc --locked --no-deps -p stesura-core` | exit 0, 18 warnings (the same 18 "links to private item" warnings as the first M4 entry; the bound of the spec is 18, not fixed here) |
| `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` | exit 0, stdout equals `tests/golden/smoke-en.txt` |
| same with `--features fixture` | exit 0, stdout equals `tests/golden/smoke-en-fixture.txt` |
| `xvfb-run -a dbus-run-session -- python3 -I tests/keyboard_smoke.py` (default build) | exit 0 |
| `python3 -I tests/test_packaging.py` (with `SCRATCH` holding the count 690), `test_flatpak.py`, `test_features.py`, `test_catalogs.py` | OK: 36, 6, 9 and 48 tests |
| Italian smoke, `desktop-file-validate`, `appstreamcli`, `cargo deny`, Flatpak build | not run for this entry |

The core test list has 690 tests by default and 694 with `--all-features`; the union of both is 695. The CI counted floor (default features off) is 690 and equals the measured count, so it has no headroom: a test removed later fails the gate on purpose. By prefix (default list): document 115, editing_session 37, error 7, features 7, manuscript 11, markdown 133, storage 195, storage::journal 179, testing 6. Goldens: 25 books, 33 chapter files. Xvfb does not establish accessibility or real GNOME Wayland behaviour.

MC-01 (FR-62): the property laws, the exhaustive short-string law over the hostile alphabet, the generator non-vacuity check and the golden round trips are the `markdown::properties` tests above, executed on the candidate SHA. Defect proof (OQ-34), a manual scratch run, not an automated test. Scratch copy of `git archive fa316b4`, one edit in `crates/stesura-core/src/markdown/serialise.rs`: `Mark::Strong => ("**", "**"),` changed to `Mark::Strong => ("", ""),`. Command: `cargo test --locked -p stesura-core markdown::properties` (separate target directory). Result: `test result: FAILED. 13 passed; 8 failed`; failing tests: `every_golden_round_trips_byte_for_byte_in_both_grammars`, `law_1_parse_of_serialise_is_identity_for_generated_bodies`, `law_1_parse_item_body_of_serialise_is_identity_for_generated_item_bodies`, `law_2_serialise_of_parse_is_identity_for_mutated_goldens`, `law_2_serialise_of_parse_is_identity_for_token_strings`, `edits_fail_without_change_or_round_trip_with_the_expected_text`, `modelled_goldens_parse_without_unknown_nodes_and_serialise_to_the_same_bytes`, `every_short_string_is_refused_or_preserved_in_every_text_context` (panics at `properties.rs` lines 728, 747, 1040 and 1100). Base SHA fa316b4455c35daa188ddf2947e888f92c8bfa5a. The worktree was not touched.

MC-02 (FR-63): the fault matrix has 18 operation rows (every journal operation kind, plus create, rewrite and remove for each of notes, Darlings and sections) and 88 (operation, step) pairs, each interrupted and recovered, with a second fault during recovery and orphan temporary files. Defect proof (OQ-34), manual scratch run on a second scratch copy of the same SHA, one edit in `storage/journal/fault_matrix.rs` inside `run_first_fault_matrix`: `if operation.name == "section_remove" && k == 2 { continue; }` inserted at the top of the step loop (one pair removed). Command: `cargo test --locked -p stesura-core storage::journal::fault_matrix`. Result: `test result: FAILED. 6 passed; 2 failed`: `matrix_covers_exactly_the_expected_operation_step_pairs` (the executed set lacks `("section_remove", 2)`; 87 pairs against 88) and `every_operation_recovers_at_every_journal_step` (`left: 87, right: 88`, `fault_matrix.rs:665`). Base SHA fa316b4455c35daa188ddf2947e888f92c8bfa5a. The worktree was not touched.

Measurements (NFR-05, OQ-36; `cargo test --locked -p stesura-core --release markdown::performance -- --nocapture`; release profile, no extra flags, no `target-cpu`; Intel Core i7-11850H 2.50 GHz, 4 logical CPUs as reported by nproc, Linux x86_64; synthetic fixture of 100 chapters and 150,000 words; one run on a possibly shared host; CI does not assert the time, the test asserts it only without debug assertions):

- Parse plus serialise: 65.8 ms best of 3, bound 500 ms (met). Rich fixture holding every node kind (153,800 words): 71.2 ms.
- Retained size: pre-M4 String baseline 870,374 B; document model 1,266,570 B (1.455x); model plus one clone 1,267,466 B (1.456x); bound 1.5x (met, margin about 3%; the first M4 text measured 1.376x).
- After an edit of one chapter, 99 of 100 chapter allocations are shared.

Complexity disclosure (NFR-06): no complexity tool is available on this host (scc, tokei, lizard and rust-code-analysis-cli are absent), so the limit of 500 per file of AGENTS.md section 2.6 is unmeasured. Largest files by line count: `editing_session.rs` 1,690, `markdown/pandoc_oracle.rs` 1,408, `document/edit.rs` 1,383, `storage/journal/text_save.rs` 1,259, `markdown/inline.rs` 1,258, `markdown/properties.rs` 1,188; a large share is test code, which does not establish compliance. `storage.rs` has 541 lines (bound 1,333).

Decisions (spec section 8, plan section 6): OQ-28 a CRLF-fenced, unfenced or empty item file is `MissingHeader`, an opening fence without a closing one is `InvalidHeader`, bytes untouched. OQ-29 an edit that would leave adjacent same-mark siblings, or a shape the parser would not read back, is refused with `ProtectedContent`; normalisation is deferred to M5. OQ-30 the end-to-end proof of FR-59 and NFR-04 stays PENDING (below). OQ-31 a diverged removal retains nothing and leaves the file, an explicit exception to FR-51 recorded in FILE-FORMAT.md. OQ-32 the sync-conflict prefix `<chapter-uuid>.sync-conflict-` is a documented guess; other names do not defer reassignment; revisit with STO-11. OQ-33 the workflow never sets or unsets `CI` (contract test) and a guard step fails when the log shows "conformance check not performed". OQ-34 the two defect proofs above are manual scratch runs; the matrix completeness check and the generator non-vacuity check are automated. OQ-35 no script ties source changes to document changes; FR-67 is checked by diff review in each commit and, here, by reading the documents against the code. OQ-36 NFR-05 is asserted only by the local release run.

Undo limit (MR-12, for M5): the history unit stays `Manuscript`. Item writes, including the section-file copy made when an edit gives a section an identifier (MR-08), are not undone: Undo restores the chapter bytes, and a section file copied by an edit and left without its marker is an orphan, kept and listed, never deleted. Redo writes the persisted after bytes with the same identifiers (EC-29). Tests: `editing_session::section_identity_tests`.

PENDING (not passed; none of these has been observed):

- Exact-SHA CI of the push and pull-request runs for the candidate SHA and for the final checkpoint SHA: PENDING until the owner authorizes the push (NFR-13, AGENTS.md section 4). A path-filtered workflow that does not run is not green.
- The Flatpak workflow dispatch (`flatpak.yml`, build, sandbox smoke, bundle): PENDING, same authorization. The Flatpak is never built on this host.
- OQ-30 end-to-end: the Pandoc install step on the runner (pinned archive and SHA-256), the CI log showing the oracle test executed on Pandoc 3.15, and the counted floor of 690 on CI: PENDING. Locally only the static pin and workflow contract tests (`tests/test_packaging.py`), the environment-check tests and a real Pandoc 3.15 run exist.
- Accessibility with Orca, IME and GNOME Wayland checks, UAT gates (still 0/6) and any release criterion: not evidenced and not claimed.

Remaining gaps and observations: the 18 rustdoc warnings are unchanged; `Body::is_plain_prose` is false for an italic-only paragraph (the editor save gate refuses it), while spec section 7 expected true: recorded, not changed here; the live editor still does not use `EditingSession`; the `loose/` folder is specified but nothing writes it; the Italian smoke and `cargo deny` were not run here.

Test accounting (NFR-07). The baseline is `cargo test --locked -p stesura-core -- --list` at 467ab0a: 429 tests with default features and 430 with `--all-features` (two fixture-only tests, one default-only test), 431 distinct names in the union. Each is listed once. Method: same name and an identical test body, ignoring whitespace, is **kept** (334); same name with a changed body, or a changed name with a named replacement, is **retargeted** (84: 59 by the same name and 25 renamed, moved or inverted by decision); no replacement of the same subject is **deleted** with its reason (13). Whether a retargeted assertion is equal or stronger was checked by a count of assertion macros (not lower for 56 of the 59 same-name tests) and by hand for the three below it; the rest of the same-name tests were not reviewed one by one, so that part is a mechanical check, not a proof. The 22 application tests of the shell are unchanged by name.

| Baseline test | Action | Replacement or reason |
| --- | --- | --- |
| `document::book::tests::assemble_demotes_later_duplicates_in_reading_order` | retargeted (renamed) | `assemble_demotes_later_duplicates_across_chapters_only`; demotion applies to in-text identifiers across chapters, a repeated section id is left to the save check (FR-12) |
| `document::book::tests::assemble_leaves_a_book_without_duplicates_unchanged` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::book::tests::assemble_refuses_bad_chapters_and_duplicate_records` | retargeted | assertion count 8 to 4 by macro count; the three duplicate-record cases are one loop over three inputs and `InvalidItem` replaces `InvalidSidecar`; the empty-book case is unchanged; reviewed by hand |
| `document::book::tests::chapter_mut_copies_only_the_edited_chapter` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::book::tests::new_accepts_distinct_parts_and_exposes_them` | retargeted (renamed) | `new_accepts_four_distinct_parts_and_exposes_them` |
| `document::book::tests::new_needs_a_chapter_and_distinct_chapter_ids` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::book::tests::new_refuses_an_in_text_identifier_repeated_anywhere` | retargeted (renamed) | `new_refuses_an_in_text_identifier_repeated_across_chapters` plus `only_the_save_check_accepts_a_repeated_section_identifier` |
| `document::book::tests::new_refuses_repeated_record_identifiers` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::book::tests::one_uuid_may_serve_once_as_each_kind` | retargeted (renamed) | `one_uuid_may_serve_once_as_each_in_text_kind` |
| `document::book::tests::set_methods_refuse_duplicates_and_leave_the_book_unchanged` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::book::tests::set_methods_replace_the_records_when_valid` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::edit::tests::a_newline_splits_the_paragraph_and_new_paragraphs_keep_the_style` | retargeted | the `| ab` poetry case moved to `a_line_feed_inside_a_stanza_line_splits_the_line_and_removing_it_joins` (stronger: joins and marks); the other two cases are unchanged; reviewed by hand |
| `document::edit::tests::a_range_across_paragraphs_joins_them_with_the_first_style` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::edit::tests::a_range_that_covers_an_anchor_and_ends_inside_an_unknown_inline_is_protected` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::edit::tests::a_range_that_touches_an_unknown_inline_inside_is_protected` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::edit::tests::a_scene_break_survives_edits_next_to_it` | kept |  |
| `document::edit::tests::a_split_at_the_ends_gives_an_empty_half` | kept |  |
| `document::edit::tests::a_split_conserves_the_text_and_the_style_of_the_cut_paragraph` | kept |  |
| `document::edit::tests::a_split_inside_an_unknown_inline_or_on_an_atomic_block_is_protected` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::edit::tests::a_tab_is_kept_as_text_and_serialised_as_a_character_reference` | kept |  |
| `document::edit::tests::adjacent_equal_marks_are_merged` | retargeted (inverted, OQ-29) | `an_edit_that_would_leave_adjacent_equal_marks_is_refused`: refusal with `ProtectedContent` replaces merging |
| `document::edit::tests::an_edit_that_ends_a_final_line_in_an_empty_paragraph_drops_the_newline_ending` | kept |  |
| `document::edit::tests::an_emptied_mark_is_removed` | kept |  |
| `document::edit::tests::an_empty_edit_changes_nothing_and_returns_the_offset` | kept |  |
| `document::edit::tests::an_unknown_block_is_protected_whole_or_in_part` | kept |  |
| `document::edit::tests::covering_a_scene_break_removes_exactly_it` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::edit::tests::covering_an_anchor_or_a_placeholder_whole_removes_it` | kept |  |
| `document::edit::tests::insert_delete_and_replace_inside_a_paragraph` | kept |  |
| `document::edit::tests::inserted_text_takes_the_marks_of_the_preceding_character` | kept |  |
| `document::edit::tests::insertion_at_the_boundary_of_an_unknown_inline_does_not_extend_it` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::edit::tests::marks_are_trimmed_to_non_space_content` | kept |  |
| `document::edit::tests::merging_takes_the_right_ending_and_conserves_the_visible_text` | kept |  |
| `document::edit::tests::only_the_separator_next_to_a_scene_break_is_protected` | kept |  |
| `document::edit::tests::ranges_count_unicode_scalars_not_graphemes` | kept |  |
| `document::edit::tests::reserved_characters_in_the_replacement_are_unsupported_text` | kept |  |
| `document::edit::tests::reversed_and_past_the_end_ranges_are_invalid_locations` | kept |  |
| `document::edit::tests::splitting_then_merging_restores_the_text_with_one_separator` | kept |  |
| `document::model::tests::ambiguous_inline_shapes_are_invalid` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::model::tests::body_requires_a_block_and_a_stable_ending` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::model::tests::chapter_document_exposes_its_parts` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::model::tests::identifiers_are_distinct_round_trip_and_collectable` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::model::tests::repeated_identifiers_are_duplicates_but_kinds_are_independent` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::model::tests::reserved_characters_in_text_are_unsupported` | kept |  |
| `document::model::tests::unknown_nodes_keep_their_raw_source` | kept |  |
| `document::model::tests::valid_shapes_and_every_style_are_accepted` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::offsets::tests::boundary_between_leaves_belongs_to_the_earlier_leaf` | kept |  |
| `document::offsets::tests::len_matches_the_scalar_count_and_every_offset_round_trips` | kept |  |
| `document::offsets::tests::locate_past_the_end_is_invalid` | kept |  |
| `document::offsets::tests::newline_after_a_block_belongs_to_that_block` | kept |  |
| `document::offsets::tests::offset_of_rejects_loci_that_name_no_leaf` | kept |  |
| `document::offsets::tests::plain_prose_is_only_body_paragraphs_of_unmarked_text` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::offsets::tests::plain_prose_visible_text_equals_the_manuscript_fixture_prose` | kept |  |
| `document::offsets::tests::title_free_line_ending_adds_nothing` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::offsets::tests::visible_text_follows_the_offset_semantics` | kept |  |
| `document::records::tests::note_and_darling_bodies_are_body_values` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `document::records::tests::note_target_covers_book_chapter_anchor` | retargeted (renamed) | `note_target_covers_book_chapter_section_anchor`: section target added |
| `document::records::tests::placeholder_accepts_tab_and_unicode` | retargeted (moved) | `document::model::tests::a_placeholder_reminder_may_be_empty_but_never_holds_a_reserved_character`; the reminder is a typed inline, not a record field |
| `document::records::tests::placeholder_refuses_cr_and_nul` | retargeted (moved) | same replacement as above |
| `document::records::tests::record_with_id_absent_from_any_text_is_accepted_unchanged` | deleted | the rule belonged to the id-bearing sidecar records removed by ADR-15; a note target that points at something that no longer exists is kept as written (FILE-FORMAT) and is covered by the item tests in `storage::items` |
| `editing_session::tests::a_failed_write_is_typed_and_requires_reopen` | kept |  |
| `editing_session::tests::a_new_session_has_nothing_to_replay_and_writes_nothing` | kept |  |
| `editing_session::tests::change_through_a_clone_conflicts_with_the_live_session` | kept |  |
| `editing_session::tests::cloned_library_saves_after_the_session_is_dropped` | kept |  |
| `editing_session::tests::command_prepared_for_another_book_is_rejected` | kept |  |
| `editing_session::tests::cross_chapter_replace_undo_redo_preserves_ids_and_unicode` | kept |  |
| `editing_session::tests::deletion_undo_redo_restores_chapter_and_rejects_tampered_archive` | kept |  |
| `editing_session::tests::discarded_or_invalid_staged_group_preserves_redo` | kept |  |
| `editing_session::tests::edit_across_a_chapter_holding_an_unknown_block_is_protected_and_writes_nothing` | kept |  |
| `editing_session::tests::empty_and_net_noop_batches_preserve_redo` | kept |  |
| `editing_session::tests::failed_inverse_changes_nothing_and_requires_reopen` | kept |  |
| `editing_session::tests::history_availability_tracks_branching_and_storage_failure` | kept |  |
| `editing_session::tests::invalid_and_noop_text_edits_add_no_history` | kept |  |
| `editing_session::tests::invalid_projected_batch_preserves_prose_and_redo` | kept |  |
| `editing_session::tests::mixed_history_retains_exactly_the_latest_fifty_actions` | kept |  |
| `editing_session::tests::mixed_structural_commands_undo_and_redo_in_order` | kept |  |
| `editing_session::tests::noops_preserve_redo_and_new_text_discards_structural_redo` | kept |  |
| `editing_session::tests::out_of_band_structure_change_blocks_execute_and_undo` | kept |  |
| `editing_session::tests::projected_batch_is_one_durable_history_action` | kept |  |
| `editing_session::tests::projected_edit_maps_unicode_and_preserves_chapter_identity` | kept |  |
| `editing_session::tests::requests_refused_before_a_write_keep_the_session_and_the_files` | kept |  |
| `editing_session::tests::second_of_two_independently_opened_libraries_conflicts` | kept |  |
| `editing_session::tests::session_edits_and_replays_after_its_creator_handle_is_dropped` | kept |  |
| `editing_session::tests::staged_group_previews_without_writing_and_commits_one_action` | kept |  |
| `editing_session::tests::staged_group_rejects_another_book_and_changed_prose` | kept |  |
| `editing_session::tests::staged_group_rejects_reordered_identical_chapters` | kept |  |
| `editing_session::tests::stale_projection_with_identical_text_cannot_edit_reordered_chapters` | kept |  |
| `editing_session::tests::storage_conflict_blocks_further_history_until_reopen` | kept |  |
| `editing_session::tests::text_and_structure_share_one_chronological_history` | kept |  |
| `editing_session::tests::text_edit_after_structural_undo_shares_the_single_history` | kept |  |
| `error::tests::errors_can_cross_threads_and_be_boxed` | kept |  |
| `error::tests::io_errors_convert_and_keep_their_source` | kept |  |
| `error::tests::new_variants_are_fieldless_and_path_free` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `error::tests::other_errors_have_a_message_without_paths_and_no_source` | kept |  |
| `error::tests::registry_errors_have_fixed_texts` | kept |  |
| `error::tests::unsupported_text_names_reserved_characters_only` | kept |  |
| `features::tests::a_build_without_optional_features_registers_nothing` | kept |  |
| `features::tests::a_platform_the_feature_does_not_name_is_offered_nothing` | kept |  |
| `features::tests::action_definition_faults_name_the_action` | kept |  |
| `features::tests::an_unknown_feature_cannot_be_set_and_states_stay` | kept |  |
| `features::tests::feature_definition_faults_name_the_feature` | kept |  |
| `features::tests::fixture_actions_are_offered_only_when_enabled` | kept |  |
| `features::tests::ids_are_short_lowercase_names` | kept |  |
| `features::tests::only_exact_ids_are_found` | kept |  |
| `features::tests::the_fixture_build_registers_the_fixture_only` | kept |  |
| `manuscript::tests::an_edit_across_the_virtual_newline_cannot_remove_it` | kept |  |
| `manuscript::tests::changed_chapters_are_exactly_the_chapters_that_are_not_shared` | kept |  |
| `manuscript::tests::cross_chapter_edit_preserves_identity_and_reports_only_changed_files` | kept |  |
| `manuscript::tests::from_book_shares_the_chapters_of_the_book_without_parsing_them` | kept |  |
| `manuscript::tests::insertion_at_end_of_chapter_does_not_move_next_chapter` | kept |  |
| `manuscript::tests::invalid_edits_do_not_mutate_any_chapter` | kept |  |
| `manuscript::tests::make_mut_copies_only_the_edited_chapters_and_leaves_the_baseline_intact` | kept |  |
| `manuscript::tests::projection_maps_all_unicode_offsets_including_empty_chapters` | kept |  |
| `manuscript::tests::replace_across_a_middle_chapter_with_an_unknown_block_is_protected` | kept |  |
| `manuscript::tests::storage_projection_round_trip_keeps_titles_and_source_separate` | kept |  |
| `manuscript::tests::unknown_chapters_bad_id_lists_and_structural_diffs_are_typed` | kept |  |
| `markdown::canonical::tests::a_canonical_block_is_returned_unchanged` | kept |  |
| `markdown::canonical::tests::an_unknown_inline_that_would_read_as_another_block_is_refused` | kept |  |
| `markdown::canonical::tests::text_after_an_unmatched_opener_merges_into_the_unknown_inline` | kept |  |
| `markdown::escape::tests::canonicality_of_fixed_spellings` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::escape::tests::escape_text_follows_every_row_of_the_table` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::escape::tests::every_escape_text_output_is_canonical_and_decodes_back` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::escape::tests::parser_and_serialiser_read_the_same_table` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::escape::tests::reserved_characters_are_never_escapable` | kept |  |
| `markdown::inline::tests::a_mark_never_nests_in_itself` | kept |  |
| `markdown::inline::tests::canonical_constructs_become_typed_nodes` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::inline::tests::deep_and_repetitive_input_is_handled_in_linear_stack` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::inline::tests::foreign_and_malformed_constructs_are_exactly_one_unknown_inline` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::inline::tests::hostile_alphabet_never_fails_and_round_trips` | kept |  |
| `markdown::inline::tests::non_canonical_spellings_are_kept_as_unknown_bytes` | kept |  |
| `markdown::inline::tests::table_inputs_round_trip_and_stay_valid` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::parse::tests::bar_without_content_after_space_is_not_canonical_poetry` | kept |  |
| `markdown::parse::tests::bar_without_space_is_not_poetry` | kept |  |
| `markdown::parse::tests::canonical_scene_break_is_typed` | retargeted (inverted) | `a_bare_break_loads_without_an_identifier_and_saves_untouched`: bare `***` is now the typed break |
| `markdown::parse::tests::crlf_source_is_one_unknown_block` | kept |  |
| `markdown::parse::tests::empty_source_is_one_empty_body_paragraph` | kept |  |
| `markdown::parse::tests::every_short_string_over_a_hostile_alphabet_round_trips` | kept |  |
| `markdown::parse::tests::every_unmodelled_block_start_is_an_unknown_block` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::parse::tests::final_newline_is_recorded_only_when_it_is_not_a_separator` | kept |  |
| `markdown::parse::tests::flush_span_followed_by_text_is_a_body_paragraph` | kept |  |
| `markdown::parse::tests::flush_spans_the_whole_segment` | kept |  |
| `markdown::parse::tests::multi_line_segment_beats_the_scene_break_rule` | kept |  |
| `markdown::parse::tests::multi_line_segment_is_one_unknown_block` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::parse::tests::near_misses_of_block_starts_stay_paragraphs` | kept |  |
| `markdown::parse::tests::non_canonical_scene_breaks_are_unknown_blocks` | retargeted (inverted) | `misplaced_or_non_canonical_markers_are_unknown_blocks`: `*** {#s-...}` is now the unknown form |
| `markdown::parse::tests::one_uuid_may_be_a_scene_an_anchor_and_a_placeholder` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::parse::tests::parse_chapter_keeps_identity_and_title` | kept |  |
| `markdown::parse::tests::plain_text_is_a_body_paragraph` | kept |  |
| `markdown::parse::tests::poetry_takes_the_text_after_bar_and_space` | retargeted (inverted) | `bar_without_content_after_space_is_not_canonical_poetry` and `bar_without_space_is_not_poetry`; stanza blocks per MR-03 |
| `markdown::parse::tests::repeated_identifiers_keep_the_first_occurrence_typed` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::parse::tests::reserved_characters_never_reach_a_typed_text` | kept |  |
| `markdown::performance::clone_memory_at_most_1_5x_string_baseline` | kept |  |
| `markdown::performance::edit_one_chapter_shares_99_of_100_arcs` | kept |  |
| `markdown::performance::fixture_has_100_chapters_and_150k_words` | kept |  |
| `markdown::performance::parse_serialise_150k_words_under_500ms` | kept |  |
| `markdown::performance::unchanged_chapters_cause_zero_reencodes` | kept |  |
| `markdown::properties::crlf_golden_really_holds_carriage_returns` | kept |  |
| `markdown::properties::edits_fail_without_change_or_round_trip_with_the_expected_text` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::properties::every_golden_file_is_listed_once_and_each_modelled_kind_has_one` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::properties::every_short_string_is_refused_or_preserved_in_every_text_context` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::properties::foreign_goldens_are_kept_byte_for_byte_in_unknown_nodes` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::properties::law_1_parse_of_serialise_is_identity_for_generated_bodies` | retargeted | the body now calls `check_law_1`, which holds the same assertions (shared with the item-body law); reviewed by hand |
| `markdown::properties::law_2_serialise_of_parse_is_identity_for_every_string_up_to_four_scalars` | kept |  |
| `markdown::properties::law_2_serialise_of_parse_is_identity_for_mutated_goldens` | kept |  |
| `markdown::properties::law_2_serialise_of_parse_is_identity_for_random_hostile_strings` | kept |  |
| `markdown::properties::law_2_serialise_of_parse_is_identity_for_token_strings` | kept |  |
| `markdown::properties::modelled_goldens_parse_without_unknown_nodes_and_serialise_to_the_same_bytes` | kept |  |
| `markdown::properties::seed_is_fixed` | kept |  |
| `markdown::serialise::tests::empty_body_paragraph_serialises_to_nothing` | kept |  |
| `markdown::serialise::tests::every_block_kind_has_its_canonical_spelling` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::serialise::tests::every_inline_kind_has_its_canonical_spelling` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `markdown::serialise::tests::final_newline_follows_only_the_newline_ending` | kept |  |
| `markdown::serialise::tests::nested_marks_nest_their_delimiters` | kept |  |
| `markdown::serialise::tests::serialise_chapter_ignores_the_title` | kept |  |
| `markdown::serialise::tests::text_runs_follow_the_escape_table_and_paragraph_edges` | kept |  |
| `markdown::serialise::tests::unknown_nodes_emit_their_raw_bytes` | kept |  |
| `storage::acceptance::a_deleted_chapter_file_blocks_every_mutation` | kept |  |
| `storage::acceptance::a_deleted_sidecar_blocks_every_mutation` | retargeted (renamed) | `a_deleted_item_file_blocks_every_mutation` |
| `storage::acceptance::a_recovered_book_is_listed_as_openable` | kept |  |
| `storage::acceptance::a_retained_copy_is_still_readable_after_later_saves` | kept |  |
| `storage::acceptance::a_second_handle_on_a_saved_book_is_refused_by_every_mutation` | kept |  |
| `storage::acceptance::a_sidecar_created_where_none_existed_blocks_every_mutation` | retargeted (renamed) | `a_foreign_file_added_to_an_item_folder_blocks_every_mutation` |
| `storage::acceptance::an_edit_in_chapter_two_changes_only_that_chapter_file` | kept |  |
| `storage::acceptance::an_edited_chapter_blocks_every_mutation` | kept |  |
| `storage::acceptance::an_edited_manifest_blocks_every_mutation` | kept |  |
| `storage::acceptance::an_edited_sidecar_blocks_every_mutation` | retargeted (renamed) | `an_edited_item_file_blocks_every_mutation` |
| `storage::acceptance::diverged_recovery_clears_the_intent` | kept |  |
| `storage::acceptance::diverged_recovery_keeps_every_file_on_disk_as_it_was` | kept |  |
| `storage::acceptance::diverged_recovery_writes_the_intended_bytes_under_conflicts_of_the_intent` | kept |  |
| `storage::acceptance::every_golden_book_loads` | kept |  |
| `storage::acceptance::later_saves_listing_and_loading_never_touch_retained_copies` | kept |  |
| `storage::acceptance::legacy_save_refuses_an_outside_change_and_writes_nothing` | kept |  |
| `storage::acceptance::listing_names_each_damaged_book_with_its_reason` | kept |  |
| `storage::acceptance::listing_reports_the_healthy_and_the_recoverable_book_with_their_state` | kept |  |
| `storage::acceptance::listing_writes_nothing` | kept |  |
| `storage::acceptance::non_plain_element_books_refuse_prose_as_protected_content` | kept |  |
| `storage::acceptance::plain_element_books_expose_their_prose` | kept |  |
| `storage::acceptance::read_retained_returns_the_intended_text_of_each_copy` | kept |  |
| `storage::acceptance::recovery_started_from_the_listing_finishes_the_write_and_the_book_opens` | kept |  |
| `storage::acceptance::retained_copies_are_listed_in_write_order_with_their_reason` | kept |  |
| `storage::acceptance::saving_the_loaded_document_unchanged_leaves_every_file_identical` | kept |  |
| `storage::acceptance::saving_the_loaded_document_unchanged_stages_no_intent` | kept |  |
| `storage::acceptance::the_edit_in_chapter_two_is_what_a_reload_reads` | kept |  |
| `storage::acceptance::the_handle_that_saved_first_stays_usable` | kept |  |
| `storage::baseline::tests::a_recorded_absent_archive_verifies_while_it_stays_absent` | kept |  |
| `storage::baseline::tests::created_sidecar_is_external_change` | retargeted (renamed) | `created_item_is_external_change` |
| `storage::baseline::tests::deleted_chapter_is_external_change` | kept |  |
| `storage::baseline::tests::deleted_sidecar_is_external_change` | retargeted (renamed) | `deleted_item_is_external_change` |
| `storage::baseline::tests::external_edit_of_each_recorded_file_is_external_change` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::baseline::tests::one_byte_difference_is_external_change` | kept |  |
| `storage::baseline::tests::replaced_by_non_utf8_or_symlink_is_external_change` | kept |  |
| `storage::baseline::tests::unchanged_book_verifies_and_absent_sidecar_stays_absent` | retargeted (renamed) | `unchanged_book_verifies_and_an_absent_item_stays_absent` |
| `storage::baseline::tests::verify_does_not_modify_the_directory` | kept |  |
| `storage::book_file::tests::each_variant_has_its_exact_relative_path` | kept |  |
| `storage::book_file::tests::listing_column_reports_every_manifest_failure_as_unreadable` | kept |  |
| `storage::book_file::tests::random_ids_never_escape_the_fixed_literals` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::book_file::tests::required_file_cells_of_the_mapping_table` | kept |  |
| `storage::book_file::tests::serde_tagging_round_trips_every_variant` | kept |  |
| `storage::book_file::tests::sidecar_cells_of_the_mapping_table` | deleted | the kind-to-path table lost its sidecar kinds; the new table is covered by `each_file_belongs_to_the_folder_whose_name_set_guards_it` and by the kind-parsing test in `storage::book_file::tests`, which refuses the removed kinds (FR-45) |
| `storage::book_file::tests::symlinked_parent_directory_is_not_followed` | kept |  |
| `storage::book_file::tests::symlinked_sidecar_directory_is_invalid_sidecar` | retargeted (renamed) | `symlinked_item_folder_is_invalid_book` |
| `storage::journal::append::typed_append_tests::append_recovery_preserves_a_conflicting_destination` | kept |  |
| `storage::journal::append::typed_append_tests::append_refuses_a_known_id_an_untidy_title_and_a_repeated_scene` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::journal::append::typed_append_tests::append_writes_the_new_chapter_then_the_manifest_last` | kept |  |
| `storage::journal::append::typed_append_tests::interrupted_append_recovers_after_each_durable_checkpoint` | kept |  |
| `storage::journal::append::typed_append_tests::validator_rejects_tampered_append_intents` | kept |  |
| `storage::journal::deletion::tests::archive_differing_from_the_intent_is_corrupt` | kept |  |
| `storage::journal::deletion::tests::archive_of_another_version_is_unsupported` | kept |  |
| `storage::journal::deletion::tests::builders_write_the_archive_then_the_manifest_and_never_a_chapter` | kept |  |
| `storage::journal::deletion::tests::delete_and_restore_reach_every_journal_fault_point` | kept |  |
| `storage::journal::deletion::tests::delete_then_restore_round_trips_manifest_order_and_chapter_bytes` | kept |  |
| `storage::journal::deletion::tests::deletion_command_rejects_altered_archive_before_restoring` | kept |  |
| `storage::journal::deletion::tests::deletion_command_rejects_stale_metadata_and_invalid_targets` | kept |  |
| `storage::journal::deletion::tests::deletion_command_reverses_without_losing_later_prose` | kept |  |
| `storage::journal::deletion::tests::deletion_preserves_metadata_prose_and_other_ids` | kept |  |
| `storage::journal::deletion::tests::deletion_recovery_keeps_both_versions_of_a_diverged_archive` | kept |  |
| `storage::journal::deletion::tests::deletion_recovery_never_rewrites_an_externally_edited_chapter_file` | kept |  |
| `storage::journal::deletion::tests::external_manifest_change_refuses_delete_and_restore_without_writing` | kept |  |
| `storage::journal::deletion::tests::interrupted_deletion_recovers_at_every_journal_step` | kept |  |
| `storage::journal::deletion::tests::interrupted_restoration_recovers_at_every_journal_step` | kept |  |
| `storage::journal::deletion::tests::restoration_preserves_identity_title_prose_and_later_edits` | kept |  |
| `storage::journal::deletion::tests::restoration_recovery_keeps_both_versions_of_a_diverged_archive` | kept |  |
| `storage::journal::deletion::tests::restoration_recovery_never_rewrites_an_externally_edited_chapter_file` | kept |  |
| `storage::journal::engine_tests::apply_intent_publishes_after_text_clears_intent_and_refreshes_baseline` | kept |  |
| `storage::journal::engine_tests::apply_intent_refuses_a_pending_intent` | kept |  |
| `storage::journal::engine_tests::apply_intent_refuses_an_external_manifest_change_and_touches_nothing` | kept |  |
| `storage::journal::engine_tests::interrupted_apply_is_replayed_and_leaves_the_baseline_stale` | kept |  |
| `storage::journal::engine_tests::recover_pending_reports_each_outcome` | kept |  |
| `storage::journal::engine_tests::recover_pending_with_nothing_pending_reports_it` | kept |  |
| `storage::journal::engine_tests::recovery_with_an_externally_edited_destination_keeps_both_versions` | kept |  |
| `storage::journal::engine_tests::staging_and_clearing_reach_their_fault_points` | kept |  |
| `storage::journal::engine_tests::unsupported_intent_or_manifest_version_is_refused_and_kept` | kept |  |
| `storage::journal::fault::tests::fail_at_k_fails_exactly_the_kth_reach` | kept |  |
| `storage::journal::fault::tests::plan_is_thread_local` | kept |  |
| `storage::journal::fault::tests::points_counts_reaches_of_last_run` | kept |  |
| `storage::journal::fault::tests::unarmed_reach_always_ok` | kept |  |
| `storage::journal::fault_matrix::declared_reach_is_one_per_stage_two_per_write_and_one_per_clear` | retargeted (moved) | `storage::journal::fault::tests::declared_reach_is_one_stage_two_per_write_and_one_clear`; the matrix also asserts the reach per row |
| `storage::journal::fault_matrix::destination_edited_outside_keeps_both_versions_at_every_pending_step` | kept |  |
| `storage::journal::fault_matrix::every_operation_recovers_at_every_journal_step` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::journal::fault_matrix::orphan_tmp_entries_never_damage_block_or_vanish_at_any_step` | kept |  |
| `storage::journal::fault_matrix::second_fault_during_recovery_still_converges_to_the_uninterrupted_state` | kept |  |
| `storage::journal::lock::tests::lock_excludes_second_handle` | kept |  |
| `storage::journal::lock::tests::lock_is_released_on_drop` | kept |  |
| `storage::journal::merge_change::tests::built_intents_apply_and_load_back` | kept |  |
| `storage::journal::merge_change::tests::changed_archive_or_stale_book_is_rejected_before_staging` | kept |  |
| `storage::journal::merge_change::tests::divergent_prose_is_rejected_without_staging_or_losing_edits` | kept |  |
| `storage::journal::merge_change::tests::merge_external_change_is_never_overwritten` | kept |  |
| `storage::journal::merge_change::tests::merge_joins_with_the_virtual_newline_and_takes_the_right_ending` | kept |  |
| `storage::journal::merge_change::tests::merge_refuses_a_titled_nonadjacent_or_unknown_second_chapter` | kept |  |
| `storage::journal::merge_change::tests::merge_undo_redo_restores_identity_and_preserves_unrelated_edits` | kept |  |
| `storage::journal::merge_change::tests::merge_validator_refuses_tampered_intents` | kept |  |
| `storage::journal::merge_change::tests::split_at_the_edges_gives_an_empty_half` | kept |  |
| `storage::journal::merge_change::tests::split_boundary_and_book_identity_are_checked` | kept |  |
| `storage::journal::merge_change::tests::split_external_change_keeps_both_versions` | kept |  |
| `storage::journal::merge_change::tests::split_in_the_middle_conserves_text_and_inserts_after_the_chapter` | kept |  |
| `storage::journal::merge_change::tests::split_inside_protected_content_builds_no_intent` | kept |  |
| `storage::journal::merge_change::tests::split_undo_redo_preserves_uuid_unicode_and_unrelated_edits` | kept |  |
| `storage::journal::merge_change::tests::split_undo_rejects_later_prose_and_redo_rejects_changed_archive` | kept |  |
| `storage::journal::merge_change::tests::split_validator_refuses_tampered_intents` | kept |  |
| `storage::journal::merge_change::tests::undo_restores_the_exact_bytes_of_every_participating_file` | kept |  |
| `storage::journal::record::tests::clear_removes_and_directory_has_no_intent` | kept |  |
| `storage::journal::record::tests::empty_write_list_is_corrupt` | kept |  |
| `storage::journal::record::tests::equal_before_and_after_is_corrupt` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::journal::record::tests::invalid_after_manifest_is_corrupt` | kept |  |
| `storage::journal::record::tests::manifest_write_not_last_is_corrupt` | kept |  |
| `storage::journal::record::tests::other_schema_version_is_unsupported_even_with_unknown_fields` | kept |  |
| `storage::journal::record::tests::read_rejects_an_invalid_record_on_disk` | kept |  |
| `storage::journal::record::tests::stage_refuses_a_structurally_invalid_intent` | kept |  |
| `storage::journal::record::tests::stage_twice_is_refused_and_first_is_intact` | kept |  |
| `storage::journal::record::tests::symlink_or_directory_at_the_intent_path_is_corrupt` | kept |  |
| `storage::journal::record::tests::three_write_intent_round_trips_through_disk` | kept |  |
| `storage::journal::record::tests::two_writes_to_one_file_are_corrupt` | kept |  |
| `storage::journal::record::tests::version_two_with_unknown_field_is_corrupt` | kept |  |
| `storage::journal::record::tests::write_removing_a_chapter_is_corrupt` | kept |  |
| `storage::journal::replay::tests::already_applied_intent_writes_nothing` | kept |  |
| `storage::journal::replay::tests::classify_covers_every_relation` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::journal::replay::tests::deleted_destination_is_recreated` | kept |  |
| `storage::journal::replay::tests::directory_destination_is_an_invalid_book` | retargeted (inverted) | `directory_destination_is_kept_both`: keep-both replaces the aborting error (FR-51 to FR-53) |
| `storage::journal::replay::tests::diverged_chapter_keeps_both_versions_and_applies_nothing` | kept |  |
| `storage::journal::replay::tests::interruption_at_every_reach_converges_to_the_uninterrupted_state` | kept |  |
| `storage::journal::replay::tests::pending_intent_is_replayed_and_replay_is_idempotent` | kept |  |
| `storage::journal::replay::tests::reach_count_is_two_per_chapter_plus_two_for_the_manifest` | kept |  |
| `storage::journal::retained::tests::book_without_conflicts_has_no_copies` | kept |  |
| `storage::journal::retained::tests::copies_are_ordered_by_intent_then_write_order_and_half_written_is_skipped` | kept |  |
| `storage::journal::retained::tests::copy_path_mirrors_the_book_file_path` | kept |  |
| `storage::journal::retained::tests::different_bytes_are_an_external_change_and_stay_untouched` | kept |  |
| `storage::journal::retained::tests::failure_after_the_record_is_rerun_safely` | kept |  |
| `storage::journal::retained::tests::identical_second_write_is_reused` | kept |  |
| `storage::journal::retained::tests::malformed_and_other_version_records_are_typed` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::journal::retained::tests::no_storage_code_removes_or_renames_a_retained_path` | kept |  |
| `storage::journal::retained::tests::read_retained_returns_exact_bytes_and_typed_failures` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::journal::retained::tests::record_is_written_last_and_a_rerun_finishes` | kept |  |
| `storage::journal::retained::tests::symlinked_conflicts_directory_is_refused` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::journal::switchover_tests::apply_intent_refuses_an_intent_whose_kind_does_not_match_its_writes` | kept |  |
| `storage::journal::switchover_tests::failed_save_leaves_the_baseline_and_the_document_unchanged` | kept |  |
| `storage::journal::switchover_tests::merge_joins_with_the_virtual_newline_and_detaches_the_second_chapter` | kept |  |
| `storage::journal::switchover_tests::save_document_writes_only_changed_files_and_refreshes_the_baseline` | kept |  |
| `storage::journal::switchover_tests::save_manuscript_writes_only_the_edited_plain_chapter` | kept |  |
| `storage::journal::switchover_tests::split_in_a_plain_chapter_creates_the_second_chapter_and_conserves_text` | kept |  |
| `storage::journal::switchover_tests::tampered_split_intent_on_disk_is_corrupt_and_kept` | kept |  |
| `storage::journal::tests::intent_published_after_the_pending_check_requires_recovery` | kept |  |
| `storage::journal::tests::malformed_journal_is_preserved_without_writes` | kept |  |
| `storage::journal::tests::merge_preserves_prose_identity_and_detached_source` | kept |  |
| `storage::journal::tests::ordinary_save_and_structural_operations_refuse_pending_intent` | kept |  |
| `storage::journal::tests::refused_structural_requests_report_their_cause_and_write_nothing` | kept |  |
| `storage::journal::tests::split_preserves_identity_order_and_unicode` | kept |  |
| `storage::journal::tests::untrusted_intent_content_is_corrupt_and_nothing_is_written` | kept |  |
| `storage::journal::tests::untrusted_records_and_lock_are_corrupt_and_left_unchanged` | kept |  |
| `storage::journal::text_save::document_intent_tests::changed_chapter_order_is_an_invalid_structural_edit` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::journal::text_save::document_intent_tests::changed_sidecar_joins_the_intent_and_unchanged_ones_are_omitted` | retargeted (moved) | `storage::journal::item_writes_tests` item create, rewrite and remove intents |
| `storage::journal::text_save::document_intent_tests::duplicate_identifier_across_chapters_is_refused` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::journal::text_save::document_intent_tests::edit_confined_to_one_chapter_writes_only_that_chapter` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::journal::text_save::document_intent_tests::unchanged_document_and_equal_reparse_produce_no_intent` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::journal::text_save::document_intent_tests::validator_rejects_tampered_intents` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::journal::text_save::tests::divergence_keeps_both_versions_before_replacing_other_destinations` | kept |  |
| `storage::journal::text_save::tests::interrupted_batch_recovers_after_each_durable_write` | kept |  |
| `storage::journal::text_save::tests::successful_batch_persists_only_changed_chapters` | kept |  |
| `storage::library_state::tests::a_failed_write_keeps_the_old_file_and_the_retry_succeeds` | kept |  |
| `storage::library_state::tests::a_fifo_is_refused_without_being_opened` | kept |  |
| `storage::library_state::tests::a_file_damaged_after_the_read_is_refused_and_left_as_it_was` | kept |  |
| `storage::library_state::tests::a_held_lock_is_not_reported_free` | kept |  |
| `storage::library_state::tests::a_lock_entry_that_is_not_a_regular_file_is_refused_before_writing` | kept |  |
| `storage::library_state::tests::a_save_waits_for_the_library_lock` | kept |  |
| `storage::library_state::tests::a_stray_temporary_file_is_ignored` | kept |  |
| `storage::library_state::tests::a_symlink_or_directory_is_refused` | kept |  |
| `storage::library_state::tests::an_external_change_is_kept_and_a_re_read_allows_the_save` | kept |  |
| `storage::library_state::tests::an_interruption_after_any_step_leaves_a_complete_file` | kept |  |
| `storage::library_state::tests::concurrent_saves_from_one_baseline_never_lose_an_update` | kept |  |
| `storage::library_state::tests::damaged_content_is_refused_and_left_as_it_was` | kept |  |
| `storage::library_state::tests::listing_ignores_the_library_level_files` | kept |  |
| `storage::library_state::tests::missing_file_is_the_default_and_nothing_is_created` | kept |  |
| `storage::library_state::tests::the_file_is_read_below_the_root_as_it_was_given` | kept |  |
| `storage::library_state::tests::the_first_save_creates_the_file_and_an_unchanged_save_keeps_its_bytes` | kept |  |
| `storage::library_state::tests::the_library_lock_and_a_book_lock_are_independent` | kept |  |
| `storage::library_state::tests::unknown_ids_are_kept_sorted_and_comments_are_dropped` | kept |  |
| `storage::library_state::tests::valid_files_are_read_with_every_stored_id` | kept |  |
| `storage::listing::tests::a_library_of_only_damaged_books_lists_only_damage` | kept |  |
| `storage::listing::tests::book_directory_that_is_not_a_real_directory_is_unreadable` | kept |  |
| `storage::listing::tests::books_sort_by_lowercase_title_then_id_and_damage_by_id` | kept |  |
| `storage::listing::tests::empty_library_lists_two_empty_vectors` | kept |  |
| `storage::listing::tests::entries_that_are_not_canonical_uuid_directories_are_ignored` | kept |  |
| `storage::listing::tests::intent_that_is_not_a_regular_file_is_untrusted` | kept |  |
| `storage::listing::tests::invalid_manifest_in_every_form` | kept |  |
| `storage::listing::tests::listing_takes_no_lock_and_modifies_nothing` | kept |  |
| `storage::listing::tests::manifest_damage_takes_precedence_over_an_untrusted_intent` | kept |  |
| `storage::listing::tests::missing_or_misplaced_books_directory_fails_the_call` | kept |  |
| `storage::listing::tests::one_damaged_book_does_not_hide_the_others` | kept |  |
| `storage::listing::tests::other_schema_versions_are_unsupported` | kept |  |
| `storage::listing::tests::regular_intent_is_recovery_pending_and_agrees_with_the_journal` | kept |  |
| `storage::listing::tests::unreadable_manifest_in_every_form` | kept |  |
| `storage::manifest::tests::format_and_kind_accept_only_their_one_value` | kept |  |
| `storage::manifest::tests::load_and_validate_agree` | kept |  |
| `storage::manifest::tests::probe_missing_negative_string_float_is_invalid_book` | kept |  |
| `storage::manifest::tests::probe_version_1_and_3_with_unknown_fields_is_unsupported` | kept |  |
| `storage::manifest::tests::probe_version_2_with_unknown_field_is_invalid_book` | retargeted (inverted) | `probe_version_2_with_unknown_field_loads`: unknown keys are kept and counted (ADR-15 item 1) |
| `storage::manifest::tests::validate_accepts_created_book` | kept |  |
| `storage::manifest::tests::validate_rejects_duplicate_chapter_ids` | kept |  |
| `storage::manifest::tests::validate_rejects_empty_chapter_list` | kept |  |
| `storage::manifest::tests::validate_rejects_file_not_derived_from_id` | kept |  |
| `storage::metadata_change::tests::change_is_bound_to_book_and_validated_before_application` | kept |  |
| `storage::metadata_change::tests::invalid_title_builds_no_intent` | kept |  |
| `storage::metadata_change::tests::manifest_naming_other_chapters_or_books_is_an_invalid_structural_edit` | kept |  |
| `storage::metadata_change::tests::rename_and_move_can_be_reversed_without_losing_later_prose` | kept |  |
| `storage::metadata_change::tests::rename_builds_one_manifest_write_with_the_new_title` | kept |  |
| `storage::metadata_change::tests::reorder_builds_one_manifest_write_with_the_new_order` | kept |  |
| `storage::metadata_change::tests::stale_metadata_and_external_prose_are_not_overwritten` | kept |  |
| `storage::metadata_change::tests::unchanged_manifest_builds_no_intent` | kept |  |
| `storage::sidecar::tests::duplicate_ids_in_every_schema_are_invalid_sidecar` | deleted | module `storage::sidecar` removed with the index files (FR-35); behaviour moved to item files, see ledger |
| `storage::sidecar::tests::each_schema_round_trips_its_records` | deleted | same: `storage::item_file` and `storage::items` round trips |
| `storage::sidecar::tests::empty_lists_are_valid_and_a_bare_version_is_an_empty_list` | deleted | same: an absent or empty folder is the empty set (`storage::baseline`, `storage::items`) |
| `storage::sidecar::tests::errors_carry_no_path_or_source_text` | deleted | same: `error::tests::every_display_text_is_free_of_paths_and_parser_text` |
| `storage::sidecar::tests::malformed_darling_origin_is_invalid_sidecar` | deleted | same: damaged-item cases in `storage::item_headers` |
| `storage::sidecar::tests::other_versions_are_unsupported_even_with_unknown_fields` | deleted | same: a header of another `schema_version` is a reported damaged item (`storage::item_headers`, `storage::load_report`) |
| `storage::sidecar::tests::serialised_files_start_with_version_two` | deleted | same: item headers carry `schema_version = 2` (`storage::item_file`) |
| `storage::sidecar::tests::symlinked_and_zero_byte_index_files_are_invalid_sidecar` | deleted | same: symlinked and 0-byte item files (`storage::item_file`, `storage::items`) |
| `storage::sidecar::tests::untrustworthy_text_is_invalid_sidecar` | deleted | same: item bodies are read as chapter bodies (`markdown::parse`) |
| `storage::tests::append_and_metadata_changes_keep_the_handle_usable` | kept |  |
| `storage::tests::baseline_reports_external_change_to_any_recorded_file` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `storage::tests::broken_manifest_is_invalid_and_its_text_is_not_reported` | kept |  |
| `storage::tests::chapter_save_does_not_rewrite_other_chapters_or_manifest` | kept |  |
| `storage::tests::chapters_reopen_in_order_and_keep_ids_and_file_names` | kept |  |
| `storage::tests::create_save_reopen_and_identical_save` | kept |  |
| `storage::tests::created_book_has_schema_version_2` | kept |  |
| `storage::tests::detected_external_change_is_not_overwritten` | kept |  |
| `storage::tests::equal_prose_writes_nothing_and_changed_prose_writes_only_that_chapter` | kept |  |
| `storage::tests::external_change_in_another_chapter_blocks_mutations` | kept |  |
| `storage::tests::external_edit_then_title_change_is_an_external_change` | kept |  |
| `storage::tests::golden_sources_load_typed_and_serialise_back_unchanged` | kept |  |
| `storage::tests::heading_chapter_loads_is_saved_unchanged_and_refuses_prose_writing` | kept |  |
| `storage::tests::load_reads_each_chapter_exactly_once` | kept |  |
| `storage::tests::load_refuses_version_1_without_modifying_files` | kept |  |
| `storage::tests::malformed_or_duplicate_sidecars_are_invalid_sidecar` | deleted | no index to be malformed; damaged items are reported, never refused (`storage::load_report`) |
| `storage::tests::missing_chapter_and_duplicate_manifest_id_are_rejected` | kept |  |
| `storage::tests::missing_chapter_and_missing_listed_body_are_not_found` | retargeted (renamed) | `a_missing_chapter_is_not_found_and_changes_nothing`; a missing listed body no longer exists as a case (there is no index) |
| `storage::tests::mixed_book_loads_with_only_the_structured_chapter_protected` | kept |  |
| `storage::tests::non_utf8_files_are_invalid_encoding_and_change_nothing` | retargeted (renamed) | `a_non_utf8_chapter_is_invalid_encoding_and_changes_nothing`; a non-UTF-8 item is a damaged item (`storage::item_headers`) |
| `storage::tests::pending_intent_is_recovery_required_and_change_nothing` | kept |  |
| `storage::tests::refused_saves_report_their_cause_and_write_nothing` | kept |  |
| `storage::tests::rejected_titles_create_nothing` | kept |  |
| `storage::tests::root_that_is_not_a_directory_is_refused` | kept |  |
| `storage::tests::sidecar_of_another_version_is_unsupported_and_change_nothing` | deleted | a header of another version is a reported damaged item, not an error that blocks the book (`storage::load_report`) |
| `storage::tests::sidecars_and_listed_bodies_load_and_unlisted_bodies_are_ignored` | retargeted (renamed) | `item_files_load_and_other_names_in_the_folders_are_ignored` |
| `storage::tests::symlink_chapter_is_rejected` | kept |  |
| `storage::tests::title_is_never_used_as_path` | kept |  |
| `storage::tests::unreadable_books_are_classified_and_left_unchanged` | kept |  |
| `storage::tests::version_2_book_loads_without_rewriting_any_byte` | kept |  |
| `testing::tests::alphabet_has_at_least_20_distinct_chars_and_required_members` | retargeted | same name, body changed for the ADR-15 grammar, layout or journal; assertion-macro count not lower |
| `testing::tests::enumerator_yields_sum_n_pow_k_strings_without_duplicates` | kept |  |
| `testing::tests::mutations_change_length_by_expected_amount` | kept |  |
| `testing::tests::random_string_respects_bound_and_alphabet` | kept |  |
| `testing::tests::same_seed_same_first_1000_values` | kept |  |
| `testing::tests::zero_seed_does_not_stick` | kept |  |

## M5 checkpoint: EditingSession on the new history, change reports, off-thread flush (2026-12-23)

Requirement IDs: FR-01 to FR-30 of the M5 spec (`docs/specs/sp-20261223-m5-editing-session-m3-canon-decisions-spec.md`), with NFR-01 to NFR-03, NFR-06, NFR-07, NFR-09 and NFR-10 and the measurement criterion MC-03. FR-31 to FR-33 (canon decisions) belong to the documentation branch `docs/m3-canon-decisions` and are not part of this checkpoint. Worktree `/home/stesura-dev/stesura-m5`, branch `feature/m5-editing-session`. Nothing is pushed by this checkpoint.

Candidate SHA (`git rev-parse HEAD` at evidence time, clean working tree before this file was appended): **80f090dbedd5ed87b0c0a7886e3217eb6d52aba2**.

Changes by module (all in `crates/stesura-core`, which stays GTK-free):

- `editing_session/history.rs`: the single chronological 50-action Undo/Redo history for text and structure, sharing chapter allocations between states.
- `editing_session/flush_worker.rs`: the off-thread flush worker; at most one job in flight, edits during a flush only mark the session dirty and one further flush follows; the `Send` assertions for `OpenedBook`, `Manuscript` and `Library` live beside `FlushJob` and `FlushReply`.
- `editing_session/flush_schedule.rs`, `clock.rs`: the 800 ms debounce and the injected clock (`SystemClock`, test-only `ManualClock`).
- `editing_session/failure.rs`: failure classification without poisoning the session (NothingWritten, ExternalChange, RecoveryRequired, PartiallyPublished, Unrecoverable); `retry_recovery` is the only call that touches the disk after an unrecoverable failure.
- `editing_session/reconcile.rs`: the plan and sequencing of `KeepMine` and `ReloadAndReapply`, with the session text retained as a copy on conflict.
- `editing_session/change_report.rs`, `boundary.rs`, `grouping.rs`, `structure.rs`, `projected_group.rs`: change reports returned to the caller, the chapter-boundary rule, grouping of typed edits, structural commands in the session, and the `ProjectedGroup` adjustments.
- `editing_session.rs`: the facade, with the capabilities placed in the owning submodules as `impl EditingSession` blocks.
- `document/edit.rs`, `manuscript.rs`, `storage.rs`, `storage/journal.rs`, `error.rs`: the small supporting changes; no `Error` variant was added or removed. `src/ui/smoke/projected_group.rs` follows the new signatures.
- Tests: the `editing_session/tests/` files (recording, flush, structural, failure, reconcile, measure) and the shared book fixtures (`testing::book_fixture`: NFR_01 is 100 chapters and 150,000 words, NFR_02 is 100 chapters and 200,000 words).

Assumptions used ([ASSUMED] in the plan, no owner decision yet):

- OQ-M5-24: the MC-03 measurements are ordinary tests, not `#[ignore]` tests as M5D-16 says, because the counted CI step requires ignored == 0. Their correctness assertions always run; the timing and memory thresholds apply only with `STESURA_MEASURE=1` in a release build with one test thread. No wall-clock assertion runs in CI. This deviation needs owner or architect confirmation.
- OQ-M5-13: an Undo that leaves an orphan section file (MR-12) stays documented and is not fixed.
- OQ-M5-26: after `KeepMine` the book reloads and `manuscript()` shows the disk text; the session text lives in the retained copy.
- OQ-M5-29: a section heading inside a cross-chapter deletion is titled and marked together; the titled chapter wins.
- OQ-M5-31: `Display` of `StorageFailure` states the outcome with no path and no manuscript text.
- OQ-M5-33: the counted core test floor is raised only (never lowered).
- Placement deviations logged in section 6 of the plan: the production `assert_send` block was created early in `send_assertions.rs` and moved into `flush_worker.rs`; the manual test clock lives in `clock.rs` under cfg(test); module and test-file stubs were created in Wave 1; capability code sits in the owning submodules instead of the facade.

MC-03 evidence (measured while writing this checkpoint, on the SHA above; the numbers were not recorded by an earlier task, so they are measured again here):

- Hardware: 11th Gen Intel Core i7-11850H @ 2.50 GHz, 4 logical CPUs visible, 30 GiB RAM, Linux x86_64.
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25), cargo 1.100.1, pinned by `rust-toolchain.toml`.
- Build flags: `--release` (default release profile, no `-C target-cpu=native`), `--locked`.
- Command: `STESURA_MEASURE=1 cargo test --locked -p stesura-core --release editing_session::tests::measure -- --test-threads=1 --nocapture`. Result: exit 0, 6 passed, 0 failed, 0 ignored, 13.34 s.

| Measurement | Fixture | Observed | Budget |
| --- | --- | --- | --- |
| Recording latency, 1,000 typed edits spread over 100 chapters (NFR-01) | NFR_01, 150,000 words | p50 57.407 us, p95 61.775 us, max 89.701 us | p95 below 10 ms |
| Recording latency while a flush holds the book (NFR-01) | NFR_01 | p50 55.307 us, p95 59.725 us, max 73.351 us | p95 below 10 ms |
| `replace_projected` with the full projection comparison, 100 edits (M5D-17) | NFR_01 | p50 373.033 us, p95 388.077 us, max 748.554 us | reported, not optimised |
| Resident growth of 50 groups (NFR-03) | NFR_02, 200,000 words | 0 KiB (VmRSS delta) | provisional ceiling 65,536 KiB |

Caveats: the budget is met by a wide margin on this one machine and one run; it is not a statistical study. The resident delta is read from `VmRSS` in `/proc/self/status` and comes out as 0 KiB, so it shows the history did not measurably grow the resident set (each group shares the untouched chapter allocations and the edited chapter is small), but it does not give a useful memory figure: the provisional 64 MiB ceiling cannot be tightened from this number, and the allocation sharing is established by the always-on test `fifty_groups_keep_at_most_one_live_chapter_version_per_group_and_share_the_rest`, not by the resident figure. The flush cost is covered by the always-on test that one edit in one chapter writes exactly that chapter file (NFR-06), not by a timing.

Local gate results (observed in this checkpoint task on the SHA above, from `/home/stesura-dev/stesura-m5`):

| Gate | Result |
| --- | --- |
| `cargo test --locked -p stesura-core` | exit 0, 872 passed in the library, 1 passed in the doctests (873 counted), 0 failed, 0 ignored |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo tree --locked -p stesura-core`, matches for gtk, gio or glib | 0 |
| `git diff main --stat -- Cargo.lock` | empty (no new package, NFR-07) |

New test floor: **873** in the `test "$passed" -ge N` step of `.github/workflows/application.yml` and in `CORE_TEST_FLOOR` of `tests/test_packaging.py` (raised from 690), committed in 80f090d. The remaining AGENTS.md section 5 gates (the workspace with `--no-default-features` and `--all-features`, the Python contract tests, the xvfb smoke with the golden diff, the keyboard smoke, cargo-deny) were not re-run for this checkpoint; their results are not claimed here.

State of the evidence: implemented (code and tests in the commits above); locally observed (the table above); CI-verified: on SHA 117de2dbd114e8f686dace96d0cd792fa0048b81 (PR #24) the Stesura application run 51361475912 and the Stesura Flatpak run 51361475894 both concluded success (observed 2026-12-23); the merge commit that resolves the DEVELOPMENT.md conflict with main is a new SHA whose CI is observed separately. Nothing here establishes UAT or release readiness; the UAT gates stay separate.

Known gaps:

- OQ-M5-27: the outcome of an external writer adding a chapter, or changing order or titles in `book.toml`, while the session is dirty is not specified; the tests accept `ExternalChange` or `Unrecoverable`, require no panic and no lost prose, and the exact outcome needs an architect decision.
- OQ-M5-28: change reports reach views only as return values; forwarding them to every view is Milestone 6.
- The GTK editor (`ui/editor_view.rs`) is still not connected to `EditingSession`; it keeps its single-chapter text view with native undo.
- MR-12: the orphan section file left by an Undo is still documented, not fixed.
- OQ-M5-24 is awaiting confirmation (see the assumptions).

Next step: observe the exact-SHA CI on the pushed branch and replace "pending" with the observed result, then Milestone 6 (connect the editor to `EditingSession` and define the forwarding of change reports).

## Canon checkpoint: three M3 decisions and the Orca statement (2026-12-22)

Requirements: FR-34, FR-35, FR-36 of the M5 canon-decisions spec (design canon only). No application code changed. Source: owner decision of 2026-12-22, on the three canon gaps left open by the M3 risk experiments.

Decisions, recorded in `docs/canon/ui-design-bible.md` (section 6.4 manuscript page, section 10 open points, point 5):
- Empty chapter: the chapter head (`type.chapter-head`), then `page.pad-top`, one empty line and `page.pad-bottom`. The caret sits on the empty line.
- Top spacing: the sheet starts with `page.pad-top`, and the 4 em above of `type.chapter-head` follows it. The two add up.
- Drop cap: deferred to the paginated widget. The continuous editor does not draw it; the bible carries a CANON GAP marker for it.

Orca: the owner states that Orca was tested locally for the spikes. No date and no further detail were given, and this is not Orca acceptance of the production editor.

IBus composition and AT-SPI readback were not performed. UAT gates remain at 0 of 6. No CI or UAT result is claimed here.

Next step: apply the empty-chapter and top-spacing rules where the editor draws the sheet; the drop cap waits for the paginated widget.

## M3 verdicts: experiments (a) and (c) reported successful by the owner (2026-12-23)

Requirement IDs: FR-15, FR-26, FR-28, FR-29 (feasibility), MC-01 and MC-03 of Milestone 3 in `docs/plans/lp-20261217-stesura-1-0-plan.md`.

Source of this entry: a statement of the owner on 2026-12-23 that both M3 experiments were successful, with Orca already tested locally by the owner for the spikes. The owner gave no measurements, dates, machine or per-criterion detail, and none is recorded here.

- (a) chapter sheets on `GtkTextView` (MC-01): reported successful by the owner. This supersedes the "PENDING" wording of the 2026-12-22 checkpoint for the manual parts (IME, Orca) only as far as the owner statement goes. Strategy S1 stays the one the automated criteria passed on; Milestone 6 keeps `GtkTextView` (D-05).
- (c) custom widget with preedit, surrounding text and accessible text (MC-03): reported successful by the owner.

Not recorded and not claimed: an IBus composition log, an AT-SPI readback (C-ATEXT), any Orca transcript, and any exact-SHA CI evidence for the manual checks. Those results were not observed by the agent. UAT gates remain 0 of 6; this entry is not Orca, IME or UAT acceptance of the production editor.

Next step: Milestone 6 (continuous editor on `EditingSession`); owner check 1 on real GNOME Wayland stays its MC-03.

## M6 checkpoint: continuous editor on EditingSession, owner check 1 open (2026-12-23)

Requirement IDs: FR-01 to FR-82 and NFR-01 to NFR-12 of the M6 spec (`docs/specs/sp-20261223-m6-continuous-editor-spec.md`), with the measurement criteria and owner check 1 (MC-03). Plan: `docs/plans/sp-20261223-m6-continuous-editor-plan.md`. Worktree `/home/stesura-dev/stesura-m6`, branch `feature/m6-continuous-editor`.

Candidate SHA (`git rev-parse HEAD` at evidence time, clean working tree before this file was appended): **0aa140ce3dc4af5ad9579145925fc995035cf486**.

### What the build contains

- The interface binds to `EditingSession` only. `BookEditor` (one per open book) owns the session, the chapter registry and the applying guard (M6D-01 to M6D-03); the old single-chapter `editor_view.rs` and `projected_action.rs` are removed. Everything runs on the GTK main thread except the session's own flush worker (M6D-02).
- Core additions in `stesura-core` (still GTK-free): `SpanMap` (M6D-08, M6D-09), `begin_user_action` / `end_user_action` (M6D-06), `format` (M6D-11), `ChapterLayout` and word counts (M6D-12), the scene-break and stanza commands in `scene_commands.rs` (M6D-14), a non-blocking `request_flush` (M6D-16), and the `long_book` example that writes the 100-chapter, 150,000-word fixture (M6D-22).
- Interface: edit bridge with the decide-before-GTK table (M6D-05, M6D-07), Enter gesture (M6D-14), flush pump and banner model (M6D-16, M6D-17), page theme with one stylesheet (M6D-18), sheets drawn in the below-text layer with no tick callback (M6D-19), window composition with two nested `AdwOverlaySplitView`s (M6D-20), one shortcut table (M6D-21), `--library-dir` and the `fixture`-only `--measure-editor` (M6D-22), explicit release profile and Flatpak release build (M6D-23), `failure_text.rs` (M6D-24).
- Decisions M6D-01 to M6D-24 are in section 4 of the spec; none was changed by the build except the entries in the next list.

### Deviations of the plan (section 6 of the plan, copied)

- TASK-20: `insert_scene_break`, `end_stanza` and `chapter_from_scene_break` live in `editing_session/scene_commands.rs` and `document/scene.rs`, not in `formatting.rs`, so two tasks had disjoint scopes.
- TASK-38: new module `src/ui/enter_controller.rs` wires the Enter gesture.
- TASK-14 and TASK-34: `edit_bridge` is split into `edit_bridge/decision.rs` (pure table, paste sanitising) and `edit_bridge.rs` (GTK wiring).
- TASK-29 and TASK-30: `buffer_render` is split into `buffer_render.rs` and `buffer_render/apply.rs`, and takes explicit parameters instead of `&BookEditor`.
- TASK-15: new pure module `src/ui/library_dir.rs` holds launch-option parsing and `--library-dir` validation.
- TASK-03: smoke module registration done in wave 1.
- TASK-40: golden lines for S8 to S10 are proposals of the spec (OQ-M6-QA-02), [ASSUMED].
- TASK-18 and TASK-46: the root-crate counted floor is the observed count at those tasks (OQ-M6-23).
- TASK-34: the bridge uses `EditingSession::replace`, not `replace_projected` as FR-03 names it (M6D-04): same grouping path, O(log chapters) instead of O(book) per key.
- Not in the plan log, observed at wave 9 and 10: the Back to Library control is now an icon button, so the catalog contract and the Italian smoke table no longer require the msgid `button/_Library`. The catalog gate was edited for that reason; it was not weakened.

### Canon gaps and decisions (FR-82)

Each gap has a `CANON GAP` marker in `docs/canon/ui-design-bible.md` with the decision of 2026-12-23. These are decisions of this build; an owner confirmation is not recorded in them.

- Hyphenation and justification (OQ-M6-09): justification kept, hyphenation not rendered by `GtkTextView`; Gelasio is not bundled (licence check open), the serif fallback is declared.
- Refused action (OQ-M6-14): a short `AdwToast` without Undo, announced politely, wording per refusal.
- Single-view switcher (OQ-M6-12): book title in the header centre; the switcher arrives with the second view.
- Banner with up to three actions (OQ-M6-QA-14): the first action is the banner button, the rest in a menu button beside it.
- Shift+Ctrl+Up/Down: scoped to the BOOK pane (M6D-21); the page keeps GTK's paragraph selection.
- New chapter accelerator: Shift+Ctrl+N, checked against the clash table.
- Placeholders: read-only chips in M6, interaction in M7.
- Drop cap: deferred to the paginated widget; the continuous editor does not draw it.

### EC-05 limitation

Ctrl+B, Ctrl+I or Ctrl+U with no selection returns `Unchanged` and records nothing. Typing after the toggle is not marked, because pending marks need a core addition (OQ-M6-QA-08, [ASSUMED]). A unit test pins the behaviour. Owner decision needed if pending marks are wanted; FR-42 and its tests would change.

### Measurements (development host)

Source: `docs/testing/m6-measurements.md`. Host: 11th Gen Intel Core i7-11850H @ 2.50 GHz, 4 logical cores, 31743 MiB RAM; this is the development host, **not owner hardware**, under Xvfb, with no GNOME Wayland session. Release build with the `fixture` feature, no RUSTFLAGS, rustc 1.100.1. One run, 100 chapters, 150,000 words, fixture hash identical before and after. The run was made on commit 6ec0115 plus uncommitted parallel work that does not touch the measured sources; it was not repeated on 0aa140c. The thresholds are [ASSUMED] (OQ-M6-21, OQ-M6-22).

| Measurement | Observed | Threshold | Verdict |
| --- | --- | --- | --- |
| Input-to-render p95, start / middle / end of the book | 31.636 ms / 34.114 ms / 50.752 ms | below 50 ms | **FAIL at the end of the book** by 0.752 ms; start and middle below |
| Edit handler p95, start / middle / end | 0.293 ms / 0.338 ms / 0.236 ms | below 10 ms | within the threshold |
| Sheet snapshot p95, start / middle / end | 0.123 ms / 0.135 ms / 0.132 ms | below 8 ms | within the threshold |
| Open time | 162.222 ms | at most 5 s | within the threshold |
| Closing flush | 30.040 ms, one sample after 180 typed characters | at most 2 s at p95 after up to 20 s of typing | NOT MEASURED (the condition is not met) |
| Memory | 156308 KiB after open, 162148 KiB at the end | at most 500 MB with 50 history groups | NOT MEASURED (the group count is not shown) |
| 0 disk operations and 0 `flush_and_wait` while typing | not in this report | 0 | NOT MEASURED here; asserted by the core test `editing_session::tests::edit_path_cost` |

The end-of-book figure is a failure of the assumed threshold in a single run of 60 samples; whether it is noise or a real cost needs more runs, and this checkpoint claims neither. The input-to-render figure includes the wait for the next painted frame. NFR-03 and NFR-04 lines that the measurements document marks NOT MEASURED stay NOT MEASURED here.

### Local gates (observed by the orchestrator on 0aa140c, development host)

| Gate | Result |
| --- | --- |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test --locked -p stesura-core --no-default-features` | ok, 951 passed, 0 failed, 0 ignored (counted floor in application.yml: 873) |
| `cargo test --locked --workspace --no-default-features` | ok: 308 passed (root, was 309 before the GTK test fix below), 951 passed (core), 3 passed, 1 passed; 0 failed, 0 ignored in each |
| `cargo test --locked --workspace --all-features` | ok: 319 passed (root, was 320 before the GTK test fix below), 955 passed (core), 3 passed, 1 passed; 0 failed, 0 ignored in each |
| root crate default run | 308 passed, 0 ignored (counted floor 307; 309 before the GTK test fix below) |
| grep for `allow(dead_code)`, `M6-TEMP`, `add_tick_callback` in `src/` | no match |
| aggregate cyclomatic complexity per file (AGENTS.md 2.6) | NOT MEASURED (no scc, lizard or rust-code-analysis-cli on the host) |
| `desktop-file-validate` | exit 0 |
| `appstreamcli validate --no-net` | "Validation was successful: infos: 1, pedantic: 2" (info developer-info-missing) |
| `tests/test_packaging.py` | OK (1 skipped) |
| `tests/test_flatpak.py`, `tests/test_features.py` | OK |
| `tests/test_catalogs.py` | OK (49 tests) |
| `tests/test_documentation.py` | OK (11 tests) |
| `python3 -m unittest tests/keyboard_smoke.py` | OK (20 tests) |
| keyboard smoke under `xvfb-run -a dbus-run-session` | passed 2 of 2 on the final tree, 16.6 s and 18.2 s (budget 60 s) |
| `--smoke`, stdout against `tests/golden/smoke-en.txt` | **FAILS locally on the final tree** (see the environment finding). Earlier the same day, before the host state changed, the plain run passed 8 of 8 and matched the golden file; with the fixture feature 7 of 8, then 5 of 12 |
| Italian smoke | NOT RUN (no it_IT locale on the host) |
| CI on the exact SHA | Observed on the pull request (see "CI evidence" below): the first push failed, two defects were fixed, and **the last code commit `f65a07d` passed `Stesura application` and `Stesura Flatpak`** |

### Findings

Wave 8, the keyboard smoke found four real defects, fixed by the orchestrator: (1) F6 could not land on the corner status or the MARGIN pane (a non-selectable `GtkLabel` and a plain `GtkBox` refuse focus; labels and the margin root are now focusable, and F6 skips the status when it sits in the header subtitle); (2) `ManuscriptView` accepted Tab, which wrote a tab character into the prose and trapped the keyboard (`accepts_tab(false)`, as the old editor had); (3) Shift+Ctrl+Up/Down in the BOOK pane bypassed `win.move-chapter-up/down` (they now activate the window actions: one path, one sensitivity, M6D-21); (4) the BOOK pane lost the keyboard focus on a row move (`RowEdit::Move` now gives it back). The smoke action line is written from a low-priority idle, so it means the action has run.

Wave 10, dead code: removing the blanket `allow(dead_code)` from 17 files exposed 38 unused items. Decisions: shortcut-table validation runs in `install_accelerators` through `debug_assert_eq!`; `SHELL_ACCELERATORS`, `Scope::PageCapture`, `DimTarget::SaveBanner`, `BoundarySide`, `boundary_key_side`, `BridgeState::end_user_action`, six unused `failure_text` functions and the duplicate `chapter_registry` sheet field are deleted. Chapter heads were never positioned and the layout reserved no space for them; they are now wired (`head_reserve`, `BookEditor::place_heads`, FR-20 to FR-22). The shortcuts dialog is now watched as an excursion (FR-50).

**Environment finding.** On 2026-12-23 between about 20:30 and 20:45 UTC the frame-dependent steps of the GTK smoke (the F9 pane animation, the window resize to the narrow breakpoints, the head distance at zoom 0.5) began to fail on this development host for every run. Commit 1a1a541, which had passed 8 of 8 runs earlier, then failed 4 of 4 when rebuilt and rerun on the same machine with no code difference, so the failures follow the host state, not the code under test. The cause is not found. Excluded: stray processes, stale X lock files or `/dev/shm` use, cgroup CPU throttling during a run (0 of 121 periods), the GSK renderer (cairo and ngl both fail), persisted application settings (the application persists none). The earlier intermittent failures below are probably the same cause in a milder form. The smoke is to be judged by the exact-SHA CI run, which is the project rule.

**Open defect: the `--smoke` run is intermittently red.** About 2 runs in 45 on the development host: one at `src/ui/smoke/save_failure.rs`, `assert_eq!(buffer_text(&editor), typed)` in the two-chapter external-change scenario (left `"\nuno\ndueabc"`, right `"uno\ndueabc"`, a leading newline in the buffer); one reported by TASK-47 at the "the long head" step of `continuous_editor.rs`. The cause is not found; 27 reruns with a dump added did not reproduce it. A timing race in the first-chapter render or the head layout is likely. The golden smoke diff in CI can therefore fail at random. The smoke is not shown stable, and this checkpoint does not claim it is.

### Defects found by the first CI run (observed on the pull request, fixed in later commits)

The first push (`fb9afba`) failed `Stesura application` and `Stesura Flatpak`. Both failures were real defects that the development host could not show (no it_IT locale, and a host state that made the smoke unreliable). The standard, fixture and release smokes of the application workflow passed on that run, which supports the environment finding above.

1. **Italian smoke, `save_failure.rs`**: the external-change scenario uses a text written by another program as a secret that must never reach the banner (FR-66). The token was the Italian word "altrove", which is also the last word of the Italian banner title "Libro modificato altrove", so the English run passed and the Italian run failed on `"altrove" in "Libro modificato altrove"`. The Flatpak sandbox Italian smoke failed on the same assertion. Fixed by a token that is a word in no language (`5b47b30`).
2. **Unit tests, SIGSEGV in "Workspace tests, no optional feature"** (the second run, on `5b47b30`; the step had passed on the first run): two unit tests, `buffer_render::tests::fill_and_retag_on_a_real_buffer` and `buffer_render::apply::tests::the_buffer_and_the_registry_follow_text_and_structural_reports`, each called `gtk::init()` on its own test thread. GTK may be initialised on one thread only. Reproduced on the host: with a display (Xvfb or the Wayland socket of the host) and `--test-threads=1`, the second test panics with "Attempted to initialize GTK from two different threads" in 100 of 100 runs of the whole binary pinned to two cores; the CI crash without a display is the same double initialisation, observed there as signal 11. Fixed by one test (`the_gtk_halves_run_on_one_thread`) that initialises GTK once and calls both bodies; the two former tests are plain functions. After the fix, 120 runs passed in five conditions (Xvfb with one thread, Xvfb on two cores, no display on two cores, no display with one thread, the host Wayland environment on two cores). This is why the root test count is 308, not 309.
3. **Italian smoke, dialog buttons** (the third run, on `8141a14`, after the two fixes above): `save_failure.rs` pressed the close-guard buttons by their English labels, "Cancel" and "Close without saving", and the Italian run could not find "Cancel" because the button reads "Annulla". The smoke now asks the dialog for the label of the response (`response_label("cancel")`, `response_label("discard")`) and presses that button, so one scenario serves both languages and no catalog entry changes. Checked on the host with a locale generated without privileges (`localedef` into a private directory) and `.mo` files from `msgfmt`: with the scenarios of the continuous editor skipped by a temporary local edit that is not in any commit (the host state stops them earlier), the Italian smoke passed 3 of 3 through the save-failure scenarios and "Locale smoke: it, 9 strings and plural forms match", and the English smoke passed 3 of 3. That is evidence for the changed scenario, not for the whole Italian smoke on the host.

### CI evidence (observed on pull request #26)

| Commit | Workflow | Result | Note |
| --- | --- | --- | --- |
| `fb9afba` | Stesura application | failure | Italian smoke: `"altrove" in "Libro modificato altrove"` (defect 1); standard, fixture and release smokes passed |
| `fb9afba` | Stesura Flatpak | failure | Sandbox Italian smoke, same assertion |
| `5b47b30` | Stesura application | failure | "Workspace tests, no optional feature": signal 11 (defect 2) |
| `5b47b30` | Stesura Flatpak | failure | Sandbox Italian smoke |
| `8141a14` | Stesura application | failure | Italian smoke: the dialog has no "Cancel" button (defect 3); the unit tests passed |
| `8141a14` | Stesura Flatpak | failure | Sandbox Italian smoke |
| `f65a07d` | Stesura application | **success** | all steps, including the Italian smoke, both keyboard smokes, the synthetic long book, the translation template and the dependency audit |
| `f65a07d` | Stesura Flatpak | **success** | offline build, sandbox smoke, catalogs, Italian smoke, bundle and artifact upload |
| `f65a07d` | Container image, Publish offline spike | success | |

The three failures were three different defects, each found by a gate that the development host could not run, and each fixed without changing a gate. The smoke diff against the golden file passed in CI on `f65a07d`; the instability seen on the development host did not appear there. Owner check 1 is still not performed.

### Not done although the spec asks

- FR-13: the registry should own the sheet rectangle; the view computes it.
- FR-18 and FR-27: the tag table is built once at zoom 1, so the inter-sheet gap and the paragraph indents do not scale with zoom and sheets overlap above 100 percent (smoke finding 3).
- FR-29: the rename popover points at the sheet top, not at the head label.
- FR-50, partly: only the shortcuts dialog is watched, not the save-banner details dialog or the rename popover.
- FR-20 known limit: a title that wraps grows over the reserved space (smoke finding 5).
- Outside M6 scope: the Light profile, Brighter Interface, and the Wide and Wider sheet widths (M13). `Profile::Night` is as unwired as Light.
- Pre-existing from M4 and M5, not touched: seven `allow(dead_code)` in `crates/stesura-core` (`book.rs`, `section_identity.rs`, `markdown/parse.rs`, `book_file.rs`, `flush_worker.rs`).

### Owner check 1 and what was not performed

- **MC-03 owner check 1 was NOT performed.** The owner does it with `docs/testing/owner-check-1.md` on the install in `docs/testing/install-test-build.md`. Every result field of that checklist is empty.
- No Orca result, no IBus composition result and no GNOME Wayland result exists for this editor; the Xvfb smokes prove structure and timing only. The Orca statement of the 2026-12-22 canon checkpoint concerns the spikes, not this editor.
- CI results are recorded below under "CI evidence", each from a run observed with `gh run watch` or `gh run view` on the exact SHA. The Flatpak and the application smokes passed on `f65a07d`; owner check 1, Orca, IBus and Wayland remain not performed.
- The Flatpak build was not run (it runs only as CI). The UAT gates stay at 0 of 6. Latency figures above are development-host figures, not owner hardware.

### Assumptions and owner decisions open

- Roughly 93 [ASSUMED] OQ-M6-nn items of spec section 8 await the owner; the thresholds of NFR-01 to NFR-04 are among them (OQ-M6-21, OQ-M6-22).
- OQ-M5-24, OQ-M5-27 and OQ-27 (from M5) remain open.
- **"Keep my text" label.** After an external change the primary banner action reads "Keep my text", but `reconcile(KeepMine)` loads the disk text into the book and keeps the author text only as a retained copy in `books/<id>/conflicts/` (OQ-M5-26). The label can read as if the author text stays on screen. Open item; the label is not renamed without the owner.
- Whether to spend more time on the intermittent smoke before merge.
- The pre-existing M4 and M5 `allow(dead_code)` in the core.

### Next step

1. TASK-52: push the branch and open the draft pull request, with the owner's authorization.
2. CI: observed, see "CI evidence". A documentation-only commit that follows `f65a07d` does not run `application.yml` (path filter): that workflow is "not run" on it, not green; the result that counts is the one on `f65a07d`, whose code is identical.
3. The owner runs owner check 1 with `docs/testing/owner-check-1.md` and decides the open items above, first the intermittent smoke and the "Keep my text" label.

## M6 follow-up: New book did nothing in the started application (2026-12-24)

Found by the owner during owner check 1: with a title in the field, pressing New book did nothing and showed no message. Requirement IDs: FR-71 (opening and showing a book) and the shelf of Milestone 6.

**Cause.** `build_window` returns the window and the `Rc<Workspace>`. The `activate` handler in `window::run` called `build_window(app, library);` and dropped the result. Every signal handler of the window (New book, the title entry, Back to the library, the recovery buttons, the close request, the deactivation) holds the workspace by a `Weak`, so once start-up ended the workspace was gone and each handler returned without doing anything. This was introduced in M6 wave 7, when the workspace stopped being owned by its own closures.

**Why nothing caught it.** Every smoke scenario builds the window with `build_window` and keeps the returned workspace, and the keyboard smoke drives keys on the shell actions of an open book, not the shelf buttons of a freshly started application. CI passed on the exact SHA of the merged code (`06c1326`) with this defect present.

**Fix.** `install_activation` (extracted from `run`) keeps the workspace in a cell that the `activate` closure owns. A new smoke scenario, `smoke/launch.rs`, installs that same production handler on a new application, activates it, and uses only the widgets of the window (found by widget name, never the workspace): it presses New book and Back to the library. It was written first and failed on the unfixed code (3 of 3 runs, `launch.rs:98`, "New book writes the book"), then passed after the fix (5 of 5 plain runs).

**Observed on the development host after the fix:** `cargo fmt --check`, strict clippy, `cargo test --workspace` with no optional feature (root 308, core 951) and with all features (root 319, core 955), the five Python contract tests, the keyboard smoke, the plain smoke against `tests/golden/smoke-en.txt`, and the Italian smoke with a locally generated `it_IT` locale all passed. The two golden files gained one line. CI on the exact SHA is not observed yet. Owner check 1 is still open: this fix lets the owner continue it, it does not complete it.

## M6 follow-up: text outside the sheet, floating first sheet, chapter naming (2026-12-24)

Found by the owner during owner check 1 (screenshot: text drawn at the left edge of the view, outside a sheet that sat in the middle of the desk). Requirement IDs: FR-17, FR-18, FR-20 to FR-22.

**Causes.** (1) Every paragraph tag in `format_tags.rs` set `left_margin(0)` and `right_margin(0)`. A `GtkTextTag` margin replaces the margin of the `GtkTextView` instead of adding to it, and the view margins are what centre the column in the sheet, so any tagged text jumped to the widget edge. Only the stanza tag now sets side margins, and `ManuscriptView::apply_column_margins` keeps them at view margin plus inset (`poetry_margins`). (2) `buffer_render/apply.rs::tag_ranges` (the incremental path) gave the first paragraph of the first chapter the `chapter-gap` tag that the full path (`chapter_tags`) reserves for chapters after the first, so the first sheet started about 290 px below the top of the view after the first edit. Both paths now agree.

**Naming.** New module `chapter_label.rs`: the page heading is "Chapter N" (untitled) or "Chapter N - Title"; the Book pane, the corner status, the margin pane and Go to chapter show "N - Title" or "Chapter N". The number is the place in the book, never stored. Catalog entries added (en, it). The Enter gesture (Return, Return, Return: paragraph, scene break, new chapter) was already in place and was checked by hand in the real window.

**Observed on the development host:** `cargo test --workspace` (311 + 951 + 3 + 1 passed), clippy with `-D warnings`, `cargo fmt --check`, the four Python contract tests, and the plain smoke (exit 0; the only diff against the golden file is the host's AT-SPI registry line). Smoke assertions on head labels and Book pane rows were changed to the new naming. The Italian smoke, the keyboard smoke and CI on the exact SHA were not run. The sheet position was checked by hand under Xvfb with a screenshot; no Wayland or real GNOME check.

## Design canon: BOOK pane, side cards and the add menu (2026-12-24)

Documentation only: no code, no tests. Requirement IDs: UX-14, OUT-08, DOC-04, KEY-01, NAT-07.

**Owner notes on the mockups.** (1) NEO's Chapters pane does not show chapter sections. (2) NEO adds parts and the special pages from a "+" that appears on hover between two rows and opens a menu of eleven kinds.

**Decisions (owner, 24 December 2026).**

- The BOOK pane lists editorial pages, parts and chapters only. Checked in NEO's source at the pinned revision (`app/nav.js`, `app/cards.js`): the Chapters pane has one row per chapter with its outline note, and the section cards ("the cards beside the page") sit at the top of the right-hand pane. The side cards of OUT-08 therefore move to the top of the MARGIN pane.
- The other page kinds are added from the "New chapter" row, which becomes an `AdwSplitButton`: the button adds a chapter, the arrow opens the other ten kinds in three groups, and the application chooses the place. NEO's hover "+" is not copied because the HIG says hover must not be the only way to reveal an action, and it has no keyboard or touch path. The owner approved the split button in the project thread.

**Changed.** `docs/canon/ui-design-bible.md` (6.1, 6.2, 6.3), `docs/SPECIFICATION.md` (UX-14, the Side cards glossary entry, the 0.5 changelog), `docs/references/gnome-hig.md` (hover rule, boxed-list conventions), `STATUS.yaml`.

**Evidence.** A set of 28 mockups was rendered from the bible's tokens and reviewed screen by screen; it is kept outside the repository. No Rust or Python check was run, because nothing they cover changed. `application.yml` is path-filtered and did not run for these files: not run, not green.

**Not implemented.** The build still has the plain "New chapter" row, no menu for the other kinds, and no Cards section in the MARGIN pane. The page kinds themselves (DOC-04) are not in the domain model yet.

**Also decided by the owner the same day.** The row menu gets a "Page Kind…" item that opens the grouped list of kinds; the right corner status drops the book total when the desk margin is too narrow for it; button and menu labels use header capitalisation ("New Chapter"). The build's labels are not changed here.

**Next step.** Implement the split button and its menu together with the DOC-04 page kinds, in the milestone where `docs/IMPLEMENTATION.md` schedules them; this checkpoint does not change the roadmap.

## Mockup set, gap map and parallel lanes in the 1.0 plan (2026-12-24)

Documentation and design files only: no code changed, so no Rust gate applies and the application workflow is not run for this change (not run is not green). Requirement IDs: UX-14, UX-16, DOC-04, OPT-01 (scheduling only); LP-spec D-11, D-12, FR-36 to FR-38.

**Owner request.** After approving the mockups, the split button and the three smaller points, the owner asked for the gaps between the build and the mockups to be verified, added to `lp-20261217-stesura-1-0-spec.md` and `lp-20261217-stesura-1-0-plan.md` in the remaining or new milestones, parallelised as far as possible, and for a directive to check the interface against the mockups.

**Gap check.** The interface code on main at `0c66aed` was read and compared with the 28 mockups. The application was not run and no screenshot of the build was taken, so this is a comparison of code with mockups, not of screens. One item (chapter note under the BOOK rows) rests on a search of `src/ui/book_pane.rs`, not on a full reading. The result is the gap map G-01 to G-28 in the plan, §6.

**Changes.**
- `design/mockups/`: the 28 mockups as PNG files at 1x (1440 × 900; two at 400 × 860), rendered on 2026-12-24, with `README.md` as the index (what each shows, requirements, milestone).
- LP-spec: owner decisions D-11 (mockups are the visual reference) and D-12 (BOOK pane decisions); FR-36 (shell hosts), FR-37 (label, row menu and corner status alignment), FR-38 (mockup check); §5.4 "Mockup conformance"; phase 6A in the roadmap and gates; §6.2 mockup scope and lanes; risks R-21 to R-23; §10 filled as a revision.
- LP-plan: Milestone 6A; the mockup gap map; "Parallel work" with lane rules and waves A to F; lanes, mockups and a mockup criterion in M7 to M16; `mockups`, `gaps` and `lanes` keys in the briefs; M12 now also waits for M6A; §8 entry.
- Design bible: §9.1 "Mockups".

**Not changed.** The first user-test bar and the spec non-goals. Page kinds with the split button, Find and Replace, page profiles, onboarding and the bookshelf stay in M13; goals, focus modes, MARGIN cards, loose cards and covers in M14. `docs/IMPLEMENTATION.md` is untouched. `AGENTS.md` section 1 gained the directive to check the interface against the mockups, at the owner's request.

**Known gaps.** No mockup exists for spelling, page views or the PDF preview. How the smoke run captures a screenshot under Xvfb is not designed yet; lane 6A-D owns it. The lanes are the intended split and each SP-plan must confirm file ownership.

**Next step.** After owner check 1 is recorded, wave A of the plan: lanes 6A-A and 6A-B, with the core lanes of M7, M9, M10 and M11.

## Application ID renamed to io.github.paolosantucci.Stesura (2026-12-24)

Owner decision of 24 December 2026, overriding the "preserve the application ID" rule of AGENTS.md section 3: the application and Flatpak ID is now `io.github.paolosantucci.Stesura` (it was `io.github.paolo_santucci.Stesura`). The new ID has no hyphen or underscore, so it is a valid D-Bus name.

**Changed.** The desktop entry, metainfo and Flatpak manifest files were renamed, and the ID was replaced in code, smokes, catalogs, workflows, container files, documents and tests, including the experiment manifests under `spikes/`. Archived plans, specs and assessments keep the old ID as history.

**Verified here (dev host, authored change then observed).** `tests/test_packaging.py` (58, 1 skipped), `test_flatpak.py` (11), `test_catalogs.py` (49) and `test_features.py` (9) pass; `desktop-file-validate` passes; `appstreamcli validate --no-net` passes with 1 info and 2 pedantic notes; `cargo fmt --check` passes.

**Not run.** Cargo build, tests and the GTK smokes, the Flatpak build and sandbox smoke (not possible on this host; they need CI on the exact commit). The development data directory and any installed development Flatpak under the old ID are not migrated: remove the old one by hand.

## Owner check 1 reported done (2026-12-24)

Documentation only: no code changed. Requirement IDs: FR-12 to FR-21, FR-30 (LP Milestone 6, MC-03).

**What the owner reported.** The owner ran owner check 1 (`docs/testing/owner-check-1.md`) with the development Flatpak built from the last commit on main, and stated that every row was run and that Orca works fine. This is the owner's verbal report in the session; nothing else was observed by the agent.

**Not recorded.** The per-row results, the OC-00 version fields (GNOME, IBus and engine, Orca, hardware), the exact commit SHA and Flatpak run URL, and the sign-off are still empty in `docs/testing/owner-check-1.md`; only the owner fills them. The last main commit at the time was `fe7f81e` (docs only; its Flatpak run on main was 51614099355, conclusion success), but which build the owner installed was not confirmed by SHA. No defect was reported.

**Changed.** LP Milestone 6 is marked completed (MC-03 ticked) on the strength of the owner's report; `STATUS.yaml` follows. UAT stays 0/6 until the owner writes the rows and the sign-off.

**Next step.** Milestone 6A, lanes 6A-A (hosts) and 6A-B (preferences) first.


## Milestone 6A mockup check, deviation fixes and gates (2026-12-24)

Requirement IDs: FR-38 (mockup check), FR-39, FR-40, NFR-03 to NFR-05 (LP Milestone 6A, TASK-25). Candidate: worktree `feature/m6a-shell-hosts` at `ef77959` plus the TASK-25 test files, committed right after this entry was written.

**Means of capture.** On 24 December 2026 none worked on the development host and all 13 rows were recorded as not made. On 25 December 2026 `tests/capture_mockups.py` made all 13 in the development container: the real debug binary (the fixture build for 21) on a synthetic seven-chapter book, under Xvfb at the mockup's size, driven by real key events, each screen read from the framebuffer. The rows below come from those captures, compared by eye with the mockups. This work includes the dark-style fix of PR #38, because manuscript text is unreadable in the dark style without it. The runs have no window manager and no Inter or Gelasio font, so fonts, accent colour, square popover corners and the window border are not judged. Real GNOME is not made (OQ-15, OQ-27).

| Mockup | Result | Detail |
|---|---|---|
| 01 | deviation fixed | panes open: Back to Library now comes before the BOOK toggle, the pane headings are small capitals, both panes take 260 px so the sheet is centred, and BOOK, MARGIN and the corner status follow the caret; chapters are named as in the mockup (owner decision of 25 December 2026); view tabs and MARGIN sections M7, drop cap and page kinds M13, "today" count M14 |
| 02 | deviation fixed | dimmed after typing: the status in the pane footers now dims with the panes; the rest as in 01 |
| 03 | deviation fixed | panes closed: header order as in 01; line height 1.75 and justified text fixed on 25 December 2026 (see the last checkpoint of that day) |
| 08 | deviation fixed | row menu: Move Up and Move Down now show their keys; groups and order match; Page Kind… M13, Export Chapter… M15, Move to Darlings M7 |
| 09 | deviation fixed | Go to: the popover opened below the window, off a full-size window's screen, and the letters typed went into the manuscript; it now opens under the header centre; rows have a number column and bold matched letters; it is narrower than the mockup; scene and note results M7 |
| 12 | CANON GAP | main menu: Format and Chapter sections stay in this menu, decision OQ-10 (assumed in the 6A spec, not yet confirmed by the owner); Keyboard Shortcuts and About Stesura absent, OQ-18 (assumed likewise); the page, focus, snapshot and export entries come with their milestones |
| 21 | CANON GAP | Features page, fixture build: one Optional Features group with the installed modules only, decision OQ-09 (assumed in the 6A spec, not yet confirmed by the owner); the full list M14 |
| 23 | CANON GAP | shortcuts window: grouped by the sections of the shortcut table, decision of the 6A spec under FR-35; the mockup groups by Moving Around, Chapters and Notes and shows a title |
| 24 | matches | toast with Undo and close at the bottom centre, seen after Delete Chapter; the Move to Darlings toast of the mockup comes in M7 |
| 25 | deviation fixed | save-error banner, from a real failed save: it now spans the window under the header, its menu button is a chevron and its labels use header capitalisation; the chevron still sits beside the strip of AdwBanner, not on it |
| 26 | not delivered yet | deleting a book from the shelf is M13; the alert the build has, Close Without Saving?, was captured instead: heading, text, Cancel and a destructive button, now with header capitalisation |
| 27 | deviation fixed | narrow, 400 x 860: the sheet now fills the window with 24 px of padding (bible 4.4); view tabs at the bottom M7; a long title that wraps comes close to the first line (open) |
| 28 | deviation fixed | narrow with BOOK overlay, 400 x 860: the overlay is now 260 px wide with the heading in small capitals; parts, notes and the split button M13 |

**Tests.** `MockupCheckTests` and `CaptureDimensionTests` in `tests/test_documentation.py` were written first. Observed red: `import mockup_capture` failed (module absent), then with the module present only `test_the_recorded_checkpoint_holds` failed ("6A mockup check heading missing"); this checkpoint turns it green. The fixture cases (12 rows, a row with two results, "matches" with no means, "not delivered yet" with no phase, "CANON GAP" with no decision) each fail naming the mockup number.

**Golden diffs against main (reviewed by hand).** `smoke-en.txt` gains, after the Launch line, `Shell hosts: views, MARGIN sections and menus register by id and order, and nothing shows while empty` and, before the last line, `Preferences: absent with no optional module`. `smoke-en-fixture.txt` gains the same Shell hosts line and `Preferences: the Features page switches the fixture module and keeps unknown ids`. Nothing else changed. The English run printed the Launch and Shell hosts lines in that order and then died, so the full golden diff was not observed locally.

**Measurements (stderr, recorded not gated, OQ-23).** NFR-04: window build p95 21.8 ms bare, 58.5 ms with 20 entries, difference 36.7 ms over 30 builds (debug build, Xvfb, this host). NFR-05: toggle to actions p95 30.3 ms over 30 flips (fixture smoke stderr, debug build, Xvfb, this host). NFR-03 complexity: unmeasured, no tool exists (OQ-26).

**Local gates (CARGO_TARGET_DIR shared with the main checkout).**
- `cargo test --locked -p stesura-core`, `--workspace --no-default-features`, `--workspace --all-features`: exit 0 each.
- `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check`: exit 0.
- Keyboard smoke (`tests/keyboard_smoke.py --binary <shared target>/debug/stesura`): "all shell actions respond" (20.8 s). Without `--binary` it looks in the worktree's own `target/`, which does not exist here.
- `python3 -I` of `test_catalogs` (49), `test_packaging` (58, 1 skipped), `test_flatpak` (11), `test_features` (9), `test_shell_hosts` (20), `test_documentation`: all OK.
- English smoke: exit 0 and stdout equal to `tests/golden/smoke-en.txt` (after removing the `SpiRegistry daemon` line the accessibility bus prints), run on this host as `env -u WAYLAND_DISPLAY GDK_BACKEND=x11 GSK_RENDERER=cairo xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke`. Fixture smoke (`--features fixture`): exit 0 and stdout equal to `tests/golden/smoke-en-fixture.txt`. The host exports a Wayland socket that GTK prefers, which made the first local runs fail at layout waits (`continuous_editor.rs:145`, `smoke/hosts/row_menu.rs:213`); those failures came from the display setup, not from the code, and the TASK-25 run above was made without this environment. The main-branch baseline passes the same command. Observed by the orchestrator after the wave 8 follow-up commit, not by the TASK-25 agent.
- Italian smoke: not run in the TASK-25 pass. CI on `bcda38c` then failed in it (the corner scenario at 100 % on a small screen, fixed in `6dd9064`; then the Rename popover closing when its error text appeared, fixed by reserving room for the error label). Reproduced and fixed here by building the locale without root (`localedef -i it_IT -f UTF-8 <dir>` with `LOCPATH=<dir>`, `msgfmt` into `target/share/locale`): `LANGUAGE=it LANG=it_IT.UTF-8 ... --smoke --expect-locale it` exits 0. CI on `4221f48` then passed the Italian smoke and failed the fixture keyboard smoke ("controls without an accessible name: GtkButton"): the two test-only buttons of the fixture module (its view and its MARGIN section) had no accessible name. Fixed with tooltips, reproduced and checked here with `tests/keyboard_smoke.py --features fixture --binary <target>/debug/stesura` (the plain build's keyboard smoke also passes). CI on the next commit decides.
- English-only check: no automated gate beyond the above; not run separately.

**Not observed.** No candidate-SHA CI result exists; the Flatpak workflow runs in CI only, on the exact SHA, with the owner's authorization (it cannot be built on this host). Owner check 2 and real GNOME are not made.

**Next step.** Push with the owner's authorization and read CI on the exact SHA; write the capture driver (book window states, Xvfb `-fbdir` grab, PNG conversion) in a task of its own, then record the 13 rows from real captures.

## Container checkpoint: cloud sessions (2026-12-25)

Requirement IDs: CI-01, NFR-06 (development environment only; no product code changed).

Changes: `CONTAINER.md` gains the section "Cloud" with the setup block for a Claude Code cloud session, and `AGENTS.md` section 5 tells a cloud session to run it before the first build, test or check.

Evidence, on a 4-CPU, 15 GB cloud VM with image `sha256:d26093bd60b5` (built from 85be16e) and synthetic data only:
- `stesura-smoke-test --full` on db8e359: 74 passed, 4 warnings, 0 failed, 4 min 58 s with no `target/`.
- The block of `CONTAINER.md`, extracted from the file and run on a new home volume at d8241e1 plus these documents: exit 0, bootstrap included, in 2 s; run a second time: exit 0. The full smoke test then gave the same counts in 2 min 26 s with `target/` present.
- The four warnings are the missing GitHub login, display, GPU render node and session D-Bus.

Not observed: Docker was already running and the image already present, so `service docker start` and `docker pull` in the block were not exercised. The container workflow does not run for documentation changes.

Next step: a new cloud thread runs the block by itself.

## Page style fix: ink, body font and zoom of the manuscript text (2026-12-25)

Requirement IDs: UX-05, EDT-06, FR-20 (bible 4.1, 4.3). Owner approval: given in the project chat, 2026-12-25.

**Defect.** In the dark style the manuscript text was drawn white on the cream sheet. `page_theme.rs` set the ink, the body font and the zoomed size on the `text` child node of the text view, and GTK draws the text with the style of the view's own CSS node. The rules matched and changed nothing: the text kept the interface colour, font and size, in every style and at every zoom.

**Changes.**
- `src/ui/page_theme.rs`: the rules select `textview.page-surface`. The body size is the token's 17 px, written as 12.75 pt so that it still follows the system text scale, times the zoom.
- `src/ui/chapter_heads.rs`: the heads inherit the zoomed body font, so they no longer apply the zoom themselves.
- `src/ui/book_editor.rs`: the heads stay parked until the view has a width. Before, the first frame of a book drew the head one letter to a line at the left of the desk, and with the larger font a few of its pixels stayed there.
- `src/ui/smoke/alignment/page_text.rs`: new scenario on the view's resolved colour (light and dark), font family and size, the head size at 100 % and 150 %, and the unplaced head.

**Evidence.** Cloud container, synthetic data. Red first: `ForceLight: the text is drawn in page.ink`, `#000006` against `#1c1c1c`; then `no head is placed before the view has a column`. Green after the changes: English smoke, `cargo test --locked --workspace`, Clippy with default and with all features, rustfmt. Screen captures of the real binary at 1440 x 900 (Xvfb `-fbdir`, converted to PNG), dark and light: the text is dark on the sheet, in a serif face, and grows with the zoom.

**Mockups.** 01 and 03 not compared here: the 6A comparison is made in its own task. This change only makes the text colour, face and size follow their tokens.

**Gaps.** Gelasio is not bundled (bible 10, open point 1), so the fallback serif is what shows. The 1.75 line height and the justification of `type.body` are not rendered yet. The chapter gap still keeps its 100 % size at other zooms (smoke finding 3). Not checked on real GNOME, nor in high contrast.

## Milestone 6A mockups captured and compared (2026-12-25)

Requirement IDs: FR-38, MC-03 (LP Milestone 6A), UX-17, FR-54, FR-55. The 13 results are in the table of "Milestone 6A mockup check, deviation fixes and gates" above.

**Two defects found by the captures.** Go to (Ctrl+L) opened below the window; with a window that fills the screen it was invisible and the typed letters went into the manuscript. BOOK, MARGIN and the corner status kept showing the old chapter after a caret move without an edit. `src/ui/smoke/alignment/navigation.rs` covers both; it failed on each before its fix and passes after.

**Other changes.** Header order (Back to Library, then BOOK; F6 into the header therefore lands on Back to Library), pane headings, pane width 260 px, footers that dim, MARGIN footer aligned to the end, key hints in the row menu, the save banner across the window, header capitalisation of the banner and close-alert labels (Italian text unchanged), and the narrow sheet that fills the window.

**Chapter naming (owner decision, 25 December 2026: follow the mockups).** The page shows the number in words in small spaced capitals above the title; BOOK and Go to have a number column; MARGIN reads "Margin · Chapter 3" in capitals; the corner reads "Ch. 3 · 42 %", the share of the chapter before the caret, and the narrow subtitle leaves the percentage out as mockup 27 does. This replaces "Chapter 3 - Title" of PR #29 on screen. Numbers are words up to 99 in English and Italian and figures from 100. An untitled chapter shows only its number on the page and "Untitled chapter" in the lists. TIT-04 ("Capitolo N – Titolo") is unchanged in the specification: exports and the table of contents, which do not exist yet, still follow it. A jump to a chapter now shows the top of its sheet; the smoke check failed before that change and passes after.

**Open differences, not fixed here.**
- Body text: line height 1.75 and justification (bible 4.3) are not applied.
- A title that wraps grows towards the first line, because the space above the text is reserved for the number and one title line.
- Go to: width and result kind.
- Corner status: the figures are not bold.

**Verified here (development container, debug build).** `cargo test --locked --workspace`: 368, 951, 3 and 1 passed, 0 failed; 370 root tests after the chapter naming. Clippy with `-D warnings` and `cargo fmt --check`. English, fixture and Italian smokes exit 0, the first two equal to their golden files apart from the accessibility bus line. Keyboard smokes, plain and fixture: all shell actions respond. The Python contract tests and the new `tests/test_capture_mockups.py`.

**Not run.** The release-profile smoke and the Android build (CI decides), the Flatpak workflow, real GNOME, Orca.

**Next step.** Merge PR #38, then this work; then line height and justification; then Milestone 7.

## Line height and justified text on the manuscript page (2026-12-25)

Requirement IDs: FR-23, FR-18, FR-38 (bible 4.3 `type.body.line-height`, `type.body.align`). Owner approval: given in the project chat, 2026-12-25. Builds on PR #38 and PR #39, neither merged when this was written.

**Changes.**
- `src/ui/page_theme.rs`: `BODY_LINE_HEIGHT` (1.75) and `line-height: 1.75em` on the text view. In em the pitch is 1.75 times the body size whatever the font's own line gap, and it follows the zoom and the system text scale. The chapter heads are labels inside the view and would inherit it as a fixed length, so they go back to `normal`.
- `src/ui/manuscript_view.rs`: the view justifies its text. The last line of a paragraph keeps its natural width.
- `src/ui/format_tags.rs`: a stanza line is left-aligned. The bible does not say it; it is an implementation choice, because a justified verse line would lose its own length.
- `src/ui/manuscript_view.rs`, `chapter_extents`: sheets are measured from the line boxes and no longer from the glyphs. With the taller lines the old measure left a 10 px strip of desk between two sheets.

**Evidence.** Development container, debug build, synthetic data. Red first: `buffer line 1: 3 line steps take 59 px, expected 29.75 px each`. The new checks in `smoke/alignment/page_text.rs` read the laid out text at 100 % and 150 %: line pitch of prose and verse, a wrapped prose line that reaches the right edge, a wrapped verse line that does not. `smoke/continuous_editor.rs` now also fails when the desk shows between two sheets at 100 %. The verse check and the sheet check were each seen failing with their change taken out. Green after: workspace tests (371, 951, 3 and 1 passed), Clippy with `-D warnings`, rustfmt, the English, fixture and Italian smokes (the first two equal to their golden files apart from the accessibility bus line), both keyboard smokes, and the Python contract tests.

**Mockups.** 01, 03 and 27 captured again with `tests/capture_mockups.py` and compared by eye. The line pitch and the justified column now match 01 and 03; 27 matches in line height and justification. The other results of the 6A table are unchanged. The mockups break one word with a hyphen: the editor does not hyphenate (`CANON GAP` OQ-M6-09), so some lines have wider word gaps, most of all in a narrow window. The other mockups were not captured again.

**Open.**
- At a zoom other than 100 % the chapter gap and the first-line indent keep their 100 % size (smoke finding 3). At 160 % the last line of a chapter was seen on the sheet of the next one. It was so before this change. Fixed the same day, see the next checkpoint.
- Gelasio is not bundled, so the fallback serif is what shows.
- The choice to turn justification off (`type.body.align`) has no setting yet.

**Not run.** Release-profile smoke and Android build (CI decides), the Flatpak workflow, real GNOME, Orca, high contrast.

**Next step.** See the next checkpoint.

## Zoomed chapter space and the desk between sheets (2026-12-25)

Requirement IDs: FR-18, FR-22, FR-27 (bible 4.4). Owner request in the project chat, 2026-12-25: fix the space between chapters at other zooms, and show a gap between one page and the next as NEO does. "Page" is read as the sheet of a chapter; splitting a chapter into pages stays with the page views (Milestone 10).

**Changes.**
- New token `page.gap`, 44 px × zoom, in the bible and in `page_theme.rs`. The size was measured on the owner's picture of NEO: 88 px at twice the size, next to a 34 px indent for 2 em. The 28 px of the page views is a different token and is unchanged. The FR-18 rule that two sheets meet is replaced by this one.
- `format_tags.rs`, `apply_metrics`: the first-line indent, the scene-break space and the chapter space are set again on every zoom change. This closes smoke finding 3.
- Defect found on the way: an empty chapter at the end of the book was drawn over the chapter before it, title on top of the text, because GTK cannot tag the empty last line of a buffer. `ManuscriptView::sync_trailing_gap` now hangs the space below the paragraph before it, with the new tag `trailing-gap`.

**Evidence.** Development container, debug build, synthetic data. `smoke/continuous_editor.rs` checks the desk between every two sheets at 50 %, 100 % and 150 %, and with the last chapter emptied and written again at 100 % and 150 %; `smoke/alignment/page_text.rs` checks the indent at 100 % and 150 %. Both were seen failing with their change taken out. The accessibility scenario now runs at 50 % so that its three sheets fit the window. Green: workspace tests, Clippy with `-D warnings`, rustfmt, the English, fixture and Italian smokes, both keyboard smokes, the Python contract tests.

**Mockups.** 03 and 27 captured again: a jump to a chapter now shows desk above its sheet, as mockup 03 draws it. Also captured and looked at: 160 % and 50 % zoom, and an empty last chapter. No mockup shows two sheets, so the gap itself was compared with the owner's picture of NEO only.

**Desk above the first sheet (owner request, same day).** New token `page.desk-top`, 28 px × zoom, the desk that mockups 01 and 03 draw above a sheet. It is part of the top margin of the view, and a jump to a chapter uses it too. The jump now computes its scroll from the sheet: before, only about 17 px of the 28 were shown, and they did not scale with the zoom. The check in `smoke/continuous_editor.rs` failed first (`0.3 px of desk above the first sheet, expected 28`) and passes at 50 %, 100 % and 150 %; `smoke/alignment/navigation.rs` checks the desk above a sheet after a jump. The top of the book and mockup 03 were captured and looked at.

**Open.** Gelasio, the justification setting and hyphenation are as in the checkpoint above.

**Not run.** Release-profile smoke and Android build (CI decides), the Flatpak workflow, real GNOME, Orca, high contrast.

**Next step.** Merge PR #38, PR #39, then PR #40; then Milestone 7.

## Faster pull request validation (2026-12-25)

Requirement IDs: CI-01. Owner request, 2026-12-25: every week, make the actions faster and avoid duplicate runs, above all for pull requests.

**Changes.**
- `application.yml`: the single `checks` job is split into `lint`, `tests`, `tests-all-features`, `smoke`, `smoke-fixture` and `release`, which run in parallel. `checks` stays the required check: it always runs and passes only when all of them passed, or when `changes` found nothing for the application to check.
- Compiled dependencies are cached per job (`actions/cache`), and Cargo uses every core of the runner instead of two.
- Two repeated test runs are gone. "Core with fixture" is part of the workspace run with all features. "Workspace tests, no optional feature" is the two counted runs, because every feature is off by default (`tests/test_features.py`). The core crate with `fixture` is no longer compiled on its own.
- `flatpak.yml` runs only when something that goes into the bundle changed, and the manifest no longer limits Cargo to two jobs.
- `container.yml` no longer deletes preinstalled software to make space: 104 GB were free after the removal, for a 6.5 GB image, and it took 37 s to 141 s.
- `native-pagination-spike.yml`: a new push cancels the older run.

**Evidence.** Before: the ten successful pull request runs of 2026-12-25 that ran the checks took 568 s to 825 s, median 669 s. After, commit 57a4491, five jobs and an empty cache: application 301 s, all jobs green ([run](https://github.com/paolo-santucci/stesura/actions/runs/51831036358)); Flatpak 269 s, green ([run](https://github.com/paolo-santucci/stesura/actions/runs/51831036461)). `tests` was the longest job (247 s), so the run with all features then moved to a job of its own. Its first run, on 49998b7, failed because that job lacked Pandoc, which the core tests require in CI; `checks` turned red with it, as intended. The job now installs Pandoc and a contract test, seen failing first, requires it. The times of a green run with a filled cache are in PR #44. The contract tests in `tests/test_packaging.py` failed on the new layout first and now reject a job missing from `checks`, a job that may fail, and a `checks` that may be skipped.

**Not done.** `main` still runs the checks after a merge, even when the pull request tested the same tree: the exact commit keeps its own evidence, and that run fills the cache that pull requests read.

**Next step.** The weekly pass measures the last seven days again.

## Container correction: starting Docker in a cloud session (2026-12-25)

Requirement IDs: CI-01, NFR-06 (documentation only). The "Cloud" block of `CONTAINER.md` started Docker with `service docker start`, which fails on the cloud VM (`ulimit: error setting limit (Operation not permitted)`); that path was recorded as not observed in the earlier container checkpoint. The block now starts `dockerd` directly and waits for it for up to 60 s. Evidence: the block, extracted from the file, was run on a resumed VM with Docker stopped: exit 0 in 15 s, bootstrap included, container running as `dev`. `docker pull` in the block is still not exercised.

## Sheets as tall as the window, and a scene break that shows (2026-12-25)

Requirement IDs: FR-16, FR-18, FR-24 (bible 4.3 `type.scene-break`, 4.4 `page.min-height`). Owner request in the project chat, 2026-12-25, after trying main on GNOME: a page takes the whole height of the window but for a strip of desk like the one at the top, and the scene break, which did not show, becomes three asterisks on one line as in NEO.

**Changes.**
- Defect: a scene break made while writing showed nothing. `buffer_render/apply.rs` wrote the U+FFFC of the projection as plain text, with no child anchor and no widget; only opening the book again made the mark appear. Undo, Redo and structural edits had the same path, and so had placeholders and kept blocks. All writes now go through `insert_pieces`, shared with `fill`.
- The mark is `* * *` instead of `⁂`, which some fonts do not have.
- New token `page.min-height` and new module `src/ui/sheet_fill.rs`: the blank paper of a short chapter is space below its last paragraph, one tag per short chapter (`sheet-fill-N`); the last chapter uses the bottom margin of the view, which now also shows `page.desk-top` of desk below the last sheet. It replaces `sync_trailing_gap` and the tag `trailing-gap`. A long chapter is recognised without laying out a line of it.
- New module `src/ui/selection_rows.rs`: GTK paints a selection over the whole height of a line, spacing included, so a word selected on the first or last line of a chapter drew a bar across the chapter head, the desk and the blank paper. The first half of this was there before. The view now paints the selection itself, line by line.

**Evidence.** Development container, debug build, synthetic data. Red first: `the break shows its mark, left: []`. `smoke/continuous_editor.rs` now checks the mark after the Enter gesture, Undo and Redo; the least height of every sheet and the desk below the last one at 50 %, 100 % and 150 %, with an empty last chapter too; and the height of a selection row. The sheet and selection checks were written with their change and were not seen failing; the selection bar was seen in a capture before the fix. The accessibility scenario goes from chapter to chapter, because three sheets no longer fit one window. A book of 90 chapters and 158,580 words was opened, and the process was idle five seconds later. Green: workspace tests (378, 951, 3 and 1 passed), Clippy with `-D warnings`, rustfmt, the English, fixture and Italian smokes (the first two equal to their golden files apart from the accessibility bus line), both keyboard smokes, the Python contract tests.

**Mockups.** 01, 03 and 27 captured again with `tests/capture_mockups.py` and compared by eye. The page is unchanged but for the scene break, which is now `* * *` where the mockups draw `⁂`: an owner decision, recorded in the bible, and the mockups are left as they are. No mockup shows a short chapter; a book of three short chapters was captured at its top, after a live scene break and with text selected, and looked at. The other mockups were not captured again.

**Open.** In a line that mixes left-to-right and right-to-left text the selection is painted as one block, not in pieces. Gelasio, the justification setting and hyphenation are as in the earlier checkpoints.

**Not run.** Release-profile smoke and Android build (CI decides), the Flatpak workflow, real GNOME, Orca, high contrast.

**Next step.** Milestone 7.

## Milestone 7 mockup check, notes, placeholders and Darlings (2026-12-25)

Requirement IDs: FR-22, FR-23, FR-30, FR-38; NOT-01, NOT-02, NOT-04, NOT-05, BEN-05, BEN-07, UX-14, UX-17; gaps G-09, G-10, G-11. Owner request in the project chat, 2026-12-25: start Milestone 7. The branch contains PR #42, which merges first.

**Core (lanes 7-A to 7-C).**
- Notes, placeholders and Darlings are edits of `EditingSession`: they share the 50 steps of the book's Undo, and are saved by the journaled document write.
- A placeholder is one atom of the text, so it moves with its paragraph. Cut and paste inside the book carries it as a `Passage` with its identity; the plain text on the clipboard and the reading text of the book do not contain it.
- A deleted chapter that has text becomes a Darling. Restore finds the place by chapter and nearby words, after changes and after a restart, and asks when it cannot.
- **Addition to ADR-15, not yet approved by the owner:** optional header keys `role` (note), `kind`, `cut` and `[origin] title` (Darling). They are in `docs/FILE-FORMAT.md`; files without them read as before.

**Interface (lanes 7-D to 7-F).**
- Views Notes (Ctrl+2) and Darlings (Ctrl+3), so the switcher and the bottom bar of the narrow window now show. The short note of a chapter is under its BOOK row.
- Shift+Ctrl+X inserts a placeholder or opens the one beside the caret; Ctrl+J and Shift+Ctrl+J walk them; Resolve offers Undo. A flag in the BOOK row says that a chapter has open ones.
- Shift+Ctrl+D, the context menu of the text and a drop on the MARGIN pane move the selection to the Darlings; the row menu has Move to Darlings.
- MARGIN sections Placeholders, Darlings from this chapter and the link to the notes page. Go to (Ctrl+L) also finds notes and placeholders.
- Undo and Redo run from any view and show the view of the change.

**Evidence.** Development container, debug build, synthetic data. Core: 986, 3 and 1 passed; the fault tests stop a note, placeholder, cut, restore, chapter deletion and chapter return at every journal step. Application: 391 passed. New scenarios in `src/ui/smoke/author_tools.rs`; `tests/keyboard_smoke.py` drives every new action by keys. Green in the English and fixture builds: application smoke, keyboard smoke, Clippy with `-D warnings`, Python contract tests. The interface scenarios were written after their code and were not seen failing for it. NFR-04 (recorded, not gated): window build p95 55.2 ms bare, 114.6 ms with 20 entries; the figure of 6A, 21.8 ms, comes from another host.

**Means of capture.** `tests/capture_mockups.py` on Xvfb, 1440 x 900, dark scheme, debug build, compared by eye. The container has neither the fonts nor the blue accent of the mockups, and Xvfb has no compositor, so popovers have no arrow, shadow or round corners there.

| Mockup | Result | Detail |
|---|---|---|
| 01 | deviation fixed | chapter notes under the BOOK rows, Placeholders, Darlings from this chapter and the notes link; section headings now in capitals and notes aligned with the titles. Cards belong to M14, the Outline view to M8 |
| 08 | matches | Xvfb capture: Move to Darlings is the last group of the row menu; Page Kind… comes in M13 and Export Chapter… in M15 |
| 11 | CANON GAP | popover with text, hint and Resolve; its text had the line height of the page, fixed. Decisions assumed: the mark shows the reminder and not words of the text, and resolved placeholders leave the list |
| 14 | CANON GAP | notes page on the sheet with its heading; the padding of the sheet was missing, fixed. Decisions assumed: notes are plain prose without headings and lists, and a button leads to the notes of the book |
| 17 | deviation fixed | origin, day and Restore for each Darling; Restore had the accent of the dark scheme, hard to read on paper, and now has the light one. A deleted chapter shows its chapter and title, without the words Deleted scene |

02, 03, 09, 12, 23, 24, 25, 27 and 28 were captured again because the header and the panes changed, and looked at: no new deviation seen.

**Open.**
- Dragging text inside the page drops the placeholders in it, because GTK drops plain text; cut and paste keeps them. Undo brings them back.
- The five assumed decisions above and in the design bible, and the header keys, wait for the owner.
- No export exists yet, so "never exported" is proved on the reading text only (MC-01).

**Defect found by CI.** The Italian heading "Darlings di questo capitolo" made the MARGIN pane wider than its 260 px, and the Italian smoke timed out waiting for the default width. Pane headings and the notes link now wrap, and add rows can shrink. Reproduced and then seen passing in the container, with a locale built by `localedef` under `/tmp`.

**Not run.** Release-profile smoke, Android build and Flatpak (CI decides), real GNOME, Orca, high contrast, a real pointer drag.

**Next step.** Merge PR #42, then this work; then Milestone 8.

## The third Enter after a pause, and a chapter head that takes a click (2026-12-25)

Requirement IDs: DOC-02, FR-16 (parent), BEN-03, TIT-02, BEN-04. Owner report in the project chat, 2026-12-25, after trying main with PR #42 and PR #43: the scene break appears, but the third Enter makes no chapter. The owner also asked where a chapter title is entered.

**Changes.**
- Defect: `enter_gesture.rs` forgot its count one second after a press (OQ-M6-08, an assumption of the M6 spec that the owner never confirmed). A writer who looked at the scene break before pressing Enter again got a plain paragraph. Time no longer counts, so the clock is gone from the gesture and its controller. Another key, a click, an edit from another source and an input method still restart the count.
- Defect found on the way: with the page scrolled past the head of the chapter, F2 opened a popover that GTK closed at once, because it pointed outside the page, and the title was typed into the text. It now points at the edge of the page.
- The page had no visible way to a chapter title (TIT-02): only F2, the main menu and the row menu of the BOOK pane. A click on the chapter head now opens the same popover under the head. This is a commit of its own, because the owner has not chosen it yet.

**Evidence.** Development container, debug build, synthetic data, real X11 keys and clicks under Xvfb. Red first: with 1.5 s between the presses the old build left one chapter with empty paragraphs; `tests/keyboard_smoke.py` failed on it with `0 new chapter files, wanted 1` and passes now, with 1.2 s between the presses. The cause of the owner's case is inferred from the same symptom; it was not observed on their computer. The scenario of the head in `smoke/alignment/rename.rs` was written after its code and was not seen failing; a real click was also driven once and its captures looked at. Green: workspace tests (389, 986, 3 and 1 passed), Clippy with `-D warnings`, rustfmt, the English application and keyboard smokes, the Python contract tests.

The first CI run of PR #45 failed in the keyboard smoke (`Escape leaves the title`): the new step had left a chapter more in the book of the following steps, whose popovers could then point out of sight (inferred: the CI failure was not reproduced locally). The step now uses a book of its own, and the F2 defect has a scenario in `smoke/alignment/rename.rs`, seen failing first.

**Mockups.** Not captured again: the page at rest draws the same head. No mockup shows the popover on the page (`CANON GAP` in the bible).

**Open.**
- Three Enters in the middle of a paragraph make empty paragraphs, as the M6 spec says (the second Enter needs an empty paragraph); Split Chapter is the command for that.
- A placeholder inserted in a new, empty chapter after another one loses its popover at once. Same cause; corrected in the Milestone 7 follow-up, not here.

**Not run.** Italian and fixture smokes, release-profile smoke, Flatpak (CI decides), real GNOME, Orca, a touch screen.

**Next step.** The owner's opinion on the chapter head; then Milestone 8.

## Notes link removed from the MARGIN pane (2026-12-26)

Requirement IDs: UX-14, OUT-08; gaps G-09, G-26. The owner asked in the project chat what the link was for, since it showed nothing of the notes and the view switcher already opens them, and accepted the proposal to remove it and to bring NEO's cards beside the page with Milestone 8.

**Changes.**
- The MARGIN pane has only the sections Placeholders and Darlings from this chapter. The notes open from the view switcher or Ctrl+2.
- UX-14, the glossary, the design bible 6.3 and the mockup index say so. The image of mockup 01 is unchanged and still draws the link.
- The section cards of MARGIN (G-26) move from M14 to M8 as lane 8-D. Milestone 8 is not started.

**Mockups.** 01 captured again with `tests/capture_mockups.py` (Xvfb, 1440 x 900, debug build) and compared by eye: the link is absent, by the owner's decision; no other new deviation seen. The other mockups were not captured again.

## Placeholder popover in a new empty chapter (2026-12-26)

Requirement IDs: NOT-02, BEN-05. Defect: after Shift+Ctrl+N, Shift+Ctrl+X opened the popover and it closed at once, so the words typed next went to the page.

**Cause.** The page scrolls to the mark over several frames, and the blank paper of the new chapter is measured one frame later. When the popover opened, its mark was still 741 px below a window of 704 px, and GTK closes a popover that points outside its parent.

**Fix.** The popover points at the nearest visible edge while its mark is out of sight, and follows the mark while the page scrolls (`src/ui/placeholder_tools.rs`).

**Evidence.** Development container, debug build. Red first, twice: the new step of `tests/keyboard_smoke.py` failed with no `focus editor` after Escape. Green afterwards, in the plain and fixture builds. For this and the removal of the notes link: 391 application tests, both application smokes (equal to their golden files apart from the accessibility bus line), Clippy with `-D warnings`, rustfmt and the Python contract tests.

**Not run.** Italian smoke, release-profile smoke and Flatpak (CI decides), real GNOME, Orca.

**Next step.** Milestone 8, when the owner asks for it.

## New Placeholder row removed from the MARGIN pane (2026-12-26)

Requirement IDs: NOT-02, UX-14, OUT-08; gap G-26. The owner noted that NEO has no such button and wants the bottom of the pane to add a card to the chapter instead.

**Changes.**
- The row at the bottom of MARGIN is gone. Shift+Ctrl+X and New Placeholder in the context menu of the text stay.
- A chapter with no placeholders shows one dim line with the shortcut under the Placeholders heading, as NEO does. The owner has not commented on this line; it is the label `hint` of `src/ui/placeholder_tools.rs` and can go on its own.
- The button that adds a card to the current chapter is in the plan as part of lane 8-D. The owner then approved the names: Sections (Sezioni), New Section (Nuova sezione), Sketch (Traccia) and the prompt "What happens in this section?" ("Che cosa succede in questa sezione?"); they are in the design bible 6.3. The names of the chapter's own note and of the Cards view are open.

**Evidence.** Development container, debug build. The new check of the hint in `src/ui/smoke/author_tools.rs` failed on a first version that used the placeholder widget of the list, which `remove_all` takes away. Green afterwards: 391 application tests, the application and keyboard smokes in the plain and fixture builds, Clippy with `-D warnings`, rustfmt, the Python contract tests.

**Mockups.** 01 captured again (Xvfb, 1440 x 900) and compared by eye: the link and the row are absent by the owner's decisions; no other new deviation. A chapter without placeholders was captured and looked at too; no mockup shows it.

**Not run.** Italian and release smokes and Flatpak (CI decides), real GNOME, Orca.

## Milestone 10, lanes 10-A and 10-B first step: page layout and page host (2026-12-26)

Requirement IDs: PAG-01, PAG-02 (in part), FR-05, FR-27 (in part). No user-visible change.

**Changes.**
- 10-A, merged with PR #47: `stesura_core::layout` places measured lines on pages, in full or again after an edit from the first line that changed. It is the packing and the incremental reflow of the spike, and nothing else of it.
- The window can show the text in more than one layout. `PageSurface` is what the commands ask of the widget that shows the text, `PageArea` holds the widget on screen, and the page host (`hosts/page_host.rs`, slot `page`) lets a module add layouts. `win.page-layout` exists only while a module offers one, so the application is as before.
- Undo, Redo, Ctrl+PageUp/Down, the third Enter, zoom, Go to, the rename and placeholder popovers and the caret memory now reach the text through these, not through the continuous view. A scroll position is put back only in the layout it was taken in.

**Evidence.** Development container, debug build, synthetic data. Workspace tests (389, 998, 3 and 1 passed), Clippy with `-D warnings`, rustfmt, the plain and fixture application smokes equal to their golden files, the plain and fixture keyboard smokes, the Python contract tests. The new scenario `smoke/hosts/pages.rs` was written after its code and was not seen failing.

**Mockups.** Not captured again: no screen changes. No mockup shows page views.

**Next step.** The paginated widget and its module (10-B to 10-D).

## Milestone 8, lane 8-A: the outline in the core (2026-12-26)

Requirement IDs: OUT-01 to OUT-05, OUT-08, UX-04; FR-24, FR-25, FR-05; gaps G-12, G-13. The owner asked for Milestones 8 to 11 to be implemented in parallel, and settled the names of the views (specification section 6, design bible 6.3).

**Changes.**
- `manuscript/outline.rs`: the outline is read from the manuscript, never stored: for each chapter and section its words, first words, sketch and place. A chapter without breaks lists no section, unless the author made one of it.
- `editing_session/outline.rs`: write a sketch, dismiss it, add a section, move a section within or between chapters, make a section a chapter and a chapter a section. Each is one step of the one history. The two conversions change the chapter list and are composites, reverted whole when a step fails.
- The sketches of sections are part of the state the history holds, with notes and Darlings (`ItemLists`). A save that gives a repeated section a new identifier copies its sketch; the copy is now folded into the live state and the history, because the next save would have removed it.
- File format: `sections/<uuid>.md` may hold `dismissed = true`, and an empty body. The version stays 2: an older build counts the key as unknown and keeps it.

**Decisions assumed** (reversible, for the owner to confirm): the title of a chapter that becomes a section goes to the first line of its sketch, because a section has no title in the format; a section that becomes a chapter takes along the sections after it; dismissing a sketch is an Undo step.

**Evidence.** Development container, debug build, synthetic data: 1003, 3 and 1 core tests passed. The tests were written with their code and were not seen failing for it, except one that failed for an error of its own.

**Open.** Nothing of this is reachable from the interface yet; lanes 8-B to 8-D follow.

## Milestone 8 mockup check and the Outline, lane 8-B (2026-12-26)

Requirement IDs: OUT-01 to OUT-05, TIT-02, UX-14, KEY-06; FR-24, FR-30, FR-38; MC-01 and MC-02 for the list, MC-04; gap G-12.

**Changes.**
- New view Structure (Struttura), Ctrl+3, between Notes and Darlings; Darlings is now Ctrl+4. It shows the Outline (Scaletta): titles and sketches written in place, words, first words of the text where a sketch is empty.
- Keys on the line with the focus, one table for the view and the shortcuts window (`src/ui/structure_keys.rs`): Enter new chapter, Alt+Enter new section, Tab makes a chapter a section or adds a section, Shift+Tab makes a section a chapter, Shift+Ctrl+Up and Down move, Ctrl+Enter goes to the text. The context menu of a line has the same commands. A second Enter on an untouched chapter makes none; a conversion that is not possible is told by a toast.
- `src/ui/structure_edit.rs` plans each command against the outline without GTK; the Corkboard will use the same commands.
- Undo and Redo stay in the view when the view shows the change, and otherwise go where they went before. A title that is still being typed is written before Undo, before a command and before the book closes.

**Decisions assumed** (reversible): the design bible 6.5.1 records two gaps, sections without a title and Alt+Enter. Focusing a line moves the caret of the manuscript to it, so the panes and the chapter commands act on that line.

**Evidence.** Development container, debug build, synthetic data. Green: 396 application tests, the application smoke (new scenario `src/ui/smoke/structure.rs`; equal to its golden file apart from the accessibility bus line), the keyboard smoke, which presses every key of the list and checks the saved files, Clippy with `-D warnings`, rustfmt, the Python contract tests. The tests were written with their code and were not seen failing for it.

**Means of capture.** `tests/capture_mockups.py` on Xvfb, 1440 x 900, dark scheme, debug build, compared by eye. The container has neither the fonts nor the blue accent of the mockups.

| Mockup | Result | Detail |
|---|---|---|
| 01 | CANON GAP | Lane 8-D, build with the Cards feature. The cards of the chapter and of its sections are at the top of MARGIN, the caret's section outlined, and the row at the bottom is New Section instead of the superseded New Placeholder. A section has no title, so its card shows its first words; decision assumed 2026-12-26, design bible 6.3. The heading is Sections, not Cards (owner). The number of the chapter is in the ink of the pane, not gold. Not delivered yet: the "today" count (M14), the drop cap, parts and the dedication (M13), Find (M9 or later). |
| 15 | CANON GAP | Lane 8-C, build with the Cards feature. A section has no title, so its card shows its first words; a button Go to Text is on every card; the zoom button shows the zoom of the page (100 % here, 90 % in the mockup); decisions assumed 2026-12-26, design bible 6.5. Loose cards pane and its toggle: not delivered yet, M14. The first card is highlighted instead of a section because the capture focuses the chapter. The rest matches: a group for each chapter, indented continuation rows, number, title, sketch, count, switch at the top right. |
| 16 | CANON GAP | A section has no title in the format, so its line is its sketch; decision assumed 2026-12-26, design bible 6.5.1. The switch Cards / List comes with lane 8-C, parts and the dedication with M13. The rest matches: number, title, sketch, words, highlighted line, hint. |

**Not run.** Italian and release smokes and Flatpak (CI decides), real GNOME, Orca, a touch screen.

**Next step.** Lane 8-C, the Corkboard.
## Milestone 9, lane 9-A: spelling in the core (2026-12-26)

Requirement IDs: FR-26 (core half), NFR-08, NFR-09; LNG-03, LNG-05, LNG-06, PORT-06, LNG-04 for Italian and English. Owner request in the project chat, 2026-12-26: implement the milestones up to 12 directly.

**Changes.**
- `stesura_core::spelling`: `Speller` finds the misspelled words of a text and suggests spellings, for Italian and the four baseline kinds of English (US, UK, Canada, Australia). It uses spellbook 0.3.5, as decided in M3 (b), and changes no text.
- It accepts typographic and keyboard apostrophes, composed and decomposed accents, soft hyphens, elisions, hyphenated words and an apostrophe at the end (`po’`). Only the wrong part of a word is given: `etàx` of `l’etàx`. `perche` suggests `perché` first.
- The dictionaries are compiled into the core crate instead of read from the runtime. M3 (b) found that the runtime files belong to the Locale extension, so a system without Italian would have had no dictionary. They add 4.3 MB to the binary. Sources, checksums and licences: `crates/stesura-core/dictionaries/README.md`; the licence texts are installed with the application.
- The author's words, and the language they chose, are in `custom-words.toml` at the library root (specification 14.1). Each change reads the file again under the library lock, so words added elsewhere stay. A damaged file is refused and kept.
- `deny.toml` allows MPL-2.0 (spellbook) and Zlib (foldhash).

**Defect avoided.** The library tries every combination of the letters in the MAP table of a dictionary: suggestions for `precipitevolissimevolmentee` did not end in two minutes. The table is left out when the dictionary is loaded; the word then takes 0.2 s. A test covers it.

**Measured** (cloud VM, release build, one run each, no gate): loading 9 to 26 ms; a check about 2 µs a word; suggestions 7 to 60 ms for common words.

**Open.** The English of a word is not told from its Italian: one language at a time. Words with digits are not checked.

**Next step.** Lane 9-B: the interface.

## Milestone 9, lane 9-B: spelling in the interface (2026-12-26)

Requirement IDs: FR-26, FR-30, FR-38, NFR-06; LNG-03, KEY-06; gap G-14.

**Changes.**
- "Check Spelling" in the main menu, on Ctrl+; and F7, underlines the misspelled words of the page. It is off whenever a book opens. The underline is a text tag of the page and never reaches the session, the history or the files (`src/ui/page_spelling.rs`).
- The text is checked by paragraph, in idle slices of 5 ms, and after an edit only where it changed. The word being typed waits until the caret leaves it.
- The context menu of the text, also from Shift+F10 and the Menu key, offers the suggestions and "Add to Personal Words", or "Remove From Personal Words" at a personal word (`src/ui/spelling_tools.rs`). A suggestion is one step of Undo and keeps the formatting. A change of the personal words has its own Undo in a toast.
- The keys and the menu belong to the page area, so they serve any layout of the page host. A layout says which character is under the pointer with `PageSurface::offset_at`.
- Preferences has a General page with the language of the check: that of the book, or one of the five dictionaries. A change checks the page again at once. A book in a language without a dictionary says so and stays unchecked.
- Preferences therefore exists in every build. Before, it appeared only with an optional module.

**Decisions made here, easy to change.** F7 beside Ctrl+;, because the semicolon needs Shift on the Italian layout. Ctrl+; opened the emoji chooser in the text view and no longer does; Ctrl+. still does, and the context menu shows that key. One language for the whole library, not one per book.

**Evidence.** Development container, debug build: 405 application tests, on top of Milestones 8-B and 11; the application and keyboard smokes in the plain and fixture builds, equal to their golden files apart from the accessibility bus line; Clippy with `-D warnings`, rustfmt and the Python contract tests. The new smoke scenario covers MC-02 (nothing underlined before the author asks, off again on the next opening), the keyboard smoke MC-03 (every entry with keys alone). The scenario caught two defects while it was written: a replaced word lost its bold, and Undo could leave a wrong word without its underline until the caret moved. It was written with the code, not before it, so there is no red run of the whole.

**Mockups.** Spelling: "no mockup" (spec 5.4, point 8). Captured with Xvfb at 1440 x 900 and looked at: the underlines, the context menu at a wrong word, Preferences General, and 12 and 21 again. 12 has the new entry at the top, in the group mockup 12 gives to the modes of the page, and now Preferences at the bottom; 21 opens on General, with Features one step to the right. No other new deviation seen.

**Open.** The Notes and Darlings views are not checked. The personal words have no list: a word is taken away from the context menu where it stands in the text. The suggestions come after the entries GTK puts in the menu. Turning the check on in a very long book was not timed.

**CI.** All checks passed on e3db349, with the Italian and release smokes. MC-01: the Flatpak was built without downloads and its smoke ran in the sandbox, which has no network permission, in English and in Italian ([run](https://github.com/paolo-santucci/stesura/actions/runs/51876033263)); the spelling scenario has accents, elisions and personal words.

One failure stays unexplained. On e04878e, the same application code, the keyboard smoke stopped once at the Darlings step, before any spelling step: "no file of darlings holds 'Lantern'" ([run](https://github.com/paolo-santucci/stesura/actions/runs/51874898877)). It did not come back in 24 whole runs in parallel, nor in 240 repeats of those steps in one application, in the container. The save path was read and no cause was found. The message now shows what the folder holds and the last reports, which tells a lost key from a missing save.

**Not run.** Real GNOME, Orca.

**Next step.** Milestone 9 has no further lane. Its check on real GNOME belongs to owner check 2, after Milestone 10.

## A book as pages: composition, PDF and preview pages in the core (2026-12-26)

Requirement IDs: FR-29 (PAG-04, PAG-05, EXP-01 PDF, EXP-08), NFR-08. Milestone 11, lanes 11-A and 11-B. The interface is lane 11-C, in the next pull request.

**Changes.**
- New module `export` of `stesura-core`. `Composition` turns the chapters of a `Manuscript` into Typst source; the look is in `export/book.typ`. The author's text reaches Typst only inside string literals, so no character of it can be read as code.
- `Typst` runs the compiler as a child process: absolute path, empty environment, private temporary directory, time limit of five minutes, stopped within milliseconds by a `CancelFlag`. `export_pdf` publishes the PDF; `render_pages` draws pages of the same source as PNG for the preview.
- `Destination` holds what the author agreed to. A file that appears after the choice is never overwritten; one the author agreed to replace is replaced by rename, so a failure leaves the old one.
- The Flatpak manifest has the pinned Typst 0.13.1 (x86_64, same checksum as the container) with its LICENSE and NOTICE. Permissions are unchanged.

**Decisions, assumed and easy to change.**
- Pages of 6 x 9 in (the size of the pagination and packaging experiments), a title page, a new page for each chapter, page numbers at the bottom from the first chapter, one bookmark for each chapter in the form of TIT-04.
- The PDF uses Libertinus Serif, which is inside the Typst binary, and not Gelasio (bible 4.3), which the application does not ship yet. Other fonts of the computer are used only for characters that Libertinus lacks, so that no character is lost; the experiment ignored them.
- Placeholders and anchors are left out, with paragraphs that hold nothing else; notes and Darlings are never part of a chapter. Content kept as in the file is printed as its source and counted. No drop cap.

**Evidence.** Development container, debug build, synthetic data. The unit tests were written with their code and were not seen failing for it. They cover cancellation (the child process is gone), the time limit, a refused book, output that is no PDF, a file that appears before or during the run, a link, and the real compiler. `tests/check_pdf.py` exports a book of three chapters and reads it with poppler: 6 pages of 432 x 648 pt, every font embedded with a text map, text in order, three bookmarks, no reminder of a placeholder; the preview pages differ from the pages poppler draws by at most 6.3 of 255 in a cell of 24 px, against a limit of 15, and a wrong page is told apart. A synthetic book of 500 pages took 6.5 s in the container for the PDF, and as long for 20 preview pages, because Typst lays out the whole book each time.

**Open.** aarch64 has no Typst here, so no export. The licence texts of the fonts inside the Typst binary are not in its archive: they belong to the inventory of Milestone 12.

**Not run.** Writing through the document portal of a real GNOME session; the Flatpak build and the sandbox export (CI, lane 11-C).

## Preview and Export… in the window (2026-12-26)

Requirement IDs: FR-29, FR-30 (PAG-05, EXP-01 PDF, EXP-08), KEY-06, KEY-08, NFR-08, NFR-09. Milestone 11, lane 11-C and the interface side of 11-B; gap G-16.

**Changes.**
- The output section of the main menu has Preview (Shift+Ctrl+P) and Export… (Shift+Ctrl+E). Both work on the text of the moment, saved or not. Where there is no Typst compiler neither the entries nor the actions exist.
- Preview (`ui/preview_dialog.rs`): one page at a time, with buttons, a page number field, Page Up, Page Down, Home, End and the arrows. Typst lays out the whole book on every run, so pages are drawn 24 at a time and the next 24 ahead of the reader. Esc gives the caret back.
- Export (`ui/pdf_export.rs`): the file chooser of the desktop, then a run in the background while the page stays editable, with Cancel. A failure is a banner that says why and offers Try Again. Closing the book stops the export and says so.
- `ui/output_tools.rs` takes the snapshot of the book, `ui/output_text.rs` holds the words; Italian and English catalogs are complete.

**Evidence.** Development container, debug build, synthetic books: 396 tests of the application crate; the smoke of both builds, with a new scenario that previews, exports, cancels, fails and closes the book with the real compiler; the keyboard smoke of both builds, which opens the preview and the file chooser by their keys. The scenario also asserts on the PDF: the same number of pages as the preview, embedded fonts, a text map. The same smoke runs in the Flatpak sandbox, which has no network permission; it passed there on 176f7ee ([run](https://github.com/paolo-santucci/stesura/actions/runs/51870724302)).

**Mockup check.** Real binary under Xvfb without a window manager, cairo renderer; 12 with `tests/capture_mockups.py`, the others with a throwaway script on the same functions.

| Mockup | Result |
|---|---|
| 12 | Export… matches: section, label and shortcut. Preview, above it, is not in the mockup (`CANON GAP`). Snapshots…, the Page and view groups, Keyboard Shortcuts and About Stesura are not delivered yet |
| none | Preview: no mockup. Looked at in the dark and light schemes at 1280 x 800, at 360 x 640, and on the last page |
| none | Progress, finished toast, failure banner, file chooser: no mockup. Looked at in the dark scheme |

**Decisions, assumed and easy to change.** Shift+Ctrl+P is the print preview shortcut of the HIG. The other choices of the interface are `CANON GAP`s in bible 6.8.

**Open.**
- The words of a chapter heading ("Chapter One") follow the language of the interface, not that of the book.
- The preview shows pages as pictures: Orca hears the number of the page, not its text, which is in the editor.
- The chooser does not remember the last folder by itself; the portal of the desktop may.

**Not run.** The export through the document portal of a real GNOME session, Orca, real GNOME Wayland.

## The Corkboard, lane 8-C (2026-12-26)

Requirement IDs: OUT-02, OUT-03, OUT-05, ROW-01 to ROW-05, KEY-04, KEY-06; FR-05, FR-25, FR-30; R-17; MC-01 to MC-04; gap G-13.

**Changes.**
- New Cargo feature `cards`, off until the author turns it on in Preferences. The module `src/ui/cards.rs` offers one face of the Structure view through a new host slot, `structure`; it has no editor and no session, and every change goes through the commands and edits of the Outline (`src/ui/structure_edit.rs`), each one Undo step.
- `src/ui/cards/geometry.rs` places the cards and `src/ui/cards/drop.rs` decides what a drop does, both without GTK. `layout.rs` is the GTK layout manager around the first.
- The Outline is now a face too (`src/ui/outline_face.rs`); with one face the view shows no switch. The face can be turned on and off with a book open.
- `EditingSession::section_to_own_chapter` in the core, for a section dropped between two chapters.
- Ctrl+] and Ctrl+[ convert between chapter and section in both faces, because Tab goes to the next card on the Corkboard.
- The Flatpak build enables `cards`; `tests/test_flatpak.py` pins the list of shipped features, and the fixture can still not be shipped. CI has the job `smoke-cards`: Clippy, application smoke and keyboard smoke with the feature alone. The jobs without it are the proof of the build that omits it.

**Decisions assumed** (reversible): design bible 6.5 records three gaps (sections without a title, the button Go to Text, one zoom for page and cards) and the rules of dropping. The Corkboard comes first in the switch; the choice of the author lasts while the book is open. A section cannot be dropped above the first chapter.

**Mockup check.** Mockups 15 and 16, in the table of lane 8-B above, captured in the same way with the `cards` build. The comparison found and fixed the controls (black box over the desk) and a long chapter title that was cut.

**Evidence.** Development container, debug build, synthetic data. Green: core tests, application tests without optional features (403) and with `cards` (418), Clippy with `-D warnings` for both, rustfmt, the Python contract tests; the application smoke of the `cards` build, whose new scenario `src/ui/smoke/cards.rs` turns the feature on and off with a book open and compares the book with the Outline; the keyboard smoke of the same build, which drags a card onto another with a real pointer, undoes it, uses every key of the board, checks the saved files and turns the feature off in Preferences. The layout is tested at 1, 2, 4 and 8 columns. The tests were written with their code; the only failures seen were wrong expectations and rules of the repository (colours outside `page_theme.rs`).

**Not run.** Orca, real GNOME on Wayland, a touch screen, real input methods; Italian smoke of the `cards` build; Flatpak (CI decides).

**Next step.** Lane 8-D: the sections in MARGIN and the sketch on the page.
## Every test file runs in a workflow (2026-12-26)

Requirement IDs: none; a gate that was missing.

`tests/test_shell_hosts.py` ran in no workflow, so its limit of 60 lines for `ProjectPage::new` was broken on main by 26955ef (Milestone 11) with every check green. The function is back under the limit since the merge of pull request 51, which moved the page area out of it. The `lint` job of `application.yml` now runs the file, and a new contract in `tests/test_packaging.py` fails when a `tests/test_*.py` is run by no workflow; it was seen failing for this file first.

What stays out of the contract, by its name: `keyboard_smoke.py` and `check_pdf.py` are run by `application.yml`; `mockup_capture.py` is a library whose tests are in `test_documentation.py` and `test_capture_mockups.py`; `capture_mockups.py` makes pictures for a person to compare and judges nothing. `test_flatpak.py` runs in `flatpak.yml`, only when something that goes into the bundle changed.

## The sections beside the page and the sketch on it, lane 8-D (2026-12-26)

Requirement IDs: OUT-08, UX-14, UX-17, KEY-06; FR-05, FR-25, FR-30; MC-02 to MC-04; gap G-26. Names approved by the owner on 2026-12-25 and 26.

**Changes.**
- MARGIN has the group Sections (Sezioni) with the Cards feature: the card of the caret's chapter and those of its sections, with the sketch edited in place. It follows the caret, and a card that takes the focus brings the caret along. Undo of a sketch stays in the pane when the pane shows it.
- The row New Section (Nuova sezione) at the bottom of MARGIN is there with and without cards.
- The sketch of an empty section stands in grey on the page. It goes under the text when the author writes, until they press Dismiss (Nascondi) or Shift+Ctrl+K. It is a widget over the text view, never text: the space for it is a tag, or the blank paper at the end of a chapter.
- Modules: `src/ui/section_pane.rs` (the group and the row), `src/ui/cards/side.rs` (the cards, offered through the new host slot `sections`), `src/ui/sketch_page.rs` and `src/ui/sketch_notes.rs` (which sketches are on the page, and their widgets), `src/ui/structure_writes.rs` (the commands the view and the pane share), `src/ui/paragraph_space.rs`. `FaceHost` became the generic `OfferHost`.
- Core: `Manuscript::page_sketches`. A sketch made for a section that already has text is stored as dismissed, so only a sketch written before the text appears on the page.
- `ManuscriptView::connect_layout_changed` takes more than one listener. A leftover check of the environment variable `NOHEADS` in `book_editor.rs` is gone.

**Decisions assumed** (reversible): the design bible 6.3 and 6.4 records them as gaps.

**Defects found by the captures and fixed.** Sketch fields in the pane were cut, or far too tall after the pane opened: the text view was not measured again at its new width. Two breaks in a row, which another program may write, have no line between them, so such a section shows no sketch on the page.

**Mockup check.** Mockup 01, in the table of lane 8-B above, captured in the same way with the `cards` build. The sketch on the page has no mockup; it was looked at in two captures, empty and written section.

**Evidence.** Development container, debug build, synthetic data. Green: core tests (1062), application tests without optional features (406) and with `cards` (421), Clippy with `-D warnings` for both, rustfmt, the Python contract tests; the application smoke of both builds with three new scenarios (New Section without cards, the sketch on the page, the cards beside the page); the keyboard smoke of both builds, which dismisses a sketch with its key and writes on a card of the pane. The tests were written with their code; they were not seen failing for it first.

**Not run.** Orca, real GNOME on Wayland, a touch screen, a real input method; the Italian smoke; Flatpak (CI decides).

**Open.** Closed by Milestone 10: the page layouts show the sketch too, from `Manuscript::page_sketches`.

**Next step.** Milestone 8 has no lane left. Milestone 12 follows when Milestones 9, 10 and 11 are closed.

## Milestone 10, lanes 10-B to 10-D: page views (2026-12-26)

Requirement IDs: FR-27, FR-28, FR-05, FR-30, FR-38; PAG-01 to PAG-03, EDT-06 (partial), UX-09, KEY-05, MOD-03, MOD-04; NFR-01, NFR-02, NFR-04, NFR-05; MC-01, MC-02; gap G-15; risks R-06, R-15, R-17.

**Changes.**
- New optional module Page Views (Viste a pagine), Cargo feature `page-views`, off until the author turns it on in Preferences, page Features. The main menu then has Continuous, Single Page and Facing Pages.
- `src/ui/paged/` is a new widget on the layout of lane 10-A. It holds no text: it draws the shared buffer and writes through the same bridge as the continuous page, so session, history, save, notes and placeholders are the same objects.
  - `geometry` places the sheets, `typeset` and `display` turn a chapter into lines and pages, `chapter` and `book` count them, again only where the text changed; `draw` paints; `sketches` places the sketches; `input`, `pointer` and `compose` take keys, mouse and input method; `accessible` answers to assistive technologies.
- Text is measured once at zoom 100 % and drawn scaled, so a zoom or a narrow window never moves a line break. Pages before the one on screen are counted when the application is idle; until then their number is not shown.
- Hyphenation by language in `stesura_core::layout::hyphens`, on the crate `hypher` 0.1.8 (MIT or Apache-2.0, no dependency), compiled only with the module.
- The sketch of a section stands on the page as on the continuous view (OUT-08): in place of an empty text, or under the text with Dismiss. On a page it is cut after 10 lines.
- The misspelled words are underlined on the pages, told to assistive technologies, and have their suggestions in the context menu (LNG-03). A long press fills that menu too.
- Fixed: writing at the end of a chapter moved the pages to the start of the next one.
- The Flatpak bundle is built with `--features cards,page-views`, so that the owner can turn both modules on. `tests/test_flatpak.py` pins the list of shipped modules and still refuses the test-only `fixture`.
- CI has the job `smoke-page-views`: Clippy, application smoke and keyboard smoke of a build with the module alone. The jobs `smoke`, `lint` and `release` stay without any module.
- `--measure-editor` measures every layout of the build.

**Decisions assumed** (reversible, for the owner to confirm): the table in design bible 4.4, `CANON GAP`. A chapter starts on a new page. Turning the module off with pages on screen brings the continuous page back. The drop cap goes to lane 13-F, US Letter and the page settings to Milestone 13.

**Evidence.** Development container, debug build, synthetic data, after the merge with main at 80dd322 (Milestones 8, 9 and 11). Green: 408 and 1062 unit tests of the default build and 451 and 1071 with all features; the application smoke of five builds (no module, `fixture`, `cards`, `page-views`, and `cards,page-views` as in the bundle), each equal to its golden file; the keyboard smoke of the builds with no module, `cards` and `page-views`, which on the pages writes with a dead key, corrects, selects, formats and uses Undo on both layouts and checks the saved files; Clippy with `-D warnings` for those builds and for all features; the Python contract tests. Incremental layout equals full layout in the tests of the core and, on the real widget, in `src/ui/smoke/page_views.rs`. The tests were written with their code; those seen failing first are the ones for the page of the caret and for the extents of a character.

On the accessibility bus of the container a script found the page as a text, with its caret, selection, words, lines, attributes and headings, could move the caret, and received the events of typing. This is not a test with Orca.

**Measurements.** [docs/testing/m10-measurements.md](docs/testing/m10-measurements.md): on 150,000 words the page views take at most 20.061 ms (p95) from a key to the screen, against a limit of 50 ms. On the same machine the continuous editor takes 95 to 99 ms and does not meet NFR-01. The build before Milestone 10 is as slow there, so this is an open point of the continuous editor and not of the pages.

**Mockup check.** No mockup exists for the page views: recorded as "no mockup". Looked at from a real run under Xvfb: single and facing pages, light and dark, zoom, a narrow window, a selection by mouse, text being composed, the context menu, a sketch in place of the text and under it, a misspelled word. The side-by-side look at the mockups of the delivered screens is row OC-10 of owner check 2: not made.

**Owner check 2: not done.** The checklist is [docs/testing/owner-check-2.md](docs/testing/owner-check-2.md). MC-03 and MC-04 stay open until the owner fills it.

**Open.**
- The layout is not remembered: a book opens in the continuous page.
- On pages there is no drag and drop of text, no paste with the middle button and no selection handles for touch.
- Home and End, and the arrows, assume text from left to right.
- The continuous page is hidden, not removed, while pages are on screen; it sends its own events on the accessibility bus from an object without the focus. Orca must show whether that is heard twice (row OC-06).

**Not run.** Orca, IBus, real GNOME Wayland, fractional scaling, a touch screen, Flatpak (CI decides).

**Next step.** Owner check 2.

## Typing in the continuous editor on a long book (2026-12-26)

Requirement IDs: NFR-01, FR-80; plan Milestone 12 (hardening), risk R-02.

**Cause.** After every key `ChapterHeads::set_titles` gave the label of every chapter head its text and attributes again. GTK drops the measured size of a label that is written, even with the same values, so each frame measured the heads of the whole book: 84 % of the processor time on 100 chapters.

**Change.** `src/ui/chapter_heads.rs`: a head that reads as before is not touched. A new, renamed or renumbered head, and a change of zoom or theme, are written as before. No change on screen.

**Test.** The application smoke, scenario "input path", counts the writes of the heads while a letter is typed and wants none. Seen red without the change (3 writes for 3 chapters) and green with it.

**Measurements.** [docs/testing/continuous-typing-measurements.md](docs/testing/continuous-typing-measurements.md): 150,000 words, same machine, three runs of each build in turn. p95 from a key to the screen went from 109.708-114.450 ms to 17.595-18.354 ms, limit 50 ms. The virtual display is not the cause: drawing was 6 % of the samples, and two renderers gave the same figures. This closes the open point of the Milestone 10 checkpoint.

**Mockup check.** Not made: the change alters no screen.

**Not run.** Owner hardware, real GNOME on Wayland, Orca, Flatpak (CI decides).

**Next step.** The candidate of Milestone 12.

## Milestone 12 mockup check (2026-12-26)

Requirement IDs: MC-04, FR-38, UX-17. Every mockup of a screen that is delivered, in one pass.

**Means of capture.** `tests/capture_mockups.py` ran the application under Xvfb at the size of each mockup and drove it with the keyboard, on synthetic data; the build had the features of the bundle (`cards,page-views`) in the debug profile. Each capture was then compared with its mockup by eye. Under Xvfb there is no compositor and no Inter or Gelasio: square popovers and the typefaces are the environment, not the application. A capture on real GNOME is row OC-10 of the owner checklist.

**Common to all screens**, and recorded before: the view is named Structure (owner decision), no "today" count (M14), no search button (M13), no Parts, Dedication or split button (M13), no drop cap and no Gelasio (M13), "* * *" for a scene break, figures of the status not bold.

| Mockup | Result | Detail |
|---|---|---|
| 01 | CANON GAP | MARGIN lists sections by their first words, because a section has no title in the format; no notes link and no New Placeholder (owner decisions); a resolved placeholder is not listed. |
| 02 | matches | Panes and header fade while typing. |
| 03 | matches | Both panes closed, position and count in the corners. |
| 08 | not delivered yet | Page Kind… (M13) and Export Chapter… (M15) are absent. Rename, Move Up, Move Down and Move to Darlings match. |
| 09 | CANON GAP | Kind and chapter of a result stand under it, not at its end; sections are not found; matches are bold, not in the accent colour. |
| 11 | CANON GAP | The mark shows the text of the reminder, not a word of the prose. |
| 12 | CANON GAP | Order and entries of OQ-10 and OQ-18. Absent: Page, Fullscreen, Snapshots…, Keyboard Shortcuts, About Stesura (M13), Focus (M14). |
| 14 | CANON GAP | Notes are plain text; the button Show Book Notes. |
| 15 | CANON GAP | Section cards show their first words; the button that goes to the text; no loose cards (M14). |
| 16 | CANON GAP | A section is one line, its sketch or its first words; no line with the key hints under the list. |
| 17 | matches | Heading, origin and date, Restore, rules between the entries. |
| 21 | CANON GAP | One group with the two modules that exist (OQ-09); the pages General and Features. |
| 23 | CANON GAP | The standard shortcuts dialog of Libadwaita with its own grouping. |
| 24 | matches | The toast names what was moved and offers Undo. |
| 25 | matches | The banner names the failure and offers a retry; the wording is that of the error met. |
| 26 | not delivered yet | The alert for deleting a book comes with the bookshelf (M13). The other alert of the application, Close Without Saving?, has the same form: heading, consequence, destructive button, Cancel. |
| 27 | matches | Title and status in the header, views at the bottom, page to the edges. |
| 28 | matches | BOOK over the page, focus on the current chapter. |

The driver of the captures had one error that this pass found: for mockup 24 it took the last entry of the main menu, which is now Preferences, for Delete Chapter. It uses the menu of the chapter now.

Not drawn in any mockup, so not compared: the page views, Preview, the export dialog. Mockups 04 to 07, 10, 13, 18 to 20 and 22 belong to later milestones; [known-limitations.md](docs/testing/known-limitations.md) lists them.

## Milestone 12: hardening for the first user test (2026-12-26)

Requirement IDs: MC-01 to MC-04 (LP Milestone 12); NFR-01 to NFR-09; NAT-04, NAT-09; FR-80; CI-06; R-18.

**Not accepted.** This checkpoint prepares the candidate. Owner check 2 and the acceptance of MC-03 are open. The commit and its runs are in "The candidate commit" below.

**Changes.**
- *A key lost after a command.* The keyboard smoke failed once at the Darlings step. Cause: some commands ran in an idle callback, after the keys already in the queue, and the focus went back to the page before the answer of a popover. `src/ui/before_input.rs` runs them before the next key. `src/ui/smoke/fast_input.rs` types without pauses and covers it.
- *Reference tasks.* `src/ui/return_to_text.rs` and changes in Go to, Structure and spelling bring the delivered tasks within their limits. `tests/reference_tasks.py` counts the steps with real keys and runs in the release job. Three `CANON GAP` notes in design bible: what Esc does, the caret after a jump, the first suggestion.
- *Licences.* `data/licenses/` holds the inventory: 4 lists with the texts, for the crates of the application, the crates and the fonts inside the Typst program, and musl. `collect.py --check` runs in `lint` and fails when the lock file and the lists differ. `data/install.sh` installs them.
- *The build as shipped.* The `release` job builds with the features of the bundle and runs the keyboard smoke and the reference tasks on that build.
- *Measurement on a large book.* The example `long_book` writes 200,000 words, 100 chapters and 500 sections; `--measure-editor` (feature `fixture` only) also measures scroll, resize, zoom, moving a chapter, Structure and moving a section.
- *Documents.* One owner checklist, [owner-check-2.md](docs/testing/owner-check-2.md), with everything that needs a person; [known-limitations.md](docs/testing/known-limitations.md); install and isolation steps in [install-test-build.md](docs/testing/install-test-build.md).

**Reference tasks (steps used / limit).** BEN-01 2/2, 02 2/2, 03 3/3, 04 3/3, 05 3/3, 07 1/1, 08 1/1, 09 3/3 for the first two suggestions, 11 3/3, 12 2/2, 13 2/2, 14 3/4, 17 2/4, 18 1/1. Not delivered: 06, 10, 15, 16. BEN-09 takes 4 for the third suggestion.

**The candidate bar of [docs/IMPLEMENTATION.md](docs/IMPLEMENTATION.md) (MC-01).**

| Item | Evidence | State |
|---|---|---|
| Flatpak, isolated test library, native theme | Workflow `flatpak.yml`; install-test-build.md | Built and run in the sandbox by CI; not installed by a person |
| Library, open, continuous writing, titles, scene breaks, save, stable IDs, recovery, no fake control | Unit tests of the core; application and keyboard smoke | Met by automated checks |
| Single and facing pages, continuity, Unicode, Undo, keyboard | Milestone 10 checkpoint; job `smoke-page-views` | Met by automated checks |
| Input method and accessible text, with local checks listed | Interface checks in the smoke; rows OC of the checklist | Automated part met; Orca, IBus and Wayland not checked |
| Structure, chapter navigation, notes, Darlings, formatting, Italian spelling | Milestones 7 to 9; `reference_tasks.py` | Met by automated checks |
| Preview and PDF export | Milestone 11; sandbox smoke | Met on x86_64; absent on aarch64; the document portal not checked |
| All CI on the exact commit, coverage of gaps | The checkpoint "The candidate commit" below; known-limitations.md | Met |
| Install steps, checklist, limitations | The three documents above | Written; acceptance open |

**Measurements.** [docs/testing/m12-measurements.md](docs/testing/m12-measurements.md).

**The rare failure of the application smoke** (open defect recorded earlier: a stray line at the start of a text, 2 of 45 runs on another host). 48 of 48 runs passed here, 8 at a time, each equal to the golden file apart from the accessibility line. Not reproduced and its cause is not known. It stays open.

**Branch protection (R-18).** `main` requires `checks`, for non-administrators only; there is no ruleset and Flatpak is not required.

**Verified here** (development container, on the tree with main at 846098e). 408 and 1062 unit tests in the default build, 451 and 1071 with all features, 0 failed; Clippy with `-D warnings` for both; `cargo fmt --check`; the application smoke, the keyboard smoke and the reference tasks of the debug build; every Python contract test. The large-book measurement ran in the release profile.

**Not run.** Real GNOME on Wayland, Orca, IBus, a touch screen, fractional scaling, the document portal, owner hardware, aarch64.

**Next step.** Merge, record the exact commit and its runs, then the owner checklist.

## Weekly pass on the workflows (2026-12-26)

Requirement IDs: CI-01. Owner request, 2026-12-25: every week, make the actions faster and avoid duplicate runs, above all for pull requests.

**Measured**, from the change of 2026-12-25 to 2026-12-26 06:30 UTC. 29 successful pull request runs of `application.yml` that ran the checks: median 301 s, longest 554 s, waiting for a runner included (median 669 s before that change). The new modules made `release` (224 s to 253 s) and `smoke` (195 s) the longest jobs on the latest pull requests; `lint` took less than 70 s.

**Changes in `application.yml`.** No check is removed.
- `release-keys` is a new job: the keyboard smoke and the reference tasks on the release build, beside `release`.
- The Italian smoke moves from `smoke` to `lint`, next to the other translation checks. The Clippy runs with `cards` and `page-views` move to `lint` too.
- The cache key has a number, because `lint` compiles more than its old cache holds.
- The contract tests require that a job which drives the release binary first builds it with the shipped features. They were seen failing before the workflow changed.

**Evidence.** Commit 4ea00f4 with an empty cache: 260 s, every job green ([run](https://github.com/paolo-santucci/stesura/actions/runs/51909896510)). The time with a filled cache is in PR #63.

**Repeated runs on `main`.** 15 of the last 19 merges ran the checks again on the same files that the pull request had passed. Owner decision, 2026-12-26: skip them. `.github/already-tested.sh` allows it only for a merge commit whose pull request contained `main`, with an equal tree and a successful run without skipped jobs. The jobs still run when `main` lacks the cache that pull requests read, when a request to GitHub fails, and always when started by hand. Flatpak is unchanged and runs on `main`. A user-test candidate needs an application run started by hand on its commit. The rule was tried on nine real merges: it accepts seven, and refuses 4ab9afa (documents only, jobs skipped) and 94d64a6 (behind `main`). `tests/test_already_tested.py` covers it. Skipping on `main` itself can only be observed after the merge.

## The candidate commit (2026-12-26)

Requirement IDs: MC-01, MC-02, MC-04 (LP Milestone 12); NFR-07, NFR-08, NFR-09.

**Superseded** by the second candidate commit, below.

**Commit: `a54f75a520e71ed156f1386c64d029d62da97eee`** on `main`, the merge of PR #60. It is ready for the owner to test. It is **not accepted**, and it is not a release.

| Gate on that commit | Run | Result |
|---|---|---|
| Format, Clippy, Rust tests, Python contracts, catalogs, licence inventory, dependency audit, five application smokes, keyboard smokes; in the release profile also the application and keyboard smokes and the reference tasks | [application](https://github.com/paolo-santucci/stesura/actions/runs/51890470958) | success, every job |
| Offline build in the release profile, isolated installation, sandbox smoke in English and Italian, bundle | [Flatpak](https://github.com/paolo-santucci/stesura/actions/runs/51890470966) | success |

The bundle is the artifact `stesura-development-flatpak` of the Flatpak run. GitHub keeps it until 2027-03-26.

**Mockup check on the commit (MC-04).** The 18 captures were taken again from a build of this commit and compared with those of the table, pixel by pixel: the same, apart from the blinking caret and a fading scroll bar.

**Corrected in the documents after the commit.** At the candidate commit the test documents and this file said that owner check 1 was not done. That was wrong: the owner ran it on 2026-12-24 (see "Owner check 1 reported done"), and only its written rows are empty. Three rows of the owner checklist also promised what the known limitations exclude: Orca does not read the text of the preview, a personal word is taken away from its context menu, and the module is called Corkboard. No code changed.

**Not done.** The bundle was not downloaded or installed here: the network of the cloud machine does not reach the storage of the artifacts. Everything under "Not run" above.

**Open.** Milestone 12 MC-03 and Milestone 10 MC-03 and MC-04, all with the owner through [owner-check-2.md](docs/testing/owner-check-2.md); the rare failure of the application smoke.

**Next step.** The review of Milestones 8 to 12, then the owner checklist. A fix that changes the code makes a new candidate commit.

## Four defects found by the review of Milestones 8 to 12 (2026-12-26)

Requirement IDs: OUT-04, FR-07, FR-22 (Structure, Undo and Redo); FR-29 (preview).

The changes touch the code, so their merge makes a new candidate commit: `a54f75a` has all four defects.

**The defects and their causes.**
- *Redo failed after a section was moved behind another chapter.* A composite command writes the text before its structural step, and that write gives identifiers to the sections. The states recorded before it did not take them over, so Redo wrote the older text, and the structural command took it for a change from outside. `Manuscript::adopt_saved` is now the one place that takes over what a save added; the flush, the history and the composite use it.
- *Undo of the same command wrote the whole page again, with a notice.* The report of a composite command listed the ranges of its text steps, which count in texts between the two states. `net_changes` replaces them with the difference between the state before and the state after. The check that refuses ranges that do not fit is unchanged.
- *The Manuscript came back at another chapter after a command in Structure.* A page off screen has no size to scroll in. The editor notes that text was written behind the view and goes to the caret when the Manuscript comes back. When nothing was written, the scroll position stays.
- *The wait for the preview was dark on dark in the light scheme.* New token `page.desk-ink`, a `CANON GAP` in section 6.8 of the design bible, for the wait and for the failure page. Its contrast with the desk is at least 7:1 in each profile, contrast level and scheme.

**A crash that the second fix uncovered.** On the first commit of this change (`e3d787b`) the keyboard smoke of the page-views build failed in CI: the application ended with a segmentation fault at Undo. Undo now deletes the changed text where it stands, and before it wrote the whole page again. GTK takes a widget that stands in deleted text, such as a scene break, off the page in the middle of the deletion; with the pointer over it, the page asked the half-changed buffer for its selection (backtrace: `gtk_text_buffer_get_selection_bounds` under `gtk_text_view_remove`). `src/ui/embedded_widgets.rs` takes such widgets out before any deletion starts, the author's own included.

**Red, then green.**
- The keyboard smoke of the page-views build failed in 7 of 8 local runs before that correction, in 0 of 8 on main, and in 0 of 12 after it. The application smoke has a check that no widget is left in a range about to be deleted: it found one in each of two deletions without the correction, none with it. A crash of main itself, with a scene break deleted by hand under the pointer, was tried in seven ways and not seen.
- `every_structure_edit_can_be_undone_and_redone_again_and_again` failed on the report of the first case, and passes. Redo was seen to fail in 6 of 6 cases of a separate program before the fix, not in this test, which stopped earlier.
- The application smoke failed in the continuous view (caret at 6079 px in a window of 704) and in the page view (at -17661 px), and passes in both. These checks print no line, so the golden files stay the same.
- The contrast test was written with the fix and was not seen to fail. The defect was seen in a capture of the application before it.

**Verified here** (development container). 409 and 1065 unit tests in the default build, 0 failed; Clippy with `-D warnings`, default and all features; `cargo fmt`; the application smoke of the default, `cards` and `page-views` builds, equal to the golden files apart from the accessibility line; the Python contract tests. 500 random sequences of structural commands with Undo and Redo, in two modes: no Redo failed and no report was refused.

**Interface check.** The wait (light) and the failure page (light and dark) were captured from a build changed only to hold that state on screen. No mockup draws the preview. The mockup captures were not taken again.

**Not run here.** Unit tests with all features, the `fixture` smoke, the keyboard smokes of the other builds and the reference tasks: CI runs them.

**Open.** The other findings of the review wait for the owner's decision. The rare failure of the application smoke stays open.

**Next step.** Merged in PR #62 with the owner's approval; see the next checkpoint.

## The second candidate commit (2026-12-26)

Requirement IDs: MC-01, MC-02, MC-04 (LP Milestone 12); NFR-07, NFR-08, NFR-09.

**Commit: `b027193282d6d44c16fc64bf5bf8f8a3fce14f5b`** on `main`, the merge of PR #62. It takes the place of `a54f75a`, which has the four defects of the checkpoint above. It is ready for the owner to test. It is **not accepted**, and it is not a release.

| Gate | Run | Result |
|---|---|---|
| Offline build in the release profile, isolated installation, sandbox smoke in English and Italian, bundle | [Flatpak](https://github.com/paolo-santucci/stesura/actions/runs/51918021968) on this commit | success |
| Format, Clippy, Rust tests, Python contracts, catalogs, licence inventory, dependency audit, five application smokes, keyboard smokes; in the release profile also the application and keyboard smokes and the reference tasks | [application](https://github.com/paolo-santucci/stesura/actions/runs/51898446473) on `d40e24e`, the head of PR #62 | success, every job |
| The same jobs on this commit | [application](https://github.com/paolo-santucci/stesura/actions/runs/51918022002) | **cancelled**: PR #63 was merged three minutes later and its run took the place of this one |
| The same jobs on `ff7227c`, the merge of PR #63 | [application](https://github.com/paolo-santucci/stesura/actions/runs/51918281391) | success |

`d40e24e` and this commit have the same tree (`git rev-parse`), so the green run tested the same files. PR #63 changed the workflow, its contract test and documents, and nothing that goes into the bundle.

The bundle is the artifact `stesura-development-flatpak` of the Flatpak run. GitHub keeps it until 2027-03-26.

**Mockup check (MC-04).** The 18 captures were taken from builds of the first candidate and of this one, and compared pixel by pixel: 11 are the same, 6 differ only by the blinking caret (01, 03, 09, 11, 15, 27) and one, 23, by a fading scroll bar. The results of the table in the Milestone 12 checkpoint stand.

**Not done.** The bundle was not downloaded or installed here. The large-book measurement was not repeated. Real GNOME on Wayland, Orca, IBus, a touch screen, fractional scaling, the document portal, owner hardware and aarch64 were not checked.

**Open.** Milestone 12 MC-03 and Milestone 10 MC-03 and MC-04, all with the owner through [owner-check-2.md](docs/testing/owner-check-2.md); the other findings of the review; the rare failure of the application smoke.

**Next step.** The owner checklist, on this commit.

## The page of a new chapter comes to the window (2026-12-26)

Requirement IDs: DOC-04, UX-17, PAG-01. Found by the owner in the second candidate, `b027193`: after a new chapter the caret was on its page and the window stayed on the page before.

**Causes.**
- The page scrolled to the caret before the blank paper of the chapter above was laid out. That paper then pushed the new sheet down, out of the window. After the third Enter the scroll went to the end of the old chapter, not to the new one.
- The New Chapter row of the BOOK pane kept the keyboard focus, so the next letters did not reach the page.

**Change.** Any step that makes the chapter of its caret shows the page of that chapter (`step_render.rs`): the New Chapter row, Shift+Ctrl+N, the third Enter, a split, and Redo of each. A step made in another view does so when the Manuscript comes back. The continuous view (`ManuscriptView::show_chapter`) goes on until every sheet has its paper and GTK has laid the text out, for two seconds at most. The page views centre a page that fits in the window (`Desk::top_showing`). Jumps to a chapter use the same path. After New Chapter, Split and Merge the focus is in the text.

**Red, then green.** `smoke/new_page.rs` drives each way with a short and a long first chapter: without the change all 12 checks of the place failed, by 356 px to 3746 px, and the two checks of the focus on the row failed. The page-view check failed with the new step switched off (first line at 534 px of 704). The return from the Outline was added after the fix and was not seen to fail.

**Verified here** (development container, X11). 427 and 1068 unit tests with `page-views`, 0 failed; Clippy with `-D warnings` and `cargo fmt`; the application smoke and the keyboard smoke of the default build and of the build with `cards,page-views`; the Python contract tests. Captured at 1440 × 900 before and after, for the third Enter and for Shift+Ctrl+N: the sheet stands with 28 px of desk above and below. No mockup shows a chapter just made; the mockup captures were not taken again.

**Limits.** In the page views the last page of the book cannot reach the middle of a window much taller than a page, because the desk ends below it: the page is whole on screen, lower than the middle. Not checked on real GNOME on Wayland.

**Seen on the way, not changed.** With 14 copies at once on 4 processors the continuous-editor smoke fails in about a third to a half of the runs, on `main` as well (7 of 14, against 4 of 14 here): `check_sheets` waits a fixed 100 ms for the layout.

**First-line indent.** The owner confirmed it on 2026-12-26: every paragraph but the first of a chapter or scene is indented (`type.body.indent`), as in NEO.

**Next step.** CI on the pull request. The merge changes the code, so it makes a new candidate commit.

## Sections have letters in the Structure view (2026-12-26)

Requirement IDs: OUT-01, OUT-02, OUT-04. Owner request, 2026-12-26: as in NEO, the sections of a chapter are marked with letters in place of names.

**Changes.**
- The Outline shows A, B, C… where it had a bullet. On the Corkboard the head of a section card is its letter, and the first words of the text move to the body, where they stand until there is a sketch, on three lines at most.
- `chapter_label::section_letter` gives the letter from the place of the section. Nothing is stored, so a move or Undo gives the letters again.
- The names for assistive technology say "Section B of Chapter 3", and an empty section in MARGIN is "Section B". The other section names in MARGIN are still the first words of the text.

**Differences from NEO** (`docs/references/neo.md`). After Z come AA, AB, where NEO starts from A again. The text before the first scene break is section A, where NEO counts it with the chapter card.

**Red, then green.** The unit test of the letters failed on figures, and the application smoke failed with no letter on screen; both pass. The first capture of the Corkboard showed the first words of a long section over the word count; the limit of three lines corrects it, and only the capture shows it, no test.

**Verified here** (development container, debug build). 410 application unit tests, 0 failed; Clippy with `-D warnings`, default and `cards`; `cargo fmt --check`; the application smoke and the keyboard smoke of the default and `cards` builds, equal to the golden files apart from the accessibility line; the Python contract tests except Flatpak.

**Mockup check.** `tests/capture_mockups.py` on Xvfb, 1440 x 900, dark scheme, `cards` build, compared by eye.

| Mockup | Result | Detail |
|---|---|---|
| 01 | CANON GAP | Unchanged by this work; the gaps of the Milestone 8 table stand |
| 15 | CANON GAP | The mockup gives a section a title; its card has a letter (owner decision, 2026-12-26). The other gaps of the Milestone 8 table stand |
| 16 | CANON GAP | The mockup draws a bullet and a title; the line has a letter and the sketch (owner decision, 2026-12-26). The other gaps of the Milestone 8 table stand |

**Not run here.** The core tests (the core did not change), the `fixture`, `page-views` and release smokes, the reference tasks and Flatpak: CI decides. Orca and real GNOME were not checked.

**Next step.** The owner's review of the pull request. Its merge makes a new candidate commit.

## The cards of the Corkboard work as in NEO (2026-12-26)

Requirement IDs: OUT-02, OUT-03, OUT-05, OUT-08, ROW-05. Owner requests, 2026-12-26: a dragged card is visible, a card grows while it is written on, the heads are those of NEO without "Untitled chapter", and a solid line that stands clear of the cards shows where a card will go. It stands on the branch of PR #66 (section letters), which goes first.

**The defect.** The picture of a dragged card was empty. It was taken from a `GtkWidgetPaintable` at the moment of the drag, when the press had left the card waiting for a layout; until that is done the paintable holds no drawing. `Card::picture` lays the card out and draws it itself.

**Changes.**
- *Drag.* The picture is the card at 70 %, leaning, with a shadow. In NEO it has its full size, but there it hides the line under it. Any part of a card at rest can be dragged, its text included.
- *Place to drop.* `drop::line` gives the line: in the middle of the space beside the card, a third of it thick. It is upright between sections and lies between chapters, which are rows. The frame GTK draws round a board that takes a drop is gone.
- *Open card.* `geometry::enlarged` gives its place, over neighbours that do not move. `surface.rs` is the new widget under the cards: it keeps them in the order of the book for Tab, because the open card is drawn last.
- *Heads.* A chapter has its number and words over a rule, with the title under it when there is one; a section has its letter. A chapter without a title is "Chapter 3" beside the page, where it was "Untitled chapter". The Outline and the BOOK pane still say "Untitled chapter".
- *Buttons.* Go to Text moved from every card to the open one, beside New Section, as in NEO. The context menu and Ctrl+Enter are as before.
- *Hover.* `--card-shade-color` made a paper card grey in the dark scheme; the shade is now the ink at 6 %.

**Red, then green.** The empty picture was seen in a capture and in a probe (no render node) before the correction, and the card is there in the capture after it. No automated test covers the picture. The tests of the line, of the place of the open card and the steps of the application smoke (a card grows with the first letter, only one is large, an absent title is not shown) were written with the code and not seen to fail for the lack of it.

**Verified here** (development container, debug build): the application unit tests of the default and `cards` builds, Clippy with `-D warnings` for the default and all features, `cargo fmt --check`, the application smoke and the keyboard smoke of the default and `cards` builds, the Python contract tests except Flatpak.

**Mockup check.** `tests/capture_mockups.py` on Xvfb, 1440 x 900, dark scheme, `cards` build, compared by eye. Open cards, drags and an untitled chapter have no mockup; they were captured with a throwaway script on the same functions, the open card and the untitled chapter in the light scheme too.

| Mockup | Result | Detail |
|---|---|---|
| 01 | CANON GAP | Unchanged by this work: the chapter has a title |
| 15 | CANON GAP | The mockup draws the title beside the number, a band behind the heads and a foot on a chapter; the heads are those of NEO (owner decision, 2026-12-26) |
| 16 | CANON GAP | Unchanged by this work |

**Not run here.** The core tests (the core did not change), the `fixture`, `page-views` and release smokes, the reference tasks and Flatpak: CI decides. Xvfb has no compositor, so the shadow of a dragged card over the board was not seen. Real GNOME on Wayland, Orca and a touch screen were not checked.

**Next step.** The owner's review of the pull request, after PR #66. Its merge makes a new candidate commit.

## A chapter that becomes a section is one section (2026-12-26)

Requirement IDs: OUT-01, OUT-02, OUT-04, OUT-05. Found by the owner in the build with PR #66, #67 and #68: Tab on a chapter in the Outline showed two sections, A and B, and Shift+Tab made one chapter of both.

**Cause.** The text was right: Tab joined the two chapters with one break. The outline was not. A chapter without breaks listed no section, but with the first break it listed the text before it as well. So the text of the chapter above became section A at the moment the other chapter became B. The letters of PR #66 made it plain; the extra line is older.

**Change.** The text before the first break belongs to the line or card of the chapter, as in NEO, with or without sections after it (`manuscript/outline.rs`). It is a section only when it has a sketch, or was made as a section and is still empty: the rule that a chapter without breaks had already. This replaces the decision of the section letters checkpoint that it is always section A.
- `OutlineSection::ordinal` gives the letter; `place.index` still counts every part of the text, so the edits of the session are the same. `OutlineChapter::parts` counts the parts, `OutlineChapter::section` finds one by its place.
- Move Up, Move Down and a drop leave that text at the start of its chapter. Move Up on the first section goes to the end of the chapter above.
- New Section in MARGIN with the caret in that text puts the section right after it.
- The card of a chapter shows the first words of that text in place of a sketch, as the Outline does.
- The file format does not change.

**Red, then green.** `a_chapter_without_sections_takes_another_as_its_one_section` does Tab and Shift+Tab on five pairs of chapters, blank and written: with the old rule it failed with 2 sections for 1, and it passes. Two new tests cover the rule and the drop on a card. The tests of the outline that counted the text as a section were changed with the rule.

**Verified here** (development container, debug build). 1067 core and 410 application unit tests, 0 failed; Clippy with `-D warnings`, default and all features; `cargo fmt --check`; the application smoke and the keyboard smoke of the default, `cards` and `cards,page-views` builds, the first two equal to the golden files apart from the accessibility line; the Python contract tests; the large example book (500 cards, as before). The case of the owner was captured on Xvfb in the Outline and on the Corkboard, with two titled chapters: one section A after Tab, two chapters after Shift+Tab. The title is then the sketch of the chapter, as before this work.

**Mockup check.** `tests/capture_mockups.py` on Xvfb, 1440 x 900, dark scheme, `cards` build, compared by eye.

| Mockup | Result | Detail |
|---|---|---|
| 01 | CANON GAP | Unchanged by this work; the gaps of the checkpoints above stand |
| 15 | CANON GAP | The sections of the mockup are the same, because each has a sketch. The gaps of the checkpoints above stand |
| 16 | CANON GAP | "The supplier" of chapter 2 is the text before the first break and has no sketch: it is on the line of the chapter, not a section (owner report, 2026-12-26). The other gaps of the checkpoints above stand |

**Limits.** When the sketch of that text is emptied, its line goes and the letters after it move back by one; before, this happened only in a chapter with no other section. Real GNOME on Wayland and Orca were not checked.

**Next step.** The owner's review of the pull request. Its merge makes a new candidate commit.

## One close request closes the window (2026-12-26)

Requirement ID: FR-68 (parent FR-12). Owner report, 2026-12-26: on closing the application a white panel stays, with no header bar and no buttons, and only Alt+F4 closes it.

**The defect.** With nothing left to save, `wait_clean` answers at once, so `close_book` took the page down and called `window.close()` while GTK was still in the `close-request` signal. GTK ignores a nested `close()`, and the handler then answered `Stop`: the window stayed with an empty stack. The second request found no book and closed it.

**Change.** `connect_close_request` answers `Proceed` when the book is gone by the time `close_book` returns. A close that has to wait for a save, or for the author's answer, works as before.

**Red, then green.** Three steps of the application smoke send one close request to a window with an open book: a saved book, a book with unsaved text, and 'Close Without Saving' after a failed save. The first timed out waiting for the window to close before the change; all three pass after it. The earlier scenarios returned to the library before they closed the window, so none covered this.

**Mockup check.** Not made: no screen changes.

**Verified here** (development container, debug build, default features): the application unit tests, the application smoke, equal to the golden file apart from the accessibility line, the keyboard smoke, Clippy with `-D warnings`, `cargo fmt --check`, the documentation and packaging contract tests.

**Not run here.** The core tests (the core did not change), the `fixture`, `cards`, `page-views` and release smokes, and Flatpak: CI decides. The panel was reproduced as a window that stays open on Xvfb, not seen on real GNOME.

**Next step.** The owner's review of the pull request, and a check on real GNOME. Its merge makes a new candidate commit.

## The buttons of the open card follow the HIG (2026-12-26)

Requirement IDs: OUT-02, OUT-03. The owner asked for a check of Go to Text and New Section on the open card against the GNOME HIG. The rules were read in the source of the HIG (`developer.gnome.org-hig`, revision 97028ea).

**Findings.** Right: a label without an icon, short labels, the same commands in the context menu and on keys. Wrong: the outlined pill (the HIG keeps the pill for the primary action of a view in open space), two widths side by side, a height of 26 px, no access key.

**Changes.** The buttons have the standard Libadwaita shape in the ink of the card, one width, that of the longer label, and 34 px of height. Alt+T and Alt+N are their access keys, in Italian too. The catalogs ask for a context where a label with an access key has a twin without one, so the menu entries and tooltips have the context "command". The buttons are still not stops of Tab, which goes to the next card (OUT-03).

**Red, then green.** The new step of the application smoke failed on the old buttons (81 and 100 px wide) and passes on the new ones.

**Verified here** (development container, debug build): 428 application unit tests of the `cards` build, Clippy with `-D warnings` for the default and all features, `cargo fmt --check`, the application smoke and the keyboard smoke of the `cards` build, the Python contract tests except Flatpak. The two access keys were pressed in a capture run: Alt+N made a section and Alt+T went to the text.

**Mockup check.** No mockup shows an open card. It was captured at 1440 x 900 on Xvfb, before and after, in the light and the dark scheme. Mockup 15 has no open card and was not captured again.

**Not run here.** The core tests (the core did not change), the `fixture`, `page-views` and release smokes, the reference tasks and Flatpak: CI decides. High contrast, real GNOME on Wayland and Orca were not checked.

**Next step.** The owner's review of the look.

## A smoother way to the page of a new chapter (2026-12-26)

Requirement IDs: DOC-04, UX-17, PAG-01. Owner request of 2026-12-26, after PR #67.

**What was seen.** Positions of the page logged at each change of the scroll, from a real run under Xvfb. The scroll of GTK took about 180 ms and covered 22 % of the way in its first frame (386 of 1682 px in a long chapter), which reads as a jump. The page views had no motion at all: one step of 1010 px.

**Change.** `page_glide.rs` is a new module: one animation of `motion.page` (500 ms, ease-in-out; new token, values assumed) that starts and stops at rest. Both views use it for the page of a new chapter. Its end is read again at each frame, because the text above can still be laid out. A key, a move of the caret or the wheel ends it. With animations turned off the page comes at once. Jumps to a chapter are as before.

**Red, then green.** `assert_glide` in `smoke/new_page.rs` asks for a way that never goes back, in six steps or more, whose first and last visible steps are under 15 % of it. With the glide switched off it failed in the continuous view (first step 23 %) and in the page view (one step). A second check types during the glide and finds the page there within 100 ms; it was written with the change and not seen to fail. Eight copies at once passed.

**Limits.** Smoothness was measured by positions, not watched: Xvfb has no display to look at. Not checked on real GNOME on Wayland. Turning animations off was not exercised by a test.

## The size of the page is a choice in Preferences (2026-12-26)

Requirement IDs: EDT-06, PAG-04, OPT-04 (the page size only); FR-27, FR-28, FR-29. Owner request, 2026-12-26: a choice between 6 × 9 in and 13.5 × 21.5 cm in Preferences. The page views were A4 and the PDF 6 × 9 in, so the page on the screen was not the page of the PDF.

**Changes.**
- `page_format::PageFormat` in the core holds the two sizes. `Library::page_format` and `Library::set_page_format` keep the choice in `page.toml`, a file of its own: an older build refuses a `library.toml` with a key it does not know, and would lose the feature flags. Reading and replacing such a file is now in `storage/settings_file.rs`, which `custom-words.toml` uses too.
- `Composition::new` takes the size, so the preview and the PDF have it. The margins of the PDF are the same for both sizes.
- The page views take the shape of the size and stay as wide as `page.width`. A change sets the pages again at once and keeps the caret in sight.
- Preferences has a new page, Page, between General and Features (bible 6.9).

**Decisions assumed** (reversible): 13.5 × 21.5 cm is the default, so a PDF exported without a choice is no longer 6 × 9 in; the choice is one for the whole library, not for each book; it is stored in the library, where OPT-04 puts the pages among the settings of a device, because it also decides the PDF. A zoom that fits the page to the window was left out: the owner is not sure of it.

**Evidence.** Development container, debug build, synthetic data. 1071 core and 446 application unit tests (`cards,page-views`), 0 failed. `tests/check_pdf.py` exports both sizes: 382.677 x 609.449 pt and 432 x 648 pt, fonts embedded, the preview the same as the PDF. The application smoke of the default, `fixture` and `cards,page-views` builds, the Italian smoke, the keyboard smoke of the default and `cards,page-views` builds, Clippy with `-D warnings`, rustfmt, the Python contract tests. A new smoke scenario chooses the size in Preferences with the pages on screen, and damages the file to see the choice go back. The tests were written with the code and not seen to fail for the lack of it.

**Mockup check.** Xvfb, 1440 x 900, dark scheme, compared by eye.

| Mockup | Result | Detail |
|---|---|---|
| 21 | Not captured again | The switcher has one more button, Page, as the mockup draws |
| 22 | CANON GAP | The page and its place in the switcher match. It has the group Page Size, which the mockup does not have; the groups of the mockup are Milestone 13 |
| none | Page views, preview | No mockup. Single pages, facing pages in both sizes and the preview were captured, the page views also in Italian |

**Open.** At 100 % a page is 1147 px high (1080 px for 6 × 9 in), where A4 was 1018 px, so less of it fits in a low window. The screen and the PDF have the same shape but not the same line breaks: the font and the margins differ.

**A red smoke, not of this change.** The `fixture` smoke failed once in CI with "the book did not close" ([run](https://github.com/paolo-santucci/stesura/actions/runs/51948804031), first attempt) and passed when it was run again. The likely cause is a slow disk: the application waits two seconds for the text and then asks whether to discard it, as it should, and the smoke never answered. With every sync slowed by 0.7 s for four seconds the same failure came in 2 of 6 runs. The smoke now answers Cancel and asks again, for ten seconds as before: 5 of 5 slowed runs pass. That the disk of CI was slow at that moment was not observed.

**Not run.** The Flatpak build, the release profile, Orca, real GNOME on Wayland.

**Next step.** The owner's review of the pull request.

## The page stays still under the first letter of a new chapter (2026-12-26)

Requirement IDs: DOC-04, UX-17. Found by the owner in the build with PR #72: the page of a new chapter came to its place, then went down a little when writing started.

**Cause.** An empty last chapter has no character to tag, so the space above it is held by the chapter before. The first letter gives the chapter a paragraph of its own, which takes that space over. Every line stays at its place in the text, but GTK holds the scroll by the top of a paragraph, so the page went down by the space: 359 px at 100 %, 537 px at 150 %. With real keys (xdotool) in the continuous view it happened in 23 of 24 runs, for a short and a long chapter before it. The fault is older than PR #72, whose check typed only during the glide.

**Change.** `sheet_fill::pass_last_gap` moves the space from one paragraph to the other inside the edit, not on a later idle, so that it is never there twice. `ManuscriptView` then keeps the scroll value while GTK lays the edit out (250 ms, one allocation at least). It lets go when the author turns the wheel, when a chapter is asked for, or when the caret would be out of sight. The same holds when the last letter is deleted, and for Undo and Redo.

**Red, then green.** `stays_still_under_the_first_letter` in `smoke/new_page.rs` reads the scroll at each frame drawn, for the first two letters, their deletion, Undo and Redo. Without the change it failed (333 for 692); with it, eight copies at once passed. With real keys, 96 of 96 runs ended where they started, in the continuous, single-page and facing-page views, in windows from 1100 x 700 to 2560 x 1500. The page views were still before the change too.

**Limits.** Checked under Xvfb, not on real GNOME on Wayland. Input methods that compose (IBus) were not tried.

## The scope of Milestones 13 to 15 is agreed (2026-12-26)

Requirement IDs: UX-05, LIB-04, EDT-04, COV-01, COV-03, GOA-01, GOA-02, LNG-01, LNG-07, EXP-05, OPT-01, OPT-04, DAT-05, STO-06, STO-07, PKG-05; FR-31, FR-32, FR-34. Documents only: no code changed, and no implementation of these milestones is authorised yet.

**Decided by the owner.** Fifteen questions and three contradictions between the documents, listed with their answers in `docs/specs/lp-20261226-m13-m15-clarification.md`. Three answers differ from the recommendation: abstract covers as in NEO, a page that follows the system style, and painted covers in the standard package, which brings the network permission in Milestone 14.

**Changes.** Specification v0.6; the 1.0 specification and the plan have the agreed scope, the new Milestone 14S for screenplays and the freeze of the file format at the end of Milestone 13; new mockups 18, 19 and 29 with abstract covers, approved by the owner and drawn with the cover code of NEO; the design bible, the mockup index, the format page and the known limitations follow.

**Where the build differs today.** It counts an elision as two words, opens on Paper whatever the system style, and shows no Undo for a deleted book because it cannot delete one. These are work for Milestone 13.

**Not settled.** The KDP size 5.5 x 8.5 was taken from NEO's list and not checked with KDP. The technical points T-1 to T-6 need experiments.

**Next step.** The owner's check of Milestone 12 on real GNOME; then lane 13-A.

## Milestone 13 mockup check: the look of the page (2026-12-26)

Requirement IDs: UX-05, UX-06, UX-10, UX-14, EDT-04, EDT-06, EDT-07, OPT-02, OPT-05, KEY-06.

**Means of capture.** `tests/capture_mockups.py --only 04,05,12,21,22,23` ran the debug build with `cards,page-views` (21 with `fixture`) under Xvfb at 1440 x 900 and drove it with the keyboard, on synthetic data. Each capture was compared with its mockup by eye. Under Xvfb there is no compositor and no Inter: square popovers and the typeface of the interface are the environment, not the application. The captures `about`, `pages`, `fullscreen` and `preferences-shortcuts` have no mockup and were looked at too.

| Mockup | Result | Detail |
|---|---|---|
| 04 | CANON GAP | Night sheet, desk, ink and Gelasio match. The drop cap is only in the page views (T-3). Sentence focus is Milestone 14, so the text is not dimmed. |
| 05 | CANON GAP | Light sheet and desk, light window and both panes match. The drop cap is only in the page views (T-3). Parts and Dedication are lane 13-D; the panes keep the deviations recorded for mockup 01. |
| 12 | CANON GAP | The groups and their order match. Added: Follow System, Check Spelling, Format, Chapter, Preview. Absent: Focus Mode and Typewriter Scrolling (Milestone 14), Snapshots… (lane 13-G). |
| 21 | CANON GAP | The four pages of the switcher match in name and order. One group with the modules that exist (OQ-09). |
| 22 | CANON GAP | Profile, Body Font, Drop Cap, Text Size and the group Typing match. Added: Page Width, Page Size, Brighter Interface, Smart Typography, Preview and PDF. The drop cap has the names of EDT-04 instead of the name of a font. Typewriter Scrolling is Milestone 14. |
| 23 | CANON GAP | The standard shortcuts dialog of Libadwaita with its own grouping, as in Milestone 12. |

## Milestone 13, lanes 13-F and 13-H: the page, Preferences, full screen and About (2026-12-26)

Requirement IDs: UX-05, UX-06, UX-07, UX-10, EDT-01, EDT-02, EDT-04, EDT-06, EDT-07, OPT-02, OPT-04, OPT-05, KEY-06, SEC-02; FR-31. Gaps G-20 and G-21 of the plan.

**The owner check of Milestone 12 on real GNOME is open.** The plan puts it before this milestone. The owner chose on 26 December 2026 to go ahead with all the remaining milestones without it. It stays open and is not counted as passed.

**Changes.**
- *The page.* Until the author chooses, the page follows the system style; Paper, Night and Light are in the main menu and in Preferences. Brighter Interface has two switches, one for writing and the library, one for the other views and the panes. Text size and page width are choices.
- *Fonts.* Six body fonts and the fonts of the drop cap are in `data/fonts`, with licences, sources and checksums. The page, the preview and the PDF use the same files. iA Writer Quattro is shipped as Stesura Quattro: two of its files declare a wrong weight and were corrected, and its licence keeps the name for unchanged files.
- *Drop cap.* Three styles, on single and facing pages, in the preview and in the PDF. The lines beside it are typeset for their width, and the first lines stay on one page.
- *Typing.* Markdown emphasis, and smart typography by language (`stesura_core::typing`). Each correction is one Undo step that gives back what was typed. The habits of the book win over the language. Non-breaking marks can be shown.
- *Preferences.* The pages General, Page, Features and Shortcuts.
- *Window.* Full screen with F11, Keyboard Shortcuts and About in the main menu. About has the release notes and the licences of the fonts. A dialog opened from the menu gives the keyboard back to the text.
- *Where settings are.* Font, drop cap, page size and chapter headings are in the library (`page.toml`). The look of the page (`page-look.toml`) and the panes, the page layout and the zoom of each layout (`window.toml`) are in the settings folder of the computer. A damaged file is left alone and the defaults are used. `src/ui/layout_memory.rs` writes the last one when a book is left.
- *Word count.* An elision is one word with the next, by the rules of 26 December 2026.
- *Tests.* The smoke scenarios and the keyboard smoke have settings folders of their own, so that a run neither reads nor changes those of the person who starts it.

**Decisions assumed** (reversible, `CANON GAP` in the design bible): the drop cap is not drawn in the continuous view; Smart Typography has a switch, on by default; Format and Chapter are submenus, because the menu had become too long; Follow System is an entry of the menu; the Shortcuts page is a list to read; the next book opens in the page layout of the last one, a new book included.

**Evidence.** Development container, debug build, synthetic data. 1122 core and 459 application unit tests with `cards,page-views`, 0 failed. The application smoke of the default, `cards`, `fixture` and `page-views` builds, each equal to its golden file apart from the accessibility line, and the keyboard smoke of the same four (`cards` and `fixture` before the last change, the memory of the window). Clippy with `-D warnings` for the four builds and with both modules, rustfmt, the Python contract tests, `tests/check_pdf.py`, the reference tasks of the debug build, the check of the licence lists. The tests were written with the code, and most were not seen to fail for the lack of it.

**Mockup check.** The section above.

**Not done.** The link for donations in About and in AppStream: its address is not known, and the owner must give it (UX-10). The language and the size of the interface (OPT-02): the language comes with LNG-01 in lane 15-E, the size has no lane. The opening of new books (OPT-02) is lane 13-B. The zoom of the views other than the page follows the page and is not kept apart (EDT-06). Focus Mode and Typewriter Scrolling are Milestone 14.

**Not run.** The Italian smoke, because the container has no Italian locale; CI runs it. The Flatpak and the release profile here. Real GNOME on Wayland, Orca, IBus. Full screen was asked for with the key, but Xvfb has no window manager, so the result was not seen.

**Limits.** Many corrections while typing use the 50 steps of Undo faster. A selection over the drop cap is painted on its first line only.

**Next step.** The owner's review of the pull request; the other lanes of Milestone 13.

## Milestone 13 library mockup check: the folder, the first start and the bookshelf (2026-12-26)

Requirement IDs: LIB-01, LIB-02, LIB-03, LIB-04 (without Duplicate), LIB-06, COV-01, STO-04, STO-12, PKG-04, OPT-02, OPT-04, UX-11 (LP Milestone 13, lanes 13-A, 13-B and 13-C; gaps G-22 and G-23). The owner asked to implement the remaining milestones directly (2026-12-26). The owner's check of Milestone 12 on real GNOME was not made and stays open.

**The library folder (13-A).** The first start proposes `Stesura` in the documents of the author; in the sandbox the folder comes from the file chooser portal. `start.toml`, in the settings of the device, remembers it. Preferences changes it: Stesura says that the books stay where they are and offers to copy them. A folder that is not there gives a page with Try Again and Choose Folder…, and no new library is made in its place. A library of an earlier build, in the hidden folder of the sandbox, opens as before, with a banner that offers a visible folder. The shelf and the open book are read again every 10 seconds and when the window gets the focus; an open book without unsaved text takes the new version, and one with unsaved text goes through the choice that existed already.

**The first start (13-B).** Four pages: name, first view of a new book, look of the page with a live sample, folder. Every page can be passed with Enter. The choices are in Preferences afterwards.

**The bookshelf (13-C).** Shelves with names, search by title and author, details, rename, a new cover, a deletion with Undo. Books and shelves move by drag, by menu and by key. A new book opens at once, untitled. Ctrl+Plus, Ctrl+Minus and Ctrl+0, also in the main menu, give the covers one of six sizes from 75 % to 200 %, which `window.toml` keeps for this computer, beside the zoom of the page layouts; no milestone had this part of LIB-06. The covers are a port of `covers.js` of NEO at `f559fd1` (MIT): the same seed gives the same cover, and the title is real text. `shelves.toml` keeps the shelves; `docs/FILE-FORMAT.md` describes it, `author`, `cover_seed` and `deleted-books/`.

**Point T-1, the portal.** Observed in the installed Flatpak in CI ([run](https://github.com/paolo-santucci/stesura/actions/runs/51989274931), commit `cd5b364`, `flatpak/check-portal-folder.py`): in a folder of the document portal an atomic replacement works, a saved book is read back, and a change from outside is seen. Read in the source of xdg-desktop-portal and GLib, versions 1.18 to 1.22 of the first: `flock` answers ENOSYS there, so the lock of a book falls back to a local one, which does not hold against another computer; inotify does not see a change from outside, hence the 10 seconds; the trash portal refuses such a folder. The deleted book then goes to `deleted-books` in the library, and a toast says so.

**Open for the owner.** LIB-04 and STO-12 say that a book stays in the library when the trash is not available. The build keeps it in `deleted-books` instead. The question is with the owner; the requirements were not changed.

**Means of capture.** `tests/capture_mockups.py --only 18,19,20` on Xvfb, X11 without a window manager, in the development container: 1440 x 900 for the shelf, 660 x 640 for the first start, debug build, compared by eye.

| Mockup | Result | Detail |
|---|---|---|
| 18 | CANON GAP | Header, shelves, tiles, covers and word counts match. The heading of a shelf has a small arrow that opens its commands (bible 6.6). Absent because they come later: New screenplay (Milestone 14S), the goal bar (Milestone 14). The seeds differ, so the covers do |
| 19 | CANON GAP | As 18, in the dark scheme |
| 20 | CANON GAP | Heading, sample, two rows, Continue and dots match. The fonts are those the owner decided, not those of the mockup; the other three pages have no mockup (bible 6.9) |

Mockup 29 was compared with one build, not kept, that drew the covers from the seeds of the mockup: the seven pictures and the seven type layouts are the same. The lower part of the second row was outside the window.

**Evidence.** Development container, debug build, synthetic data. The application smoke has two new scenarios: Bookshelf (new, rename, cover, shelves, order, search, zoom, delete, Undo, a change from outside) and Start (first start, next start, missing library, another folder). The keyboard smoke makes a book with the button and with Ctrl+N, opens one, searches, and recovers a save. It found a defect: Escape left the focus nowhere useful when the search closed; now it goes to the book that was found. 424 application unit tests, Clippy with `-D warnings`, rustfmt and the Python contract tests passed. The core tests ran in CI. The scenarios were written after the code they test and, apart from that defect, were not seen to fail.

**Limits.** Books are read on the main thread, so a slow disk holds the window while the shelf is built. NFR-04 (recorded, not gated): window build p95 65.4 ms bare and 144.3 ms with 20 entries on this host. Not checked: real GNOME on Wayland, the real file chooser portal with an author in front of it, Orca, high contrast, a first start by keys only from a script.

**Next step.** The section below, then the other lanes of Milestone 13.

## Milestone 13: deleted books go to the system trash (2026-12-27)

Requirement IDs: LIB-04, STO-12, PKG-04.

**Decision of the owner (2026-12-27).** The Flatpak has a fixed permission on one folder, `Stesura` in the documents of the author (`--filesystem=xdg-documents/Stesura:create`), so that the system trash takes a deleted book. LIB-04 and STO-12 stay as they were. This replaces the folder `deleted-books` of the section above, which is removed.

**Changes.** The first start in the sandbox proposes that folder, as outside it; without the permission it asks for one, as before. When the file chooser gives the same folder through the portal, Stesura uses its own path. In any other folder of the portal the trash still refuses the book: it comes back on the shelf, whole, and a toast says that the folder has no system trash.

**Evidence.** `flatpak/check-portal-folder.py` runs in the installed Flatpak in CI on both kinds of folder. Its result is recorded on the pull request. The shelf scenario of the smoke checks that a refused book stays whole.

**Limits.** The choice of the same folder in the real file chooser was not tried. An older desktop portal does not tell the real place of a folder: there the author who chooses `Documents` by hand gets a folder without the trash.

**Next step.** The other lanes of Milestone 13.

## Page kinds and Parts (Milestone 13, lane 13-D, 2026-12-26)

Requirement IDs: DOC-04, DOC-05, TIT-06, ROW-04, GOA-01 (which pages count), D-12; FR-31. Gaps G-17 and G-18 are closed.

**Open before this lane.** The plan asks for the owner's check of Milestone 12 on real GNOME before Milestone 13. It was not made: on 2026-12-26 the owner asked to implement all the remaining milestones directly. The check stays open.

**Changes.**
- `page_kind` in the core has the eleven kinds, their groups, their numbers and the place the application proposes for a new page. Adding a page, changing its kind and restarting the numbers in each Part are each one history step, written through the journal. The Contents take no text, and a page with text cannot become the Contents, so no change of kind hides a word. Only pages of the story have sections.
- The PDF and the preview set every kind: Parts and titles on pages of their own, Dedication and Epigraph without a heading and centred, Contents with page numbers.
- BOOK has the split button with the menu of the other ten kinds, Page Kind… in the menu of a row and, on a Part, Restart Chapter Numbers in Each Part. A page placed away from the caret's chapter is named in a toast with Undo, and its row is scrolled into view.
- `page_stand_in` gives the words in the place of an empty Dedication and of the Contents, in the continuous view and in the page views. They are never in the text.
- The total and the corner count the words of chapters, unnumbered chapters, prologue and epilogue only.
- The format of the kinds is in `docs/FILE-FORMAT.md`. The first amendment of ADR-15 (above) was approved by the owner on 2026-12-26.

**A defect found by the captures, older than this lane.** When another page became the first of the book, the page that was first got no space above it, so two sheets touched. `buffer_render/apply.rs` now looks for such pages after each structural step. Red first: the check of the buffer test failed with `page at 15` for a chapter moved to the front, and the new smoke scenario failed with two sheets that overlapped; both pass.

**With the look of the page (PR #80), 2026-12-27.** The two lanes met in the composition of the PDF, the page views and the heads. The drop cap opens only the pages of the story: a Dedication, a Copyright page or a Part has none, on the screen and in the PDF. "Chapter titles only" holds for every page with a title. Tests: `only_the_pages_of_the_story_have_the_initial`, `a_page_outside_the_story_has_no_initial`. The place of a character on the pages is now the nearest pixel, not the one before: a line a hair short of a whole pixel made the smoke of the drop cap fail.

**Two menus without their last entries, 2026-12-27.** Captures taken again after the merge showed the menu of a row without "Move to Darlings": its items were built again at each opening, and GTK kept a height too small for them. The list of Page Kind… had the same defect from the second time on. The items of the row menu stay as they are, and the list is a new popover each time; the smoke `the_list_of_kinds_opens_whole_each_time` opens it three times. Mockups 06, 07 and 08 were captured again on the joined build, with the same results as below.

**With the bookshelf (PR #76), 2026-12-27.** The words under a cover counted every page, so they would have differed from the open book. `Library::book_words` counts the story only; red first with `the_words_of_a_book_are_those_of_its_story` (5 for 3).

**A defect found by the keyboard smoke.** On a Part the menu of a row gave the focus to the entry for the numbers, which had just appeared, instead of Rename, so the arrow keys started from the wrong place. The menu now gives the focus to its first item. The new step failed before (the keys reached Move to Darlings) and passes now.

**Decisions assumed** (`CANON GAP` in the bible, 6.3): where the list of Page Kind… opens; the item for the numbers of the Parts; the look of the Contents and of centred pages.

**Known limits.** In the page views the Contents stop at the end of the page; the continuous view, the preview and the PDF show all of them. The order of the pages is proposed and not enforced. Checked under Xvfb: not on real GNOME on Wayland, with Orca or with input methods that compose.

### Milestone 13-D mockup check

**Means of capture.** `tests/capture_mockups.py --only 06,07,08` on Xvfb, 1440 x 900, dark scheme, debug build with `cards,page-views`, on a synthetic book with two Parts; compared by eye. The container has neither the fonts nor the blue accent of the mockups, and Xvfb has no compositor, so menus have no arrow, shadow or round corners there.

| Mockup | Result | Detail |
|---|---|---|
| 06 | deviation fixed | Xvfb capture: the ten kinds in three groups, Parts with their title in italics; the menu stood over the page and the arrow was 24 px wide, now it stands over the pane and the arrow is 36 px. GTK centres the headings of the groups. Search in the header is lane 13-E and the drop cap 13-F |
| 07 | deviation fixed | Xvfb capture: the sheet of the Dedication touched the next one (see above). Row, centred prompt, toast and Undo as drawn; MARGIN follows the new page, where the mockup keeps chapter 3 |
| 08 | matches | Xvfb capture: Page Kind… under Rename. Export Chapter… comes in M15 |

The Contents, a Part, the Page Kind… list and the Corkboard with a Dedication and Parts have no mockup; they were captured and looked at.

## Snapshots and backups (2026-12-26)

Requirement IDs: STO-06, STO-07, STO-08, STO-09, NOT-06, BEN-15; FR-31 in part. Lane 13-G. Owner request, 2026-12-26: implement the remaining milestones.

**Order of the gates.** The plan puts the owner's check of Milestone 12 on real GNOME before Milestone 13. It has not been made. The owner chose to go ahead, so it stays open here, and MC-01 of Milestone 13 with it.

**What it does.**
- `storage/snapshots.rs` keeps a snapshot of the manuscript in the `history/` folder of the book: `book.toml`, a SHA-256 for every chapter, and only the texts no other snapshot holds. The record is written last. Before a snapshot goes, the texts only it holds are copied into one that needs them, so the others stay whole.
- Ctrl+S takes one. The session takes one before the first change of a writing day, which starts at four in the morning (`writing_day.rs`), and one before each restore. Those two kinds go after 30 days; the manual ones stay until the author deletes them.
- A restore is one entry of the history, for a chapter or for the book. It goes through a new journal operation, `replace`. A chapter that the snapshot does not have goes to the Darlings.
- The list is beside the Darlings. A snapshot is read on the sheet with the words the book has lost marked (`comparison.rs`), and a passage of it can go to the Darlings.
- `storage/backup.rs` writes one ZIP a day of the library without the snapshots, reads it back before it gets its name and keeps 14 for each device. A file that does not answer within 20 seconds is left out and the archive is named incomplete. `backups.rs` runs it off the main thread, two minutes after the start and then every hour. Preferences, General, choose the folder.
- Splitting and merging chapters lost the keys of `book.toml` that this build does not know. They keep them now, like every other change.

**Decisions assumed** (reversible): the name of an archive has a random code for each device, kept in the configuration of the application; a snapshot holds the manuscript and not the notes, the Darlings or the sketches; a snapshot that the trash refuses is deleted for good only after an alert; a library opened with `--library-dir` gets no backups. New dependencies: `sha2` and `zip` (deflate only, in Rust).

**Evidence.** Development container, debug build, synthetic data. After the merge of `main` with pull requests #76, #77, #80, #82 and #83: 1234 core tests (1230 of them unit tests) and 454 application unit tests, 0 failed. The application smoke of the default, `fixture`, `cards` and `page-views` builds, equal to the golden files apart from the accessibility line, with two new scenarios for the snapshots and the backups; the keyboard smoke of the default build, with a new step; Clippy with `-D warnings` for the default, `cards` and `page-views` features; rustfmt; the Python contract tests.

BEN-15 is one step: Ctrl+S, pressed by the keyboard smoke. A test unpacks an archive and opens the library in it. Tests interrupt a snapshot, a removal, a restore and a backup at each of their steps. The tests were written with the code; only that of a restore with nothing to do was seen to fail first.

**Mockup check.** `tests/capture_mockups.py` and a script on the same functions, on Xvfb, dark scheme, compared by eye. After the merge of `main` the reading page and Preferences were captured again.

| Mockup | Result | Detail |
|---|---|---|
| 12 | CANON GAP | "Snapshots…" is the first entry of its group, without a key, as drawn. The other gaps of the checkpoints above stand |
| 17 | Matches as before | With the MARGIN pane closed nothing changed. Open, it has the section Snapshots |
| 22 | CANON GAP | The group Backups is not in the mockup (bible 6.9) |
| none | The list, the reading page | No mockup (CANON GAP, bible 6.7). Captured at 1440 x 900, and the reading page at 360 x 760 without overflow |

**Open.**
- The folder chooser was not used through the document portal, and the trash was not seen to work: the container has none, so the smoke took the way of the alert.
- Q-05: snapshots are outside the backup, as STO-06 says, so losing the library folder loses them.
- MC-04, the freeze of the file format, is the last change of Milestone 13, in lane 13-D.

**Not run.** Flatpak, the release profile, the licence audit (`cargo deny`), the Android build, Orca, real GNOME on Wayland: the first four are left to CI.

**With the library folder and the page look.** The backups belong to the library that is open and use the folder chooser of `library_folder.rs`; `backup.toml` is beside the other settings of the computer. The reading page follows the profile, the font, the size and the width of the page. `--check-library-folder`, which CI runs in the sandbox on a folder of the document portal, now also takes, reads and deletes a snapshot and makes a backup.

**With the kinds of page (PR #77).** A snapshot keeps the kind of every page, names the pages as the book does and counts only the words of the story. Restoring the book gives the kinds back; restoring one page keeps its present kind, unless it has become the Contents, which would hide its words. "Restart Chapter Numbers in Each Part" is a setting of the book and stays as it is. In the reading page a Dedication is not centred.

**Merge.** On 27 December 2026 the owner allowed every pull request of the remaining milestones to be merged when its checks pass.

**Next step.** Lane 13-E, then the freeze of the file format.

## Find and Replace (Milestone 13-E, 2026-12-26)

Requirement IDs: FIND-01, BEN-10, NAT-04, NAT-09; gap G-19. The scope is `docs/specs/lp-20261226-m13-m15-clarification.md` §4. The owner's check of Milestone 12 on real GNOME, which the plan asks for before Milestone 13, is **not done and stays open**; the owner chose to go ahead without it.

**Core.**
- `manuscript/search.rs` finds a text in the whole manuscript, titles included, chapter by chapter, so no hit crosses a chapter. Without Match Case it folds case; composed and decomposed letters are the same, soft hyphens do not count, a straight quote or a plain space also finds the curved or non-breaking one.
- `ChapterDocument::replace_in_place` gives the new text the look of the first character it replaces and leaves content this build does not edit alone.
- `EditingSession::replace_hit` and `replace_every_hit` look for the hits again before they write. Each is one history entry, whatever the number of chapters.

**Interface.** `find_bar` (widgets), `find_tools` (behaviour), `find_marks` (tags of the hits, at most 5 ms in a row), `find_origin` (the way back), `title_marks` (hits in the headings). The behaviour is in the bible, 6.1. Marks are never part of the session, the history or the files. The continuous view and the page views both draw them. The search button of the header, Ctrl+F, Ctrl+H, Ctrl+G and Shift+Ctrl+G are in the shortcut table.

**Decisions assumed** (reversible): Match Case and Whole Words are in a menu after the arrows, because mockup 10 shows no place for them; hits go around the ends of the book; a selection of up to 100 characters inside a paragraph becomes the words to find; Notes and Darlings are not searched, as agreed.

**Red, then green.** The core tests (10 for the search, 4 for the replacement in place, 7 for the session) were seen to fail first. Most of the window scenario was written after the code. Faults found while testing, and fixed:
- The first letter typed right after Ctrl+F was lost at times: during the first frame of the slide of `GtkSearchBar` the field has the focus but is not mapped. The bar now opens at once. Seen red in the window smoke.
- The first fix for it, no transition, left 80 px of empty room under the header with the bar closed. The keyboard smoke of the `cards` build found it, by a drag that missed. Seen red in the window smoke, then fixed with a slide of zero length.
- With the focus in the text, the next hit was shown but not selected: the caret was placed first and the selection made after, and X11 told of the dropped selection late. The hit is now selected in one step. Seen red.
- With minimise and maximise buttons the header with the search button needed 395 px, more than a narrow window has, and Libadwaita warned. The button now goes away below `breakpoint.compact`, as in mockup 27; the keys stay. Seen red in a new smoke step.
- The Flatpak run in Italian failed at the first push ([job](https://github.com/paolo-santucci/stesura/actions/runs/51993469965/job/160756872537)): the page scenario of the smoke waited for a heading with the English words "Chapter Two". The same failure was seen here with a `page-views` build in Italian, which passes after the correction. The application was right.
- The test that pins the list of actions, and the smoke that kept Find out until this milestone, were changed on purpose.

**Performance.** Release profile, 1,203,960 characters, 28,000 hits: find 11.7 ms, replace all 400 ms, in memory. No baseline: the function is new. The search runs at each letter without a delay.

**Verified here** (development container, debug build, synthetic data): the workspace tests, default (411 application, 1094 core) and all features (459 and 1103); after the last interface fixes the application tests again, the core not having changed; the application smoke of the default, `cards`, `fixture` and `page-views` builds against their golden files; the Italian smoke; the keyboard smoke of the default, `cards` and `page-views` builds; the reference tasks, BEN-10 in 4 steps of 4; Clippy with `-D warnings`, default and all features; `cargo fmt --check`; the Python contract tests.

**Not run.** The release profile and Flatpak (CI decides), Orca, high contrast, real GNOME on Wayland, a real input method.

**Known limits.** Typing over a selected hit takes two Undo steps, as typing over any selection does in this build. Below 600 sp the bar opens only from the keyboard.

**Merge with main (2026-12-27).** Lanes 13-F, 13-H, the library lane, 13-D and 13-G (pull requests 80, 76, 82, 77 and 78) are merged in. A page can now have a title without a number over it, and the mark of a hit in a title starts from the title itself (unit test). The page views now have a drop cap, which no mark of a hit covered: a hit on the first words of a chapter has a mark behind the large letter too, in the size of the letter, and the letter takes the ink of the hit. Seen in captures of a `page-views` build, not covered by an automatic test. The owner allowed the merge of the pull requests of the remaining milestones once their checks pass (2026-12-27).

**A check that was too early.** The window smoke read the height of the open bar before the frame that gives it one. It failed in three CI jobs ([one](https://github.com/paolo-santucci/stesura/actions/runs/52036205871/job/160894993148)), never here; it now waits for the frame. The release build passed it here three times in a row.

**Length of the keyboard smoke.** With the steps of Find the run of the `cards` and `page-views` build reached 60.0 s in CI, over its limit of 60 s ([job](https://github.com/paolo-santucci/stesura/actions/runs/52036205871/job/160894993155)). The limit stays. The steps of Find wait for two saves instead of four, and the keys of the fixture are checked on the report of the whole run instead of after a wait of 2 s, which also finds a later action. Here the same run went from 57.3 to 54.3 s (debug build).

**Next step.** The other lanes of Milestone 13.

## Milestone 13-E mockup check (2026-12-26)

**Means of capture.** `tests/capture_mockups.py --only 10` on the debug build in the development container: Xvfb, 1440 x 900, dark scheme, compared by eye. The bar was also captured at 360 x 640 in English and in Italian and at 1024 x 600, light scheme, and mockup 15 again with the bar closed.

| Mockup | Result | Detail |
|---|---|---|
| 10 | CANON GAP | Regions, order, labels, the number in the field, the two rows and the pressed search button match. One more button, the menu Search Options (Match Case, Whole Words), which the scope asks for and the mockup does not have; decision of 2026-12-26, assumed. The accent is that of the system, as the bible asks. In the continuous view the mark is as high as the line, not as the letters. Captured again after the merge of main on 2026-12-27, with the page font of lane 13-F: the same result. The drop cap is not in the continuous page, a limit of that lane; the page views have it |

## Milestone 13, lane 13-F: the size of the interface and the zoom of each view (2026-12-26)

Requirement IDs: OPT-02, OPT-04, EDT-06, OUT-02. Closes two of the points that the checkpoint of lanes 13-F and 13-H lists as not done.

**Changes.**
- *Interface Size.* Preferences, General: 90, 100, 110, 125 or 150 % of the text size of the system, kept on the computer (`page-look.toml`). `src/ui/interface_size.rs` multiplies the resolution of the type that GTK has from the system, so every window and dialog follows at once.
- *Zoom of each view.* `src/ui/view_zoom.rs` keeps one zoom for Notes, Structure and Darlings each, beside the one that each page layout has. The zoom keys and buttons act on the view on screen. The next book opens with the same zooms (`window.toml`).
- *Large text.* The sheet of the continuous page, its margins and the space of the chapter heads now follow the text scale, like the page views. Before, at 150 % the title of a chapter touched the first line; the text size of the system had the same effect. The capture at 150 % showed it.
- *One file, several writers.* `DeviceSettings::change_window_layout` reads, changes and writes under one lock, so a book that closes no longer puts back what another part of the application wrote, such as the zoom of the library (LIB-06, lane 13-C).

**Decisions assumed** (reversible, `CANON GAP` in the design bible): the five sizes and their place; the page grows with the interface, as it does with the text size of the system; the cards have the zoom of Structure, between 50 and 150 %.

**Evidence.** Development container, debug build, synthetic data. Core tests 1120 plus 4 integration tests and 459 application unit tests with `cards,page-views`, 0 failed. The application smoke and the keyboard smoke of the default, `cards`, `fixture` and `page-views` builds; each application smoke equals its golden file apart from the accessibility line. Clippy with `-D warnings`, rustfmt and the Python contract tests. New checks in the smoke: each view keeps its own zoom and the next book has the same; a size chosen in Preferences changes the resolution, and 100 % gives back that of the system. They were written with the code and not seen to fail for the lack of it. Before the merge of the library lanes (PR #76), CI passed on `1a94456`. After it, on 27 December 2026: 1162 core tests plus 4 integration tests and 466 application unit tests, Clippy for three builds, and the application smoke of the default, `cards` and `fixture` builds passed here; on this commit, `537ac74`, every job of CI passed too, the `page-views` smoke included, which here ran out of its 150 seconds on a slow machine. Then PR #82 was merged in. Not run here: the Flatpak, the release profile, real GNOME, Orca.

**Mockup check.** No mockup shows the General page: recorded as "no mockup". `tests/capture_mockups.py --only preferences-general` captured it from the debug build under Xvfb, and it was looked at. Mockup 22 was captured again and has not changed.

**Limits.** While the size is not 100 %, a change of the text size in the system settings is taken at the next start or at the next choice in Preferences. The first start and the page of a missing library, which come before the main window, keep the size of the system.

**Open: a crash of the smoke in CI.** Three application smokes ended with a segmentation fault (exit code 139): the Italian one on `6082922`, and those of `cards` and `page-views` on `819d603`. The log of the first shows every scenario passed and the crash while the process was closing; those of the other two do not say where. The other 40 or so smokes of this branch in CI passed, on the same code too. In the development container it never happened: about 60 whole smokes, some 600 runs of the last scenarios and 480 short ones, eight with freed memory filled with garbage. The cause is not known. `.github/crash-trace.sh` now makes CI print the stack of every thread when a smoke crashes; the next crash is to be read there. What was tried after is under "The crash of the smoke in CI" below.

## Milestone 13: the book format is frozen (2026-12-27)

Requirement IDs: FR-31, MC-04 (LP Milestone 13), T-5; ADR-15 and its first amendment. The last change of Milestone 13, after pull requests 76 to 83.

**Changes.**
- `docs/FILE-FORMAT.md` says that format version 2 is frozen and that every later change converts the books after a backup. It describes the approved syntax of footnotes, alignment (with the `alignment` key of the book) and LitRPG boxes, and what this build does with them.
- Three golden chapters pin that syntax: `alignment`, `foreign_inline_footnote` and `foreign_litrpg_box`. Each comes back byte for byte, and each is compared with Pandoc 3.15. No application code changes.

**What the freeze asks of later work.** A build that needs another format raises `schema_version`, makes a backup and converts. No such conversion exists yet, because there is nothing to convert: the first change that needs one brings it. Milestone 14 adds the features on the syntax above, which needs no conversion.

**Known limit.** Until Milestone 14 a LitRPG box is divided at its blank lines, and a part that looks like a paragraph or a break is treated as one. An unedited box stays byte for byte, but an edit of the chapter could put a section marker inside it. Stesura cannot create a box, so only a file written elsewhere has one. The format page warns of it, and the feature must read the box as one piece. (Fixed on 27 December 2026, see the next checkpoint.)

**Evidence.** Development container, debug build: the core tests, Clippy on the core crate, rustfmt and the documentation tests pass. The golden chapters passed at the first run, because the codec already kept these forms: they guard the format, they did not drive a change. CI passed on `480432a`, before pull requests 79 and 81 were merged in. No mockup is concerned.

**Open in Milestone 13.** MC-01 to MC-03 as the plan lists them, and the owner's check of Milestone 12 on real GNOME.

**Next step.** The review of the open criteria of Milestone 13, then Milestone 14.

## Milestone 14: a fenced block is read as one piece (2026-12-27)

Requirement IDs: DAT-02, MOD-05, NFR-03; ADR-15, first amendment, point 3. It closes the known limit of the checkpoint above, before the first module of wave 14-1.

**Changes.**
- `markdown/segments.rs` cuts a body into the source of its blocks. The blank lines between the two fences of a code block belong to the block, so a LitRPG box, or any other fenced block, is one read-only piece: no part of it is read as prose, a break or a section marker, and no edit can write among its lines. A fence that is never closed is text, as Pandoc reads it.
- `Body::new` refuses a body in which a fence left open in one unknown block would be closed by a later one. Only joining or moving text that already holds such a stray fence can make one, and the edit is refused with nothing changed.

**Evidence.** Development container, debug build: the 1256 core tests and the 3 long-book tests pass, with Clippy on the core crate and rustfmt. The two golden boxes now agree with Pandoc 3.15 block for block, and left the list of samples compared loosely. The property test of the codec failed on two bodies with stray fences, which led to the second change. The whole application is checked by CI on the pull request.

**Next step.** The Footnotes module of wave 14-1.

## The keyboard smoke in parts (2026-12-27)

Requirement IDs: NAT-04 (every action by keys), CI. Owner request: the remaining milestones; Milestones 14 and 15 add steps to this check, which took 57 to 60 of its 60 seconds.

**Changes.** `tests/keyboard_smoke.py` runs `PARTS` one after another: `library`, `writing`, `structure`, `menus` and, in the builds that have them, `page-views`. Each part starts the application on a new library, has the 60 seconds to itself and runs alone with `--part`. A whole run still fails unless the parts together drove every action. No step was removed. The limit of 60 seconds of the shell specification (NFR-09 there) is now for each part: a part that comes near it is divided.

**Rule for new steps.** They go in the part of their subject; an optional module gets a part of its own, with its feature in the third column of `PARTS`.

**Found on the way.** With the menus as the first thing done in a book, the report of the application did not list the first menu, because it looked for the menus only when the focus next moved. The report does it when the book is on screen now. The application itself was right.

**Evidence.** Development container, debug build, one run each: the longest part takes 20.4 s with `cards,page-views`, 17.2 s in the default build and 17.3 s with `fixture`. Before, the same steps took 59.5 s in one piece with `cards,page-views`. The unit tests of the script, with four new ones, and the packaging contract tests pass.

## Milestone 13: the review of MC-02 and MC-03 (2026-12-27)

Requirement IDs: FR-31, FR-38; MC-02 and MC-03 of LP Milestone 13.

### MC-02: a gate for every requirement of FR-31

"Core" and "application" are the unit tests, "smoke" is `--smoke` and "keys" is `tests/keyboard_smoke.py`; CI runs them all. "Sandbox" is `flatpak/check-portal-folder.py`, in the Flatpak workflow. The checkpoints of the lanes above have the details.

| Requirement | Gate | State |
|---|---|---|
| LIB-01 | Smoke `Start`: four pages, next start, missing library | Passes |
| LIB-02, LIB-03 | Smoke `Bookshelf`; keys, part `library` | Passes |
| LIB-04 | Smoke `Bookshelf` (delete, Undo); sandbox (the system trash takes the book, or the book stays) | Passes. Duplicate is Milestone 14, export from the shelf Milestone 15 |
| LIB-06, PKG-04 | Smoke `Start` (another folder); sandbox, on both kinds of folder: replacement, lock, change from outside, trash | Passes. **Not run:** the real file chooser and the revocation of a real permission |
| COV-01 | Core `cover`: style, layout and lettering of a seed as in NEO; smoke `Bookshelf` | Passes |
| DOC-04, DOC-05 | Core `page_kind`; smoke scenarios of `page_kinds.rs`; `tests/check_pdf.py`; keys, part `menus` | Passes |
| EDT-02 | Core `typing` (quotes, sentences, emphasis, French spaces); smoke `Page look` | Passes |
| EDT-04 | Application and core tests of the drop cap and the fonts; `check_pdf.py` | Passes. `CANON GAP`: no drop cap in the continuous view |
| EDT-06 | Smoke `Page look` (zoom of each view) and `Page views` | Passes |
| NOT-06, STO-07, STO-08, STO-09 | Core `storage/snapshots`, with interruption at each step; smoke `Snapshots`; keys, part `writing` (BEN-15) | Passes |
| STO-04 | Smoke `Bookshelf` (a change from outside); core `disk_check`; sandbox | Passes |
| DAT-05 | Core: other schema versions are refused and not modified; links and paths that leave the book are refused; damaged books are listed | Passes. No conversion exists, because no later format does |
| STO-06 | Core `storage/backup`: an archive is unpacked and opened as a library, rotation, files that do not answer; smoke `Backups` | Passes |
| STO-11 | Core (a file that does not answer is not an empty one); smoke `Start` (missing folder) | **In part.** Opening a book, and the shelf after one of its commands, read on the main thread: a disk that stops answering then holds the window |
| STO-12 | Sandbox: trash taken and trash refused | Passes for the trash. The protection of imports comes with the imports, Milestone 15 |
| FIND-01 | Core `manuscript/search`; smoke `Find and Replace`; keys, part `writing`; reference task BEN-10 | Passes |
| UX-05, UX-06 | Smoke `Page look`; application tests of the themes | Passes |
| UX-07 | Keys: F11 | The key asks for full screen; the result was **not seen**, because Xvfb has no window manager. Focus Mode and Typewriter Scrolling are Milestone 14 |
| UX-10 | Smoke `Page look` (About); keys (Preferences, shortcuts) | **In part.** No link for donations, in About or in AppStream: the owner has not given an address |
| OPT-02, OPT-04 | Smoke `Page look` and `Preferences`: kept, a refused save goes back, size of the interface | Passes. The language of the interface is Milestone 15 (15-E) |

**Result: MC-02 stays open** for two things. The donation link needs its address from the owner. STO-11 asks that the main loop stays free on a slow disk; it is in the known limitations now, and the plan names it as work before E2E-11 (Milestone 16). A local folder, one that Syncthing keeps included, is not affected.

### MC-03: the mockups on the joined build

The lanes were captured one by one, on builds without the others. The eleven screens were captured again on a build with `cards,page-views` that has all of them (`2ae0296` and the change to the report of the keyboard smoke above), with `tests/capture_mockups.py` on Xvfb, 1440 x 900, and compared side by side by eye.

| Mockup | Result | Detail |
|---|---|---|
| 04, 05 | CANON GAP | As in the table of the look of the page: no drop cap in the continuous view, sentence focus in Milestone 14 |
| 06, 07, 08 | Matches | As in the table of lane 13-D |
| 10 | CANON GAP | As in the table of lane 13-E: the menu Search Options is added |
| 18, 19 | CANON GAP | As in the table of the library: New screenplay (14S) and the goal (14) are absent |
| 20 | CANON GAP | The fonts are those the owner chose |
| 21 | CANON GAP | The two modules that exist, off |
| 22 | Deviation fixed | The second switch of Brighter Interface said "Outline, Notes and Darlings", while the view is called Structure in the header; it says "Structure, Notes and Darlings" now. The other differences are those of the table above, `CANON GAP` |

29 is not a screen and was compared in the library lane. **MC-03 is met.** The look on real GNOME is row OC-10 of owner check 2: not made.

## Milestone 14, wave 14-1: the rest of the Corkboard (2026-12-27)

Requirement IDs: OUT-06, OUT-07, OUT-09, MOD-06, NOT-05 (loose cards), KEY-04 (cards). Closes G-27. Scope: `docs/specs/lp-20261226-m13-m15-clarification.md` §5. Scenes of a screenplay come with Milestone 14S.

**Core.**
- *Files.* A loose card is `loose/<uuid>.md`, already part of format version 2 (`docs/FILE-FORMAT.md`), so no book is converted. The card keeps the identifier it had in the manuscript, and with it its sketch and its notes.
- *Edits.* `editing_session/arrange.rs`: move, delete, add and paste cards. Each edit computes the whole book it leads to and makes it one history entry. When the list of chapters changes, the records of both books are written first and the chapters after them, through the journal: an interruption can leave a text twice, never lose it.
- *Pasted lists.* `pasted_outline.rs` reads plain text (bullets, numbers, indentation) and the lists of HTML, those of Word included.

**Interface.** `cards/desk.rs` holds the selection, the dragged cards and the commands for the board and the pane; `cards/selection.rs` (without GTK) says where they lead, `cards/lasso.rs` draws the rectangle, `cards/loose.rs` is the pane, `cards/keys.rs` the keys. A face of the Structure view can now offer a widget for the MARGIN pane. The behaviour is in the bible, 6.5 to 6.5.2.

**Decisions assumed** (reversible, `CANON GAP` in the bible): the keys, the captions, chapters and sections that move together become chapters, and the loose cards that wait unseen while the module is off. OUT-09 asks for a preview or a clear handling of doubtful cases: only a list of two items or more becomes cards by itself, another text needs the command Paste as Cards, and one Undo takes the cards away.

**Faults found with the real pointer and keys, and fixed.**
- After a change that kept the focused card on the board, the keys reached no card: GTK kept the focus of the window and forgot the way to it. The fault was there before; the keyboard smoke found it (red, then green). Cards that stay no longer leave the board.
- The first rectangle after a drag was ignored: a press the rectangle had refused kept the next one away. Red in the keyboard smoke, then green.
- A loose card without a sketch was too low for its first words: seen in a capture.

**A check that depended on the clock.** The last step of the part `library` of the keyboard smoke failed twice on the joined build: a save after a change from outside went through. Nothing was lost: the look at the disk every ten seconds (`book_watch.rs`) had taken the new version in before the key arrived, so the save had nothing to refuse. A pause of 11 seconds before the key gave the same failure. The step now changes the file while an edit waits for its save, when the look stays away, and passes with the same pause.

**Limits.** The board does not scroll by itself during a drag or while the rectangle is drawn.

| Mockup | Result | Detail |
|---|---|---|
| 13 | Not delivered here | The popover of the goals belongs to the lane Goals and Sprints |
| 15 | CANON GAP | The pane LOOSE CARDS matches: heading, paper cards, captions, row New Loose Card. A caption says "Section" where the mockup says "Scene", until Milestone 14S |

Captured with `tests/capture_mockups.py` on Xvfb, 1440 x 900, debug build with `cards`, synthetic book, and compared by eye. The selection, the menus and the drag have their mockups in the check after this checkpoint.

**Evidence.** Development container, debug build, synthetic data, on the build joined with PRs #85 and #86. 1277 core tests plus 4 integration tests; 458 application unit tests in the default build and 482 with `cards`; the workspace tests with all features pass too. Clippy with `-D warnings` for the default build, `cards` and all features, rustfmt, the Python contract tests, desktop and AppStream validation. The application smoke of the default and `cards` builds equals its golden file apart from the environment and timing lines. Keyboard smoke: `library`, `writing`, `structure` and `menus` with `cards`, `structure` in the default build; the longest part takes 20.6 s.

The first run of the Flatpak on the pull request (`e1f1156`) failed: the smoke of the loose cards compared a caption with its English words, and the sandbox runs the smoke in Italian too. Reproduced here with an Italian locale (red), then fixed in the smoke (green, `Locale smoke: it, 30 strings and plural forms match`).

After the import from NEO (PR #87) was joined, the loose cards have one owner: the import writes `document::LooseCard` with the header writer of the Corkboard, and its own type, writer and count are gone. A core test opens an imported book and finds its loose cards. On that build 1306 core tests plus 4 integration tests, 487 application unit tests with `cards`, Clippy for the default build and `cards`, the smoke of the `cards` build in English and Italian, and the keyboard parts `library` and `structure` pass.

After the fix of the closed book (PR #93) and Focus Mode (PR #88) were joined, the scenario of a closed book also uses the board, moves a chapter to the loose cards and adds an idea: nothing of it stays in memory. The smoke of the sheets measured the page 100 ms after a change of zoom: on a loaded machine the layout was not finished, and 2 of 12 runs failed. It now waits until the height of the page rests, with the same limits: 8 of 8 runs pass it with six at the same time.

CI on `402626d` failed once more at `win.remove-personal-word`, with the wait for the entry of the word (PR #93) in place, as four earlier runs did. The cause: the menu can open under the resting pointer, and GTK then gives the focus to the entry there, at times just after the entry of the word took it, so Return ran the entry above. With the pointer put over that place 3 of 3 runs failed; the script now moves the pointer to a corner of the window first, and 3 of 3 runs with 24 menus each pass. An author sees the highlight move, so the application is unchanged.

**The number of the dragged cards (mockup 42).** `cards/picture.rs` draws a second card under the dragged one and a pill with their number. The smoke counts the pixels of the accent in the picture: none for one card, also a selected one, and more than a hundred for three. The part on the selected card failed before its style rule and passes with it; the part on the number was written with the code.

**With Goals and Sprints and the footnotes (PRs #90 and #89).** A section that went to the loose cards took its words off those of the day, and gave them back as written when it returned: the edit now counts as carried, not written (GOA-03). The helper of the core tests checks that count around every edit of cards, its Undo and its Redo (two tests red, then green). A footnote goes to the loose cards with its section and comes back whole.

**Seen once, not explained.** On the build joined with PR #90, one of ten runs of the smoke stopped in the scenario of the backups, before that of the cards: `object_ref: assertion '!object_already_finalized' failed`, then a segmentation fault. The machine was busy with Clippy. Three runs under gdb, with critical warnings fatal, did not repeat it.

**Not run here.** The smokes of the `fixture` and `page-views` builds (CI runs them), the Flatpak, the release profile, real GNOME on Wayland, Orca, and a drag on a touch screen.

**Next step.** The other lanes of wave 14-1; the scenes on the cards come with Milestone 14S.

## Milestone 14 mockup check: the Corkboard (2026-12-27)

**Means of capture.** `tests/capture_mockups.py --only 40,41,42,43,44,45` on a debug build with `cards` in the development container: Xvfb, 1440 x 900, compared by eye. The book is the synthetic one of the script, so the figures and the chosen cards differ from those of the mockups, and the accent is that of the system. 15 was captured before the drawing of the dragged cards changed, which it does not show.

| Mockup | Result | Detail |
|---|---|---|
| 15 | CANON GAP | As in the checkpoint above: a caption says "Section" where the mockup says "Scene" |
| 40 | matches | The rectangle, the outline and the check icon of the cards it touches. The card of the caret keeps the ring of the focus |
| 41 | matches | The entries, their groups and their order. The menu opens at the end of the words of the card, as before, and scrolls where the window has no room: the last entries were seen in a second capture |
| 42 | deviation fixed | The build showed one card with its selected outline. Now it has the second card, the number and no outline. The dashed places and the line match. Xvfb has no compositor, so the picture has a black ground there; the Cairo renderer of the captures leaves a gap in the turned shadow, which a capture with the GL renderer does not have |
| 43 | matches | The three cards in the pane, the first with the focus, the toast and its Undo |
| 44 | matches | The entries, their groups and their order |
| 45 | matches | Two chapters, two sections and the toast. The chapter with the focus is open, because the keys were used last. The empty pane was not captured |

The owner approved mockups 40 to 45 on 2026-12-27.

## Milestone 14, wave 14-1: Focus Mode and typewriter scrolling (2026-12-27)

Requirement IDs: EDT-08, FR-20, UX-05, UX-14. Closes gap G-25, and the two entries of the main menu that mockup 12 has and the build had not.

**Changes.**
- *An optional module,* `focus-mode`, off by default at build time and in a library, without dependency on another module. While it is off nothing of it is registered and the page behaves as before.
- *Focus Mode* (Shift+Ctrl+F, main menu, Preferences) leaves the paragraph or the sentence of the caret in full ink and dims the rest, chapter heads and scene breaks included. `crates/stesura-core/src/sentence.rs` finds the sentence, with the abbreviations that smart typography knows. `src/ui/unit_focus.rs` paints half of the sheet colour over the rest, which gives `page.ink-dim` exactly: no text is coloured or laid out again. In high contrast a bar stands beside the unit instead.
- *Typewriter Scrolling* (main menu, Preferences) keeps the line of the caret at 45 % of the window after an edit and after a key, with room below the last line. A click and the wheel leave the page where it is.
- Both work in the continuous view and in the page views, and are kept on the computer (`page-look.toml`).
- *A fifth host,* `src/ui/hosts/aid_host.rs`: a module registers a writing aid, which starts with each book and stops with it.

**Decisions assumed** (reversible, `CANON GAP` in the design bible): the row that chooses between paragraph and sentence; reminders keep their colour, because they ask for attention; the first lines of a book stand higher than 45 %, where the page starts.

**The page that moved by itself.** The owner reported it twice (pull requests 72 and 74). The scroll of this module runs only while Typewriter Scrolling is on. The window smoke writes at the top and at the bottom of the window, with the module off and with it on and both switches off, and checks that the page stays. The scenarios of those two reports, which write after a new chapter, still pass in the builds without the module and with it.

**Evidence.** Development container, debug build, synthetic data. Core tests 1252 plus 4 integration tests, and 1265 plus 4 with all features. The 513 application unit tests with all features: three failed at first (two lists of the shortcut table, and a colour that the style sheet held twice), were corrected and passed on their own; the other 510 were not run again. The application smoke of the default build, of `focus-mode` and of `cards,page-views,focus-mode`; the first equals its golden file and the second has a new one. The keyboard smoke of the same three builds, in 37.8, 39.6 and 56.3 s of the 60 s allowed. Clippy with `-D warnings` for the default build, `focus-mode` alone and all features; rustfmt; the Python contract tests. New smoke scenarios read the page from its picture: the unit in ink, the rest dimmed, the line at 45 % in every frame that is drawn, a new chapter that starts there, a click that moves nothing.

**Mockup check.** `tests/capture_mockups.py --only 04,12,21,22,focus-paragraph` on the debug build with `cards,page-views,focus-mode`, in the development container: Xvfb, 1440 x 900, compared by eye.

| Mockup | Result | Detail |
|---|---|---|
| 04 | Deviation fixed | The scene break was not dimmed; now it is. The sentence of the caret, the rest, the chapter head and the caret at 45 % match. The drop cap and the ornament of the mockup are not in the continuous page, as before; the caret is in another sentence |
| 12 | CANON GAP | Focus Mode with Shift+Ctrl+F, Typewriter Scrolling with its check mark and Fullscreen, in that order, match. The other entries that differ have their decisions of 2026-12-26 |
| 21 | Matches for this module | Focus Mode has its row and switch. The modules of the other lanes are not delivered yet |
| 22 | CANON GAP | Typewriter Scrolling has its row. The row Focus Mode is not in the mockup; decision of 2026-12-27, assumed |

**Not run.** The Flatpak (CI), Orca, real GNOME on Wayland, a real input method. The bar of high contrast was not seen on a screen: unit tests cover where it stands.

**Merge with main (2026-12-27).** The keyboard smoke is in parts now, so the steps of this module are the part `focus-mode`, which takes 4.1 s here. The times above are of the run in one piece.

**A key that came too early.** The keyboard smoke of the release build failed once in CI at the menu of an unknown word ([job](https://github.com/paolo-santucci/stesura/actions/runs/52049462304/job/160936997700)), and passed twelve times here. The report gave the entries of that menu the name of the text, which reports the focus while the menu opens, so the script could press Return before an entry had the focus. That is the reading of the two reports, not a failure repeated here. The entries report `text-menu` now, and the scripts wait for it.

**Next step.** The other lanes of wave 14-1.

## Milestone 14, wave 14-1: Goals and Sprints (2026-12-27)

Requirement IDs: GOA-01, GOA-02, GOA-03, BEN-16, MOD-01 to MOD-07, OPT-01, OPT-03. Closes gap G-24. GOA-04 belongs to the screenplay.

**Changes.**
- *What counts as written (GOA-03).* `EditingSession::carried_words` says how many words came into the text or left it without being written or deleted by the author: a passage moved to the Darlings or back, a chapter deleted or restored, a snapshot restored. "Today" is the change of the total less those words, and Undo takes both back. A move, a split and a merge leave the total as it is.
- *Core.* The module `progress` has the count of the days and the sprint, without a clock or a file of its own. `storage/progress.rs` keeps the goal of a book and the words of its days, `storage/goals_file.rs` the goal of a day, `storage/device_file.rs` the name of the computer.
- *The files.* `goals.toml` in the library and `progress/` in a book, described in `docs/FILE-FORMAT.md`. They are new files: nothing in the frozen format changes, so no book is converted. Each computer writes its own file and a day is their sum, which closes Q-02 of the specification.
- *A new host.* `src/ui/hosts/status_host.rs`: a module can lead the right corner status and answer a click or Enter on it. The shell knows nothing of goals.
- *The module.* `src/ui/goals.rs` and `src/ui/goals/`, behind the Cargo feature `goals`, off until the author turns it on. The bundle has it.
- *The bookshelf.* A book with a goal shows "48,312 / 80,000 words" and a bar.
- *Checks.* The CI job `smoke-goals`, the part `goals` of the keyboard smoke, BEN-16 in `tests/reference_tasks.py`, and the states of the module in `tests/capture_mockups.py`, whose `--modules-binary` replaces `--cards-binary`.

**Decisions assumed** (reversible). "Today" is of the open book, on every computer, and never below zero on screen; the goal of a day is of the library. A sprint ends when its book closes. The words of a day are written up to five seconds after the save of the text, off the main thread, and at once when the book closes. The interface that mockup 13 does not show follows a proposal shown to the owner on 2026-12-27 (`CANON GAP` in bible 6.2).

**Found with real keys and a real pointer,** after the scenarios of the window had passed, because these press the buttons themselves:
- Enter in the number of the sprint did nothing. Seen red in the keyboard smoke and in the reference tasks. The popover now takes the key before the number does.
- A click on the corner status only gave it the focus. Seen in a capture; no automatic check drives the pointer there.
- GTK acts a quarter of a second after Enter on a button. The popover acts when the key goes down, so that what is typed next is not lost.
- The bar on the bookshelf made its cover wider than the others. Seen in the capture of mockup 18.

**Tests.** The tests of the module were written with its code and not seen to fail for the lack of it, except as above.

**Evidence.** Development container, debug build, synthetic data, after the merge of main at `2d063c8`: 523 application and 1292 core unit tests with all features, 0 failed; Clippy with `-D warnings` for the default build, `goals` and all features; rustfmt; the application smoke of the default and `goals` builds, equal to their golden files, and of `cards,goals,page-views`; all parts of the keyboard smoke with `cards,goals,page-views`; the reference tasks, BEN-16 in 4 steps of 4; the Python contract tests. Before that merge also the application smoke of `fixture` and the keyboard smoke of the default build. **Not run here:** the release profile and the Flatpak (CI decides), Orca, high contrast, real GNOME on Wayland, a library shared by two real computers.

**The sandbox in Italian.** The Flatpak workflow failed on `2344d29` ([job](https://github.com/paolo-santucci/stesura/actions/runs/52050696888/job/160940805370)): the scenario of the goals compared English texts, and that job runs it in Italian. The application was right. The scenario now takes its texts from the catalogs; the whole smoke of the `cards,goals,page-views` build passes here in both languages.

**After the import from NEO (`06326a2`) was joined:** 528 application and 1320 core unit tests with all features, Clippy for the default build and all features, the smoke of `goals` against its golden file, the Italian smoke and all parts of the keyboard smoke of `cards,goals,page-views`, and the contract tests passed here.

**After Focus Mode (`aeb8ad8`) was joined.** The bundle has `cards,focus-mode,goals,page-views`. `tests/capture_mockups.py` draws the screens of every module with one build, `--modules-binary`, which replaces `--focus-binary`. Two findings of the smoke with all the modules, which no earlier build had together:
- It took longer than its 280 seconds here. Each text that was still alive loaded the same style sheet again at every change of the look, and Focus Mode changes it often. `page_theme::load` now leaves rules that are already in use alone: the part of Focus Mode went from 127 to 53 seconds.
- A check of Focus Mode read the picture of the page 60 ms after a letter, and on a busy machine the page still waited for its layout. It waits for the picture now; what it asserts is the same.

The scenarios also left widgets of closed books alive (1,584 listeners of the look at the end). The application did too, and pull request 93 corrected it.

**After that correction (`d5304a8`) was joined.** The smoke of the goals closes a book in a sprint, after its popover and its dialog were open, with the check of `closed_book`. It failed: the popover hung from the corner status until the next idle moment, and the status now goes with its book before that, so GTK warned of a label with a child left. The popover lets go when its anchor is destroyed. Seen red, then green. Run again on the joined code: all unit tests, Clippy, rustfmt, the contract tests, the smoke of `goals`, and the Italian and keyboard smokes of the four modules.

**A race of the keyboard smoke.** The job `smoke-goals` failed once on `7d98f27` ([job](https://github.com/paolo-santucci/stesura/actions/runs/52065476090/job/160988045572)), in the part `library`, without the module. The test changed a chapter from outside and then typed. The watch for outside changes, which runs every ten seconds, came between the two and read the book again, as it should with nothing left to save, so no save was refused. Reproduced by a pause of ten seconds there. The test now changes the file while a letter waits for its save: 18 runs of 18, six at a time.

Evidence, same container: 534 application and 1324 core unit tests with all features, Clippy for the default build and all features, rustfmt, the Python contract tests, the smokes of `goals` and `focus-mode` against their golden files, the keyboard smoke of `focus-mode` and of the four modules, and the Italian smoke of the four modules three times at once.

**Next step.** The other modules of wave 14-1.

## Milestone 14 mockup check: goals and sprints (2026-12-27)

**Means of capture.** `tests/capture_mockups.py` on a debug build with `cards,goals,page-views` in the development container: Xvfb, 1440 x 900 (27 at 400 x 860), compared by eye. The book is the synthetic one of the script, so the figures differ from those drawn.

| Mockup | Result | Detail |
|---|---|---|
| 01 | matches | Judged for the "today" count only: "1,240 today · 3,586 words · Saved" in the foot of MARGIN |
| 13 | CANON GAP | Heading, the two goals with their bars and "Start a Sprint…" match. "Goals and Progress" is one button more: mockup 30, approved by the owner on 2026-12-27, takes the place of this one. The accent is that of the system. Xvfb has no compositor, so the popover has square corners and no arrow |
| 18 | deviation fixed | Judged for the goal only. The bar made its cover wider than the others; now it is as wide as the cover. Words, goal and bar match. New screenplay is still absent (14S) |
| 19 | deviation fixed | As 18, in the dark style |
| 21 | matches | Judged for the row "Goals and Sprints" only, off at first |
| 27 | matches | Judged for the "today" count only: "Ch. 3 · 1,240 today · Saved" in the subtitle |
| 30 | matches | Regions, order and labels. Corners, arrow and accent as in 13 |
| 31 | matches | Back, Words and Time, the number with the focus, Start |
| 32 | matches | The sprint over the goals, "31 / 50 sprint" in the corner |
| 33 | matches | The card of the last 30 days and the two goals. The numbers in the two rows have no thousands separator, which the mockup draws |
| 34 | matches | "Sprint finished: 12 words in 1 minute" |

The owner approved mockups 30 to 34 on 2026-12-27, with captures of the build beside them. These five were captured again after the merge of `d5304a8`, with `cards,focus-mode,goals,page-views`.

## Milestone 14, wave 14-1: the Footnotes module (2026-12-27)

Requirement IDs: NOT-03, NOT-05, BEN-06, MOD-01 to MOD-06, OPT-01, OPT-03, DAT-05; E2E-04 and E2E-17 in part. The syntax is the one frozen in Milestone 13, so no book is converted.

**Core.**
- A footnote is one atomic inline that holds its words (`document/footnote.rs`, `document/atomic.rs`). It moves with cut, paste, split and merge. One that Stesura cannot read whole stays byte for byte.
- `EditingSession` inserts, rewrites and removes a footnote, each as one Undo step. A removed one with words goes to the Darlings in the same step.
- Numbers are counted, never stored: `manuscript::FootnoteIndex` follows the edits and the order of the chapters.
- The PDF and the preview set the words at the foot of the page of their number, with bold, italic, underline and strikethrough.

**Interface.** The book shows its footnotes in every build: the number in the text (`footnote_marks`), the list under the last line of the chapter (`footnote_list`), and both on the pages of the page views (`paged/footnotes`). The optional module `footnotes` adds what writes them: Shift+Ctrl+N, New Footnote in the context menu, and the popover (`footnotes`, `footnote_tools`). The contract between the two is `footnote_face`. The module is off in a new library and is in the Flatpak bundle.

**A defect found on the way, in main.** In the page views the second or third line beside the large initial was missing when the line before it ended in a divided word. Pango gave each letter of that line the width of the initial, so all but the first stood outside the sheet. No word is divided there now. A new step of the smoke of the page views fails on the code before the correction (a letter 777 px wide) and passes after it.

**Decisions.** The owner approved mockup 35 (30 on the card, renumbered when the goals took 30 to 34) on 2026-12-27: while the author writes, the footnotes stand under the last line of the chapter; in the PDF and the preview, at the foot of the page. On the same day the owner chose Shift+Ctrl+N for a footnote, as in NEO; New Chapter moves from there to Shift+Ctrl+T, in every build. The goals had Shift+Ctrl+T, assumed by their lane, and move to Shift+Ctrl+O, which nothing used: assumed, reversible. The candidate of Milestone 13 still has the old key, which owner check 2 names, and mockup 23 draws it; its row in the index says so.

**Evidence.** Development container, debug build, synthetic data: the workspace tests with all features (1281 core, 513 application, 4 others; one application test failed first on a colour written twice in the stylesheet, and passed with the 24 tests of its module after the correction). The application smoke of the default build and of the build with `cards,footnotes,page-views` equals its golden file; it holds the new scenarios of the footnotes: without the module, with it, switched off with a book open, reopened from disk, and on pages. The keyboard smoke of the parts `writing`, `footnotes` and `page-views`; the reference tasks, BEN-06 in 3 steps of 3. Clippy with `-D warnings` for all features, rustfmt, the Python contract tests. The other builds and the whole keyboard run are left to CI.

**Joined with the import from NEO (lane 15-A).** An imported footnote is now one the author can open. The word count of the import report leaves out the footnotes as whole elements; its tests pass on the joined code (1310 core and 518 application tests, all features).

**Joined with Focus Mode (same wave).** The number, the rule and the list of the footnotes dim with the rest of the page in both views; seen in two captures of the build with all four modules, not covered by a test. On that code: 1318 core and 524 application tests with all features, Clippy, rustfmt and the Python contract tests; the smokes of the default, `footnotes` and `focus-mode` builds equal their golden files, and that of the four modules together passes; all seven parts of the keyboard smoke and the reference tasks pass on the build with the four modules.

**Joined with the correction of the closed book.** The scenario `closed_book.rs` now writes a footnote in the book it closes and opens the popover in the builds with the module: nothing stays in memory. Its handlers already held their owners weakly, so nothing had to change. The tests and smokes named above passed again on the joined code; IBus is only in CI.

**Joined with Goals and Sprints (`c59c2d2`).** 1341 core and 540 application tests with all features, Clippy, rustfmt and the Python contract tests; the smokes of the default, `footnotes`, `focus-mode` and `goals` builds equal their golden files, and that of the five modules together passes; every part of the keyboard smoke and the reference tasks, BEN-06 and BEN-16 included, pass on the build with the five modules.

**A failure of the keyboard smoke that came and went.** `Return win.remove-personal-word` failed once in CI and in about one local run of ten. The pointer rested where the context menu opened; GTK gives the focus to the entry under it, so Return ran Insert Emoji. The smoke now moves the pointer to the corner of the screen first. This is the cause that "A closed book leaves the memory" looks for: a trace of the focus showed it. The wait for `word-menu` was needed too but does not exclude this case. An author who opens the menu by key with the pointer at rest there meets the same behaviour of GTK, as in every GTK application; it was not changed.

**Known limits.** Footnotes are not in the word counts (as agreed, Q13-5), and Find does not search them. Text deleted together with a number takes the footnote along: Undo brings it back, not the Darlings. A placeholder or underlined text cannot stand directly after a footnote, because Pandoc would not read the footnote there. In a justified line of the page views that has a number and ends in a divided word, the hyphen stands about 5 px in the margin.

**Not run.** The release profile and Flatpak (CI decides), Orca, high contrast, real GNOME on Wayland, a real input method in the popover.

**Next step.** The other lanes of wave 14-1.

## Milestone 14 mockup check: footnotes (2026-12-27)

**Means of capture.** `tests/capture_mockups.py --only 35` on a debug build with `footnotes` in the development container: Xvfb, 1440 x 900, dark scheme, compared by eye.

| Mockup | Result | Detail |
|---|---|---|
| 35 | matches | Number, popover with its hint and button, rule and list as drawn. The capture starts at the head of the chapter, which the mockup has scrolled away. The popover has no arrow and square corners under Xvfb, as mockup 11 has there |

## Milestone 15, lane 15-A: import of a NEO library (2026-12-27)

Requirement IDs: IMP-04, FR-34 (in part), ADR-07, AD-11. Scope: `docs/specs/lp-20261226-m13-m15-clarification.md`, section 6.

**Changes.**
- *Engine.* The core module `neo` reads a library of NEO and never writes to it. It converts pages with their looks, titles and kinds, section and chapter sketches, notes pages, placeholders with their reminders, footnotes, alignment, LitRPG boxes, Darlings with their place, loose cards, snapshots, shelves, the name of the author and the words added to the spelling. Links are not followed, and names that lead out of a folder are refused.
- *Nothing dropped in silence.* What Stesura has no place for is kept in `imported/`, in the book or in the library, and the report names it: word goals and daily counts, cover pictures, subtitle and series, print setup, pen names, bound shelves, screenplays, pages the book does not list, and the originals of texts that did not arrive whole. After the conversion each text is read back and compared with its source letter by letter.
- *Counts on both sides.* The report compares words, pages, sketches, notes, placeholders, Darlings, loose cards and snapshots. Those of NEO are counted in its files, the others in the new book read back from disk.
- *Again and again.* The identifiers follow from the names in NEO. A second import adds only new books. Each book appears with one rename, so a stop or a failure leaves whole books only.
- *Interface.* Import From NEO… in the New menu of the library, a question with the number of books, progress with Stop, and the report with Copy Report. English and Italian.
- *Format.* The new folder `imported/` is an addition: books of format version 2 stay as they are, and an older build ignores it. Backups and the copy to another library folder hold it. `loose/` is written for the first time, in the form agreed with the Corkboard lane.
- *New dependency:* `serde_json`, because the files of NEO are JSON.
- Two source checks changed: the one that forbade the name of the `loose/` folder is gone, because this milestone writes it; the one that forbids the vocabulary of a removed store leaves out the import, which reads the field names of NEO.

**Decisions assumed** (reversible). The whole library is imported, with no choice of books. Snapshots arrive as taken by the author, so none is removed after 30 days. A page book of a bound shelf becomes a book of its own; the cover of one is kept as files. Sketches are not part of a snapshot here. Words are counted by the rules of Stesura on both sides, so a total can differ from the one NEO shows.

**Evidence.** Development container, debug build, synthetic data: 1281 core tests with 3 of the long book, 461 application unit tests, the application smoke of the default build against its golden file, Clippy with `-D warnings`, rustfmt and the Python contract tests, before main was joined; the core tests and Clippy again after it. An invented library with one of everything arrives with equal counts, and its folder is the same byte for byte afterwards. A book with doubled identifiers, control characters and broken lists arrives too; writing that test found a doubled sketch that was lost and an indented line of verse in bold that did not come back, both fixed. The other builds, the Italian smoke and the keyboard smoke are left to CI.

**Mockup check.** No mockup shows the import: recorded as "no mockup" and as a `CANON GAP` in the bible (6.6). The question and the report were captured from the debug build under Xvfb, in English (dark) and Italian (light), and looked at. The progress dialog was not captured: a small library ends before it can be seen.

**Limits.** Only invented libraries were imported: no library written by a running NEO was available here. The folder chooser through the portal, Orca and a real GNOME session were not tried. Goals, loose cards and pictures show when their lanes are done.

**Next step.** The goals of an imported book once the Goals lane is merged; then 15-B and 15-C.

## Milestone 13: the crash of the smoke in CI (2026-12-27)

Requirement IDs: none; it concerns the safety of the text (E2E-05, STO-01). Follows the point left open in the checkpoint of the interface size.

**Result: the crash did not come back, and its cause is not known.** Three smokes ended with a segmentation fault in CI: the Italian one on `6082922`, and `cards` and `page-views` on `819d603`, in the same run.

**What was tried.**

| Where | Code | Runs | Crashes |
|---|---|---|---|
| CI, 16 machines, one or two smokes at a time ([run](https://github.com/paolo-santucci/stesura/actions/runs/52045283133)) | `2ae0296` and the change to the report of the keyboard smoke, `cards,page-views` | 227 smokes | 0 |
| CI, 8 machines ([run](https://github.com/paolo-santucci/stesura/actions/runs/52049310757)) | `819d603`, the commit of two of the crashes, `cards` and `page-views` | 154 smokes | 0 |
| Development container, three at a time | `819d603`, `cards,page-views` | 15 smokes | 0 |
| Development container, four at a time, the machine busy | application of `2d063c8`: start on a new library, close the window | 1,979 | 0 |
| Development container, four at a time | the same: start, new book, type, close within a second, read the file | 683 | 0 |

**What is known.**
- Of the first crash the log shows every scenario passed and the process closing. The other two came 10.3 and 8.0 s after the last line on the error stream, about as long as the rest of a normal run takes: a crash at the end too is likely, but not proven.
- A debugger stopped at `exit` shows threads that still live then: those of the Mesa software renderer, which draws without a graphics card, the idle threads of GLib, and the one of dconf. A race between one of them and the end of the process fits what was seen. It is a guess: no stack of the crash exists.
- The application has one `unsafe` block, the call to `setlocale` at the start.

**What it means for the text.** At the end of a session the books are written before the process ends, so a crash there comes after the last save. The last row of the table checks it: each run read its words back from the file. No word was missing in 683 runs. A crash while writing can lose what was typed since the last save, 800 ms after the last change; the files are replaced atomically.

**What stays in place.** `.github/crash-trace.sh` prints the stack of every thread at the next crash in CI. The workflow of the repeated runs was temporary and is not in `main`. Ending the process without the exit handlers would probably hide such a crash; it was not done, because it would hide its cause as well.

## Milestone 13: the candidate for the user test (2026-12-27)

The candidate is `2d063c8`, `main` after pull request 86. It has the whole of Milestone 13, and of Milestone 14 only the reading of a fenced block as one piece.

- [Application run](https://github.com/paolo-santucci/stesura/actions/runs/52050277422), started by hand on that commit: every job passed.
- [Flatpak run](https://github.com/paolo-santucci/stesura/actions/runs/52049304158) on that commit: passed; the bundle is its artifact `stesura-development-flatpak`, kept until 27 March 2027. The bundle was not installed outside CI, and its checksum was not verified here: the network of the session refuses the artifact store.

**Open in Milestone 13.** MC-01 and the owner's check on real GNOME, Orca included, for Milestones 12 and 13 ([owner-check-2.md](docs/testing/owner-check-2.md)); MC-02 for the donation address and STO-11.

**Next step.** The owner's check on the candidate; Milestones 14 and 15 go on beside it.

## Milestone 13: a closed book leaves the memory (2026-12-27)

Requirement IDs: none; it concerns the memory of a long session. Reported by the Goals lane, which counted listeners of closed books in the window smoke.

**The fault was real in the application.** Closing a book freed its editing session, but not its page: about 851 of its 864 widgets and its text stayed until the application ended. Widgets held each other in circles, through signal handlers that kept a strong reference to the structure that owns the widget.

| A book of 10 chapters, about 40,000 words | After opening it once | After opening and closing it 16 times |
|---|---|---|
| Before | 212 MB | 304 MB, about 6 MB more each time |
| After | 202 MB | 204 MB, still from the sixth time on |

Resident memory of one run each, debug build of the default features, development container, Xvfb; the measuring code is not in the repository.

**Changes.**
- The handlers of the binder, of the project page, of Go To, of the rename popover and of the save banner hold their owner weakly. `ProjectPage` and `GoToPopover` are shared through an `Rc` and are no longer cloned.
- The place where the page views are drawn is a weak reference in `PageText`: it holds the view, and the view held it.
- The page views part from the input method when they leave the window. With IBus, which GNOME uses, the method kept the page and the page kept the method. CI found it: the development container has no IBus. It was repeated here with the IBus module unpacked beside the build, failing before and passing after.
- The menu of a chapter row leaves its list when the binder ends. A `GtkListBox` that is freed with a popover still in it never finishes.
- `look::connect_changed` forgets its listener when the widget is freed.

**The test.** The window smoke has a new scenario, `src/ui/smoke/closed_book.rs`: it closes a book that was only read, then one that was worked on twice with every module on, every view and every page layout, and fails if the session, the page, a widget or the text is still there. It failed before each part of the correction, the page views last. A new handler that holds its owner strongly makes it fail again.

**Evidence.** Development container, debug build, synthetic data: the application smoke of the default build, `fixture`, `cards`, `page-views` and `cards,page-views,focus-mode`; the keyboard smoke of the first and the last; 467 application unit tests; Clippy with `-D warnings` for all features; rustfmt. The smoke of `cards,page-views,focus-mode` ran with IBus too.

**The keyboard smoke that failed now and then** at `win.remove-personal-word`, also on `main` before this change ([run](https://github.com/paolo-santucci/stesura/actions/runs/52052998112)). The report shows that GTK gives the focus to its own first entry of the menu and the page then moves it to the entry of the word; the script waited for any entry, so its Return could come between the two. The entry of the word has a name now, `word-menu`, and the scripts wait for it. The failure itself could not be repeated here at will, before or after, so the cause is a reading of the order in the report.

**Limits.** Only books closed in the same window were measured, not a session of hours. Whether the crash of the smoke in CI had to do with these widgets is not known. The appearance does not change, so no mockup was compared.

**Next step.** A new candidate for the user test with this correction.

## Milestone 13: the second candidate for the user test (2026-12-27)

The candidate is `d5304a8`, `main` after pull request 93. It replaces `2d063c8`, which kept every closed book in memory. Besides Milestone 13 it has Focus Mode (14) and the import from NEO (15), which owner check 2 does not cover.

- [Application run](https://github.com/paolo-santucci/stesura/actions/runs/52064513853), started by hand on that commit: every job passed.
- [Flatpak run](https://github.com/paolo-santucci/stesura/actions/runs/52064515544) on that commit: passed; the bundle is its artifact `stesura-development-flatpak`, kept until 27 March 2027. It was not installed outside CI, and its checksum was not verified here.

**Open in Milestone 13.** As for the first candidate: MC-01 and the owner's check on real GNOME for Milestones 12 and 13, Orca included; MC-02 for the donation address and STO-11; the cause of the crash in CI.

**Next step.** The owner's check on this candidate.

## Milestone 13: the cause of the crash of the smoke (2026-12-27)

Requirement IDs: none; it concerns the safety of the text (E2E-05, STO-01). Closes the point left open in "the crash of the smoke in CI".

**The cause.** The crash came back in the smoke of pull request 95, and `.github/crash-trace.sh` kept its stack ([job](https://github.com/paolo-santucci/stesura/actions/runs/52154101048/job/161271966786)). The main thread is in `exit()`, among the exit handlers of the libraries. A worker thread of GTK is still filling a shape with cairo and jumps to an invalid address inside `_pixman_implementation_fill`. pixman frees its table of drawing functions in an exit handler of its own (read in the machine code of `libpixman-1.so.0.46.4`), and nothing waits for the threads of GTK. The earlier guess was right about the race and wrong about the thread, which is not of Mesa. That the thread draws an icon ahead is a reading: GTK has no symbols there. The three earlier crashes left no stack, so that they were the same is likely, not proven.

**The correction.** `src/process_end.rs` ends the process with `_exit`, without the exit handlers, as the last statement of `main`. Everything the application opened is dropped before it, as before. The earlier checkpoint had not done this, because it would have hidden an unknown cause; the cause is known now, and GTK offers no way to wait for its threads. It is the second `unsafe` block of the application. `libc`, already in the lock file through other crates, is now a direct dependency.

**The test.** A unit test starts itself ten times as a process that ends while four threads draw. With the ordinary `exit` it ended with a segmentation fault 10 times out of 10; with the correction it passes.

**Evidence.** Development container, debug build of the default features, synthetic data: 470 application unit tests; the application smoke against its golden file; Clippy with `-D warnings` for all features; rustfmt; the Python contract tests. 103 times, three at a time: start, new book, type, close within a second, read the file. No crash, and every word was there.

**Limits.** A crash at another moment would not be covered. The candidate `d5304a8` does not have this correction.

**Next step.** The next candidate takes it in.

## Milestone 15, lane 15-A: the goals of NEO (2026-12-27)

Requirement IDs: IMP-04, GOA-01, FR-34 (in part). It closes the next step of the checkpoint of lane 15-A: Goals and Sprints is in `main` (pull request 90).

**Changes.**
- The import brings the goal of each book, the words of each day and, when the library here has none, the daily goal. The new core module `neo::goals` reads them.
- The files of `progress/` are written with the book, before the rename that makes it appear, so no book is there without its goal. The days go in a file of their own, `6e656f00.toml`, not in that of the computer that imports: two computers that import the same library into a shared folder write the same file, and a day is not doubled.
- NEO can count characters (`countUnit`). Such numbers are kept in `imported/` and not used, because Stesura counts words, and the report says so.
- The report says that goal and days are here and that Goals and Sprints shows them, and has a line for the daily goal.

**A failure found by CI, older than this work.** The Italian smoke stopped once at the list of snapshots with "No such file or directory" ([job](https://github.com/paolo-santucci/stesura/actions/runs/52153553381/job/161269914807)). The list takes no lock, and a snapshot that went to the trash between the look at its record and the reading of it made the whole list fail. Such a snapshot is left out now. A new core test moves a snapshot away and back while the list is read: it failed with the same error before the correction and passes after it.

**Decisions assumed** (reversible). A day of NEO on which more was cut than written counts zero, as NEO shows it. Goals and days follow the word count of NEO and are not converted: for the same text Stesura can count a few words more or less.

**Evidence.** Development container, debug build, synthetic data: 1315 core tests with 3 of the long book (one more with the correction above, run with the other tests of the snapshots), 470 application unit tests, the application smoke of the default build and of `goals` against their golden files, Clippy with `-D warnings` for both, rustfmt and the Python contract tests. After main with the footnotes was joined, the tests (1332 and 472), the default smoke and Clippy ran again and passed. The smoke imports a goal, a day and a daily goal and reads them back. The other builds, the Italian smoke and the keyboard smoke are left to CI.

**Mockup check.** No mockup shows the import (see lane 15-A). The report has the same rows as before, one of them new; it was not captured again.

**Limits.** A book imported by a build older than this one keeps its goal in `imported/neo/book.json` only: an import never changes a book that is already here. With a Japanese or Chinese interface NEO counts characters without writing it in the library, so the import takes those numbers for words. Only invented libraries were imported.

**Next step.** Lanes 15-B and 15-C.

## Milestone 13: the third candidate for the user test (2026-12-27)

The candidate is `65b0a0e`, `main` after pull requests 96, 91 and 95. It replaces `d5304a8`, which could crash while closing. Besides Milestone 13 it has Focus Mode, Goals and Sprints, Footnotes and the rest of the Corkboard (14) and the import from NEO (15), which owner check 2 does not cover. New Chapter is on Shift+Ctrl+T now, and the check says so.

- [Application run](https://github.com/paolo-santucci/stesura/actions/runs/52161143068), started by hand on that commit: every job passed.
- [Flatpak run](https://github.com/paolo-santucci/stesura/actions/runs/52161144928) on that commit: passed; the bundle is its artifact `stesura-development-flatpak`. It was not installed outside CI, and its checksum was not verified here.

**Open in Milestone 13.** MC-01 and the owner's check on real GNOME for Milestones 12 and 13, Orca included; MC-02 for the donation address and STO-11.

**Next step.** The owner's check on this candidate.

## Milestone 14: LitRPG boxes and Vim keys, the core (2026-12-27)

Requirement IDs: EDT-10, EDT-09, MOD-07; in part EXP-01, IMP-04. Wave 14-2. The mockups of both screens were approved on 2026-12-28, after this part was built, so nothing new can be switched on yet.

**LitRPG boxes.** A box was a read-only block of the file. It is now `Block::Litrpg` in the document model, literal lines in the frozen syntax of [FILE-FORMAT.md](docs/FILE-FORMAT.md).
- A line of a box is a line of the chapter, so typing, selection, search, copy, paste and Undo work in it as in prose. Smart typing, bold and italic stand aside there, and Enter only adds lines.
- The session has the three commands of EDT-10: `open_box` for `[[` at the start of a line, `leave_box` for Enter on the blank last line, `unbox_first_line` for Backspace at the start. Each is one step of Undo. No key of the page calls them yet.
- The import from NEO makes boxes that can be edited. The PDF prints them in a frame (`litrpg` in `book.typ`, agreed with the export lane).
- On the page the lines are in IBM Plex Mono, `type.mono` of the design bible, now among the fonts of Stesura. The frame comes with the screen.

**Vim keys.** `vim` in the core, behind the feature `vim-keys` of the core alone: normal, insert, visual and whole-line visual mode, every motion of EDT-09, counts, `d`, `y` and `c` with a motion or doubled, `x`, `D`, `C`, `p`, `P`, `u`, Ctrl+R, `/`, `n`, `N`. It reads a key, the text and the caret, and answers with commands for the page. In insert mode it takes Esc alone. A line of Vim is a paragraph; plain `j`, `k` and the half page follow the lines of the screen, which the page measures.

**Key order.** `key_order` names the stages of MOD-07 once and offers a key to them in order. Its tests press keys on a real session: Vim with a box, Vim with a screenplay, poetry with a box, each with a composition of the input method. The screenplay is a stand-in until Milestone 14S. The page does not use `key_order` yet; it will when the Vim keys are connected.

**Assumptions to confirm.**
- The words of a box count in the totals (Q-01 is open).
- Two boxes side by side stay two.
- Text that joins a box loses its bold and italic; what a box cannot hold, such as a footnote, is refused.
- In normal mode Ctrl+D, Ctrl+U and Ctrl+R are those of Vim, before any shortcut of the application.

**Evidence.** Development container, debug build, synthetic data: 1410 core unit tests with all features, the pandoc comparison among them; the long book test; Clippy with `-D warnings` for all features; rustfmt; the Python contract tests; the application smoke of the default build and of `page-views` against their golden files. A box was opened in a real run at 1440x900, in the continuous view and as pages; with keys alone, two Enters and `x  "y" -- z` typed in it were saved as typed. The PDF block was compiled with Typst 0.13.1 and looked at.

**Mockup check.** 36, 37, 38, 39, 46 and 47: not delivered yet, not compared.

**Limits.** An input method was simulated, never a real one. The spell check still underlines words in a box as in prose. The keyboard smoke and the other feature builds were left to CI.

**Next step.** The screens: `[[`, the menu item and the frame of the box, the mode indicator, both rows of the Features page, and their smokes.

## Milestone 15, lane 15-B: reading Word, text and Markdown manuscripts (2026-12-27)

Requirement IDs: IMP-01, IMP-02, STO-12, part of FR-34. **Implemented in the domain library, not reachable from the application yet:** the preview has no approved mockup, so there is no menu item, dialog or drop target.

**What it does.** `stesura_core::import::FoundManuscript::read` reads a file and writes nothing. It returns the pages found, how they were found, the title, the author and a counted list of what was not carried over or changed. The pages are a `Manuscript`, so the preview can number and count them as the editor does.

- `Library::create_with_pages` makes a new book of them, complete or not at all.
- `EditingSession::insert_pages` puts them in an open book as one Undo step, with new identifiers. Their words count as carried, not as written.

**How it is built** (`crates/stesura-core/src/import/`). `plain_text`, `markdown` and `docx` each turn a file into the same pieces (`source`). `division` finds the pages in them, with the words for "chapter" in `labels`; `conversion` writes the body of each page in the dialect of Stesura and reads it back.

- *Pages*: from the headings; else from lines such as "Chapter 3" or numbers that count up; else from the page breaks; else the whole text is one chapter. What is not taken for a title stays in the text.
- *Kept*: bold, italic, underline, strikethrough, centred and right-aligned paragraphs, scene breaks, stanzas in a verse style, footnotes. A paragraph of Markdown that is already in the dialect of Stesura is taken as it is.
- *Changed, and counted*: endnotes become footnotes, a note on a title a paragraph below it, lists text with their bullet or number, a table a paragraph for each row, headings below the chapters bold paragraphs, tracked changes are taken as accepted, raised letters come down to the line, links lose their address.
- *Left out, and counted*: pictures and embedded objects, comments, hidden text, formulas, signs of symbol fonts, the list of contents, HTML tags.
- *Not reported*: fonts, sizes, colours, small capitals, headers and footers. They belong to the layout, which Stesura sets for the whole book.

**Files that are not trusted (STO-12).** Nothing is unpacked to the disk, no link is followed, a document type is refused, so no entity can grow. Limits: 12 million letters, 128 MiB for each part, 128 elements inside each other, 2 million nodes for each paragraph or table. A password or the format of Word 2003 has an error of its own.

**Dependencies.** `quick-xml` 0.43.0 (MIT) reads the XML and `pulldown-cmark` 0.13.6 (MIT, without its default features) the Markdown of others; `unicase` comes with the second. The licence inventory has them.

**Evidence.** Development container, debug build, synthetic data: 1,414 unit tests of the domain library, 59 of them new. Read by hand too, with a temporary program that is not in the repository: documents written by python-docx, by Pandoc and by LibreOffice, and a text exported by LibreOffice. The one of LibreOffice showed two ways of drawing a scene break that were missed, now covered by tests. A Markdown file of a million words took 3 seconds in a release build.

**Limits.** No document saved by Word itself was read. A text file that is not Unicode is read as Western European. A deleted paragraph mark in tracked changes does not join the two paragraphs. The round trip with the export to Word (15-C) has no test: the lane that merges second adds it. No screen changed, so no mockup was compared.

**Next step.** The preview, New › Import Manuscript…, dropping a file on a shelf and Import Chapters…, when the owner has approved the mockup.

## Milestones 14, 14S and 15: the mockups that were missing (2026-12-28)

Requirement IDs: FR-38; the screens of EDT-04, EDT-05, EDT-09, EDT-10, LNG-01, LNG-07, LIB-04, LIB-05, BND-01 to BND-04, COV-02 to COV-04, SCR-01 to SCR-06, IMP-01, IMP-02 and EXP-01 to EXP-07. No code changed.

**Changes.** 43 mockups, 36 to 39 and 46 to 84, are in `design/mockups/`, with their index. The owner approved them on 2026-12-28, and chose Wiktionary for Look Up, which closes Q-08. The design bible has their rules in section 6.10, and the plan names them in the three milestones.

**Decisions assumed** (reversible). In a screenplay Ctrl+1…7 chooses the element, as SCR-02 asks, so the views change from the switcher.

**Evidence.** HTML renders, checked by eye on contact sheets before the owner saw them. They are not screens of the application: each lane still records its own mockup check.

**Next step.** Waves 14-2 and 14-3, Milestone 14S, lanes 15-B to 15-E.

## Milestone 14: switches for Poetry and Chapter Notes Pages (2026-12-27)

Requirement IDs: OPT-01, OPT-03, MOD-01 to MOD-06, NOT-01, EDT-03 (the command, not its key). First part of wave 14-2. The owner decided on 26 December that both, which every book had, become features to turn on, as in NEO: on in a library that exists, off in a new one.

**What the author sees.**
- Preferences, Features has two more rows, Chapter Notes Pages and Poetry, with the texts of mockup 21.
- Poetry off: the Format menu has no Poetry entry. Verse already written stays verse on the page, in the file and in the PDF, and Body Paragraph still turns it into prose.
- Chapter Notes Pages off: the Notes view shows the notes of the book. A chapter that has notes keeps its page, and Go To still lists every note, so nothing written is out of reach. An author who deletes the last letter stays on the page until they leave it. The short sketch of a chapter row is not part of the feature.

**Which library is new.** The first time a build with the switch opens a library, `Library::settle_features` gives each of the two a flag when `library.toml` has none: on when the library has a `library.toml` or anything in `books/`, off otherwise. The flag is stored at once, because after its first book a new library looks like an old one. A choice of the author is never changed, and a damaged file is not written. The list of these features is closed (`ONCE_ALWAYS_ON`): a feature that is new to the author stays off everywhere.

**Structure.** Cargo features `poetry` and `chapter-notes` in both crates. Each module only makes an offer to a host of its own (`look`, `note-pages`); the command and the view stay in the shell, because they write the book. A build without the modules has neither the command nor the page of a chapter without notes. The test bundle has both.

**Mockups.** Captured with `tests/capture_mockups.py` under Xvfb at 1440 x 900, dark, debug build with the modules of the bundle.
- 21: the two rows match in name, description and control. `CANON GAP` in bible 6.9: the groups (Planning, Writing), All Features and the line under the title are still absent, as decided for the first module (OQ-09).
- 14: unchanged with the module on; the gaps of Milestone 7 stay (headings and lists, the button to the notes of the book). `CANON GAP` in bible 6.7: no mockup shows the view with the module off.
- 12: the main menu is unchanged. The open Format submenu was not captured; the smoke checks its entries and their order.

**Tests.** New unit tests in `storage/settled_features.rs`, two of which failed before the rule existed. New window smokes `src/ui/smoke/poetry.rs` and `src/ui/smoke/chapter_notes.rs`, written together with the code and so not seen to fail first; leaving the Poetry action always on, or not looking at the notes already written, makes the smoke fail. New parts `poetry` and `chapter-notes` of the keyboard smoke, two CI jobs, two golden files.

**Evidence.** Development container, debug builds, synthetic data: core tests 1,355 (default) and 1,369 (all features), application tests 474 and 548; Clippy with `-D warnings` for the default build, each new feature and all features; rustfmt; the Python contract tests; the application smoke of the default build, `poetry`, `chapter-notes`, `fixture` and the seven modules of the bundle; the keyboard smoke of the first three and of the last. After joining `main` (the goals from NEO) the smoke of the bundle and the contract tests were repeated. CI is on the pull request.

**Limits.**
- The smoke of a build with `--all-features` stops at a check of the fixture that counts its own two actions and finds the one of Footnotes too. No CI job makes that run, and it is older than this change.
- Ctrl+Shift+Enter for a poetry paragraph (EDT-03) is still not bound.
- Not tried on real GNOME or with Orca.

**Next step.** The rest of wave 14-2: Alignment and Other Fonts, LitRPG, Vim Keys, Read Aloud and Look Up.

## Milestone 15-C, first part: the formats and Export Chapter… (2026-12-27)

Requirement IDs: EXP-01 and TIT-04 in the core, EXP-02 in the window as PDF, EXP-08 for the module More Exports in the core. Closes G-28. What an author can do now is export one chapter as PDF. **EPUB, Word, Markdown, HTML and TXT cannot be reached from the window yet**: no approved mockup shows where the format is chosen.

**One input for every format.** `export/publication.rs` has `Publication`: a book or one chapter, with the words of its headings. `Composition::new` takes it instead of five arguments. `DocumentFormat` in `export/document.rs` writes the other formats, through the same guarded write as the PDF: whole or not at all, never over a file nobody agreed to replace, nothing after Cancel.

**What leaves the book is decided in one place.** `export/printed.rs` turns the pages into pieces that have no room for a placeholder, an anchor, the mark of a section or the attributes of a span, so no writer can let one out. It also numbers the footnotes, drops pages with nothing on them and makes the Contents. Notes and Darlings are not in a chapter and never get there.

| Format | What it is |
|---|---|
| EPUB 3 | One file for each page, a navigation document that is also the Contents page, landmarks, accessibility metadata, footnotes as pop-ups, the cover given by the caller. The reader chooses the font; no initials |
| DOCX | Named styles (Title, Heading 1 and 2, Body Text, First Paragraph, Verse, Scene Break), real footnotes, a Contents field with its entries, page numbers, the body font of the book at 12 pt with 1.5 lines, A4 or Letter by the language |
| Markdown | The spelling of the files of the book, so that Stesura and Pandoc read it again |
| HTML | One page that needs no other file |
| TXT | The words, with the footnotes under each chapter |

The last three are behind the feature `more-exports` of the core. No switch in Preferences names it yet, because it would do nothing. No dependency was added.

**Export Chapter….** The row menu has it after Move Down, on a page of the story with text (mockup 08). It opens the file chooser for a PDF named after the book and the chapter. The PDF has no title page, does not start with a blank page, and the chapter keeps its number. `book.typ` has two new parameters for this, `title-page` and `breaks`.

**Evidence.** Development container, debug build, synthetic data.
- `tests/check_exports.py`, new, runs in CI in the job `tests-all-features`: Pandoc 3.15 reads the EPUB, the DOCX, the HTML and the Markdown and finds the words in order, the emphasis and the footnotes; every link in the EPUB and the DOCX leads somewhere; no placeholder, anchor or section mark is in any file. Here EPUBCheck 5.2.1 ran apart on the same kind of book: 0 errors, 0 warnings.
- LibreOffice 24.2 opened the DOCX and Chromium the HTML; both were looked at. Microsoft Word, Apple Books, Kindle and Thorium were not tried.
- `tests/check_pdf.py` in its three formats, after the change of the template.
- After joining `main`: 550 application and 1404 core unit tests with all features. Before it: 1379 core tests without features; Clippy with `-D warnings` for the default and for all features; rustfmt; the application smoke against its golden file, with a new scenario for one chapter; the keyboard smoke, which opens Export Chapter… by keys alone; the Python contract tests of packaging and catalogs.
- The unit tests of the writers were written together with the code, not seen to fail first. Two failed at their first run because they expected a lone `<` to be escaped; the expectation was wrong, as the codec keeps it.

| Mockup | Result | Notes |
|---|---|---|
| 08 | matches | Capture under Xvfb with `tests/capture_mockups.py --only 08`: Export Chapter… stands alone between Move Down and Move to Darlings |

**Limits.** The title page of the PDF does not show the author, as before; those of the other formats do. The test that exports a DOCX and imports it again came with the import (15-B).

**Next step.** The choice of the format, in the next section.

## Milestone 15-C, second part: the choice of the format (2026-12-28)

Requirement IDs: EXP-01, EXP-02, EXP-08, FR-38. An author can now export the book or one chapter as PDF, EPUB or Word, and with the module More Exports also as Markdown, a web page or plain text. The owner approved mockups 55 and 56 on 2026-12-28.

**One dialog.** `src/ui/export_dialog.rs` asks for the format, then the file chooser opens. The formats are offers of the window: the slot `export` of `BookHosts` takes a `FormatItem` (`src/ui/export_format.rs`), so the dialog names no format and no module. Those of the shell come first, those of modules under "More Formats". `src/ui/pdf_export.rs` is now `src/ui/book_export.rs` and writes any of them, with the same progress, Cancel, toast and banner. Export… in the preview goes straight to the PDF.

**Without Typst** there is no Preview and no PDF row; the other formats stay. Before, both export commands were absent.

**More Exports** is a module with a switch in Preferences, off at first: descriptor in the core, `src/ui/more_exports.rs` in the application, the CI job `smoke-more-exports`, and the bundle. It has no command of its own.

**What is remembered.** The format and the folder of the last export, on this computer, in `export.toml` beside `window.toml` (`storage/export_file.rs`). A damaged file is left alone.

**The cover.** The EPUB of a whole book has the generated cover of the shelf, 1600 by 2400 pixels. It is drawn on the main thread and packed as PNG on the thread of the export. The EPUB of a chapter has none.

**LitRPG boxes.** Joined with their core (pull request 101), the exports read `Block::Litrpg` instead of looking for the fence of a block that is not understood. After joining, 552 application and 1511 core tests passed with every feature; the smoke runs below are from before joining and are repeated by the CI.

**Evidence.** Development container, debug build, synthetic data.
- The application smoke against its golden file in the plain, fixture and More Exports builds, with new scenarios: the choice of the format and what it remembers, EPUB with the cover and Word, and the three formats of the module with its switch on and off. The keyboard smoke in the same three builds.
- `tests/reference_tasks.py`: BEN-17, the PDF by keys alone, takes 3 steps of 4.
- EPUBCheck 5.2.1 on the EPUB that the application wrote, with its cover: 0 errors, 0 warnings. The cover was looked at.
- The first run of the smoke and of the keyboard smoke failed: a key pressed while the dialog was fading away did nothing. The dialog now counts as closed as soon as it starts to close.
- After joining `main` with the import: 550 application and 1465 core unit tests with all features, the core tests without features, Clippy with `-D warnings` for the default, for More Exports and for all features, rustfmt, the licence inventory and the Python contract tests.

The mockups are in the next section.

**Seen in the CI.** On `c627c86` the keyboard smoke of Chapter Notes Pages stopped with an X error: `xdotool` was going through the windows while the file chooser closed. The step now looks again until its time limit. The same runs log `gtk_box_remove: assertion 'GTK_IS_BOX (box)' failed`. By its source, the path bar of the GTK 4.22.4 file chooser does this when it is closed while its folder is still being read; no code of Stesura is involved, and the development container did not reproduce it in 19 runs. One of those runs, before the correction, failed and its log was not kept, so its cause is not known; after it, eight whole runs passed. The job `release-keys` failed on the same commit because the window was not ready within 10 seconds of the start; three runs of the same release build passed in the development container.

**Limits.** Under Xvfb the file chooser is that of GTK, not that of the desktop: the folder it proposes inside the Flatpak was not tried. Microsoft Word, Apple Books, Kindle and Thorium were not tried.

**Next step.** 15-D: Manuscript Format, Paperback for KDP and Email Draft to Myself (mockups 73 to 76).

## Milestone 15 mockup check: exporting (2026-12-28)

**Means of capture.** `tests/capture_mockups.py` in the development container: Xvfb, 1440 x 900, compared by eye. 55 is a build without modules, 56 one with the modules of the bundle. The accent is that of the system, and the book is the synthetic one of the script.

| Mockup | Result | Detail |
|---|---|---|
| 08 | matches | Judged for Export Chapter… only, which stands alone between Move Down and Move to Darlings. Captured on 2026-12-27, before the dialog, which does not change the menu |
| 55 | matches | Rows, texts, buttons and order. The note under the list stands a little lower, at the spacing of `AdwPreferencesPage` |
| 56 | matches | As 55, with More Formats and its three rows; Word, the last format used, is chosen |

## Milestone 14: LitRPG boxes and Vim keys, the screens (2026-12-28)

Requirement IDs: EDT-10, EDT-09, NAT-02, KEY-01, KEY-06, MOD-01 to MOD-07, OPT-01, OPT-03. Second half of these two parts of wave 14-2, after the core (PR 101). Both modules are off until the author turns them on.

**LitRPG boxes.** Cargo feature `litrpg`.
- A box has its frame in the continuous view and on the pages, with the module on or off.
- With the module on, `[[` at the start of a line opens a box, Enter on its blank last line leaves it and Backspace at its start gives the first line back to the prose. "LitRPG Box" is a check item of Format, after Poetry.

**Vim keys.** Cargo feature `vim-keys`.
- Normal, Insert and Visual, with a block caret and the name of the mode in the corner or, in a narrow window, at the start of the subtitle. The part of the periphery that shows the mode does not dim.
- Every key of the core works on the page, in both views. A command is one step of Undo; copies go through the clipboard of the system and keep formatting. `/`, `n` and `N` are Find and its two steps.
- The keys are listed in Keyboard Shortcuts and in Preferences while the module is on.
- Ctrl+D, Ctrl+U and Ctrl+R come before the shortcuts of the application, except in Insert mode, where Ctrl+U is Underline.
- The switch belongs to the computer (`vim_keys` in `page-look.toml`), not to the library: a habit of the hands does not follow the book to another keyboard. This is a decision assumed, and reversible.

**Structure.** `page_keys` offers a key to the stages of `key_order`; `typed_character` is the one place where a character typed on the page is seen; `book_commands` is what a writing aid may ask of the book. `litrpg` and `vim_keys` know those and not each other. `block_caret`, `box_frame`, `display_lines` and `key_caps` draw and measure. In the core, `EditingSession::paste_passage` pastes as lines and more than once in one step.

**Mockup check.** In the section below.

**Tests.** New window smokes `smoke/litrpg.rs` and `smoke/vim_keys.rs`, new parts `litrpg` and `vim-keys` of the keyboard smoke with real key presses, two CI jobs, two golden files, unit tests beside the new modules. The smokes were written with the code; that of the Vim keys failed first on the Undo of a paste, on a hit of Find taken for a selection and on the list of keys, and each was a real defect.

**Evidence.** Development container, debug builds, synthetic data: core tests 1,443 (default) and 1,477 (all features), application tests 481 and 559; Clippy with `-D warnings` for the default build, each module and all features; rustfmt; the Python contract tests; the application smoke and the keyboard smoke of `litrpg`, of `vim-keys` and of the nine modules of the bundle, in English and in Italian. After joining `main` (the export of books) the runs were repeated with ten modules: 1,514 core and 560 application tests with all features. CI is on the pull request.

**Limits.**
- Text that an input method or an on-screen keyboard commits without a key is not stopped in Normal mode.
- The spell check underlines words in a box as in prose.
- An empty last line of the book inside a box has the height of the prose until a letter is typed.
- On the pages, the block over a large initial covers part of the letter.
- Not tried on real GNOME, on Wayland or with Orca.

**Next step.** The rest of wave 14-2: Alignment and Other Fonts, Read Aloud and Look Up.

## Milestone 14 mockup check: LitRPG boxes and Vim keys (2026-12-28)

**Means of capture.** `tests/capture_mockups.py --only 36,37,38,39,46,47` on a debug build with the modules of the bundle in the development container: Xvfb, 1440 x 900 and, for 47, 400 x 860, dark scheme, Paper, compared by eye.

| Mockup | Result | Detail |
|---|---|---|
| 36 | matches | Frame, letters, caret on the empty last line, the space around the box. The book of the check also has the title of the chapter and a placeholder in view |
| 37 | matches | The item, its place after Poetry and its check. Older than this change: no line between Strikethrough and Flush Paragraph, and GTK puts the check before the label |
| 38 | matches | The block and the outlined mode before the chapter. The block is as high as the line, like the selection of the page, and not only as the letters |
| 39 | matches | The whole paragraph, with the block on its last letter. The colour of the selection is that of the system |
| 46 | CANON GAP | Rows, words and keys as drawn. The search of `AdwShortcutsDialog` shows one list without the headings, and its field takes the place of the title. Decision: 2026-12-28, assumed, the standard dialog stays; without a search the groups have their headings (bible 6.10) |
| 47 | CANON GAP | The mode leads the subtitle and the block is on the page. `AdwWindowTitle` dims its whole subtitle. Decision: 2026-12-28, assumed, the mode is bold and not brighter (bible 6.10). The subtitle is cut sooner, because the header also has Back and Close |

## Milestone 15, lane 15-B: Import Manuscript… (2026-12-28)

Requirement IDs: IMP-01, STO-12, part of FR-34. **Implemented and reachable:** New › Import Manuscript… in the library, and a file dropped on a shelf. **Not implemented:** Import Chapters… in an open book (IMP-02, mockups 52 to 54), which waits for the module More Exports.

**What the author sees.** The file chooser shows Word, text and Markdown files, old `.doc` files among them. The preview has the title and the author, to change, then "Needs a Look" with what changed or was left out, then every page found with its number, sections and words. Nothing is written before Import. Then the book is made off the main thread, takes the first place on its shelf and opens. A file that cannot be read gives an alert with what to do.

**How it is built.** `src/ui/manuscript_import.rs` reads, asks and writes; `preview_text` has all the words and no widget; `preview_dialog` the widgets; `refusal` the words of the alert. `bookshelf/drag.rs` takes the dropped file. In the domain library, `FoundManuscript::replaced` names the pages with a table or a list, `ImportError` tells an old Word document from one with a password, and tracked changes that touch count as one.

**Decisions assumed** (reversible).

- A title taken from the name of a file gets spaces for its hyphens and one capital: "Winter notebook", where mockup 50 has "Winter Notebook". Capitals on every word are wrong in Italian.
- The imported book opens, as a new book does. A dropped file goes first on the shelf it was dropped on; two files at once are refused with a toast.
- A chapter without a title shows its first words, as the one of mockup 50 does.

**Evidence.** Development container, debug build, synthetic data. The unit tests of `import`, the words of the preview and of the refusals, and the new smoke scenario pass; the smoke runs the refusal, the preview, the check that nothing is written before Import, and the book open on the shelf chosen. On this host the smoke needs `GSK_RENDERER=cairo`: the software driver of Mesa stops on an illegal instruction. The drop itself has no automatic test; it calls the function that the smoke calls.

**Seen in the CI.** After joining LitRPG and Vim keys, the Flatpak smoke stopped in `smoke/vim_keys.rs` here and on `main` (`4c35cf7`): it gave 30 ms to a mode that follows on an idle, too little for a slow computer. The smoke now waits for the mode, for the hit of Find and for the list of the shortcuts. The application did not change.

**Limits.** No document saved by Word itself was read. The file chooser of the portal and a drop in the Flatpak were not tried.

**Next step.** Import Chapters… and the round trip with the export to Word, when More Exports is in main.

## Milestone 15 mockup check: import of a manuscript (2026-12-28)

**Means of capture.** `tests/capture_mockups.py` on a debug build in the development container: Xvfb, 1440 x 900, light style, compared by eye. The script writes the files, so the figures differ from those drawn, and opens them through the file chooser of GTK. The accent and the interface font are those of the container.

| Mockup | Result | Detail |
|---|---|---|
| 48 | matches | New Book, New Shelf…, a line, Import Manuscript…, Import From NEO… |
| 49 | matches | Header, names, the three rows of Needs a Look, Pages Found with the Parts as headings. The title has the focus and is selected, as in Book Details; the mockup draws a caret |
| 50 | matches | Natural height, one page with its first words. The title has one capital, see the decisions above |
| 51 | matches | Heading, text and Close |

## Milestone 15, lane 15-B: Import Chapters… and the round trip with Word (2026-12-28)

Requirement IDs: IMP-02, IMP-01 (Word), part of FR-34. **Implemented and reachable:** main menu › Import Chapters… in an open book, with the module More Exports on. This completes lane 15-B. **Not implemented:** nothing of the lane.

**What the author sees.** The file chooser, then the preview of Import Manuscript… without the names of the book and with "Place After", which starts at the chapter of the caret. The numbers of the pages found follow the place chosen. Nothing is written before Import. The pages then go in as one Undo step, the caret goes to the first of them and a toast says how many came, with Undo.

**How it is built.** `src/ui/chapter_import.rs` owns the action and its steps, and shares the chooser, the reading, the preview and the refusals with `src/ui/manuscript_import`. The entry belongs to `src/ui/more_exports.rs`, so it leaves the menu with the module. In the domain library, `Manuscript::outline_of_added` numbers pages for a place before they are in the book, and `FoundManuscript::without_contents` leaves out a list of contents that the book makes by itself.

**The round trip.** `import::tests::an_exported_word_document_comes_back_as_the_same_book` exports a book with a Contents, a Part, a prologue, chapters, an epilogue, marks, footnotes, a scene break, a centred paragraph and verse to Word and reads it again. It showed two faults, now corrected: the name of the author on the title page became a page of the book, and the heading of the Contents was read as text. A line below the title of a document is now left out when it is the author that the properties name, and the style "Front Heading" is a heading.

**Limits.** A dedication comes back from Word as an unnumbered page, because nothing in the document says what it is. No document saved by Word itself was read. The import into an open book was not tried in the Flatpak.

**Evidence.** Development container, debug build, synthetic data. 489 application tests and 1,477 of the core pass without the optional modules, 567 and 1,517 with all of them; Clippy passes both ways. The smoke of the build with More Exports gives its golden output: it checks the numbers for two places, that nothing is written before Import, and that one Undo takes all the pages back.

**Open: a warning of GTK in the CI.** The smoke of the Corkboard on `19dc398` ([job](https://github.com/paolo-santucci/stesura/actions/runs/52290767578/job/161713598026)) stopped because GTK logged `g_signal_handler_disconnect: assertion 'handler_id > 0'` and `gdk_frame_clock_idle_end_updating: assertion 'priv->updating_count > 0'`. That build has no Import Chapters…, and the time of the message, compared with another run, points at the scenarios between fast typing and Placeholders. It did not come back in 4 whole runs and about 90 runs of those scenarios alone, all with the cairo renderer, which the CI does not use. The cause is not known. The smoke now prints the calls that led to a warning, so the next one says where it is.

**Next step.** Lanes 15-D and 15-E.

## Milestone 15 mockup check: Import Chapters (2026-12-28)

**Means of capture.** `tests/capture_mockups.py` on a debug build with the module, in the development container: Xvfb, 1440 x 900, dark style as drawn, compared by eye. The script writes a Markdown file where the mockup names a Word document, and the caret is in the second chapter where the mockup has the third, so the numbers differ by one. The accent and the interface font are those of the container.

| Mockup | Result | Detail |
|---|---|---|
| 52 | matches | Import Chapters… after Export… |
| 53 | matches | Header, Place After, the picture left out, three pages with numbers, sections and words |
| 54 | matches | The first chapter imported is open with the caret at its start; toast "3 chapters imported" with Undo |

## Milestone 14, wave 14-3: Pen Names and Bound Shelves (2026-12-28)

Requirement IDs: LIB-05, the duplicate and the export of LIB-04, BND-01 to BND-04, part of EXP-01 to EXP-03. **Implemented and reachable** with the module Pen Names and Bound Shelves on (Preferences, Features; off in a new library). **Not implemented here:** the submenu Cover of mockup 65, which comes with the module Covers.

**What the author sees.**
- The title of the library is a menu with the pen names, how many books each has, and New, Rename and Remove. One name is in use at a time: its shelves are on screen and it signs new books. Remove asks which name takes the books and the shelves.
- The menu of a book has Duplicate, Move to Pen Name and Export….
- The menu of a shelf has Bind Into One Book. The volume then stands before its books. Its dialog has the title, the author, the pages and the books in their order, two choices about Parts and numbers, Export… and Unbind.

**How the data is kept.** No book and no file that existed changes its format, so there is nothing to convert. `pen-names.toml` and `volumes.toml` are new and optional, and `volumes/<id>/` has the format of a book ([FILE-FORMAT.md](docs/FILE-FORMAT.md)). An older version shows every shelf and every book. Binding, ordering and unbinding write nothing in the books; the smoke compares them byte by byte. A shelf that is removed while its volume has written pages leaves them as a book. The daily backup holds the new files.

**How it is built.** In the domain library: `storage/pen_names`, `storage/volumes`, `storage/book_duplicate`, and `volume`, which makes one text of the pages and the books for every format of export. In the application: `bookshelf/pen_names`, `bookshelf/binding`, `bookshelf/volume_dialog` and `bookshelf/shelf_export`; `export_file` has the steps that the export of an open book and that from the shelf share. The pages of a volume open in the editor as any book does.

**Decisions assumed** (reversible).
- A command signs a book again only where its author is the old name; another signature is the author's own.
- A copy has the text, the notes, the cards, the Darlings and the goal, not the snapshots or the words of each day.
- A page of a volume that is still empty is left out of the export, and the volume gets a Contents when it has none.
- The shelves of a library that had no pen names, and those of an import from NEO, belong to the first name.
- The choices of the interface are `CANON GAP`s in the bible, 6.6 and 6.10.

**A fault found by the keyboard smoke.** A command of the menu of a book could take the tile away before the menu had let go of it, and GTK then used a widget that was gone. It was there before for every command that rebuilds the shelf, and came up in 2 of 8 runs with Duplicate. The menu now goes with its tile; 24 runs passed.

**Evidence.** Development container, debug builds, synthetic data. Core tests 1,504 (default) and 1,544 (all features), application tests 570 (all features); Clippy with `-D warnings` for the default build and for all features; rustfmt; the Python contract tests. The new window smoke `smoke/pen_names.rs` and the new part `pen-names` of the keyboard smoke, with real key presses, pass, and so do both smokes of the default build. The new smoke makes a PDF and an EPUB of a volume and checks that the PDF has its seven pages. A shelf is exported without opening its books. The tests were written with the code, not before it.

**The warning of GTK left open under lane 15-B is explained and fixed.** It stopped `smoke-cards` on the first push of this branch ([job](https://github.com/paolo-santucci/stesura/actions/runs/52310084582/job/161778896608)), and the calls that the smoke now prints led to it. The page went off the screen while GTK still scrolled it. `gtk_adjustment_enable_animation` of GTK 4.22.4 then sets the last value, and when a listener of that change sets the scroll again, as the text view does, it disconnects from the frame clock twice. `ManuscriptView` now ends the scroll before it leaves the screen. A scenario of `smoke/new_page.rs` gave both messages before the fix and none after it. A scroll that is cut short stays where it was. The fault in GTK itself has not been reported.

**Limits.** Not tried on real GNOME, on Wayland or with Orca. Dragging a page in the dialog was not tried with a pointer; its keys are in the keyboard smoke. See also [known-limitations.md](docs/testing/known-limitations.md).

**After joining lane 15-D.** The export of the shelf and that of an open book share the file chooser, the memory of the last export, the writing and the toasts (`export_file.rs`), now for one file and for a folder. The group Agents and Printers needs the open book, so Export… from the shelf does not have it.

**Next step.** The submenu Cover, with the module Covers, in its own pull request.

### Execution report

| Denominator | Before | After |
|---|---|---|
| Requirements LIB-04 and LIB-05 complete | 0 of 2 | 2 of 2 |
| Requirements BND-01 to BND-04 reachable | 0 of 4 | 4 of 4 |
| Mockups 64 to 68 compared | 0 of 5 | 5 of 5 |

**Diagnostica GitHub.** Trigger: a request of the owner in the project. Read and write with git and the REST API of GitHub; the branch started from `2fff75a`. The CI runs are on the pull request; none is claimed here. Merging waits for the owner.

## Milestone 14 mockup check: pen names and bound shelves (2026-12-28)

**Means of capture.** `tests/capture_mockups.py --only 64,65,66,67,68,bound-book-end` on a debug build with all the modules in the development container: Xvfb, 1440 x 900, light style, compared by eye. The covers are drawn from other seeds, and the accent and the interface font are those of the container.

| Mockup | Result | Detail |
|---|---|---|
| 64 | matches | Heading, the two names with the dot and their books, the line, the three commands |
| 65 | not delivered yet | All but the submenu Cover (M14, wave 14-3, the module Covers): the menu still has New Cover. The keys that exist are shown, an older `CANON GAP` |
| 66 | deviation fixed | Rename… stood in a section of its own; it is now with Move Up and Move Down. Move Down is absent on the last shelf. The title is the menu button, a `CANON GAP` of the bible 6.10 |
| 67 | deviation fixed | The edges behind the volume were one grey shape, because GTK draws the first shadow at the bottom; they are now two pages with their lines. The title as for 66 |
| 68 | CANON GAP | Header, rows, Parts, words, switches and Unbind as drawn. The standard rows are higher, so Unbind is reached by scrolling; it was captured too. The title as for 66 |

## Milestone 15, lane 15-D: agents and printers (2026-12-28)

Requirement IDs: EXP-03 to EXP-07, part of FR-34. **Implemented and reachable:** Export… has the group "Agents and Printers" with Manuscript Format, which belongs to More Exports, and Paperback for KDP; the main menu and Ctrl+E have Email Draft to Myself. **Not implemented:** nothing of the lane; the proof on a printed copy that EXP-06 asks for is not made.

**What the author sees.** Each row of the group opens a page of the same dialog. Manuscript Format writes a Word document or a PDF with the contacts and the rounded count of words on the title page. Paperback writes two PDF files into a folder and never replaces one that is there. Email Draft composes the PDF of the text of that moment, opens a message with it in the mail application and sends nothing.

**How it is built.** Every export is a `Job` (`src/ui/export_job.rs`) that `BookExport` runs, so progress, Cancel, failure and Try Again are the same for all. The pages are offers of the host slot `export-page` (`export_page.rs`); `paperback_page.rs` and `more_exports/manuscript_format.rs` are the two there are, and a module can add its own. `email_draft.rs` has the dialog and `mail_portal.rs` the call to `org.freedesktop.portal.Email`; without it the author saves the PDF, and a `mailto:` address opens the message. In the core, `export/paperback.rs` holds the rules of the printer, `export/manuscript_format.rs` the manuscript, `export/fingerprint.rs` the SHA-256 of the Plain Text export, and `storage/publishing_file.rs` what is remembered (`docs/FILE-FORMAT.md`).

**The numbers of KDP.** Inside margin 0.375 in to 150 pages, 0.5 to 300, 0.625 to 500, 0.75 to 700, 0.875 to 828; the build adds a quarter of an inch to each. From 24 pages to 828 on white and 776 on cream paper. The spine is 0.002252 in a page on white and 0.0025 on cream, with words from 80 pages, and the bleed is 0.125 in. The help pages of KDP could not be opened from the container: the numbers are those that a web search gave of them on 2026-12-28. **To check on the pages themselves before the release.** The trim is 5.5 × 8.5 (C-9 of the clarification).

**Decisions assumed** (reversible).

- The email draft and the paperback need no module; Manuscript Format is in More Exports, as agreed (clarification, 15-D).
- The two manuscript fonts are Liberation Serif, which has the widths of Times New Roman, and Courier Prime in the PDF; the Word document names Times New Roman and Courier New.
- What is remembered for all the books is in `publishing.toml` of the library, so a library in a shared folder carries the address of the author.
- An attachment stays in the cache of the application for a day, because the mail application may read it late.

**A fault found by the smoke.** The rule that never divides a name was first a pattern in Typst. It stopped every export with "maximum grouping depth exceeded" on a paragraph with many hundreds of capital letters. The words are now marked in the source (`export/composition/names.rs`), and only for a paperback. German is left out, because it writes every noun with a capital letter.

**Evidence.** Development container, debug build, synthetic data. 500 application tests and 1,498 of the core pass without the optional modules, 580 and 1,547 with all of them; Clippy, the smoke and its golden output pass both ways, and so does the keyboard smoke. `tests/check_agents.py` reads the files with poppler and Pandoc: exact sizes, margins, blank pages without header, chapters on the right, the width of the spine, embedded fonts, header and numbers of the manuscript. The smoke drives both pages, the refusal of a wrong ISBN, two exports into one folder, a book that is too short, and the email draft with a portal of its own on the bus.

**Limits.** No file was uploaded to KDP, nothing was printed and no real mail application was used; the portal was not tried in the Flatpak. No document was opened in Microsoft Word.

**Next step.** Lane 15-E, and mockup 81 of the screenplay in the same dialog.

## Milestone 15 mockup check: agents and printers (2026-12-28)

**Means of capture.** `tests/capture_mockups.py --only 73,74,75,76` on a debug build with More Exports in the development container: Xvfb, 1440 x 900, dark style as drawn, compared by eye. The count of words and the time are those of the run. The accent and the interface font are those of the container.

| Mockup | Result | Detail |
|---|---|---|
| 73 | matches | Three groups, order, words and the note at the end |
| 74 | deviation fixed | Rows, words and choices as drawn. The dialog kept the height of the page before and hid the last row; each page now has its own height. The first entry has the focus, which the mockup does not draw |
| 75 | CANON GAP | Rows, words and choices as drawn. An empty ISBN shows its title alone, where the mockup has "Not set" (bible 6.10) |
| 76 | matches | Address, note, both rows. The address is selected; the mockup draws a caret |

## Milestone 14S: screenplays (2026-12-28)

Requirement IDs: SCR-01 to SCR-07, GOA-04, ROW-06, the Fountain and Final Draft part of IMP-03, MOD-08 for the screenplay, FR-32, part of FR-05. **Implemented and reachable**, with the module Screenplay on. **Not implemented:** see Limits.

**What the author sees.** New Screenplay is on the shelf and in the New menu. The screenplay opens on US Letter pages in Courier Prime, with the caret after its title page. The first letters of a line say what it is (INT., a name in capitals, a bracket, TO:), Enter and Tab go to the element that usually follows, Ctrl+1 to Ctrl+7 choose one, and Undo takes back a wrong guess alone. Places, times of day and the next speaker are proposed in grey. BOOK has the element of the caret and the scenes with their length in eighths; Structure has a card for each scene, whatever the switch of Cards says, or a line in the outline in a build without Cards (MOD-08). Export… offers PDF, Fountain and Final Draft. Import Manuscript…, a file dropped on a shelf and pasted text read Fountain, and the first two Final Draft. The shelf shows a typed cover with the pages and the minutes.

**How it is built.** In the core, `fountain` reads and writes the text, `screenplay/typing.rs` holds the rules of the keys, `screenplay/layout.rs` breaks the pages for the screen, the PDF and the counts alike, `export/script.rs` and `export/fdx.rs` write the files, and `storage/screenplays.rs` makes a new one. In the application, `src/ui/screenplay` is the module and `script_export.rs` its formats; the page is the one of the page views. The format is additive: a book of prose is written as before, and `format = "screenplay"` is refused by a build that does not know it (`docs/FILE-FORMAT.md`), so no book had to be converted.

**With the module off** a screenplay opens, is written, exported and counted. Only New Screenplay, the import and the keys of the elements go.

**Decisions assumed** (reversible).

- A Shot, which Fountain does not have, is an action line with the note `[[element: shot]]` (MC-01 of the plan). Other applications hide the note.
- The identifiers of the scenes are in `script.toml`, so the Fountain file has nothing of Stesura in it.
- The type has its true measures, 10 characters and 6 lines to the inch, smaller than the mockups draw it. Page and PDF break at the same lines.
- The views have no key of their own in a screenplay (bible 6.10).
- The fingerprint of an Email Draft is that of the Fountain file, because a screenplay has no Plain Text export.
- A screenplay on a bound shelf stays beside the volume and is not in its export: the layout of a book of prose does not fit it (SCR-07). A shelf that holds nothing else is not offered Bind Into One Book.

**A fault of the LitRPG boxes, corrected here.** The window could stand still for ever when it drew a box that reached the empty last line of the book between two steps of an edit. It is in `main` since LitRPG Boxes came. The smoke of all the modules stopped on it once in this work; ten copies of its scenario at a time hung in about 6 runs of 40. `a_frame_ends_with_the_text` hung on every run before the correction in `box_frame.rs`; after it 41 runs of 41 under the same load pass.

**Evidence.** Development container, debug builds, synthetic data. On the merge with the editor and KDP exports, 1,632 tests of the core and 602 of the application pass with every feature, and Clippy passes with none, with Screenplay alone and with all. The smoke passes with Screenplay alone and with all the modules, three copies at a time. The keyboard smoke passes in both builds, with a part that writes a scene with keys alone. A scene of the keyboard smoke was read in the file it left.

**After the merge with Pen Names and Bound Shelves.** Export… and Duplicate of the shelf know a screenplay: it has its own three formats there, and a copy has a Fountain file of its own (`book_duplicate.rs`, which knew only `.md`). `a_copy_of_a_screenplay_is_a_screenplay_with_a_file_of_its_own` and the smoke `a_screenplay_stays_beside_the_volume` check it. With every feature 1,660 tests of the core and 605 of the application pass, and so do the smoke with all the modules and with Screenplay alone.

**Limits.** Final Draft was not tried: its files were written and read back by Stesura. No other screenwriting application was tried. Dual dialogue, scene numbers in the text, revision marks and locked pages are not made. A screenplay of a NEO library stays in `imported`, and the report says how to bring it here. The title of the book and that of the title page are independent. Nothing was checked on real GNOME, with Orca or an input method.

**Next step.** Lane 15-E, whose strings can now be final for this module; the owner check of the screenplay on real GNOME.

## Milestone 14S mockup check (2026-12-28)

**Means of capture.** `tests/capture_mockups.py --only 77,78,79,80,81,83` on a debug build with the modules in the development container: Xvfb, 1440 x 900, dark style for 77 to 81 and light for 83 as drawn, compared by eye. The screenplay is written by the script, so its words differ in part. The accent, the interface font and the icons are those of the container and of the build.

| Mockup | Result | Detail |
|---|---|---|
| 77 | CANON GAP | Regions, element, scenes, page and corner as drawn. The type has its true measures, so it is smaller and the third scene is 3/8 and not 4/8 (bible 6.10). A trace of one pixel beside the name of the element, of the drawing under Xvfb, was not seen in the other captures |
| 78 | matches | Seven elements with their keys, Character marked. The marks are the radio buttons of the toolkit, and the first row is lit in place of the fifth |
| 79 | CANON GAP | Heading, people, note and length of each scene, the scene of the caret framed. The scene without a note shows its first words (bible 6.10) |
| 80 | matches | Title page with its six parts, no element and no page number, corner without a page |
| 81 | matches | Title, three formats with their words, PDF chosen, note. On the dialog that came with the editor and KDP exports |
| 83 | CANON GAP | Empty cover, typed cover, pages and minutes. The colours of the cover are fixed (bible 6.10) |

## Milestone 14, wave 14-3: covers of the author and painted covers (2026-12-28)

Requirement IDs: COV-02, COV-03, COV-04, OPT-03, PKG-05, SEC-01, the cover part of E2E-14, part of FR-32. **Implemented and reachable**, with the module Painted Covers on: Cover › Choose Picture… and Cover › Paint From the Text… in the menu of a book, a picture dropped on a book, and the key in Preferences › General. Changing between the covers a book has works also with the module off. **Not implemented:** the cover pictures of a NEO library still go to `imported/neo/` and are not shown (IMP-04).

**What the author sees.** A picture is a PNG, JPEG or WebP file of up to 32 MB. It is kept as it came and shown cut to 2:3 from its middle. "Paint From the Text…" says what is sent and who pays, and asks for a key of OpenAI when there is none. While the picture is being painted the cover is darkened, and the author can go on writing. The title and the author are written over it by Stesura. A toast with Undo ends each change. Every earlier painting that Undo can no longer bring back goes to the trash of the system.

**The network.** The Flatpak has `--share=network` from this change on, as the owner decided (Q14-3). It is used by `src/ui/covers/service.rs` only, after Paint. The smoke has a service of its own on the computer and asserts that nothing arrives before Paint, that then two requests arrive with the text and without the title or the author, and that the key is in the header alone and in no file of the library or of the settings.

**The key** is in the keyring of the system (libsecret; in the sandbox, the Secret portal, which needs no permission). Without a keyring it stays in memory until Stesura closes and a toast says so. It is kept only after a picture was painted with it, and forgotten when OpenAI refuses it.

**The format.** `assets/cover.toml` and the pictures beside it are new files (`docs/FILE-FORMAT.md`, "Covers"). No existing file changes, so no book is converted.

**How it is built.** Core: `cover/picture_kind`, `storage/book_covers`, and `cover_painting` behind the feature `covers`, which makes the requests and reads the answers without network or key. Application: `src/ui/covers/`, reached by the shelf through `ShelfModuleUi` in `feature_modules.rs`, the first interface of a module towards the shelf. The new crates are `libsecret` and `soup3`; their C libraries are in the GNOME runtime. A debug build reads the address of the service from `STESURA_COVERS_AT`, for the captures; a release build does not.

**Decisions assumed** (reversible).

- The brief is asked of `gpt-6-luna` and the picture of `gpt-image-2.6-flare`, 1024 by 1536, medium quality, the smaller models of each family; when a model is gone the next one is asked, and at last the newest that the service names. NEO works in the same two steps.
- The first 4,500 and the last 1,500 words of the pages that tell the story are sent, not the pages around them, which name the author.
- An EPUB has the picture of the author when the shelf shows it, and otherwise the generated cover: a painted cover stays on the shelf, as in NEO.
- The dialog opens for every painting, because each one sends text and costs.

**Found on the way.**

- The menu of a book was destroyed together with its tile when a command drew the shelf again. GTK logged errors about a widget already gone, with a real key press only. It was so for the older commands too. The menu now leaves the tile first; the new part `covers` of the keyboard smoke shows it.
- A picture made larger had a pale line at its edges; the unit test of the cut found it.
- The publishing probe of the spike must work without the network, so its contract test now compares its permissions with those of the application less that one.
- `data/licenses/collect.py` left out optional dependencies without a word. It now reads them, and stops when a linked crate has no entry.

**Evidence.** Development container with libsoup 3 and libsecret added, debug build, synthetic data. All of these passed:

- Unit tests: 490 of the application and 1,489 of the core without the modules, 572 and 1,537 with all features. Clippy with `-D warnings` for the default build, for Painted Covers and for all features; rustfmt.
- The application smoke of the plain build and of Painted Covers against their golden files, and that of the eleven modules of the bundle. Its new scenario covers the menu with the module off and on, a painting, the switch, a second painting with Undo, a refused key, a picture and the EPUB with it, and a computer without a keyring.
- The keyboard smoke of Painted Covers and of the eleven modules.
- The Python contract tests, the catalogs, the licence inventory, the desktop file and the AppStream file.
- Once by hand, a painting with a real GNOME Keyring in the container and the imitated service: the key was in the keyring, and Preferences offered to remove it.

The dependency audit, the core for Android, the image and the Flatpak are left to the CI.

**Limits.** Never tried with the real service, with a real key or in the Flatpak. The size of a real bill was not measured. The tests were written with the code, not before it.

**After joining Pen Names, the editor and KDP exports, and Screenplay.**

- The submenu Cover stands after Duplicate, as mockup 65 draws it. Duplicate copies the covers (`a_copy_has_the_covers_of_the_book`).
- The picture of the author is also in an EPUB exported from the shelf, and on the front of a Paperback for KDP, cut to the trim size. `src/ui/exported_cover.rs` is the one place that decides which cover an export has.
- A screenplay has its typed cover only, and a bound shelf the generated one: no menu entry and no dropped picture changes that (`CANON GAP`s of the bible, 6.10).
- On the merged code, in the development container with debug builds: 514 application and 1,624 core tests without the modules, 610 and 1,681 with all features; Clippy for the default build, Painted Covers, Pen Names and all features; the smoke of the plain build, of Painted Covers (both against their golden files) and of the thirteen modules; the keyboard smoke of Painted Covers and of the thirteen modules; the Python contract tests. The smoke reads the picture back from both EPUB files and from the front of the paperback, not from its PDF.

**Next step.** The cover pictures of NEO; the first painting with a real key, by the owner.

### Execution report

| Denominator | Before | After |
|---|---|---|
| Requirements COV-02 to COV-04 reachable | 0 of 3 | 3 of 3 |
| Mockups 69 to 72 and 82 compared | 0 of 5 | 5 of 5 |

**Diagnostica GitHub.** Trigger: a request of the owner in the project. Read and write with git and the REST API of GitHub; `main` was merged at `7b04682`. The CI runs are on pull request 106; none is claimed here for the merged code. Merging waits for the owner.

## Milestone 14 mockup check: covers (2026-12-28)

**Means of capture.** `tests/capture_mockups.py --only 69,70,71,72,82,preferences-covers` on a debug build with the modules of the bundle in the development container: Xvfb, 1440 x 900, light style as drawn, compared by eye. A service on the same computer paints a picture of its own, and the generated covers follow the names of the books, so the pictures differ from those drawn. The accent and the interface font are those of the container.

| Mockup | Result | Detail |
|---|---|---|
| 69 | matches | New Cover, a line, Choose Picture…, Paint From the Text… |
| 70 | matches | Header, key, note with its link, the two rows of What Happens. `AdwPasswordEntryRow` adds the button that shows the key |
| 71 | matches | Darkened cover, spinner, "Painting…" |
| 72 | matches | The painting under the lettering of the shelf; toast with Undo |
| 82 | matches | Two covers with the mark, a line, Paint Again…, Choose Picture…. GTK draws the empty mark too and indents the entries below |

Of two mockups that other lanes finish, one part was also captured: the group Painted Covers of 62, with OpenAI Key and Remove Key, which is there only while a key is kept, and the entry Cover of the menu of 65. Both match.

65, 67, 69 to 72, 82 and 83 were captured and compared again after joining `main`, with the thirteen modules: nothing else changed on them, and 65 now has all its entries, so its row "not delivered yet" above is closed.

## Milestone 14, wave 14-2: alignment, other fonts, Look Up, reading aloud and their preferences (2026-12-28)

Requirement IDs: EDT-03, EDT-04, EDT-05, LNG-01 (the choice), LNG-07, PKG-06, OPT-02, MOD-01 to MOD-07. This closes wave 14-2 and builds the choice of the interface language of 15-E. **Implemented and reachable:** all that follows. **Not implemented:** the other fifteen languages of 15-E.

**Alignment and Other Fonts.** Cargo feature `alignment-fonts`, off at first.
- Format has two rows of four icons, Align Paragraph and Align All Prose; the second is one Undo step for the whole book, with a toast. The file keeps `[Beta]{.right}`, as `docs/FILE-FORMAT.md` says, and is drawn with the module on or off.
- Body Font ends with "Other Font…", which opens the font list of GTK. The library keeps `installed:<Family>` in `page.toml`, and the PDF embeds that font. A family that is missing says "Not installed on this computer".

**Read Aloud and Look Up.** Cargo feature `read-aloud`, off at first.
- The menu of the text has Look Up "word", which opens Wiktionary in the language of the book in the browser, and Read Aloud From Here. A bar with Stop stays while the voice reads, the sentence is marked, and the page follows it when the author was looking at it. Without a voice for the language a toast says so.
- The voice is Speech Dispatcher, spoken to over its socket (`speech` in the core); no dependency was added. The settings are of the computer: `speech.toml`.

**Preferences.** General begins with Language and Interface Size, then Spelling, Reading Aloud and Look Up; the last two are there only with the module. The language is kept in `interface.toml` and appears at the next start.

**Poetry.** Ctrl+Shift+Enter starts a paragraph inside the poem, which PR 100 had left out.

**Decisions assumed** (reversible).
- Look Up opens the search address of Wiktionary, which goes to the word when it has a page.
- The voice does not say the titles of the chapters. Escape stops it from the page, Stop from anywhere.
- A new book takes the language of the interface.
- A paragraph of verse without letters cannot be kept in the file, so it looks like prose until its first letter.
- The Flatpak may now reach the socket of Speech Dispatcher (`--filesystem=xdg-run/speech-dispatcher:ro`), without which LNG-07 cannot work there. It is the only new permission.

**Two crashes found and corrected before publishing.** The list of the voices and of the fonts could stop the application: one because a row was asked for its owner before it had one, the other because the list was replaced while the author was choosing from it. The debugger showed the second in `g_object_notify_by_pspec`. It does not happen every time, so the new step of the keyboard smoke that chooses another font can also pass on the code with the fault.

**Evidence.** Development container, debug builds, synthetic data.
- 493 application and 1,492 core unit tests with the default features, 564 and 1,536 with all twelve modules; Clippy with `-D warnings` for the default, all modules and, one at a time, Poetry, Alignment and Other Fonts, Read Aloud, Page Views and LitRPG; rustfmt; the licence inventory; the Python contract tests.
- The application smoke in five builds: no module, all of them, Poetry, Alignment and Other Fonts, Read Aloud. The keyboard smoke with no module, with all of them and with Read Aloud. The last two features have CI jobs of their own. The Flatpak of the pull request stopped in the Italian smoke, because the new scenario looked for English labels; it now asks the catalog, and the whole smoke in Italian passes with every module.
- `tests/check_pdf.py` has a fourth book, in Liberation Sans, which Stesura does not carry: the font is embedded and the preview is the same.
- The real Speech Dispatcher 0.12 was spoken to with the example `read_aloud` of the core: 131 voices, and the beginning and the end of each sentence. No sound was heard. The smokes use `tests/speech_service.py`, a service that answers in its place.
- CI is on the pull request.

**Joined with main** (pull requests 107, 108 and 109). The numbers above are of the version before.
- In a bound volume each book keeps the alignment that its author chose.
- A screenplay has its own places on the page: it has no Align Text and Align Paragraph, and it takes no alignment.
- Manuscript Format is ragged right, whatever the alignment of the book; a paragraph that the author centred or put on the right keeps its place.
- Two faults appeared only once the parts met. Manuscript Format wrote no PDF, because the new argument of its template was compared in a way that Typst refuses. The list of the computer's fonts stopped the application on every font that Stesura carries, to which main had added Liberation Serif: Pango knows no usual face for a file that the application gave it. The dialog now has a map with the fonts of the computer alone, and leaves out a family without a usual face. The keyboard smoke failed every time before the correction and passes after it.
- Run again on the joined code: 518 application and 1,628 core unit tests with the default features, 603 and 1,681 with all fourteen modules; the Python contract tests; Clippy and rustfmt; the application smoke with no module, all of them, Poetry, Alignment and Other Fonts, Read Aloud, and in Italian with all of them; the keyboard smoke with no module and with all of them; `tests/check_pdf.py`, whose fourth book is now in Liberation Sans.
- Then joined with pull request 106 (the covers), on 2026-12-29. In General the group of the painted covers stands after those of reading aloud. Unit tests with the default features: 519 application and 1,641 core. The checks with every module are those of the pull request.

**Limits.** Not tried on real GNOME, on Wayland, with Orca, in the Flatpak or with audible sound.

**Next step.** 15-E: the fifteen other languages and their dictionaries, when the strings of the screenplay are final.

**Diagnostica GitHub.** 2026-12-28, started by the owner's request. Reading of branches, pull requests and job logs worked with `gh api`. Base verified: `2fff75a`. Publishing: branch `claude/project-thread-g0rkk3` and a draft pull request; the merge waits for the owner.

## Milestone 15 mockup check: alignment, fonts and reading aloud (2026-12-28)

**Means of capture.** `tests/capture_mockups.py --only 57,58,59,60,61,62,63,84` on a debug build with every module, in the development container: Xvfb, 1440 x 900, dark style, Paper, compared by eye. The voices are those of `tests/speech_service.py`. The accent and the interface font are those of the container.

| Mockup | Result | Detail |
|---|---|---|
| 57 | CANON GAP | The two rows, their places and the icons. The icons are joined toggles under an indented heading. Decision: 2026-12-28, assumed (bible 6.10) |
| 58 | matches | The prose aligned left, the toast with Undo |
| 59 | matches | Names, the line, the font of the computer with its note, Other Font…. The names of the fonts are written in full |
| 60 | CANON GAP | The two entries and their words. The entries that GTK puts in every text menu stay above them. Decision: 2026-12-28, assumed (bible 6.10) |
| 61 | matches | The bar, Stop and the marked sentence, which has the selection colour of the system |
| 62 | CANON GAP | Groups, rows and words. Below them General also has Books and Backups, which the mockup leaves out, and Dictionary has no arrow because it has one entry. Decision: 2026-12-28, assumed (bible 6.10) |
| 63 | CANON GAP | Follow System, the line, the languages and the note. Two languages and not seventeen, until 15-E; the search says "Search". Decision: 2026-12-28, assumed (bible 6.10) |
| 84 | matches | The toast "No voice for English on this computer" |

## The application id and the small gaps for GNOME Circle (2026-12-29)

Requirement IDs: PKG-02, ADR-01, FR-58, FR-68. Asked by the owner after a comparison of the repository with the criteria of GNOME Circle and Flathub.

**The id is `io.github.paolo_santucci.Stesura` again.** On 24 December it became `io.github.paolosantucci.Stesura`, because a name without hyphen or underscore was thought necessary for D-Bus. That reason does not hold: D-Bus allows the underscore, and only the hyphen is discouraged. Flathub reads the account of the repository from the id, with `_` for `-`: the old id named the account `paolosantucci`, the new one names `paolo-santucci`, which owns the repository. The records above keep the id of their day. `test_the_id_is_that_of_the_repository` checks the rule.

**What it means for a test build.** For the system it is another application. The books in the documents are not touched; settings start again unless they are copied, and the folder of the library is chosen again. `docs/testing/install-test-build.md` has the steps. Nothing is moved by the application, which cannot read the data of another Flatpak. The candidate 65b0a0e keeps the old id.

**Ctrl+W and Ctrl+Q** (`src/ui/closing.rs`) close the window and end the application. Both ask the window to close, so the guard of an open book runs. They are in the shortcuts dialog. Under a dialog neither acts, and Esc closes it: `AdwDialog` keeps the keys of the application to itself, seen also in a bare libadwaita window.

**Metadata.** The metainfo names the developer, the source and the controls (keyboard and pointing). `stesura.doap` describes the project for GNOME. The README applies the GNOME Code of Conduct.

**Evidence.** Development container, debug build, synthetic data. The keyboard smoke has the parts `close-key` and `quit-key`: with the two keys blanked both failed with "the window is still open"; with them both pass, and the last word is in the file. The gates of this change are in its pull request.

**Mockup check.** Mockup 23 (shortcuts): a capture under Xvfb, 1000 x 760, light style, shows the two new rows at the end of General. It was not compared with the mockup at the size and in the style of the mockup.

**Limits.**

- No screenshots in the metainfo. GNOME asks for the window with its shadow on a real desktop, and Xvfb has no window manager; the address must also name a tag or a commit.
- No `releases`: nothing has been released.
- No minimum width: under Xvfb the window did not go below 370 pixels, over the 360 of a phone. Touch is not declared, because it was never tried.
- The manifest in `flatpak/` is that of the development build. The one for Flathub must be written without AI, by the owner.
- The new id was not tried in a Flatpak on real GNOME.

**Channel in reserve (owner decision, 2026-12-29).** If Flathub refuses Stesura, a signed Flatpak repository of the project on GitHub Pages, installed from a `.flatpakref`, distributes it, and updates stay with Flatpak and GNOME Software (UX-10). Nothing is built until then. The application gets no update check of its own. The owner keeps the signing key.

**Next step.** The owner's question to Circle and Flathub about AI-assisted projects; screenshots on real GNOME for the first release.

## A shadow under the sheet of Light (2026-12-30)

Requirement ID: UX-05. Asked by the owner: a shadow for the pages of the manuscript.

**What changed.** Paper and Night had the shadow of `page.sheet-edge`; Light had only a line, so its sheet looked flat. Light now has the same shadow, `0 4px 30px`, with black at 12 %, and keeps the line. The value is one token of `PageTheme`, so the continuous view, the page views, Notes, Darlings and the preview all take it. High contrast still has the line in the whole ink and no shadow (bible 4.5). Bible 4.1 has the new value.

**Why 12 %.** At the edge of the sheet the desk goes from 239 to 229 and is itself again after about 25 pixels. A screenshot of NEO that the owner sent has the same two values. The 45 % of Paper is meant for a dark desk.

**Evidence.** Two unit tests failed before the change and pass after it: the edge of Light, and a shadow in each profile except in high contrast. Captures before and after in the development container (Xvfb, 1440 x 900, Cairo renderer, debug build): Light in the continuous view and in single pages show the shadow; Night and Paper keep the values they had. The gates of this change are in its pull request.

**Mockup check.** Mockup 05 (Light), captured with `tests/capture_mockups.py --only 05` and compared by eye for the sheet alone: deviation wanted by the owner, the shadow; the picture has only the line. The rest of the screen was not compared again.

**Limits.** Not seen on real GNOME, on Wayland or with the GL renderer.

## The chapter head stays over the first letter of a new chapter (2026-12-30)

Requirement IDs: FR-20, FR-22, DOC-04, UX-17. Reported by the owner with a screenshot: in a new chapter the head went to the middle of the page, under the text, at the first letter.

**Cause.** The gap above an empty last chapter hangs on the chapter before it, and goes to the chapter itself with its first letter. The layout notice of that edit ran before GTK laid the text out: the paragraph was still at its old place, its tag had the gap already, and the gap was counted twice. The head went down by it. The layout that followed changed neither the height of the page nor the scroll, so nothing placed the head again.

**Correction.** `ManuscriptView::has_measured_sheets` is false between such an edit and the allocation that follows it. Meanwhile nothing on the page is placed; the allocation asks for the next notice.

**Evidence.** Development container, synthetic data. `stays_still_under_the_first_letter` now also checks the head in every drawn frame, for the first letter, the second, both deleted, Undo and Redo. Without the correction it failed at the first letter: the head at 525 px in place of 166. With it the scenario passes, after a short chapter and after a long one. The gates are in the pull request.

**Mockup check.** Mockup 05 (Paper, light): not compared, because no composition changed. The page was captured under Xvfb at the size of the mockup, with a new last chapter before and after real keys: the head has the same place.

**Limits.** Not tried on real GNOME, on Wayland or in the Flatpak.

## The Outline asks only what happens (2026-12-30)

Requirement IDs: OUT-02, OUT-03, OUT-04, TIT-02. Asked by the owner: the Outline (Scaletta) should not ask for the title of a chapter, only for what happens.

**What changed.** The line of a chapter has one field, its sketch. Enter makes a chapter and the author types what happens in it at once. No "Untitled chapter" stands for a missing title. A title that exists is shown above the sketch and is not a field. A page without a number shows its name there, such as Prologue. The large number stands on the first line of its chapter, as in mockup 16; before it stood 9 px lower.

**Decisions assumed** (reversible). An existing title stays visible, because it tells the author which chapter the line is. It is given with Rename, now in the menu of the line, and with F2, which already worked there and goes to the heading on the page; this keeps TIT-02. The Corkboard is as before: an open card keeps its place for the title. The scenes of a screenplay keep their heading.

**Evidence.** Development container, debug build, synthetic data. The changed smoke of the Structure view failed on the old list (the caret was in the title and not in the sketch) and passes on the new one. The gates are in the pull request.

**Mockup check.** Mockup 16, captured from a run under Xvfb with the states of `tests/capture_mockups.py`, 1440 x 900, dark style, Paper, compared by eye: matches, with the owner decisions of 2026-12-26 and 2026-12-30 in the index of the mockups. Chapters without a title, a new chapter, the menu of a line and Rename were captured too; they have no mockup.

**Limits.** Not tried on real GNOME, on Wayland or with Orca.

## The menu says why a cover cannot be painted (2026-12-30)

Requirement IDs: COV-03. Asked by the owner, who found "Paint From the Text…" insensitive and could not tell why.

**What changed** (`src/ui/covers.rs`). While painting is off, its entry stands in a section of its own in the submenu Cover, and the heading of the section gives the reason: "Needs a story of 1,000 words", or "A cover is being painted". While it is on, the menu is as before. The minimum itself did not change. It comes from NEO, whose guide states it without a reason, and COV-03 took it over.

**Evidence.** Development container, debug builds, synthetic data. The smoke scenario of the covers looks for the two headings, and for none while painting is on; it failed before the change and passes after it. Run and passed: the smokes with Painted Covers and with every module, the keyboard smoke with Painted Covers, Clippy with the default features and with `covers`, rustfmt and the Python contract tests. The unit tests were not run here, because no domain code changed; CI runs them.

**Mockup check.** `tests/capture_mockups.py --only 69,82,cover-too-short,cover-awaited` in the development container: Xvfb, 1440 x 900, light style, compared by eye.

| Mockup | Result | Detail |
|---|---|---|
| 69 | matches | Painting is on: the entries, their order and their groups |
| 82 | matches | The covers with their mark, then Paint Again… and Choose Picture… |
| none | CANON GAP | The menu while painting is off, seen in English and Italian. Decision: owner, 2026-12-30 (bible 6.10) |

**Limits.** Not tried on real GNOME or with Orca. The arrow keys skip an insensitive entry and the heading over it, so a screen reader may not read the reason.

**Next step.** The owner decides whether the key gets a field in Preferences before the first painting.

## The cards beside the page have letters and room (2026-12-30)

Requirement IDs: OUT-08, UX-14, OPT-01. Owner requests of 30 December 2026, with a capture of NEO: the cards of the chapter and its sections in the right pane; then more space between them, and no text on the lower edge of a card.

**Owner decision.** The cards stay with the Corkboard switch, off in a new library, as in NEO. The owner had not found them, so the line under the switch now says "Chapters and sections as cards, in the Structure view and beside the page".

**Changes.**
- The card of a section in MARGIN is named "Section A" with and without text. Its first words stand in the place of a sketch, as on the Corkboard.
- Cards are 12 px apart with 12 px inside on every side (6 px, and 6 and 10 px, before), and the sketch is 3 px under the name. A card grows with the words in place of a sketch: a prompt on two lines was cut at the edge.
- Defect found by the capture: the rules of these cards were in the stylesheet that waits for the first view that is not the Manuscript. A book opened on its page showed them without padding and without the outline of the caret's section until the author changed view. `cards::side_rules` is now part of the stylesheet of the page.

**Red, then green.** The new part of the cards smoke failed three times before the changes: on the name of the card, on "28 px of words in 20 px", and on "0 px under the words" with the rules missing.

**Mockup check.** `tests/capture_mockups.py`, screen 05 with the Corkboard on (a local wrapper added the module), 1440 x 900, light style, Xvfb, compared by eye, with and without sketches.

| Mockup | Result | Detail |
|---|---|---|
| 01 | CANON GAP | Letters in place of the titles of the sections, and more space than drawn, between the cards and inside them. Owner requests, 2026-12-30 (bible 6.3) |

**Not run.** Orca, real GNOME on Wayland, Flatpak. CI is on the pull request.

**Next step.** The owner's review.

**Diagnostica GitHub.** 2026-12-30, started by the owner's request. Base verified: `7454805`. Publishing: branch `claude/project-thread-yhjt4x` and a draft pull request; the merge waits for the owner.

## Short paragraphs beside the drop cap (2026-12-30)

Requirement IDs: EDT-04, PAG-01. Reported by the owner: after Enter at the end of a one-line first paragraph, the second paragraph started under the drop cap and left the space beside it empty.

**Cause.** The first paragraph always took all three lines of its initial, in the page views (`typeset.rs` added the missing lines to its height) and in the PDF (`opening` in `book.typ` was a block three lines high).

**Change.** The lines that a paragraph leaves beside the initial go to the next paragraph, up to three lines in all; the text returns to the margin under the third. An empty paragraph counts, so the caret goes there as soon as Enter is pressed. The indent of each paragraph is kept. A scene break, verse, a box, or a paragraph in the middle or at the right starts under the initial. In the page views `Flow` carries the lines from paragraph to paragraph, and an unchanged paragraph is set again only when its lines beside the initial change. In the PDF and the preview `opening` receives the next paragraphs too. The three lines stay on one page. The rule is in design bible 6.4.

**Evidence.** Development container, synthetic data. The new smoke `paragraphs_beside_the_initial` failed before the change (the caret after Enter was under the initial) and passes after it, with the whole application smoke and the keyboard smoke of the build with page-views. Unit tests: 1,642 core, 551 application with page-views. `tests/check_pdf.py` passes in its four formats. A page whose first paragraph fills the three lines is the same, pixel by pixel, as before in the preview. Clippy, rustfmt and the Python contract tests pass. The other builds are those of the pull request.

**Mockup check.** Captures under Xvfb, 1440 x 900, Paper, single pages: the caret after Enter, a second paragraph typed, one that goes on under the initial, a selection and a scene break. No mockup shows a first paragraph shorter than its initial, so none was compared.

**Limits.** Not tried on real GNOME or with an input method. The continuous view has no drop cap, as before. A selection leaves the place of the initial unpainted beside the later paragraphs.

## A beta channel with a fixed link and updates (2026-12-30)

Requirement IDs: PKG-01, PKG-07, UX-10, CI-05. Asked by the owner: a link in the repository that always downloads the latest beta, and installed builds that update when a new one comes.

**What changed.** The channel held in reserve on 2026-12-29 is built now, for the beta: a signed Flatpak repository on GitHub Pages, installed from `stesura-beta.flatpakref`. The README links it. The job `publish-beta` of `flatpak.yml` runs on `main` only, after the bundle passed its tests, and publishes that same bundle. The branch in the manifest is `beta` instead of the default `master`, so a later stable build can stand beside it. The application gets no update check of its own. Flathub stays the proposed channel of the release.

**Decisions assumed** (reversible until the first publication). The channel holds only the newest build. It lives below `/stesura/beta/`, so the owner can put a site of Stesura at the root, from the same job: a Pages deployment replaces everything. The key has no passphrase and is an Actions secret made by the owner; [docs/BETA.md](docs/BETA.md) says how.

**Evidence.** `tests/test_beta_channel.py`, with a synthetic application, a throwaway key and a local web server: an installation from the link updates to the next build, and a build signed with another key is refused. It runs in the `sandbox` job too.

**Mockup check.** Not applicable: no screen changed.

**Limits.** Not published yet: it needs the Pages setting and the key. Installation from the link was not tried in GNOME Software or with the real bundle. Only x86_64. Bundles installed earlier do not update; their users install once from the link.

**Correction (same day).** The first publication, after the merge 2f0e34b, was cancelled by the next merge while the bundle was being made ([run 52794734277](https://github.com/paolo-santucci/stesura/actions/runs/52794734277)): with merges less than twenty minutes apart nothing would ever be published. On `main` a run of `flatpak.yml` is no longer cancelled by a newer one.

**Next step.** The owner does the setup and merges; then install from the public link on real GNOME.

## The link for donations (2026-12-30)

Requirement IDs: UX-10, PKG-02. The owner gave the address: https://ko-fi.com/paolosantucci.

**What changed.** The Details of About have the link "Donate on Ko-fi" ("Dona su Ko-fi" in Italian) after Website, a row of `AdwAboutDialog` itself. The AppStream metadata names the same page as `donation`, for GNOME Software and Flathub. This closes the point of UX-10 that kept MC-02 open; STO-11 still does.

**Evidence.** Development container, debug build, synthetic data. The smoke `Page look` opens the Details and checks the row and its address: without the link it failed with "timed out waiting for the link for donations", with it it passes. `test_about_and_metainfo_name_the_same_page_for_donations` keeps the two addresses equal. The gates are in the pull request.

**Mockup check.** No mockup shows About. The Details were captured from a real run under Xvfb, 1440 x 900, dark style.

**Limits.** The link was not followed: the container has no browser. Not tried on real GNOME or in the Flatpak, where the portal opens it.

## No words for a missing chapter title (2026-12-30)

Requirement IDs: UX-17, TIT-02. Asked by the owner: without a title, "Untitled chapter" ("Capitolo senza titolo") must not be written in the MARGIN pane, nor anywhere else.

**What changed.** The string is gone from the code and from the catalogs.

| Place | A chapter without a title |
|---|---|
| MARGIN pane | Its heading and its words; no title line |
| Notes view | The small line "Notes · Chapter 3"; no title line, and the small line names the sheet for assistive technology |
| BOOK pane, Go to, preview of an import | "Chapter 3", with nothing in the number column |
| Pages of a bound volume, whose chapters have no number there | "Chapter" |
| Toast of a deletion | "“Chapter 3” moved to Darlings" |
| Darling of a chapter that left the book without a title | "Deleted chapter" |

Go to finds such a chapter by "chapter" and by its number. `chapter_label::list_columns` owns the rule of the two columns.

**Decision assumed** (reversible). The owner did not say what stands in the lists. "Chapter 3" is what NEO shows; the number is not repeated before it.

**Evidence.** Development container, debug builds, synthetic data. 621 application unit tests with every feature. The application smoke with no module, with all of them, and in Italian with all of them; `s10` now also checks that the MARGIN pane has no title line for such a chapter. The changed tests were not run on the old code. Clippy with the default features and with all of them; rustfmt; the Python contract tests.

**Mockup check.** `tests/capture_mockups.py` with three titles taken out of its book, Xvfb, 1440 x 900, dark style, in Italian, looked at by eye: the panes (mockup 01), Go to (09) and Notes (14). The mockups have only chapters with titles, so this state has none to be compared with; titled rows keep their composition.

**Limits.** Not tried on real GNOME, on Wayland, with Orca or in the Flatpak.

## The site of Stesura, with the manual (2026-12-30)

Requirement IDs: PKG-07, UX-10. Asked by the owner: a page for Stesura on GitHub Pages, with a Jekyll theme in the style of GNOME like that of the repository `website`, on the domain `stesura.paolosantucci.com`, optimized for search engines, with a manual and a place for the video on YouTube. In English and Italian.

**What changed.** `website/` holds the site: a home page, an installation page and a manual of 13 chapters, each in both languages, 33 pages with the 404. [website/README.md](website/README.md) says how to work on it. The job `publish-beta` builds it and publishes it with the beta, in one deployment; `site.yml` builds and checks it on a pull request. The README links the site.

**Decisions assumed** (reversible). English is at the root and Italian below `/it/`; nobody is redirected by the language of the browser. The accent is the orange of the video. The page of the home that answers Enter uses the page tokens of the design bible. No analytics, no cookies, no font or script from another site; YouTube is contacted only after a press on play. The Italian tagline is "Resta nella frase.". The home page in AppStream and in the `.flatpakref` stays the repository until the domain answers.

**The domain and the beta.** The channel keeps the address of GitHub, which redirects to the domain once it is set. `test_an_installation_follows_the_channel_to_a_custom_domain` installs from one address and updates after it redirects to another. The steps for the owner, in order, are in [docs/BETA.md](docs/BETA.md).

**Evidence.** Cloud container. `website/build.sh`: 33 pages, 868 links, no problem found by `check.py`, with and without a video identifier. Chromium at 1440 and 390 pixels, light and dark: no error in the console, no horizontal overflow, looked at by eye; the theme button, the Enter demonstration and the change from the still to the player were operated, below a folder as on `github.io/stesura/`. `tests/test_beta_channel.py`, `tests/test_flatpak.py` and `tests/test_packaging.py` pass. The pictures are of the release build with all the features, under Xvfb, with an invented book.

**Mockup check.** Not applicable: no screen of the application changed.

**Limits.** Not published yet. The player was not seen playing: the container does not reach YouTube. Not tried in Firefox or Safari, or with a screen reader. The screenplay in the Italian pictures is in English, and the shortcuts dialog is described and not shown because its search field is not translated by GTK. The description of the manual follows the source and the strings of the application; its procedures were not each carried out by hand.

**The video.** The owner approved the site and gave the address of the video, https://youtu.be/QNfTZOdh_K8. Its date in the structured data, 2026-12-30, is the day the address was given: the page on YouTube could not be read from the container.

**Next step.** The owner sets the domain; then the home page in AppStream and in the `.flatpakref` can become the site.

## A late frame no longer makes the way to a new chapter jump (2026-12-30)

Requirement IDs: DOC-04, UX-17, PAG-01. Found by a failed Flatpak smoke of PR #113 (`new_page.rs`, "starts and stops at rest"); the owner asked for the fix on 2026-12-30.

**Cause.** The glide of `motion.page` was an animation of libadwaita, which follows the clock of the computer. After a frame that came late it made up for the time lost: with a frame 200 ms late one step covered 45 % of the way.

**Change.** The glide in `page_glide.rs` counts its own time. The animation of libadwaita stays, to ask for the frames and to stop, so the editor still has no tick callback (M6D-19). The time starts at the first frame, and one frame takes the glide on by 50 ms at most, so no step is longer than about a sixth of the way. Down to 20 frames a second the glide still lasts 500 ms; below that it lasts longer, and after 5 s it goes to its place at once (bible 7). The easing, the turned-off animations, the keys, the wheel and a page that leaves the screen work as before.

**A second defect, in the smoke only.** `go_to_the_end` took the page as at rest while GTK had not laid out the rest of the text, so on a busy computer the check measured the scroll of the preparation too. It now waits until the last line is on screen and the height of the text is steady. `scroll_values` waits until the scroll is over instead of a fixed time.

**Red, then green.** The new scenario `glides_through_a_late_frame` holds one frame for 200 ms and asks for no step over 20 % of the way. It failed before the change. Under load (12 copies at once on 4 processors, twice):

| Check | Before | Corrected smoke, old glide | Both changes |
|---|---|---|---|
| The glide as it comes | 15 of 24 failed | 0 of 24 | 0 of 24 |
| The glide with a late frame | 24 of 24 failed | 24 of 24 | 0 of 24 |

**Mockup check.** Not made: no screen changes, only the time of a movement.

**Limits.** Measured by positions under Xvfb, not watched on real GNOME. The 50 ms are assumed. With animations turned off the page still comes in one step: seen in a trial run, not kept as a test.

## The site opens in the reader's language, and the video looks like one (2026-12-31)

Requirement IDs: UX-10. Asked by the owner on 2026-12-30: "I do not see the video of the site" and "can you land the user on the version in their language?"

**The video.** No fault was found in the player. YouTube answers for the video (oEmbed 200, so it is public and may be embedded), and in Chromium, also as an iPhone, a press on play loads the player with the title and the length of the video. Before that press the page showed a screenshot of the library with a bare round button, much like the screenshots around it. That this is why the owner did not see it is an assumption. The page now shows the thumbnail of the video, a button with the words "Play the video", and a link to YouTube below it. The length in the structured data is 10:24, as YouTube says.

**The language.** This replaces "nobody is redirected" of 2026-12-30. Only the bare address `/` looks at the language: it goes to `/it/` when Italian comes before English in the browser, or when the reader chose it with the button of the header, which is remembered in the browser. All other addresses, and links followed inside the site, open as written. Canonical and `hreflang` links are unchanged, and `/` stays `x-default`.

**Evidence.** `website/build.sh`: 33 pages, 904 links, no problem. Eleven cases of language, choice and direct address in Chromium, and the page without JavaScript. The section of the video was looked at on a phone and a desktop size, light and dark.

**Mockup check.** Not applicable: no screen of the application changed.

**Limits.** The film itself was not seen moving: the container does not reach the servers of the video. Not tried in Safari.

## The downloads of the beta are counted (2026-12-31)

Requirement IDs: PKG-07. Asked by the owner: how many people download the beta. GitHub Pages does not say; a release of GitHub counts the downloads of each file.

**What changed.** The installation file is now in the release `beta`, put there by the new job `beta-link` of `flatpak.yml` after the channel is published. The README, the release and the site (`beta_url`) give that address. The signed repository and its updates stay on Pages, and so does the first address of the file, which is not counted. The job compares the digest GitHub gives with that of the new file and leaves an equal file alone, because a replaced file starts its count again. The workflow `beta-downloads.yml` adds the count of the day to `downloads.csv` on the branch `beta-downloads`, with a total that goes on after a replacement. [docs/BETA.md](docs/BETA.md) says what the number means.

**Decisions assumed** (reversible). The counts are on a branch of their own, because `main` takes only pull requests. The release is a prerelease, and its tag marks the link, not a build.

**Evidence.** Development container, synthetic data. `tests/test_beta_channel.py`: an installation works when the link redirects to the file, as GitHub does, and the file is the same for two builds. `tests/test_beta_downloads.py`: a row for each day, and the total after a replaced file.

**Mockup check.** Not applicable: no screen changed.

**Limits.** The release, its link and the daily row can be seen only after the merge. The number is of downloads, not of people or installations. Earlier downloads were not counted.

**Next step.** The owner puts the new address in the description of the video.

## Weekly pass on the workflows (2027-01-02)

Requirement IDs: CI-01, R-17.

**Measured**, from 2026-12-26 08:43 to 2027-01-02 06:32 UTC. 59 successful pull request runs of `application.yml`: median 718 s, longest 1,908 s (median 301 s the week before). Each optional module had brought a job of its own, 22 in all. They waited for machines: the median wait of a module job was about 210 s, the longest 1,219 s. The longest jobs were `release` (455 s) and `lint` (405 s, 147 s of it the Italian smoke). The Flatpak runs on pull requests took a median of 715 s, 421 s of it the two sandbox smokes one after the other. The skip on `main` works: several merges ended after the `changes` job, for example a207510 in 20 s.

**Cause.** An application smoke takes about 122 s and computes for about 62 s of them (measured in the development container, 4 cores). Four builds with both smokes each, at the same time, took 182 s there, and all passed.

**Changes.** No check is removed.
- `smoke` is one job on five machines, in place of 17 jobs. Each machine has three or four variants. A run starts when its own build is there, beside the next build and the other runs.
- `tests/together.sh` runs commands side by side and fails when any fails. `tests/module_smoke.sh` builds and runs one variant. `tests/test_ci_scripts.py` covers both with stand-ins for the programs; it found that a last line without a newline was left out.
- `lint` runs the Italian smoke while Clippy checks the modules. `release-keys` runs the keyboard smoke beside the reference tasks, and takes the long book from `release`.
- The Flatpak workflow runs the English and the Italian sandbox smoke at the same time.
- `.github/crash-trace.sh` reads from the kernel which program crashed, because a machine now has several. Tried with a program that crashes.
- **A first version failed.** It built four or five variants first and started their runs together ([run](https://github.com/paolo-santucci/stesura/actions/runs/53262021617), 3b8e89a). Four of the 17 runs passed the 5 s limit of the wait for the paperback, which composes two books: all had reached it at the same moment. The limit is unchanged; the runs are now spaced by their builds.
- The contract tests require each module of the bundle, the fixture build and the shell without modules in exactly one group, and each module in the Clippy list, which nothing required before.

**Evidence.** Commit 9d2571c, with the smoke caches of most machines still empty: 421 s, every job green ([run](https://github.com/paolo-santucci/stesura/actions/runs/53263775634)). The machines of one run worked about 48 minutes in all, down from about 95 (median of the runs measured above). The Flatpak run took 534 s ([run](https://github.com/paolo-santucci/stesura/actions/runs/53263775194)). The times of the following run, with filled caches, are in PR #128.

**Gaps.** `release` and `release-keys` are now the longest jobs, at about 380 s, and each makes the same release build (about 150 s). In 15 of 502 measured jobs the Ubuntu mirror took more than a minute, up to 15, to give the packages.

## The notice that Stesura is becoming Tajpilo (2027-01-02)

Requirement IDs: PKG-07, UX-17. On 2027-01-02 the owner chose the name Tajpilo and the ID `io.github.tajpilo.Tajpilo`, and asked for a last update of Stesura that says so to the people who have the beta. The rename itself is not in this change: name, ID, icon and addresses are as they were.

**What changed.** An `AdwBanner` over the shelves says "Stesura is becoming Tajpilo. Your books stay where they are." It comes back at each start until the author presses Got It, which `rename-notice.toml` in the settings of the computer remembers. The banner is `ui/rename_notice.rs`, the file is `storage/rename_notice_file.rs`; both go away with the new name. A file that cannot be read shows the notice, and one that cannot be written brings it back at the next start: neither stops the library from opening.

**Evidence**, development container, synthetic data, before the commit. `cargo test --locked --workspace`, strict Clippy, the keyboard smoke, the application smoke in Italian with the locale check, and the packaging, catalog, feature and documentation tests passed. The tests were written with the code; the new smoke was then seen to fail ("a notice that was read stays away") with the saving taken out, and to pass with it.

**Mockup check.** No mockup shows this notice (`CANON GAP` in bible 6.6). Captured from a real run under Xvfb with the state of mockup 18, light style, 1440 x 900 in English and Italian and 400 x 700 in both: the sentence wraps and the button goes below it. With the keyboard alone: Shift+Tab to Got It and Space close it, and the focus goes on to the shelves. The rest of the shelf was not compared with mockup 18 again. `tests/capture_mockups.py` starts with the notice read.

**Limits.** Not seen on real GNOME or with Orca. Someone who never updates does not see the notice. The reference tasks need a build with the modules and are left to the CI.

**Next step.** The owner's approval: a merge to `main` publishes this to the beta channel. Then Tajpilo is prepared and the passage from one application to the other is tried with synthetic books, before anything is published. The repository must not be renamed or moved before the address of the updates is safe.
