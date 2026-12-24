> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-PLAN] Core crate with intact gates (LP M1)

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_plan: docs/plans/lp-20261217-stesura-1-0-plan.md
parent_milestone: 1
```

**Date**: 2026-12-20
**Author**: sp-planner
**Status**: archived
**Archived-date**: 2026-12-20
**Spec ref**: `docs/specs/sp-20261220-core-crate-split-spec.md`

---

## 1. Context

Milestone 1 of the Stesura 1.0 long plan: move the GTK-free core into `crates/stesura-core`, give it typed errors and an owned library handle, remove the two unused histories, raise the toolkit floor to GNOME 50 and keep every gate intact. See the spec; assessment at `docs/specs/sp-20261220-core-crate-split-assessment/` (HEAD 98056ac, 67 core tests).

**Ordering.** All tasks share one working tree and one Cargo target directory, and a Rust red phase usually breaks compilation. Rust tasks are therefore serialised even where their data is independent; only tasks that compile nothing (or run after the code is stable) share a wave. The GNOME 50 floor is placed late (waves 13 and 14) so that all application code is compiled and tested on this machine (GTK 4.14.5) first. No tech debt needs a separate earlier wave: the blocking items (C1 coverage, borrowed handle, untyped errors) are the tasks themselves.

**Delivery (orchestrator only).** Implementers run no git write command. Branch from `main` before wave 1. Commit code and committed documents only; `STATUS.yaml`, `CLAUDE.md`, `.claude/`, planning documents and the existing `AGENTS.md` status block stay local. For `AGENTS.md` stage the section 5 hunk only (for example `git apply --cached` with a hand-cut patch). Stage by explicit path, never `git add -A`.

| Commit | After wave | Content | Gate before committing |
|--------|-----------|---------|------------------------|
| C1 | 2 | split, CI, container, command docs | workspace tests (67 core), smoke, Clippy, fmt, Python tests |
| C2 | 4 | ported tests, history removal | core >= 69, Clippy, fmt |
| C3 | 5 | owned handle | workspace gates |
| C4 | 12 | typed errors and messages | TASK-14 report all green; then push and open the draft PR |
| C5 | 13 | floor raise (bindings, runner, image, checks) | core tests, fmt, TASK-15 and TASK-16 evidence |
| C6 | 14 | decision record and checkpoint | document review |

Pushing C4 first gets application, Flatpak and container CI on the old floor, so later failures are attributable to the raise. Wait for those runs to finish before pushing C5 (workflows cancel in progress). Candidate verification is CI on the final pushed SHA: application (with Android and core-count steps), Flatpak and container must each conclude `success`. No merge. Read the run logs for the core test count, GTK/libadwaita versions and deprecation warnings, and report per `AGENTS.md` section 6.

**Help impact.** The spec has no §6.3; no help-update wave.

> ⚠️ Spec gaps (none blocks a task)
> - The spec header still reads `Status: review` with no approver filled in, although it was handed over as owner-approved.
> - OQ-20: an externally deleted chapter gives the `Io` message without "copy your unsaved text" advice; kept as specified.
> - `CLAUDE.md` commands become stale after C1 (OQ-13). No task edits it; the owner decides.
> - Message wording (OQ-07) is reviewed by the owner in the pull request.

---

## 2. Dependency Graph

```mermaid
graph TD
    T01["TASK-01"]
    T02["TASK-02"]
    T03["TASK-03"]
    T04["TASK-04"]
    T05["TASK-05"]
    T06["TASK-06"]
    T07["TASK-07"]
    T08["TASK-08"]
    T09["TASK-09"]
    T10["TASK-10"]
    T11["TASK-11"]
    T12["TASK-12"]
    T13["TASK-13"]
    T14["TASK-14"]
    T15["TASK-15"]
    T16["TASK-16"]
    T17["TASK-17"]
    T01 --> T02
    T01 --> T03
    T01 --> T04
    T01 --> T05
    T05 --> T06
    T06 --> T07
    T07 --> T08
    T08 --> T09
    T09 --> T10
    T10 --> T11
    T11 --> T12
    T09 --> T13
    T12 --> T13
    T02 --> T14
    T03 --> T14
    T04 --> T14
    T13 --> T14
    T14 --> T15
    T14 --> T16
    T15 --> T17
    T16 --> T17
```

---

## 3. Execution Waves

### Wave 1 — Workspace split

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-01 | Move-only workspace split and `gui` feature removal | — | — |

### Wave 2 — Build plumbing and command docs (commit C1)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-02 | Application workflow: workspace gates, core-only steps, Flatpak runtime assertion | ✓ | TASK-01 |
| TASK-03 | Container image, container workflow and container guide for the workspace | ✓ | TASK-01 |
| TASK-04 | Command documentation for the workspace (README, AGENTS.md section 5) | ✓ | TASK-01 |

### Wave 3 — Port history coverage

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-05 | Port history coverage to `EditingSession` tests | — | TASK-01 |

### Wave 4 — Remove duplicate histories (commit C2)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-06 | Remove `TextHistory` and `StructuralHistory`; rename to `structural_command.rs` | — | TASK-05 |

### Wave 5 — Owned library handle (commit C3)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-07 | Owned library handle in `EditingSession` | — | TASK-06 |

### Wave 6 — Error type

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-08 | Typed core error type | — | TASK-07 |

### Wave 7 — Application messages

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-09 | Application-side English/Italian error messages | — | TASK-08 |

### Wave 8 — Typed errors: storage and codec

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-10 | Typed errors in `storage.rs` and the Markdown codec | — | TASK-09 |

### Wave 9 — Typed errors: journal

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-11 | Typed errors in the journal, metadata change and structural command | — | TASK-10 |

### Wave 10 — Typed errors: manuscript and session

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-12 | Typed errors in manuscript, editing session and the projected adapter | — | TASK-11 |

### Wave 11 — Application wiring

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-13 | Wire `ui.rs` to typed messages, add failure smoke assertions, drop the bridge | — | TASK-09, TASK-12 |

### Wave 12 — Pre-floor verification (commit C4, push, draft PR)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-14 | Local gate verification before the floor raise | — | TASK-02, TASK-03, TASK-04, TASK-13 |

### Wave 13 — GNOME 50 floor (commit C5)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-15 | Raise the Rust bindings to the GNOME 50 floor | ✓ | TASK-14 |
| TASK-16 | Raise CI, image and container checks to the GNOME 50 floor | ✓ | TASK-14 |

### Wave 14 — Decision record (commit C6)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-17 | Record OQ-12, the image deviation and the checkpoint in DEVELOPMENT.md | — | TASK-15, TASK-16 |

---

## 4. Tasks

### TASK-01 — Move-only workspace split and `gui` feature removal

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: no
**Depends on**: —
**Spec refs**: FR-01, FR-07, FR-08, FR-09, FR-11, NFR-03, NFR-06
**Files in scope**: `Cargo.toml`, `Cargo.lock`, `crates/stesura-core/**` (new), `src/**`
**Agent**: rust-engineer
**Tech context**: Cargo workspace, crate boundaries, GTK-free core

**Description**:
Create the workspace per spec §4.1 and §5.2: `[workspace]` with `members = ["crates/stesura-core"]`, `default-members = [".", "crates/stesura-core"]`, `exclude = ["spikes/native-pagination"]`, `[workspace.package]` and `[workspace.dependencies]`. Create `crates/stesura-core` (package `stesura-core`, lib `stesura_core`) and move `src/{lib,markdown,manuscript,storage,editing_session}.rs`, `src/storage/` and `src/editing_session/` into it with plain `mv` (no `git mv`). Core runtime dependencies are exactly `serde`, `toml`, `uuid`, `tempfile`. The root stays package `stesura`, binary-only; it keeps only the dependencies `src/` still uses plus `stesura-core`. Remove `[features]`, the `optional` flags, `#[cfg(feature = "gui")]` and the non-GUI `main` stub. Replace `stesura::` with `stesura_core::`. Refresh `Cargo.lock` offline (`cargo metadata --offline`), then use `--locked`.

Out: any behaviour, signature or test change; any GTK/libadwaita version change.

**Test to write first** (TDD):
```
Structural checks (no new Rust test; the 67 moved tests are the regression net). Run before and after:
1. cargo test --locked -p stesura-core            -> before: unknown package; after: 67 passed, 0 failed, 0 ignored
2. cargo metadata --locked --no-deps              -> lists exactly stesura and stesura-core
3. cargo tree --locked -p stesura-core -e normal,build,dev -> no gtk/gdk/gsk/gio/glib/gobject/adw/pango/cairo/graphene package
4. cargo metadata --locked --manifest-path spikes/native-pagination/Cargo.toml --no-deps -> resolves as its own workspace;
   on a scratch copy without the exclude entry it fails (EC-21)
```

**Acceptance criteria**:
- [x] The four checks above give the stated results.
- [x] `cargo test --locked --workspace`, a bare `cargo test --locked` (also runs the 67 core tests), `cargo clippy --locked --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` pass.
- [x] `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` exits 0 with the five smoke lines in their current order; `target/debug/stesura`, `APP_ID` and the `stesura-development/library` path are unchanged.
- [x] Moved files differ from their originals only in `use` paths and crate-level docs (on-disk schema and journal stay v1).
- [x] `python3 tests/test_packaging.py` passes.
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. (If the canon file is absent, this criterion is advisory — the canon-absent notice carries forward.)

---

### TASK-02 — Application workflow: workspace gates, core-only steps, Flatpak runtime assertion

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-02, FR-03, FR-04, FR-05, FR-10, NFR-01, NFR-02, NFR-03
**Files in scope**: `.github/workflows/application.yml`, `tests/test_flatpak.py`
**Agent**: infra-ops
**Tech context**: GitHub Actions, Cargo workspace, shell gates

**Description**:
Apply spec §5.1.4 to `application.yml`: add `'crates/**'` to both path lists; replace "Domain tests" with "Core tests (counted)" (`shell: bash`); add the Android step (`rustup target add aarch64-linux-android`, then `cargo build --locked -p stesura-core --target aarch64-linux-android`; do not touch `rust-toolchain.toml`); add `--workspace` to tests and Clippy; smoke uses `-p stesura`. Add two assertions beyond the spec command table (OQ-21, OQ-22):
- the counted step also sums the ignored field (awk `$8` of `^test result:` lines) and fails unless it is 0;
- a "Core stays GTK-free" step captures `cargo tree --locked -p stesura-core -e normal,build,dev --prefix none` and fails if a line matches `^(gtk|gdk|gsk|gio|glib|gobject|libadwaita|adw|pango|cairo|graphene|flatpak)`. Write it as `if grep -E ...; then exit 1; fi`, because `! grep` does not trip `set -e`; a failing `cargo tree` must fail the step too.

Add `runtime-version == "50"` to `tests/test_flatpak.py`, keeping every existing assertion (including the literal `cargo build --frozen`). The runner stays `ubuntu-24.04` until TASK-16.

**Test to write first** (TDD):
```
Extract the run: blocks and execute them locally with bash -eo pipefail (scratch copies for the negative cases, with their own CARGO_TARGET_DIR; never mutate the shared tree):
- clean tree                       -> "stesura-core tests passed: 67", exit 0
- floor raised above the count     -> non-zero
- one failing test                 -> non-zero
- one #[ignore]d test              -> non-zero
- tree step, clean                 -> exit 0; with a grep pattern temporarily matching "serde" -> non-zero
- test_flatpak with runtime "49" in a scratch manifest -> fails; unchanged manifest -> passes
```

**Acceptance criteria**:
- [x] All local cases above behave as stated.
- [x] Both `push` and `pull_request` path lists contain `crates/**`; the workflow parses as YAML.
- [x] The Android step is authored but recorded as not executed locally (target not installed); CI is the evidence.

---

### TASK-03 — Container image, container workflow and container guide for the workspace

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-05, FR-06, FR-07, FR-21
**Files in scope**: `container/Containerfile`, `container/smoke-test.sh`, `.dockerignore`, `.github/workflows/container.yml`, `CONTAINER.md`
**Agent**: infra-ops
**Tech context**: Containerfile dependency seeding, shellcheck, GitHub Actions

**Description**:
Seed the workspace: copy `crates/stesura-core/Cargo.toml` next to the root manifests, stub `src/main.rs` and `crates/stesura-core/src/lib.rs`. In `.dockerignore` re-include only that manifest (`!crates/`, `crates/**`, `!crates/stesura-core/`, `!crates/stesura-core/Cargo.toml`). Add `'crates/**/Cargo.toml'` to both path lists of `container.yml`. In `smoke-test.sh` apply spec §5.1.4: `--project` checks that `cargo metadata --locked --offline --format-version 1 --no-deps` lists exactly `stesura` and `stesura-core` and runs `cargo test --locked -p stesura-core`; `--full` uses `--workspace` and `-p stesura`; remove `--no-default-features`. Keep `cc_is_checkout` working. Update the command text in `CONTAINER.md`.

Never edit `container/common/`. Base image and version floors are TASK-16.

**Test to write first** (TDD):
```
In a scratch directory reproduce the seed (root Cargo.toml + Cargo.lock + member Cargo.toml + the two stubs):
- cargo metadata --locked --offline            -> succeeds
- same without the member manifest             -> fails (EC-20)
- the --project membership check run against the checkout -> passes; against a metadata list missing stesura-core -> fails
```

**Acceptance criteria**:
- [x] The scratch cases behave as stated.
- [x] `shellcheck -x --source-path=container/common container/*.sh` (as far as the uninitialised submodule allows; report what could not be followed), `bash -n` on changed scripts and a YAML parse of `container.yml` pass.
- [x] `git diff --submodule` shows no change under `container/common`.
- [x] Image build recorded as not executed locally (no podman/docker); CI is the evidence.

---

### TASK-04 — Command documentation for the workspace (README, AGENTS.md section 5)

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: yes
**Depends on**: TASK-01
**Spec refs**: FR-05, FR-08, FR-21
**Files in scope**: `README.md`, `AGENTS.md` (section 5 command block only)
**Agent**: infra-ops
**Tech context**: Build command documentation

**Description**:
Replace the documented cargo commands with the spec §5.1.4 strings and describe the two-crate layout in `README.md`. No `--no-default-features` for the application. In `AGENTS.md` change only the command lines of section 5: the file carries a pre-existing uncommitted status block that must stay byte-identical. Library floor text is TASK-16. Do not edit `CLAUDE.md`.

**Test to write first** (TDD):
```
Documentation check: every cargo line in README.md and AGENTS.md section 5, run verbatim at the repository root, exits 0 (the smoke via xvfb);
grep -n "no-default-features" README.md AGENTS.md (section 5) -> no application hit.
```

**Acceptance criteria**:
- [x] The documented commands match spec §5.1.4 and pass.
- [x] `git diff AGENTS.md` shows the earlier status hunk unchanged plus only section 5 command edits.

---

### TASK-05 — Port history coverage to `EditingSession` tests

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: no
**Depends on**: TASK-01
**Spec refs**: FR-12, FR-13, NFR-01
**Files in scope**: `crates/stesura-core/src/editing_session.rs` (test module only)
**Agent**: rust-engineer
**Tech context**: Rust unit tests, undo history, tempfile fixtures

**Description**:
Add the eight "Ported history coverage" tests of spec §7.1 (mixed Split/Merge/rename/reorder/Delete undo and redo; text edit after structural command; cross-chapter replace; invalid and no-op edits; failed inverse; foreign-book command; out-of-band structure change; Delete undo/redo with tampered archive), over at least two chapters holding `È 🌱` and `漢字`, while `TextHistory` and `StructuralHistory` still exist. Production code is not changed; if a port exposes a behaviour difference, stop and report.

**Test to write first** (TDD):
```
Characterisation tests, green on first run by design. Concrete expectations include:
- Split, Merge, rename, reorder, Delete then five undo() -> manifest, ids, prose equal the start; sixth undo() -> Ok(false); five redo() -> reload equals final manifest
- replacement "\0" -> error, requires_reopen() == false; empty replacement at a caret adds no history
- suffix chapter changed externally, then undo() -> conflict (ErrorKind::AlreadyExists today), files untouched, requires_reopen() == true
- rename prepared for book A executed on session B -> conflict, both books unchanged
Show sensitivity for the Delete and failed-inverse tests by a temporary wrong expectation, observe the failure, restore.
```

**Acceptance criteria**:
- [x] Eight behaviours of §7.1 covered; `cargo test --locked -p stesura-core` reports at least 75 passed, 0 failed, 0 ignored.
- [x] No non-test line changed.
- [x] Each of the 6 tests to be removed maps to a named new test (list the mapping in the report).

---

### TASK-06 — Remove `TextHistory` and `StructuralHistory`; rename to `structural_command.rs`

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: no
**Depends on**: TASK-05
**Spec refs**: FR-12, FR-13, NFR-01
**Files in scope**: `crates/stesura-core/src/manuscript.rs`, `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/storage/structural_history.rs` -> `structural_command.rs`
**Agent**: rust-engineer
**Tech context**: Dead-code removal with coverage preservation

**Description**:
Delete both types, their 6 tests and the `StructuralHistory` re-export. Keep `StructuralCommand` with `pub(crate) apply`/`revert`. Rename the file with plain `mv`. Fix imports and doc comments only.

**Test to write first** (TDD):
```
grep -rnE "TextHistory|StructuralHistory|structural_history" src crates -> no hit; "StructuralCommand" still re-exported.
cargo test --locked -p stesura-core -> at least 69 passed, 0 failed, 0 ignored.
```

**Acceptance criteria**:
- [x] Both checks pass.
- [x] Workspace Clippy with `-D warnings` and fmt pass (no dead-code leftovers).

---

### TASK-07 — Owned library handle in `EditingSession`

**Wave**: 5
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: no
**Depends on**: TASK-06
**Spec refs**: FR-14, NFR-06
**Files in scope**: `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/editing_session.rs`, `crates/stesura-core/src/editing_session/**`, `src/ui/projected_group_smoke.rs`
**Agent**: rust-engineer
**Tech context**: Ownership, Library clone semantics, per-operation locking

**Description**:
`#[derive(Clone)]` on `Library`; `EditingSession` drops its lifetime, stores the `Library` by value, `open(library: Library, id)`. Update tests and smoke constructors. No `Rc`/`Arc`. Signatures stay `io::Result` here.

**Test to write first** (TDD):
```
fn open_session() -> (tempdir, Library, EditingSession): creates a Library inside, returns the session after dropping the creator's handle  (does not compile before the change)
- session edits, undo() -> Ok(true), redo() -> Ok(true)
- drop session, save through a clone -> Ok
- clone changes the chapter while the session is live -> next session mutation is a conflict; clone's bytes stay (EC-23)
- two Library::open values on one root: first saves, second save -> conflict, nothing written (EC-24)
```

**Acceptance criteria**:
- [x] Tests observed failing (compile error) first, then passing.
- [x] `cargo test --locked --workspace`, smoke, Clippy and fmt pass.
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. (If the canon file is absent, this criterion is advisory — the canon-absent notice carries forward.)

---

### TASK-08 — Typed core error type

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: no
**Depends on**: TASK-07
**Spec refs**: FR-15, NFR-03
**Files in scope**: `crates/stesura-core/src/error.rs` (new), `crates/stesura-core/src/lib.rs`
**Agent**: rust-engineer
**Tech context**: Rust error design, no third-party crates

**Description**:
Add `Error` (the 13 variants of spec §5.1.1, not `#[non_exhaustive]`), `Result<T>`, `From<io::Error>`, `Display`, `std::error::Error`, and re-export both. Variant rustdoc carries the construction rules. Purely additive: no existing signature changes.

**Test to write first** (TDD):
```
- Error::from(io::Error::new(PermissionDenied, "x")) -> matches Io; source() is Some with kind PermissionDenied
- for each of the other 12 variants: source() is None, Display non-empty and contains no '/'
- compile-time: fn assert<T: Send + Sync + 'static>() instantiated with Error
```

**Acceptance criteria**:
- [x] Tests fail first (type absent), then pass.
- [x] No new dependency; `cargo tree` for the core unchanged.
- [x] Rustdoc on every variant.

---

### TASK-09 — Application-side English/Italian error messages

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: no
**Depends on**: TASK-08
**Spec refs**: FR-16, FR-17, FR-18, NFR-05
**Files in scope**: `src/ui/error_text.rs` (new), `src/ui.rs` (module declaration only)
**Agent**: gnome-app-developer
**Tech context**: Inline tr() pairs, exhaustive match, no GTK types in the module

**Description**:
Add `Message { english, italian }` and `message(&Error) -> Message` with the exact strings of the spec §5.1.3 table, exhaustive with no `_` or binding catch-all, never reading `Display` or `source()`. Wiring is TASK-13 (a temporary dead-code warning is expected until then).

**Test to write first** (TDD):
```
- all 13 variants -> english/italian equal the table, non-empty, differ from each other; the 13 English strings pairwise distinct
- Conflict contains "copy your unsaved text" / "copia il testo non salvato"
- Io(io::Error::other("SEGRETO-7f3a /home/x/book.toml")) -> neither marker nor path in either string
Run: cargo test --locked -p stesura (compiles locally while the floor is still GTK 4.8).
```

**Acceptance criteria**:
- [x] Tests observed failing, then passing, locally.
- [x] On a scratch copy, adding an `Error` variant makes `error_text` fail to compile (EC-22); result recorded.
- [x] No `_` arm.
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. (If the canon file is absent, this criterion is advisory — the canon-absent notice carries forward.)

---

### TASK-10 — Typed errors in `storage.rs` and the Markdown codec

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: no
**Depends on**: TASK-09
**Spec refs**: FR-15, FR-17, FR-11, NFR-06
**Files in scope**: `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/markdown.rs`, `crates/stesura-core/src/error.rs` (temporary bridge), compile-only adaptations in `crates/stesura-core/src/**`, `src/ui.rs`, `src/ui/**`
**Agent**: rust-engineer
**Tech context**: Storage error classification, TOML boundary, data safety

**Description**:
Convert the public functions of `storage.rs` and `markdown.rs` to `stesura_core::Result`, classifying each producer per spec §5.1.1/§5.1.2; TOML errors are dropped, never carried. Add a temporary, commented `impl From<Error> for std::io::Error` so unconverted layers and the app keep compiling; TASK-13 deletes it. The `invalid` helper may stay only for not-yet-converted journal callers (TASK-11 deletes it). Raw `io::ErrorKind::NotFound` probes stay on the `io::Error` before conversion.

**Test to write first** (TDD):
```
(spec §7.1, assert with matches!, compare directory bytes for "unchanged")
- broken book.toml containing SEGRETO-7f3a: list()/load() -> InvalidBook; marker absent from {e} and {e:?}; file unchanged
- schema 2 / mismatched id / duplicate chapter id / symlinked chapter -> InvalidBook; unsupported Markdown -> UnsupportedText
- create("", "   ", "a\u{7}b") -> InvalidTitle, books/ empty
- save: external change -> Conflict twice, bytes intact; deleted chapter file -> Io(NotFound), not recreated; two chapters -> MultiChapterUnsupported; CR/NUL -> UnsupportedText
- root is a regular file -> Io; books symlink -> InvalidBook
- v1 fixture book written as literal strings: load leaves bytes identical (FR-11)
```

**Acceptance criteria**:
- [x] Tests observed failing, then passing.
- [x] No assertion weakened: touched `is_err()`/`ErrorKind` checks assert the variant.
- [x] `cargo test --locked --workspace` and the smoke pass.
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. (If the canon file is absent, this criterion is advisory — the canon-absent notice carries forward.)

---

### TASK-11 — Typed errors in the journal, metadata change and structural command

**Wave**: 9
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: no
**Depends on**: TASK-10
**Spec refs**: FR-15, FR-17, FR-11, NFR-06
**Files in scope**: `crates/stesura-core/src/storage.rs`, `crates/stesura-core/src/storage/**`, compile-only adaptations in `crates/stesura-core/src/**`, `src/ui.rs`, `src/ui/**`
**Agent**: rust-engineer
**Tech context**: Durable journal, recovery, conflict classification

**Description**:
Convert `journal.rs`, `journal/{deletion,merge_change}.rs`, `metadata_change.rs` and `structural_command.rs`. Apply the spec §5.1.1 classification rule: request checks before an intent exists give `InvalidStructuralEdit`/`InvalidLocation`; checks on intent content give `CorruptJournal`; destination or manifest mismatch with disk gives `Conflict`. Delete the private `invalid(impl Display)` and `conflict()` helpers if nothing needs them. Journal format and write order do not change.

**Test to write first** (TDD):
```
- intent path is a directory; broken TOML with marker; unknown version -> CorruptJournal, marker absent, record byte-identical; non-regular .write-lock -> CorruptJournal
- destination holding neither old nor new -> recover_pending Conflict, journal and external text unchanged
- has_pending_save false, then write a valid intent, load -> RecoveryRequired; recover_pending then load -> recovered prose (EC-25)
- hand-written v1 journal literal -> recovers to the recorded new text; versions stay 1
- delete last chapter / merge non-adjacent -> InvalidStructuralEdit; unknown chapter id, destination == chapter count -> InvalidLocation; control char in chapter title -> InvalidTitle
```

**Acceptance criteria**:
- [x] Tests observed failing, then passing.
- [x] The existing interruption tests pass with assertions no weaker.
- [x] `cargo test --locked --workspace` and the smoke (recovery smoke replays its hand-written intent) pass.
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. (If the canon file is absent, this criterion is advisory — the canon-absent notice carries forward.)

---

### TASK-12 — Typed errors in manuscript, editing session and the projected adapter

**Wave**: 10
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: no
**Depends on**: TASK-11
**Spec refs**: FR-15, FR-13, FR-14
**Files in scope**: `crates/stesura-core/src/manuscript.rs`, `crates/stesura-core/src/editing_session.rs`, `crates/stesura-core/src/editing_session/**`, `src/ui/projected_action.rs`, `src/ui/projected_group_smoke.rs`, compile-only adaptations in `src/ui.rs`
**Agent**: rust-engineer
**Tech context**: Session invalidation, projected edits, GtkTextBuffer adapter types

**Description**:
Convert the remaining core signatures (spec §5.1.2). Any storage-write error still invalidates the session and later calls return `ReopenRequired`; pre-write validation errors do not. Introduce `ActionError` in `projected_action.rs` (spec §5.1.3). After this task no public core function returns `io::Result`.

**Test to write first** (TDD):
```
- offset past end, reversed selection -> InvalidLocation; CR/NUL -> UnsupportedText; no chapter mutates
- stale projection / poisoned group / group of another book -> StaleProjection; nothing written, redo kept, session active
- external change then text persist, execute, undo, redo (each in turn) -> Conflict (Io if file deleted); next mutation and begin_projected_group -> ReopenRequired; can_undo/can_redo false
- new book: undo()/redo() -> Ok(false), directory unchanged
- update the TASK-05 and TASK-07 conflict assertions to Error::Conflict
```

**Acceptance criteria**:
- [x] Tests observed failing, then passing.
- [x] `grep -rn "io::Result" crates/stesura-core/src` shows only private OS-level helpers, none on a public item.
- [x] `cargo test --locked --workspace` and the smoke (projected adapter smoke assertions unchanged in meaning) pass.
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. (If the canon file is absent, this criterion is advisory — the canon-absent notice carries forward.)

---

### TASK-13 — Wire `ui.rs` to typed messages, add failure smoke assertions, drop the bridge

**Wave**: 11
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: no
**Depends on**: TASK-09, TASK-12
**Spec refs**: FR-09, FR-16, FR-17, FR-18, NFR-05
**Files in scope**: `src/ui.rs`, `src/ui/**`, `crates/stesura-core/src/error.rs` (bridge removal)
**Agent**: gnome-app-developer
**Tech context**: GTK 4 status labels, smoke harness, autosave failure path

**Description**:
Replace every user-visible `to_string()`/`{error}` of a core error with `tr(message(&e))` at the sites of the spec §5.1.3 composition table, keeping prefixes, Retry, blocked close and recovery confirmation. `enter_book` returns `stesura_core::Result<()>`. Delete `From<Error> for io::Error` and any leftover compile shim. No new widget; `has_pending_save` swallowing in `refresh_library` stays (OQ-17).

**Test to write first** (TDD):
```
Extend --smoke (assertions only; printed lines and order unchanged), written and seen failing before the wiring:
- external change, edit, flush() -> false; editor_status == tr("Not saved") + ": " + Conflict pair; Retry visible; buffer and external file unchanged; second retry same; restore fixture
- conflicting recovery confirmation -> retained-record prefix + Conflict pair; journal kept
- broken book.toml with marker -> exactly the InvalidBook pair, no marker; broken journal -> CorruptJournal pair; two-chapter book -> MultiChapterUnsupported, not entered; "   " title -> InvalidTitle, entry text kept; deleted chapter file -> Io pair; empty library -> "Create your first book."
```

**Acceptance criteria**:
- [x] Smoke assertions observed red, then green.
- [x] No `From<Error> for` `io::Error` remains; source search over `src/` finds core `Display` only on stderr.
- [x] Smoke exits 0 with the five lines in order; `cargo test --locked --workspace`, Clippy `-D warnings`, fmt pass.
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. (If the canon file is absent, this criterion is advisory — the canon-absent notice carries forward.)

---

### TASK-14 — Local gate verification before the floor raise

**Wave**: 12
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: no
**Depends on**: TASK-02, TASK-03, TASK-04, TASK-13
**Spec refs**: FR-07, FR-09, FR-10, FR-11, FR-17, NFR-01, NFR-02, NFR-03, NFR-04, NFR-06
**Files in scope**: none (read-only verification; reports failures, changes no file)
**Agent**: test-writer-fixer
**Tech context**: Rust and packaging gate execution

**Description**:
Run on the complete pre-floor tree every gate that this machine can run, the last state in which the GUI compiles locally. Run the spec §7.2 local checks. Report failures to the orchestrator for a fix task (log it in §6); do not patch here.

**Test to write first** (TDD):
```
cargo test --locked -p stesura-core            -> >= 71 passed, 0 failed, 0 ignored
cargo test --locked --workspace; smoke; clippy -D warnings; fmt --check   -> exit 0
CARGO_NET_OFFLINE=true cargo build --frozen      -> exit 0
python3 tests/test_packaging.py; python3 tests/test_flatpak.py; desktop-file-validate; appstreamcli validate --no-net -> exit 0
CI counted-step and tree-step snippets           -> pass
spike cargo metadata; on a scratch copy a lint violation in the core fails workspace Clippy
```

**Acceptance criteria**:
- [x] Every command reported with its exit code and test counts.
- [x] Authored-but-not-executed items listed (Android build, image build, Flatpak workflow).

---

### TASK-15 — Raise the Rust bindings to the GNOME 50 floor

**Wave**: 13
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: yes
**Depends on**: TASK-14
**Spec refs**: FR-19, FR-09, NFR-04
**Files in scope**: `Cargo.toml`, `Cargo.lock`, `src/ui.rs` (and `src/ui/**` only for API changes the new bindings force)
**Agent**: gnome-app-developer
**Tech context**: gtk4-rs 0.11 (v4_22), libadwaita-rs 0.9 (v1_9)

**Description**:
Set `gtk4` 0.11 with `v4_22` and `libadwaita` 0.9 with `v1_9`; replace `CssProvider::load_from_data` with `load_from_string`. Update the lock with minimal resolution (`cargo metadata --offline`; no blanket `cargo update`). After this the GUI package no longer builds on this machine; that is expected.

**Test to write first** (TDD):
```
In the real tree: cargo build --locked -p stesura -> fails in a -sys build script naming the required version (EC-18);
cargo test --locked -p stesura-core and cargo fmt --all -- --check -> pass.
In a scratch copy with features lowered to v4_12 and no libadwaita version feature, own CARGO_TARGET_DIR:
cargo test, clippy -D warnings and --smoke -> exit 0 (this checks the source against gtk4-rs 0.11; it does not prove the floor).
```

**Acceptance criteria**:
- [x] Both sets of results observed and recorded.
- [x] `Cargo.lock` diff limited to the GTK/GLib binding graph; core dependencies unchanged.
- [x] FR-19 is marked unverified until CI on the pushed commit is green.
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md`; any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report. (If the canon file is absent, this criterion is advisory — the canon-absent notice carries forward.)

---

### TASK-16 — Raise CI, image and container checks to the GNOME 50 floor

**Wave**: 13
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: yes
**Depends on**: TASK-14
**Spec refs**: FR-19, FR-06, FR-21, NFR-07
**Files in scope**: `.github/workflows/application.yml`, `container/Containerfile`, `container/smoke-test.sh`, `CONTAINER.md`, `README.md`
**Agent**: infra-ops
**Tech context**: Ubuntu 26.04 runner and base image, pkg-config floors

**Description**:
`application.yml` `runs-on: ubuntu-26.04` (the Native dependencies step keeps printing the versions). `FROM docker.io/library/ubuntu:26.04`. `smoke-test.sh`: `pkg-config --atleast-version=4.22 gtk4` and `--atleast-version=1.9 libadwaita-1`, each `cc_bad` on failure; update its header text. State the floor in `CONTAINER.md` and `README.md`. `container.yml` host runner, `flatpak.yml` and the manifest stay. Never edit `container/common/`.

**Test to write first** (TDD):
```
On this machine (GTK 4.14.5, libadwaita 1.5.0): pkg-config --atleast-version=4.22 gtk4 -> non-zero; --atleast-version=1.9 libadwaita-1 -> non-zero;
the new check block, run with cc_ok/cc_bad stubs -> two cc_bad.
```

**Acceptance criteria**:
- [x] Local negative checks as stated; `bash -n`, shellcheck and YAML parse pass.
- [x] Package names on 26.04 and `base-ubuntu.sh` recorded as unverified until CI (EC-19). A failure there is reported to the owner, not patched in `container/common`.

---

### TASK-17 — Record OQ-12, the image deviation and the checkpoint in DEVELOPMENT.md

**Wave**: 14
**Status**: archived
**Archived-date**: 2026-12-20
**Parallel**: no
**Depends on**: TASK-15, TASK-16
**Spec refs**: FR-20, FR-21
**Files in scope**: `DEVELOPMENT.md`
**Agent**: infra-ops
**Tech context**: ADR and implementation checkpoint writing

**Description**:
Add the ADR entry: floor GTK 4.22 / Libadwaita 1.9 (GNOME 50), CI and image on Ubuntu 26.04, deviation from `container/common/RULES.md` §4, owner decision 2026-12-20. Append a checkpoint: requirement IDs, changes, executed versus authored tests with counts, remaining gaps (Android runtime, CI results pending), next step. State no CI result as passed unless observed. `docs/SPECIFICATION.md` is not edited.

**Test to write first** (TDD):
```
Document review: the entry names floor, base image, deviation and date; every command quoted exists in application.yml; python3 tests/test_packaging.py still passes.
```

**Acceptance criteria**:
- [x] FR-20 elements all present.
- [x] No unobserved CI success claimed.
- [x] Earlier checkpoints are not rewritten.

---

## 5. Conformance Rules

1. No task in wave N+1 may start before all tasks in wave N are `[x]`.
2. Any work not in this plan must be added to section 6 before it starts.
3. A task is complete only when all its acceptance criteria are checked.
4. Deviations are logged in section 6 before the deviating work begins.
5. Implementers must not act on assessment findings, tech debt, or code quality issues that are not listed in their task's spec refs and acceptance criteria.
6. Implementers must not modify files outside their task's "Files in scope" list.
7. Implementers run no git write command (commit, add, stash, reset, checkout, restore, mv); file moves use plain `mv`.
8. `container/common/` is never edited.
9. Scratch experiments use the session scratchpad with a separate `CARGO_TARGET_DIR`, never the shared tree.
10. A test that was authored but not executed is reported as such.

---

## 6. Plan Changes

- 2026-12-20 | TASK-15, TASK-16 | changed | Spec §4.4 puts the floor first; it is placed after the code changes so application code is verified locally. The raise remains one self-contained, gate-green commit including the `load_from_string` fix. Owner planning constraint.
- 2026-12-20 | TASK-02 | added | CI assertions for a GTK-free `cargo tree` and zero ignored tests (OQ-21, OQ-22), beyond the spec §5.1.4 table.
- 2026-12-20 | TASK-10..13 | added | Temporary `From<Error> for io::Error` bridge keeps each intermediate task compiling; added in TASK-10, removed in TASK-13, never committed.
- 2026-12-20 | TASK-04, TASK-17 | changed | No documentation specialist is deployed; assigned to `infra-ops` (build and command documentation).
- 2026-12-20 | TASK-06 | changed | One-line comment fix in editing_session.rs tests (named the removed types), outside TASK-06 file scope.
