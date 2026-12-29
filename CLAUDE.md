# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

@AGENTS.md

AGENTS.md (imported above) holds the binding rules: sources of truth, engineering and data-safety constraints, the execution protocol and the report format. This file only adds commands and an orientation to the code.

## Commands

The full gate list is in AGENTS.md section 5. For day-to-day work:

```sh
# Domain only (no GTK build), the fast loop
cargo test --locked --no-default-features

# One module, or one test
cargo test --locked --no-default-features editing_session::tests
cargo test --locked --no-default-features --lib storage::tests::symlink_chapter_is_rejected -- --exact

cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all -- --check

# GTK code has no #[test]s: it is exercised by the --smoke run of the binary
xvfb-run -a dbus-run-session -- cargo run --locked -- --smoke

# Contract tests for packaging and the Flatpak manifest
python3 tests/test_packaging.py
python3 tests/test_flatpak.py
```

All Rust tests are unit tests inside `src/`; `tests/` contains only the Python contract tests. Run the app with `CARGO_PROFILE_DEV_DEBUG=0 cargo run -j 1`; its data goes to the folder chosen at the first start, `Stesura` in the user's documents by default; pass `-- --library-dir <new-dir>` to keep a trial apart.

`spikes/native-pagination/` is a separate Cargo project (paginated editor and Typst experiments) with its own workflow, which builds it with `cargo +stable`. It is not part of the application build.

## Testing the Flatpak

`flatpak-builder` does not work on the development host (no `/dev/fuse`, `bwrap: Can't mount proc`), so never try to build or smoke-test a Flatpak locally. Whenever you need to test a Flatpak (the application or a probe such as the M3 `PublishProbe`):

1. Run the build as a CI action: dispatch the Flatpak workflow (`.github/workflows/flatpak.yml` has `workflow_dispatch`) on the branch or exact SHA under test, e.g. `gh workflow run flatpak.yml --ref <branch>`. For an experiment with its own workflow, dispatch that one. Find the run id with `gh run list --workflow flatpak.yml --branch <branch> -L 1` and confirm it ran on the exact SHA.
2. Wait for it in one bounded foreground command: `gh run watch <run-id> --exit-status`. A failed, cancelled or timed-out run is not a pass.
3. Download the artifact from that run into a new empty directory: `gh run download <run-id> -n stesura-development-flatpak -D <dir>` (the workflow uploads `stesura-development.flatpak`).
4. Install it for the user only: `flatpak install --user --bundle <dir>/stesura-development.flatpak`. Use synthetic data only and never install over a real user library (the first start proposes `Stesura` in the user's documents, the same folder a real library would use).
5. Run it and record what you observed, with the run URL and SHA. Do not claim results you did not observe.

Pushing the branch and dispatching a workflow publish work, so do both only with the owner's authorization (AGENTS.md section 4).

## Architecture

One crate, split by the `gui` feature (on by default):

- `src/lib.rs`: GTK-free domain library (`manuscript`, `markdown`, `storage`, `editing_session`). Keep it building with `--no-default-features`.
- `src/main.rs` + `src/ui.rs` + `src/ui/`: the GTK 4 / libadwaita binary.

### Domain layers

- `markdown` is a deliberately narrow, reversible plain-prose codec. Source it cannot round-trip is rejected, never rewritten.
- `storage::Library` owns the on-disk layout: `books/<book-uuid>/book.toml` (manifest: UUIDs, titles, order) plus `manuscript/<chapter-uuid>.md`. `OpenedBook` is the caller's baseline: mutations re-verify it against disk and fail on any external change.
- Writes that span files (batch text save, chapter append, split, merge, delete, restore) go through a durable intent in `storage/journal.rs` and its submodules, under a per-book lock. A pending intent blocks loading and mutation until `recover_pending` replays it.
- Reversible structural edits are `StructuralCommand`s (`storage/structural_history.rs`), covering metadata, deletion, merge and split.
- `manuscript::Manuscript` is the continuous projection of all chapters. Offsets are Unicode scalar values, and the newline between chapters is virtual: edits may not remove it.
- `editing_session::EditingSession` sits on top and keeps one chronological, 50-action Undo/Redo history for both text and structure. A storage failure invalidates the session (`requires_reopen`), because part of the write may have been published. `ProjectedGroup` stages multi-step edits in memory until commit.

### What the GUI actually uses

The live editor in `ui.rs` does **not** use `EditingSession` or `Manuscript` yet. It is a single-chapter `GtkTextView` with its own native undo, autosaving 800 ms after a change through `Library::save`, which refuses books with more than one chapter. `ui/projected_action.rs` (GTK user-action signals to a `ProjectedGroup`) is wired only into the smoke test (`ui/projected_group_smoke.rs`). Check the latest checkpoint at the end of `DEVELOPMENT.md` before assuming a domain capability is reachable from the UI.

User-visible strings are inline English/Italian pairs via `tr()` in `ui.rs`.

## CI

`application.yml` always starts on a pull request, but its `changes` job skips the rest when only documentation or container files changed. The jobs `lint`, `tests`, `tests-all-features`, `smoke`, `smoke-alignment-fonts`, `smoke-fixture`, `smoke-cards`, `smoke-chapter-notes`, `smoke-covers`, `smoke-focus-mode`, `smoke-footnotes`, `smoke-goals`, `smoke-litrpg`, `smoke-more-exports`, `smoke-page-views`, `smoke-pen-names`, `smoke-poetry`, `smoke-read-aloud`, `smoke-screenplay`, `smoke-vim-keys`, `release` and `release-keys` run in parallel, and `checks`, the required check, passes only when all of them did. A new job must be added to the `needs` and to the result lists of `checks`; `tests/test_packaging.py` enforces it. After a merge to `main` the jobs are skipped when the pull request passed them on the same files (`.github/already-tested.sh`), so a user-test candidate needs a run started by hand: `gh workflow run application.yml --ref main`. `container.yml` covers the development image (see `CONTAINER.md`), and `flatpak.yml` builds offline from vendored sources (`flatpak/prepare.sh`) when something that goes into the bundle changed.
