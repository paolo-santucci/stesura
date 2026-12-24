# Consolidated assessment inputs, LP M1 (core crate with intact gates), HEAD 98056ac, 2026-12-20
Per-module detail: core-review.md, ui-review.md, build-ci-review.md (same folder). Read them for file:line depth.

## Owner decisions so far
- Scope: milestone as written (FR-01, FR-02, MC-01..MC-03). OQ-12: raise floor to the GNOME 50 runtime level (native CI and dev image included).
- Delivery: branch from main, commits, push, draft PR, no merge. Commit code only: uncommitted AGENTS.md status block, CLAUDE.md, STATUS.yaml and planning docs stay local (command-doc edits to AGENTS.md are committed hunk-only).

- Gate 1 (2026-12-20): approved; owner accepted moving container/Containerfile to ubuntu:26.04 as a project deviation (container/common untouched).

## Spec Inputs (unified)
1. Layout: app stays root package `stesura`; core in `crates/stesura-core` (lib, markdown, manuscript, storage, editing_session); `[workspace] members=["crates/stesura-core"]`, `default-members` covering both, `exclude=["spikes/native-pagination"]`. Remove the now-redundant `gui` feature and non-GUI main stub (and --no-default-features uses).
2. Typed errors: core error enum (no new dependency), exhaustive app mapping to tr() pairs without `_` arm; never Display io/TOML sources. UI sites: ui.rs:82,93,96,115,121,163-171,238-240,495-498; projected_action.rs:35-140; projected_group_smoke.rs. Keep "copy your unsaved text" guidance.
3. EditingSession owns a cloned Library (derive Clone).
4. Remove TextHistory and StructuralHistory (keep StructuralCommand) only with >=6 ported tests (baseline 67; gate >=67 under core).
5. GNOME 50: gtk4 0.11 (v4_22), libadwaita 0.9 (v1_9), runner ubuntu-26.04, image FROM ubuntu:26.04, smoke-test.sh version checks; fix deprecated CssProvider::load_from_data (ui.rs:263). ADR in DEVELOPMENT.md.
6. CI/container: --workspace everywhere, crates/** path filters, core test step logging count, rustup target add + cargo check/build -p stesura-core --target aarch64-linux-android (target not in rust-toolchain.toml), Containerfile seed, .dockerignore, container.yml filters. tests/test_flatpak.py keeps asserting `cargo build --frozen`, add runtime 50 assertion.
7. Docs in same PR: README, CONTAINER.md, CLAUDE.md, AGENTS.md §5, DEVELOPMENT.md.

## Cross-module concerns
- container/common (submodule, not checked out locally; never edit) RULES.md §4 says base ubuntu:24.04 "unless the project targets another distribution"; 26.04 needs owner acceptance as project deviation (or a common-container change). base-ubuntu.sh on 26.04 unverified.
- Local GTK is 4.14.5 and no podman/docker: after the floor raise the GUI and image are provable only in CI.
- Ordering: floor bump (own commit), move-only commit (67 tests), history removal + ported tests, typed errors, owned handle.

## Constraints
On-disk schema and journal stay v1; smoke behaviour and its output line order unchanged; package name, binary path, app IDs, dev data path unchanged.

## Latent items (not in scope)
ui.rs:62-69 swallows has_pending_save errors; File::lock runtime behaviour on Android unverified; Actions unpinned (M2+); ui.rs split is M2.
