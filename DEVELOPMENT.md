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

- Branch: `spike/native-pagination`; draft PR #2, stacked on architecture PR #1.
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

Core feasibility is demonstrated; recommend proceeding with the dedicated paginated GTK widget and shared native buffer within the already approved hybrid ADR. This is not a full acceptance of SP-01/SP-05. Remaining engineering gates listed above are binding, especially native IME preedit/surrounding text and accessible text tested with Orca. No further manual verification of missing features is requested until their implementation exists. The latest integrated viewport has not been manually tested on the owner's workstation. No merge to main.

## Application implementation — 2026-12-07

The project owner authorized autonomous application implementation after the positive core feasibility checkpoint. Branch `feature/application`, [draft PR #3](https://github.com/paolo-santucci/stesura/pull/3), is stacked on the spike branch. No merge to main or release publication. The complete specification v0.4 is now versioned as [docs/SPECIFICATION.md](docs/SPECIFICATION.md). Both approved-as-candidates icon SVGs are preserved in design/icons; no final icon selection. [docs/IMPLEMENTATION.md](docs/IMPLEMENTATION.md) defines staged development and user-test readiness gates, distinct from full parity/release gates.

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
