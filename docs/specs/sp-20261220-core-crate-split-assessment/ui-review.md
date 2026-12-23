# UI/application review (LP M1), HEAD 98056ac

Executed: cargo test --locked and --no-default-features: 67 passed each (all in the library, 0 in the binary). Scratch clippy probe with gtk4 0.11.5/libadwaita 0.9.2. Smoke/fmt not run.

## Findings
- C1: GNOME 50 floor: SDK 50 has GTK 4.22.5/libadwaita 1.9.4; Ubuntu 26.04 4.22.4/1.9.1; 24.04 4.14.5/1.5.0. Cargo: gtk4 0.11 (v4_22), libadwaita 0.9 (v1_9); runner ubuntu-26.04; FROM ubuntu:26.04; smoke-test.sh:74-77 require >=4.22 and libadwaita-1 >=1.9. ADR for OQ-12. apt names on 26.04 unverified.
- C2: upgrade breaks strict clippy at src/ui.rs:263: CssProvider::load_from_data deprecated; use load_from_string.
- C3: removing histories drops 67->61 (src/manuscript.rs:362,390; storage/structural_history.rs:125,181,214,237). Port to >=6 EditingSession tests: failed inverse leaves cursor/prose unchanged; command for another book rejected; out-of-band structure change rejected; mixed Metadata/Delete/Split/Merge undo/redo in order; cross-chapter text undo/redo keeps IDs and Unicode; invalid/no-op edit adds no history. 50-action limit already covered (editing_session.rs:395).
- C4: add --workspace (application.yml:55-63, smoke-test.sh:117-123), crates/** to both application.yml path lists; keep an explicit cargo test --locked -p stesura-core step logging the count.
- I1: [workspace] members=["crates/stesura-core"], exclude=["spikes/native-pagination"].
- I2: Containerfile ~110-117 copy crates/stesura-core/Cargo.toml + stub lib.rs; .dockerignore (!crates/, crates/**, !crates/stesura-core/Cargo.toml); container.yml path filters.
- I3: raw errors in src/ui.rs: 82 (list), 93/96 (create, enter_book), 115/121 (has_pending_save, load, prose), 163-171 (recover), 238-240 (save: keep "copy your unsaved text"), 494-499 (open). TOML errors stringified by invalid() (storage.rs:323) can quote file content. Fix: core error enum (Io, Conflict, RecoveryRequired, ReopenRequired, UnsupportedMarkdown, InvalidTitle, MultiChapterUnsupported, UnsupportedBook, Serialization, StaleProjection, InvalidPosition, InvalidStructuralEdit...; enumerate every invalid() site), Display/Error/source/From<io::Error>, no new dependency; app module maps it by exhaustive match with no _ arm to tr() pairs.
- I4: EditingSession borrows Library (editing_session.rs:44-59); derive Clone, store by value, open(library: Library, id); update projected_group_smoke.rs:16,85,120 and tests.
- I5: gui feature becomes redundant: remove it, the non-GUI main stub (main.rs:22-25) and --no-default-features uses (application.yml:53, smoke-test.sh:117, CLAUDE.md, AGENTS.md §5), or record why not.
- I6: CI: rustup target add aarch64-linux-android; cargo check --locked -p stesura-core --target aarch64-linux-android (justified exception to --workspace). Not installed locally.
- I7: tests/test_flatpak.py asserts exact "cargo build --frozen"; keep it at root.
- Suggestion: ui.rs:62-69 drops has_pending_save errors; keep behaviour in M1; ui.rs split is M2.

## Spec Inputs
**Layout**: app stays root package stesura; core to crates/stesura-core/src/ (lib.rs, markdown.rs, manuscript.rs, storage(.rs|/), editing_session(.rs|/)). main.rs, ui.rs, ui/ stay, plus an error-message module. Core deps: serde, toml, uuid, tempfile; app also needs them plus gtk, adw, stesura-core.
**UI calls**: Library::{open,list,create,has_pending_save,load,save,recover_pending,save_chapter,append_chapter}, OpenedBook::{prose,manifest}, markdown::encode, Manifest, ProjectedGroup::{preview,replace}, ProjectedEdit, EditingSession::{open,book,begin_projected_group,commit_projected_group,undo,redo,can_undo}, Manuscript::{from_book,project}, Projection::offset. ui/projected_action.rs:35-140 has io::Result signatures and own errors.
**Patterns**: private-by-default, tr() pairs, weak refs in callbacks, explicit recovery confirmation. Avoid _ arms over errors, Display of io/TOML sources in UI, facade re-export modules, weakened assertions.
**Constraints**: journal/on-disk format unchanged (smoke hand-writes intent ui.rs:565-596); conflicts retain journal and external text; failed save blocks close and shows Retry; session poisoned after storage failure; smoke prints "Recovery UI smoke", "Projected signal smoke", "Projected selection smoke", "Projected group smoke", "Application smoke" in that order; dev data path and app IDs unchanged.
**Blocking debt order**: floor bump (own commit), move-only commit (67 tests), history removal with ported tests, typed errors, owned handle. storage.rs:399 asserts ErrorKind and must assert the new variant.
**Coverage baseline**: 67 tests; no UI #[test]. Add core tests per user-reachable error variant and a test that mapped messages in both languages contain no raw source text.
