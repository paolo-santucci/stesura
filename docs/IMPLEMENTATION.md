# Implementation and UAT gates

Status: implementation in progress. This is a working roadmap, not a reduction of the specification. The full baseline is docs/SPECIFICATION.md (v0.5), including all stable requirement IDs, the feature modularity rules (§13.1) and core portability rules (§16.3). NEO reference is paolo-santucci/neo at f559fd1f0cb9189ce62126b96967d0f5be3307dd. Native visual design follows the official GNOME HIG. The two preserved icon candidates under design/icons are not a final selection. GPL-3.0-only follows the repository license; provisional application ID is io.github.paolo_santucci.Stesura.

## Delivery policy

Work on a short-lived branch from main with a draft pull request into main; no merge to main, release publication or changes to NEO without explicit approval. Use synthetic data, small reviewable commits and tests first. Never drop a parity requirement or silently change an approved architectural decision. Record actual CI results (commit and run links), blockers and assumptions in DEVELOPMENT.md. Avoid creating a parallel canonical format. Never declare a test passed before evidence exists.

## Increments

1. Bootstrap: native application, domain tests, GitHub Actions, pinned lockfile/toolchain, desktop/AppStream metadata, Flatpak manifest/build/smoke, Italian/English localization. Initial library/edit/save/reopen vertical slice.
2. SP-01/02/03: typed semantic Markdown model, lossless round-trip, continuous multi-file book, stable chapter IDs/titles, scene/chapter creation through Enter gestures, native undo and recovery, file conflict/backup/snapshot safety and portal integration.
3. Editor and layout: integrate the experimentally validated GtkTextBuffer/Pango/Rust paginated engine without promoting the spike's incomplete input layer unchanged. Continuous, single and facing pages, native accessible text/Orca, complete IME preedit/surrounding text, keyboard navigation, selection, clipboard, styling, incremental reflow and realistic benchmarks.
4. Contextual panels and bottom navigation: Manuscript, Notes, Outline, Darlings, return to library. Native minimal header bar and standard theme, no duplicate top navigation. List/Cards chapter groups start on their own row; loose cards, notes, footnotes, placeholders, undo and keyboard alternatives for every drag/drop.
5. Remaining narrative features, preferences, Italian spelling and all baseline languages, goals, focus, Vim, LitRPG, screenplay, TTS, library/pen names, covers, anthologies, front/back matter and optional services.
6. Import/export and publication: Typst preview/PDF parity, KDP, screenplay, EPUB/DOCX/HTML/TXT/MD/FDX/Fountain, NEO library import (IMP-04), NEO parity audit, Flatpak offline and license/security checks.
7. User-test readiness and final stable release gate. UAT is separate from stable publication. Full mandatory scope remains binding.

## First user-test candidate: mandatory before notification

- User-facing build is installable as Flatpak with a documented safe isolated test library; native GNOME theme and essential UI.
- Library, new/open book, continuous multi-chapter writing, chapter titles and scene breaks, save/reopen, stable IDs, recovery and no known data-loss bug. No fake controls or unsupported operations enabled without disclosure.
- Single/facing editable pagination, text and selection continuity, tested Unicode, Undo/Redo, real input and keyboard-first core flows. Native IME and accessible text implementation present with automated interface checks, and explicit local UAT checks for real GNOME/Orca/Wayland.
- Outline Cards chapter-row invariant, List and chapter navigation, core notes and Darlings, core formatting and Italian spellcheck; print/PDF preview and export basic narrative fixture.
- All applicable CI checks on the exact candidate commit pass: format, strict Clippy, locked builds, Rust unit/integration tests, real GTK keyboard smoke, Markdown and data-safety regressions, Flatpak build/smoke, audit. Coverage and remaining gaps recorded. No known critical defect.
- Document install steps and specific manual acceptance checklist; record implemented/unimplemented requirements and known limitations. Do not announce a stable or full-parity release merely because an alpha is ready for UAT. Subsequent mandatory functionality remains tracked.

## Current milestone

First vertical slice deliberately supports only one chapter and a strict reversible prose subset. Manifest rejects unknown fields and paths; storage detects observed external changes and refuses overwrites, but cannot yet eliminate an external writer's check/rename race. Synchronous save and no journal/recovery are engineering limitations. No general Markdown parser, rich text, structural undo, paginated production surface or Flatpak yet. Cargo.lock recovered from two matching CI logs and toolchain pinned to the observed 1.100.1; CI formatting diffs applied. Locked CI at b4ea63e passed both runs. Desktop metadata, staged installer and packaging tests are now authored; CI passed at 5ec51c2. Concept B is a temporary development icon only. Development Flatpak manifest, offline source preparation and sandbox smoke workflow authored; validation and SDK pinning pending. Earlier CI passed seven domain tests, native build/tests, application smoke and Clippy but failed formatting. Accessibility bus unavailable in that smoke. Do not ask the owner to test this checkpoint.

### Current checkpoint (2026-12-08)

Flatpak CI passed at 393a236. Multi-chapter persistence APIs and regression tests authored, awaiting CI; old UI deliberately refuses multi-chapter editing. Next: continuous manuscript projection, journal/recovery and structural undo. UAT remains blocked.

### Continuous projection checkpoint

Multi-chapter storage CI green at ec12d4c. Domain-level Unicode projection and text edits authored; virtual chapter separators are not persisted. Multi-file saves still need a recoverable journal; no UI exposure before that gate. Full structural merge/split, Undo/Redo, scene and rich-text semantics remain binding. New CI pending.

### Recoverable batch save checkpoint

Text-only batch journal and explicit roll-forward recovery authored, awaiting CI. Pending intent blocks ordinary loads and writes; no recovery UI yet. Structural transaction and Undo, external conflict preservation UX, actual power-loss/portal validation and multi-chapter GTK integration are still required.

### Explicit recovery UI checkpoint

21 unit tests, native smoke, Clippy, rustfmt and Flatpak green at 722849f. Contextual library recovery prompt and GTK regression smoke authored; new CI pending. Structural transaction and Undo, continuous GTK projection and full conflict UX remain next. UAT still blocked.

### Structural history checkpoint (2026-12-10)

All five reversible structural primitive families have passed exact-SHA application and Flatpak CI at 30a07499; split and merge remain nondivergent-only. The new `src/storage/structural_history.rs` owns the session-local command sequence, cursor and 50-action bound; existing storage commands own durable transactions and conflict checks. The application composition layer will later own the combined text/structure history and GTK integration. New history tests await CI. Divergent prose preservation, Darlings, references, recovery reconciliation, accessible input and all UAT gates remain open.

### Unified editing session checkpoint (2026-12-10)

Exact-HEAD application and Flatpak CI at de763e49 passed. The application composition layer now has a session-local chronological history for durable text replacements and existing structural commands, bounded to 50 actions. Three regression tests await CI. Session invalidation after a storage error requires recovery/reopen; no GTK or autosave integration yet. Split/merge divergence and Darlings, references, persistent recovery reconciliation, memory/performance and all UAT gates remain open.

### Grouped projected editing checkpoint (2026-12-11)

Exact-SHA application, Flatpak and development container CI passed at 8f53d45e. The editing session accepts a group of logical projected replacements, validates the entire group before persistence, and records the net change as one history action. Three regressions await CI. This prepares GTK user-action grouping; no multi-chapter editing UI, autosave, IME or structural merge policy is enabled by this increment. UAT remains blocked.

### Grouped editing formatting repair (2026-12-11)

At 10a6b811, all 63 domain/native tests (including the three grouped regressions), native smoke and strict Clippy passed; application and container formatting gates failed, Flatpak push and PR passed. The exact four rustfmt hunks are applied without behavior changes. New candidate CI pending; GTK integration and UAT remain blocked.

### Staged projected user actions (2026-12-11)

At 085bd7b4, all five exact-SHA workflows passed, with 63 tests in both configurations. A temporary projected group can now preview edits without writing, reject invalid or stale groups, and commit as one durable Undo/Redo action. The existing batch method reuses this boundary. Four domain regressions and a native single-chapter GtkTextBuffer offset probe await exact-candidate CI. Production GTK signals, IME, autosave and multichapter input remain unconnected; UAT is blocked.

### Native projected user-action signal adapter (2026-12-11)

At f2372222, all five exact-SHA workflows passed, 67 tests in both configurations and the native staged probe passed. A separate GTK signal adapter now stages the outermost action and validates the real buffer after each change, returning a candidate or error without saving. Three synthetic native scenarios await CI. Live editor wiring, ungrouped changes, IME, autosave and conflict/caret handling remain open; UAT is blocked.

### Projected selection checkpoint (2026-12-11)

At 1eeb96ae, all five exact-SHA workflows passed, 67 tests in both configurations and all three projected native scenarios passed. The adapter now captures insertion and selection-bound offsets for owner-directed reconciliation, including backwards selections and explicit bounds validation. One new synthetic GTK regression awaits CI. Live editor wiring, safe conflict reconciliation, ungrouped input, IME, autosave and UAT remain open.
