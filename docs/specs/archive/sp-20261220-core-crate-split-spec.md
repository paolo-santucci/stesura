> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-SPEC] Core crate with intact gates (LP M1)

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 1
```

**Date**: 2026-12-20
**Authors**: sp-pm · sp-architect · sp-qa
**Approved by**: <name, YYYY-MM-DD> · <name, YYYY-MM-DD>
**Status**: archived
**Archived-date**: 2026-12-20
**Plan ref**: `docs/plans/sp-20261220-core-crate-split-plan.md`

---

## 1. Context & Problem

<!-- OWNER: sp-pm. No other agent modifies this section.
     Why does this work exist? What user or system problem does it solve?
     Be specific: who is affected, how often, what breaks or is missing.
     If parent_spec is set, ground this section in the parent's §1 and the
     relevant milestone's FRs — do not reinvent context. -->

### 1.1 Context

This is phase 1 (milestone 1) of `lp-20261217-stesura-1-0`, covering parent FR-01 and FR-02, parent NFR-07 and NFR-09, and risks R-07, R-08 and R-19. Parent §1.1 applies: one Cargo package with a default `gui` feature, a GTK-free library (Markdown codec, journaled storage, manuscript projection, editing session) and a single-chapter GUI. Every later milestone depends on this one (parent plan CP-01). It serves vision bet B1 and decision principles D1 (data safety) and D5 (portable core).

The assessment at `docs/specs/sp-20261220-core-crate-split-assessment/consolidated-inputs.md` (commit 98056ac) found the following.

| Today | Consequence | Affects |
|-------|-------------|---------|
| The core is GTK-free only by feature gating inside one package. | Nothing structural stops a GTK dependency entering the core, and it is not compiled for Android. | Contributors, every later milestone |
| Every public core operation returns `std::io::Result`. | Internal text, which for TOML errors can quote file content, is shown to the author, untranslated, on library list, create, open, save and recovery failures. | Authors, on any failed operation |
| `EditingSession` borrows its `Library`. | The application cannot hold a session as long-lived state, which the continuous editor needs. | Later milestones |
| `TextHistory` and `StructuralHistory` are unused duplicates of the session history; they hold 6 of the 67 core tests, and delete and merge are exercised only there. | Removing them without porting loses coverage. | Data safety |
| CI and container commands and path filters assume a single package. | After a split, CI can narrow silently while staying green (R-07) and the development image can stop building (R-08). | Contributors |
| Native CI and the development image provide GTK 4.14 and Libadwaita 1.5 (Ubuntu 24.04), while the Flatpak uses the GNOME 50 runtime. | Native gates do not prove what ships, and the floor that later work needs is absent. | Contributors, later milestones |

### 1.2 Scope

**In scope**

- A Cargo workspace with the GTK-free core (domain, storage, editing session) in its own crate, `crates/stesura-core`; the application stays the root package `stesura`.
- Typed core errors and their mapping to the existing English and Italian messages.
- An owned library handle in `EditingSession`.
- Removal of `TextHistory` and `StructuralHistory`, with their behaviours covered by session tests.
- GTK/Libadwaita floor raised to the GNOME 50 runtime level in the application, native CI and development image (OQ-12, owner decision of 2026-12-20). `container/Containerfile` moves to `ubuntu:26.04` as a recorded project deviation.
- CI, container, contract-test and command-documentation updates in the same pull request.

**Out of scope**

- Translation catalogs, feature and action registry, `ui.rs` split, keyboard smoke and dependency audit (M2).
- Content model, on-disk format or journal changes (M4).
- Off-thread flush, undo grouping and wiring the live editor to `EditingSession` (M5, M6).
- New error presentation such as a persistent banner, reopen-and-reconcile, or "Show details" (M6, parent FR-12).
- Layout and pagination logic, including the spike (M10).
- Any Android or macOS interface; only compilation of the core is checked.
- Any edit under `container/common/`.
- Merge to `main` or publication. Delivery is a branch and a draft pull request; the uncommitted `AGENTS.md` status block, `CLAUDE.md`, `STATUS.yaml` and planning documents stay local.

---

## 2. Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Each requirement: one sentence, uniquely identified, testable (pass/fail).
     Priority column is the single authority — do not use RFC 2119 verbs
     (SHALL/SHOULD/MAY) in the requirement text. -->

| ID | Requirement | Priority |
|----|-------------|----------|
| FR-01 | The domain, storage and editing-session code lives in the workspace crate `crates/stesura-core`, which has no direct or transitive GTK, GIO, GLib, Libadwaita or Flatpak dependency (parent FR-01). | Must |
| FR-02 | The application workflow runs the core tests for `stesura-core` alone in a step whose log shows the number of tests executed (parent FR-01). | Must |
| FR-03 | The application workflow compiles `stesura-core` for `aarch64-linux-android` (parent FR-01). | Must |
| FR-04 | A change confined to `crates/**` triggers the application workflow (parent FR-01; R-07). | Must |
| FR-05 | Every test, lint and format command in CI, container scripts and committed command documentation covers all workspace members, using `--workspace` (or `--all` for `cargo fmt`), except commands that deliberately target one package (parent FR-01; R-07). | Must |
| FR-06 | The development image builds from the workspace and its smoke test detects the checkout and checks all workspace members (parent FR-01; R-08). | Must |
| FR-07 | The separate `spikes/native-pagination` project still builds on its own, outside the workspace (parent FR-01). | Must |
| FR-08 | The redundant `gui` Cargo feature, the non-GUI `main` stub and every `--no-default-features` use for the application are removed (parent FR-01). | Should |
| FR-09 | The application keeps its observable behaviour and identity: smoke output lines and their order, package name, binary path, application ID and development data location (parent FR-01). | Must |
| FR-10 | The Flatpak still builds offline from locked sources and passes its sandbox smoke (parent FR-01; parent NFR-09). | Must |
| FR-11 | Books and pending journal intents written before this change load and recover unchanged (parent FR-01). | Must |
| FR-12 | `TextHistory` and `StructuralHistory` are removed, leaving the editing session history as the only Undo history, with `StructuralCommand` retained (parent FR-01). | Must |
| FR-13 | Every behaviour verified only by the tests of the removed histories is verified through `EditingSession` or `StructuralCommand` tests, including delete and merge with Undo and Redo (parent FR-01). | Must |
| FR-14 | `EditingSession` owns or shares its library handle, so a session can be stored without borrowing from its creator (parent FR-01). | Must |
| FR-15 | Every fallible public core operation reports failure as a typed core error whose variants distinguish the causes the interface words differently, with no identification by message string (parent FR-02). | Must |
| FR-16 | The application translates every core error variant into an English and an Italian message through an exhaustive match with no wildcard arm (parent FR-02). | Must |
| FR-17 | No raw text from an I/O, TOML, journal or other internal error source appears in any user-visible surface (parent FR-02). | Must |
| FR-18 | Each failure keeps its current protective behaviour and guidance: advice to copy unsaved text, Retry and blocked close after a failed save, and retention of the recovery record and external content after a failed recovery or conflict (parent FR-02). | Must |
| FR-19 | The application, native CI and development image require and provide the GTK 4 and Libadwaita versions of the GNOME 50 runtime (parent FR-01; OQ-12). | Must |
| FR-20 | `DEVELOPMENT.md` records the GTK floor decision (OQ-12) and the `ubuntu:26.04` base-image deviation from the common container rules. | Must |
| FR-21 | The committed command documentation (`README.md`, `CONTAINER.md`, `AGENTS.md` section 5, `DEVELOPMENT.md`) describes the workspace layout, commands and library floor in the same pull request. | Should |

Priority key — **Must**: blocks acceptance. **Should**: included if it does not jeopardise the deadline. **Could**: deferred unless trivial.

---

## 3. Non-Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Omit rows that do not apply — do not fill placeholder rows. -->

| ID | Category | Requirement | Metric |
|----|----------|-------------|--------|
| NFR-01 | Maintainability (parent NFR-07) | The core test count does not drop across the split and history removal. | `cargo test --locked -p stesura-core` reports at least 67 passed, 0 failed, 0 ignored. |
| NFR-02 | Maintainability (parent NFR-07) | All gates hold on the exact candidate commit. | Every `AGENTS.md` section 5 command exits 0 with 0 Clippy warnings; application, Flatpak and container workflows each conclude `success` (not skipped or cancelled) for that SHA. |
| NFR-03 | Portability | The core stays free of platform UI dependencies and gains no new third-party crate. | `cargo tree -p stesura-core` lists 0 gtk, gdk, gio, glib, adw or pango packages; direct runtime dependencies are within `serde`, `toml`, `uuid`, `tempfile`. |
| NFR-04 | Reproducibility (parent NFR-09) | The test build stays offline, locked and minimally permitted. | `cargo build --frozen` succeeds with `CARGO_NET_OFFLINE=true`; `finish-args` has the same 3 entries; runtime version is 50. |
| NFR-05 | Localization | Typed failures are fully worded in both current languages. | 100 % of core error variants have a non-empty English and Italian message; 0 messages contain source-error text. |
| NFR-06 | Compatibility | Stored data is unaffected. | 0 changes to the on-disk schema and journal version (both remain v1). |
| NFR-07 | Platform floor | The library floor is enforced, not only installed. | The container smoke test fails below GTK 4.22 or Libadwaita 1.9. |

---

## 4. Architecture Overview

<!-- OWNER: sp-architect. Do not modify sections 1, 2, 3, 7, 8. -->

Grounding: assessment `docs/specs/sp-20261220-core-crate-split-assessment/` at 98056ac, source read at the same HEAD, parent spec §5. The assessment's `build-ci-review.md` writes the crate path as `crates/core`; this spec uses `crates/stesura-core` (FR-01), and every path below follows it.

Architect review of the §8 items marked for review (answers here; §8 itself is left to its owners):

- **OQ-05 (handle).** `Library` gets `#[derive(Clone)]` and `EditingSession` stores it by value. `Library` holds only the `books` path. Locks are taken per operation on `.write-lock` and released when the operation returns, and every mutation re-checks the disk against the caller's `OpenedBook`. A clone therefore shares no in-memory state that could drift, and `Rc` or `Arc` would add indirection that does nothing.
- **OQ-09 (R-19).** In M1 the file-access boundary is the `storage` module of `stesura-core`. No other module in either crate calls `std::fs` on library data, apart from the recovery smoke, which writes a fixture journal on purpose. A `FileAccess` trait (PORT-02) would have one implementation and no consumer that needs a second, so it is not added (YAGNI). It is introduced when a second backend exists: portal-mediated access or Android storage.
- **OQ-10 (floor).** The floor is enforced in three places so that one missed check cannot hide a downgrade. The Cargo features `gtk4/v4_22` and `libadwaita/v1_9` make the `-sys` build scripts reject older system libraries. `container/smoke-test.sh` checks the versions with `pkg-config --atleast-version`. The CI "Native dependencies" step prints the versions it found. Package names on Ubuntu 26.04 stay unverified until the container and application workflows run.

### 4.1 Components involved

UI vocabulary follows `docs/canon/ui-design-bible.md`. M1 adds no widget. Error text reaches the existing `GtkLabel` status labels (library status, editor status) and the existing Retry `GtkButton`. The canon's target for save and I/O errors is the `AdwBanner` of §6.8; that gap is already flagged as OQ-15 and parent FR-12.

| Component | New / Existing | Role in this feature |
|-----------|---------------|----------------------|
| Cargo workspace root (`Cargo.toml`) | Existing, changed | Gains `[workspace]` with `members = ["crates/stesura-core"]`, `default-members = [".", "crates/stesura-core"]` and `exclude = ["spikes/native-pagination"]`. `[workspace.package]` and `[workspace.dependencies]` hold edition, licence and the shared versions of `serde`, `toml`, `uuid` and `tempfile`. The root stays the package `stesura`, now binary-only. `default-members` makes a bare `cargo test` or `cargo build` cover both crates, so a gate that forgets `--workspace` still does not narrow silently (R-07). |
| `crates/stesura-core` (package `stesura-core`, lib `stesura_core`) | New | The GTK-free core. It receives `markdown`, `manuscript`, `storage` (with `journal/*`, `metadata_change`, `structural_command`) and `editing_session` (with `projected_group`), moved from `src/` with their unit tests. It adds `error.rs`. Its only dependencies are `serde`, `toml`, `uuid` and `tempfile`. |
| `stesura_core::error` | New | `Error` enum and `Result<T>` alias (§5.1). It is the only failure type of every public core operation. `From<io::Error>` keeps `?` working on OS calls. |
| `storage::Library` | Existing, changed | `#[derive(Clone)]`. All `invalid(..)`/`conflict()` producers return typed variants. The private `invalid(impl Display)` helper, which leaked TOML text, is deleted. |
| `storage::structural_command` (renamed from `structural_history.rs`) | Existing, changed | Keeps `StructuralCommand` with `pub(crate) apply`/`revert`. `StructuralHistory` and its 4 tests are removed after the session ports (FR-12, FR-13). |
| `manuscript` | Existing, changed | `TextHistory` and its 2 tests are removed. Position and validation errors become `Error::InvalidLocation` and the other variants listed in §5.1. |
| `editing_session::EditingSession` | Existing, changed | Loses its lifetime parameter and owns a `Library`. It is the only Undo history. Its tests gain the ported structural and text cases. |
| Application package `stesura` (`src/main.rs`, `src/ui.rs`, `src/ui/*`) | Existing, changed | Imports `stesura_core::…` instead of `stesura::…`. `#[cfg(feature = "gui")]` and the non-GUI `main` stub are removed. `CssProvider::load_from_data` becomes `load_from_string` (GTK 4.22 deprecation). Each `error.to_string()` or `{error}` site goes through `error_text`. |
| `src/ui/error_text.rs` | New | Application-side translation of `stesura_core::Error` to an English/Italian `Message` pair by exhaustive `match` with no wildcard arm (FR-16). It takes no GTK types, so its unit tests run without a display. |
| `src/ui/projected_action.rs` | Existing, changed | Its signatures move from `io::Result` to a local `ActionError` (core error plus two adapter failures, §5.1). It is still smoke-only. |
| `.github/workflows/application.yml` | Existing, changed | Runner `ubuntu-26.04`. Path filters gain `crates/**`. The domain step becomes a counted `-p stesura-core` step with a floor assertion. Commands use `--workspace`. The smoke names `-p stesura`. A new Android step is added. |
| `.github/workflows/container.yml`, `.dockerignore`, `container/Containerfile`, `container/smoke-test.sh` | Existing, changed | Base `ubuntu:26.04` (recorded deviation, `container/common` untouched). Member manifests are seeded with stub targets. Path filters gain `crates/**/Cargo.toml`. Version floors are 4.22 and 1.9. Workspace-wide checks are used. |
| `tests/test_flatpak.py` | Existing, changed | Adds the assertion `runtime-version == "50"`. `cargo build --frozen` stays at the root and builds both default members. |
| Flatpak manifest, `flatpak/prepare.sh`, `.github/workflows/flatpak.yml` | Existing, unchanged | `prepare.sh` re-vendors from the new `Cargo.lock` on every run. Path dependencies need no vendoring. The Flatpak workflow has no path filter. |
| `spikes/native-pagination` | Existing, unchanged | Excluded from the root workspace and still built by its own workflow (FR-07). |
| `DEVELOPMENT.md`, `README.md`, `CONTAINER.md`, `AGENTS.md` §5 | Existing, changed | Commands, layout, floor, the OQ-12 decision and the `ubuntu:26.04` deviation (FR-20, FR-21). `AGENTS.md` is committed as the §5 hunk only. |

### 4.2 Component interactions

Crate and build dependency graph (arrows point from dependent to dependency):

```mermaid
flowchart LR
    subgraph ws["Cargo workspace (repository root)"]
        app["stesura (bin)<br/>main.rs, ui.rs, ui/error_text.rs,<br/>ui/projected_action.rs"]
        core["stesura-core (lib)<br/>markdown, manuscript, storage,<br/>editing_session, error"]
    end
    spike["spikes/native-pagination<br/>(excluded, own workspace)"]
    gtk["gtk4 0.11 v4_22<br/>libadwaita 0.9 v1_9"]
    deps["serde, toml, uuid, tempfile"]
    app --> core
    app --> gtk
    app --> deps
    core --> deps
    ci["application.yml<br/>(crates/** filter)"] -. "test -p stesura-core (counted), Android build, --workspace gates" .-> ws
    img["container image<br/>(ubuntu:26.04)"] -. "seed: root + member manifests" .-> ws
    flat["Flatpak (GNOME 50)"] -. "cargo build --frozen" .-> ws
```

Typed failure on autosave (the protective path that FR-17 and FR-18 constrain):

```mermaid
sequenceDiagram
    participant UI as ui.rs (AppState::flush)
    participant L as stesura_core::Library
    participant FS as Filesystem
    participant ET as ui/error_text
    UI->>L: save(&mut book, text)
    L->>FS: lock_book, require_no_pending, verify
    alt chapter changed externally
        FS-->>L: bytes differ from OpenedBook baseline
        L-->>UI: Err(Error::Conflict)
    else OS failure (e.g. EACCES)
        FS-->>L: io::Error
        L-->>UI: Err(Error::Io(source))
    end
    UI->>ET: message(&error)
    ET-->>UI: Message { english, italian }, static text only
    UI->>UI: editor_status = "Not saved: " + tr(message), Retry shown, close blocked, buffer kept
```

### 4.3 Data flow

**Failure data.** OS calls produce `io::Error`, which becomes `Error::Io` through `From` at the first `?` inside the core. Every check the core makes itself constructs its own variant at the point of detection, and a TOML parse failure becomes `Error::InvalidBook` or `Error::CorruptJournal` without its text. The value reaches the application unchanged. There `error_text::message` selects a static pair, and `tr()` picks the language. The surrounding prefix that each call site already uses ("Not saved", "Recovery stopped. The recovery record is retained", "Cannot open library") is kept, and the two are joined with `": "`. `Display` on `Error` exists only for logs and tests and is never passed to a widget (FR-17).

**Session ownership.** `EditingSession::open(library.clone(), id)` moves a clone into the session. The UI's own `Library` and the session's copy point at the same directory. Neither caches disk state; each operation re-verifies under the per-book lock. An external change made through either handle therefore surfaces in the other as `Error::Conflict` on its next mutation (FR-14), with no write.

**Build data.** `Cargo.lock` stays at the root and gains `stesura-core` plus the gtk4 0.11 and libadwaita 0.9 graph. The container seed copies the root and member manifests with stub `src/main.rs` and `crates/stesura-core/src/lib.rs`, so `cargo-seed.sh` resolves the whole workspace and no source enters the image. The Flatpak vendors from the same lock.

**Persistent data.** Unchanged: `book.toml` schema v1, chapter Markdown files, `.pending-save.toml` journal v1, `.write-lock`, and the development data path `<XDG data>/stesura-development/library` (FR-11, NFR-06).

### 4.4 Change sequencing constraints

The plan owns the waves. These constraints keep every commit gate-green:

1. **Floor first, in its own commit.** gtk4 0.11 / libadwaita 0.9, `ubuntu-26.04` runner, `FROM ubuntu:26.04`, smoke-test floors and the `load_from_string` fix. Strict Clippy fails on the deprecation otherwise.
2. **Move-only split** with all build plumbing in the same commit: workspace table, `default-members`, `exclude`, path filters, `--workspace`, container seed, `.dockerignore`, the counted core step and the Android step. `gui` feature removal also goes here. The core must still report 67 tests.
3. **Ported session tests before the deletion** of `TextHistory`/`StructuralHistory`: the new tests are added green, then the old types and their 6 tests are removed, then the file is renamed to `structural_command.rs`.
4. **Owned handle** (`Library: Clone`, no lifetime).
5. **Typed errors and `error_text`** last among code changes, because they touch every signature that step 4 has just stabilised.
6. **Docs and the ADR** (`DEVELOPMENT.md` OQ-12 entry, README, CONTAINER.md, AGENTS.md §5 hunk).

---

## 5. API / Contracts / Data Model

<!-- OWNER: sp-architect. -->

There is no network API. The contracts are the public Rust interface of `stesura-core`, the application-side error mapping, the Cargo manifests and the CI/container command surface. Each is specified below before any implementation note.

### 5.1 New or changed API endpoints

#### 5.1.1 `stesura_core::Error` (new, `crates/stesura-core/src/error.rs`)

```rust
/// Every failure of a public core operation. Variants distinguish causes that
/// the interface words differently; callers match on the variant, never on text.
/// Deliberately NOT #[non_exhaustive]: the application must fail to compile
/// when a variant is added without a message (FR-16).
#[derive(Debug)]
pub enum Error {
    /// The OS failed a filesystem operation. The source is kept (FR-15).
    Io(std::io::Error),
    /// Disk no longer matches the caller's OpenedBook baseline, or a journal
    /// destination holds neither its recorded old nor new text. Nothing was
    /// overwritten; a pending journal and all external text are retained.
    Conflict,
    /// A durable intent is pending; Library::recover_pending must run first.
    RecoveryRequired,
    /// The session saw a storage failure and may have published part of a
    /// write. Every further edit/undo/redo returns this until reopened.
    ReopenRequired,
    /// The caller's projection or projected group no longer matches the
    /// session, or the group was invalidated by an earlier rejected edit.
    StaleProjection,
    /// An offset, selection, split point, destination index or chapter ID
    /// does not exist in the book or manuscript (includes reversed selection).
    InvalidLocation,
    /// Prose or stored Markdown cannot round-trip through the plain-prose
    /// codec (e.g. CR, NUL, unsupported syntax). Source is never rewritten.
    UnsupportedText,
    /// A book or chapter title is empty (books only) or has control characters.
    InvalidTitle,
    /// The single-chapter save path was called for a multi-chapter book.
    MultiChapterUnsupported,
    /// A structural request is not allowed: deleting the last chapter, a
    /// structural change inside a text transaction, merge/split preparation
    /// on a non-adjacent or foreign chapter.
    InvalidStructuralEdit,
    /// book.toml or the book directory is unreadable as a v1 book: TOML
    /// parse failure, schema/format/ID mismatch, invalid chapter entry,
    /// symlink or non-regular file where a real one is required.
    InvalidBook,
    /// The pending journal or lock file cannot be trusted: TOML parse
    /// failure, unknown version, manifest mismatch, malformed sections,
    /// non-regular .pending-save.toml or .write-lock. It is left on disk.
    CorruptJournal,
    /// Stesura could not serialise its own manifest or journal before writing.
    /// Nothing was written.
    Serialization,
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<std::io::Error> for Error { /* Error::Io(error) */ }
impl std::fmt::Display for Error { /* short English developer text; Io delegates to source */ }
impl std::error::Error for Error { /* source(): Some(io) for Io, None otherwise */ }
```

Contract rules:

- **Construction.** Each variant is built where the condition is detected. No variant is chosen from an `io::ErrorKind` or a message. Core-internal checks that branch on `io::ErrorKind::NotFound` (lock, pending-save, destination probes) do so on the raw `io::Error` before conversion; that stays allowed.
- **Classifying journal checks.** A check on the caller's request *before* an intent exists (`ChapterDeletion::prepare`, `ChapterMerge::prepare`, `merge_intent`, `delete_intent`, `ChapterMetadataChange::reorder`) returns `InvalidStructuralEdit` or `InvalidLocation`. A check on an intent's *content* (`preflight`, `*_manifest`, `deleted_record`, `read_intent`) returns `CorruptJournal`. A destination or manifest mismatch with disk returns `Conflict`.
- **No payload text.** No variant except `Io` carries data, and TOML errors are dropped at the boundary. This is what makes FR-17 hold by construction rather than by review: a `book.toml` marker string has no path to a widget.
- **Bounds.** `Error: Send + Sync + 'static` (holds because `io::Error` is). No `PartialEq`: tests use `matches!`.
- Re-exported as `stesura_core::{Error, Result}`. Every public function below that returned `io::Result<T>` now returns `stesura_core::Result<T>`.

#### 5.1.2 Changed public core signatures

```rust
// storage
#[derive(Clone)]                                   // + added (OQ-05)
pub struct Library { /* books: PathBuf */ }
impl Library {
    pub fn open(root: &Path) -> Result<Self>;                         // Io, InvalidBook
    pub fn list(&self) -> Result<Vec<Manifest>>;                     // Io, InvalidBook
    pub fn create(&self, title: &str, language: &str) -> Result<OpenedBook>; // Io, InvalidTitle, InvalidBook, Serialization
    pub fn load(&self, id: Uuid) -> Result<OpenedBook>;              // Io, RecoveryRequired, InvalidBook, CorruptJournal, UnsupportedText
    pub fn save(&self, opened: &mut OpenedBook, prose: &str) -> Result<()>; // + MultiChapterUnsupported, Conflict, UnsupportedText, Serialization
    pub fn save_chapter(&self, opened: &mut OpenedBook, id: Uuid, prose: &str) -> Result<()>;
    pub fn append_chapter(/* unchanged params */) -> Result<Uuid>;
    pub fn set_chapter_title(/* unchanged */) -> Result<()>;         // + InvalidTitle
    pub fn move_chapter(/* unchanged */) -> Result<()>;              // + InvalidLocation
    pub fn has_pending_save(&self, id: Uuid) -> Result<bool>;        // Io, InvalidBook, CorruptJournal
    pub fn save_manuscript(&self, opened: &mut OpenedBook, m: &Manuscript) -> Result<()>;
    pub fn recover_pending(&self, id: Uuid) -> Result<bool>;         // Io, Conflict, CorruptJournal, InvalidBook
    pub fn split_chapter(/* unchanged */) -> Result<Uuid>;
    pub fn merge_chapters(/* unchanged */) -> Result<()>;
    pub fn delete_chapter(&self, opened: &mut OpenedBook, removed: Uuid) -> Result<()>;
    pub fn restore_deleted_chapter(/* unchanged */) -> Result<()>;
}
impl OpenedBook {
    pub fn prose(&self) -> Result<String>;                           // MultiChapterUnsupported
    pub fn chapter_prose(&self, id: Uuid) -> Result<String>;         // InvalidLocation
}
pub enum StructuralCommand { Metadata(..), Delete(..), Split(..), Merge(..) } // unchanged; apply/revert stay pub(crate)
// ChapterMetadataChange::{rename, reorder}, ChapterDeletion::prepare,
// ChapterMerge::prepare, ChapterSplit::prepare and their apply/revert: io::Result -> Result.
// - removed: pub use structural_history::StructuralHistory

// manuscript
impl Projection { pub fn position(&self, offset: usize) -> Result<Position>;   // InvalidLocation
                  pub fn offset(&self, position: Position) -> Result<usize>; }  // InvalidLocation
impl Manuscript { pub fn from_book(book: &OpenedBook) -> Result<Self>;         // UnsupportedText, InvalidBook
                  pub fn new(chapters: Vec<ChapterText>) -> Result<Self>;      // InvalidBook
                  pub fn replace(&mut self, start: Position, end: Position, text: &str) -> Result<Position>; // InvalidLocation, UnsupportedText
                  pub fn changed_chapters<'a>(&'a self, baseline: &Self) -> Result<Vec<&'a ChapterText>>; } // InvalidStructuralEdit
// - removed: pub struct TextHistory

// markdown
pub fn encode(text: &str) -> Result<String>;   // UnsupportedText
pub fn decode(source: &str) -> Result<String>; // UnsupportedText

// editing_session
pub struct EditingSession { library: Library, book: OpenedBook, /* … */ } // ~ was EditingSession<'a> { library: &'a Library }
impl EditingSession {
    pub fn open(library: Library, id: Uuid) -> Result<Self>;          // ~ was (&'a Library, Uuid)
    pub fn replace(/* unchanged */) -> Result<Position>;              // ReopenRequired, InvalidLocation, UnsupportedText, Io, Conflict
    pub fn replace_projected(/* unchanged */) -> Result<Position>;    // + StaleProjection
    pub fn replace_projected_batch(/* unchanged */) -> Result<Option<Position>>;
    pub fn begin_projected_group(&self, expected: &Projection) -> Result<ProjectedGroup>; // ReopenRequired, StaleProjection
    pub fn commit_projected_group(&mut self, group: ProjectedGroup) -> Result<Option<Position>>;
    pub fn execute(&mut self, command: StructuralCommand) -> Result<bool>;
    pub fn undo(&mut self) -> Result<bool>;   // Ok(false) on empty history
    pub fn redo(&mut self) -> Result<bool>;   // Ok(false) at the end of history
    // book(), can_undo(), can_redo(), requires_reopen(): unchanged, infallible
}
impl ProjectedGroup { pub fn replace(&mut self, edit: &ProjectedEdit<'_>) -> Result<Position>; } // StaleProjection, InvalidLocation, UnsupportedText
```

Invariants kept: any error from a storage write inside `persist_text`, `execute`, `undo` or `redo` sets `failed` (the variant does not matter), and later calls return `ReopenRequired`. Validation failures detected before any write (`StaleProjection`, `InvalidLocation`, `UnsupportedText` from `Manuscript::replace`) do **not** invalidate the session, as today.

#### 5.1.3 Application-side contracts (package `stesura`)

```rust
// src/ui/error_text.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Message { pub english: &'static str, pub italian: &'static str }

/// Exhaustive, with no wildcard arm (FR-16). Never reads Display or source() (FR-17).
pub(super) fn message(error: &stesura_core::Error) -> Message;

// src/ui/projected_action.rs
pub(super) enum ActionError {
    Core(stesura_core::Error),      // From<stesura_core::Error>
    SelectionOutsideBuffer,         // was io::ErrorKind::InvalidInput text
    BufferDiverged,                 // GTK text != group preview
    OffsetOutOfRange,               // i32 -> usize conversion failed
}
// connect(buffer, begin: impl Fn() -> stesura_core::Result<ProjectedGroup>,
//         finish: impl Fn(Result<ProjectedGroup, ActionError>, SelectionSnapshot))
// SelectionSnapshot::restore(self, buffer) -> Result<(), ActionError>
```

`ActionError` is smoke-only (not user-visible in M1) and needs no translation. When M5/M6 wires it to the live editor, it gets an `error_text` arm.

Message table. English and Italian are the M1 wording; the owner reviews them in the PR (OQ-07). Where an English message already existed it is kept.

| Variant | English | Italian |
|---------|---------|---------|
| `Io` | The library files could not be read or written. Check that the disk is available and not full. | Impossibile leggere o scrivere i file della libreria. Verifica che il disco sia disponibile e non pieno. |
| `Conflict` | Book changed externally. Save stopped; copy your unsaved text before leaving. *(existing)* | Il libro è stato modificato esternamente. Salvataggio interrotto: copia il testo non salvato prima di uscire. |
| `RecoveryRequired` | This book has an interrupted save. Recover it from the library before editing. | Questo libro ha un salvataggio interrotto. Recuperalo dalla libreria prima di modificarlo. |
| `ReopenRequired` | Editing stopped after a storage failure. Copy your unsaved text and reopen the book. | Modifica interrotta dopo un errore di archiviazione. Copia il testo non salvato e riapri il libro. |
| `StaleProjection` | The edit no longer matches the book and was not applied. | La modifica non corrisponde più al libro e non è stata applicata. |
| `InvalidLocation` | The edit refers to a position or chapter that does not exist and was not applied. | La modifica si riferisce a una posizione o a un capitolo inesistente e non è stata applicata. |
| `UnsupportedText` | The text contains characters or Markdown that Stesura cannot keep unchanged. Nothing was changed. | Il testo contiene caratteri o Markdown che Stesura non può conservare invariati. Non è stato modificato nulla. |
| `InvalidTitle` | Enter a nonempty title without control characters. *(extends existing "Enter a nonempty book title")* | Inserisci un titolo non vuoto e senza caratteri di controllo. |
| `MultiChapterUnsupported` | The current editor only supports one chapter. The book was not changed. *(extends existing)* | L'editor attuale supporta un solo capitolo. Il libro non è stato modificato. |
| `InvalidStructuralEdit` | This chapter change is not possible. Nothing was changed. | Questa modifica ai capitoli non è possibile. Non è stato modificato nulla. |
| `InvalidBook` | This book's files are not in a format Stesura supports. The original files were not changed. *(rewords existing "Unsupported book schema or structure; original files untouched")* | I file di questo libro non sono in un formato supportato da Stesura. I file originali non sono stati modificati. |
| `CorruptJournal` | The recovery record of this book cannot be read. It has been kept unchanged. | Il registro di recupero di questo libro non è leggibile. È stato conservato senza modifiche. |
| `Serialization` | The book data could not be prepared for saving. Nothing was changed. | Impossibile preparare i dati del libro per il salvataggio. Non è stato modificato nulla. |

Call-site composition in `ui.rs`. Each existing prefix and protective action stays (FR-18):

| Site (98056ac line) | Before | After |
|---------------------|--------|-------|
| `refresh_library` list error (82) | `error.to_string()` | `tr(message(&e))` |
| `create_book` (93, 96) | `error.to_string()` | `tr(message(&e))`; `enter_book` returns `stesura_core::Result<()>` |
| `open_book` pending check and load (115, 121) | `error.to_string()` | `tr(message(&e))` |
| `recover_selected` (163-171) | `"{prefix}: {error}"` | `"{prefix}: {tr(message(&e))}"`; the record is retained by the core |
| `flush` save (238-240) | `"Not saved: {error}"` | `"Not saved: {tr(message(&e))}"`; Retry stays visible and `flush` still returns `false`, so close is blocked |
| `run` library open (495-498) | `"Cannot open library: {error}"` | `"Cannot open library: {tr(message(&e))}"` |
| `refresh_library` `has_pending_save` (62-68) | the wildcard arm hides the error | unchanged in M1 (OQ-17). The match is over `Result<bool>`, not over `Error`, so FR-16 does not apply |

`tr` keeps its signature; call sites pass `m.english, m.italian`. A local `fn tr_message(m: Message) -> &'static str` in `ui.rs` is allowed only if it replaces at least 3 identical expansions.

#### 5.1.4 Build and CI command contract

| Where | Command (exact) | Scope reason |
|-------|-----------------|--------------|
| `application.yml` "Core tests (counted)" (`shell: bash`, so `pipefail` is on) | `cargo test --locked -p stesura-core 2>&1 \| tee core-tests.log`, then `passed=$(awk '/^test result:/ {s+=$4} END {print s+0}' core-tests.log)`; `echo "stesura-core tests passed: $passed"`; `test "$passed" -ge 67` | One package on purpose: FR-02 count and NFR-01 floor |
| `application.yml` "Core for Android" | `rustup target add aarch64-linux-android` then `cargo build --locked -p stesura-core --target aarch64-linux-android` | One package: the app is not portable. An rlib needs no NDK linker. The target is not added to `rust-toolchain.toml` (offline container) |
| `application.yml` "Workspace tests" | `cargo test --locked --workspace` | All members |
| `application.yml` "Application smoke" | `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` | One binary |
| `application.yml` "Strict Clippy" | `cargo clippy --locked --workspace --all-targets -- -D warnings` | All members |
| `application.yml` "Formatting" | `cargo fmt --all -- --check` | All members (the spike is excluded from the workspace) |
| `application.yml` path filters (push and pull_request) | add `'crates/**'` | FR-04 |
| `container.yml` path filters (push and pull_request) | add `'crates/**/Cargo.toml'` | FR-06: the seed depends on member manifests |
| `container/smoke-test.sh` image level | `pkg-config --atleast-version=4.22 gtk4`; `pkg-config --atleast-version=1.9 libadwaita-1` (each `cc_bad` on failure) | NFR-07 |
| `container/smoke-test.sh` `--project` | `cargo metadata --locked --offline --format-version 1 --no-deps` checked to list exactly `stesura` and `stesura-core`; `cargo test --locked -p stesura-core` | Detects the workspace (FR-06) |
| `container/smoke-test.sh` `--full` | `cargo test --locked --workspace`; smoke with `-p stesura`; `cargo clippy --locked --workspace --all-targets -- -D warnings`; `cargo fmt --all -- --check` | Mirrors application.yml |
| Flatpak manifest | `cargo build --frozen` (unchanged) | `default-members` builds both; `test_flatpak.py` asserts the literal |
| Local docs (README, CONTAINER.md, AGENTS.md §5) | same strings as above; no `--no-default-features` | FR-05, FR-08, FR-21 |

### 5.2 Data model changes

On-disk data: **no change** (FR-11, NFR-06).

```
File: books/<uuid>/book.toml          schema_version = 1   (unchanged)
File: books/<uuid>/manuscript/*.md    plain-prose Markdown (unchanged)
File: books/<uuid>/.pending-save.toml journal version = 1 (unchanged)
File: books/<uuid>/.write-lock        advisory lock         (unchanged)

Migration: none
Backfill:  no
Downtime:  none
```

Build manifests and public Rust API. Breaking for in-repository consumers only: the binary, the smoke and the tests. Nothing is published (`publish = false`).

```
Cargo.toml (root)
+ [workspace] members = ["crates/stesura-core"]
+ [workspace] default-members = [".", "crates/stesura-core"]
+ [workspace] exclude = ["spikes/native-pagination"]
+ [workspace.package] edition = "2021", license = "GPL-3.0-only", publish = false
+ [workspace.dependencies] serde, toml, uuid, tempfile (current versions)
+ [dependencies] stesura-core = { path = "crates/stesura-core" }
~ gtk = { package = "gtk4", version = "0.11", features = ["v4_22"] }      (was 0.9, v4_8, optional)
~ adw = { package = "libadwaita", version = "0.9", features = ["v1_9"] }  (was 0.7, optional)
- [features] default = ["gui"], gui = [...]                                (removed — breaking for --no-default-features users)
- lib target "stesura" (src/lib.rs moves)                                  (removed — breaking: stesura:: paths)

crates/stesura-core/Cargo.toml (new)
+ name = "stesura-core"; deps serde (derive), toml, uuid (v4, serde), tempfile

Public Rust API
~ every io::Result<T> in the core -> stesura_core::Result<T>               (breaking)
~ EditingSession<'a> -> EditingSession; open(&'a Library, ..) -> open(Library, ..) (breaking)
+ Library: Clone
+ stesura_core::{Error, Result}
- storage::StructuralHistory                                               (removed — breaking, no consumer)
- manuscript::TextHistory                                                  (removed — breaking, no consumer)
~ storage/structural_history.rs -> storage/structural_command.rs           (private module rename)

CI / image
~ application.yml runs-on: ubuntu-24.04 -> ubuntu-26.04
~ Containerfile FROM ubuntu:24.04 -> ubuntu:26.04                          (recorded deviation from container/common/RULES.md §4)
~ smoke-test.sh GTK floor 4.8 -> 4.22; + libadwaita floor 1.9
```

### 5.3 Events / Messages (if applicable)

Not applicable. No events, channels or GTK signals are added or changed. `projected_action` keeps the same four `TextBuffer` signal connections; only its error type changes.

---

## 6. Edge Cases, Spec Impact & Help Impact

<!-- OWNER: sp-architect for all three subsections (§6.1, §6.2, §6.3).
     sp-qa MUST cover §6.1 with tests in §7.1/§7.2 but MUST NOT modify §6.2 or §6.3.
     §6.2 is conditional — see spec-impact-trigger.md for inclusion rules.
     §6.3 is conditional — see help-impact-trigger.md for inclusion rules. -->

### 6.1 Edge Cases

The canon defines no state IDs. UI states are named by the existing widget and the canon component they will become (bible §6.2 corner status, §6.8 feedback). <!-- CANON GAP: save and I/O errors stay in GtkLabel status text plus the Retry GtkButton in M1 instead of the §6.8 AdwBanner with "Show details"; already tracked as OQ-15 / parent FR-12. -->

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-01 | **Empty state.** Empty library (no `books/*` entries) after the split | `list()` returns `Ok(vec![])`; library status shows the existing "Create your first book." pair; no error variant involved. |
| EC-02 | **Empty state.** New book with one empty chapter opened in an `EditingSession`; `undo()`/`redo()` with no history | Both return `Ok(false)`; `can_undo()`/`can_redo()` are `false`; nothing is written; the session is not invalidated. |
| EC-03 | **Empty state.** Empty projected group committed, or a group whose net result equals the baseline | `commit_projected_group` returns `Ok(None)` or the caret, adds no history and keeps the redo tail (existing contract, now under `Result`). |
| EC-04 | **Error state.** `book.toml` is invalid TOML and contains a unique marker string | `list()`/`load()` return `Error::InvalidBook` with no payload; the library status shows only the `InvalidBook` pair; the marker appears neither in the label nor in `format!("{error}")`; the file is untouched (FR-17). |
| EC-05 | **Error state.** `.pending-save.toml` is invalid TOML, an unknown version, or a directory | `has_pending_save` (directory case) or `recover_pending` (content cases) returns `Error::CorruptJournal`; the record stays on disk; the message says it was kept. `load()` still refuses with `RecoveryRequired` when the file is regular. |
| EC-06 | **Error state.** OS failure: library root not writable, disk full on temp-file write, `EACCES` on chapter read | `Error::Io(source)` with `source().is_some()` and the original `ErrorKind` readable for diagnostics; the UI shows only the `Io` pair with its operation prefix; save keeps Retry and blocks close (FR-18). |
| EC-07 | **Error state.** Save after an external change to the chapter file (Retry path) | `Error::Conflict`; the "copy your unsaved text" wording is kept; the buffer keeps the prose; the external file is byte-identical; a repeated Retry returns `Conflict` again rather than overwriting. |
| EC-08 | **Error state.** Recovery meets a destination holding neither recorded old nor new text | `recover_pending` returns `Error::Conflict`; the journal and external text remain; the UI shows "Recovery stopped. The recovery record is retained: " plus the `Conflict` pair; the confirmation flow is unchanged. |
| EC-09 | **Error state.** Storage failure mid-session (injected on `execute`, `undo` or a text persist) | The call returns the underlying variant (`Io` or `Conflict`); every later mutating call returns `Error::ReopenRequired`; `can_undo`/`can_redo` become `false`; the cursor does not move. |
| EC-10 | **Error state.** Validation failure before any write (stale projection, offset beyond the end, reversed selection, CR or NUL in replacement) | `StaleProjection` / `InvalidLocation` / `UnsupportedText`; no file is touched; the session is **not** invalidated; history and the redo tail are unchanged. |
| EC-11 | **Error state.** Failed inverse during Undo of a structural command (for example the restored chapter path was occupied externally) | Undo returns `Conflict`; the session requires reopening; the cursor and in-memory prose are unchanged; no partial manifest is published (ported from `StructuralHistory` tests, FR-13). |
| EC-12 | **Error state.** `StructuralCommand` prepared for book A executed in a session on book B | Rejected with `Conflict` from the command's own manifest-baseline check before any write; no history entry; book B unchanged. As in the existing `execute` contract, the session is then invalidated (`requires_reopen()`), because command errors are not split into pre-write and post-write (ported). |
| EC-13 | **Error state.** Delete of the last remaining chapter | `ChapterDeletion::prepare` returns `InvalidStructuralEdit`; nothing is staged. |
| EC-14 | **Error state.** Multi-chapter book opened in the single-chapter editor | `OpenedBook::prose` returns `MultiChapterUnsupported`; the library status shows its pair; the book is not entered. |
| EC-15 | **Error state.** Book title entered as whitespace or with a control character | `create` returns `InvalidTitle`; nothing is created; the entry keeps its text. |
| EC-16 | **Error state (build).** A GTK or GIO dependency is added to `crates/stesura-core` by mistake | The Android step fails (no GTK for that target) and the NFR-03 `cargo tree -p stesura-core` check lists the package; both are CI failures. |
| EC-17 | **Error state (build).** Core change in a file the old path filters did not list (`crates/stesura-core/src/x.rs`) | `crates/**` triggers application.yml; the counted step runs. A core test lost silently (for example a module dropped from `lib.rs`) makes the passed count fall below 67 and the step fails. |
| EC-18 | **Error state (build).** Runner or image has GTK below 4.22 or Libadwaita below 1.9 | `gtk4-sys`/`libadwaita-sys` build scripts fail with a version requirement; `container/smoke-test.sh` reports `cc_bad` on the floor; neither builds against the old library. |
| EC-19 | **Error state (build).** A package name, or `container/common`'s `base-ubuntu.sh`, is missing or behaves differently on Ubuntu 26.04 | The container workflow fails at image build; no fix inside `container/common`. The fallback base is an owner decision (OQ-10); the PR stays draft. |
| EC-20 | **Error state (build).** `cargo-seed.sh` runs without the member manifest | Prevented: the Containerfile copies `crates/stesura-core/Cargo.toml` and creates its stub `src/lib.rs`; `.dockerignore` re-includes that one file; a member-manifest-only change triggers `container.yml`. |
| EC-21 | **Error state (build).** `spikes/native-pagination` resolved from inside the root workspace | `exclude` keeps it out; its own `cargo metadata` resolves its own workspace; `cargo fmt --all` at the root does not touch it. |
| EC-22 | **Error state (compile).** A new `Error` variant is added without a message | `error_text::message` stops compiling (no wildcard arm, enum not `#[non_exhaustive]`). |
| EC-23 | **Concurrency.** The UI's `Library` and a session's cloned `Library` mutate the same book | Each mutation takes the per-book `.write-lock` and re-verifies against its own `OpenedBook`; the second writer gets `Error::Conflict` and writes nothing. A clone carries no cached disk state, so clones never disagree silently. |
| EC-24 | **Concurrency.** Two Stesura processes (for example the app and the smoke) on one library | The advisory `File::lock` serialises them; the loser's verify step sees the winner's change as `Conflict`. External editors are not locked (existing, documented limit). |
| EC-25 | **Concurrency.** A pending intent appears between `list()` and `open_book` (another process crashed mid-save) | `has_pending_save` is checked first and routes to the recovery prompt; if the intent appears after that check, `load()` returns `RecoveryRequired` and the status shows its pair. |
| EC-26 | **Concurrency.** A session is dropped while the UI keeps its own `Library` | No lock outlives an operation, so dropping the session releases nothing extra; the next UI save proceeds or conflicts on disk state alone. |
| EC-27 | **Compatibility.** Books and a hand-written v1 journal created by 98056ac code | They load and recover byte-identically; `SCHEMA_VERSION` and `JOURNAL_VERSION` remain 1; the recovery smoke's hand-written intent still replays. |
| EC-28 | **Portability.** `File::lock` on `aarch64-linux-android` | Compiles (std API); runtime behaviour is unverified and not claimed (OQ-08). |
| EC-29 | **Identity.** The binary is built after the lib target moves out of the root package | `target/debug/stesura`, `APP_ID`, the smoke output lines and their order, and the `stesura-development/library` path are unchanged; `tests/test_packaging.py` passes. |

---

## 7. Test Strategy

<!-- Section 7.3 is initially written by sp-pm.
     Sections 7.1 and 7.2 are written by sp-qa.
     sp-qa enriches 7.3 but does not remove existing tests. -->

### 7.1 Unit tests

<!-- OWNER: sp-qa. Which units need new tests? What behaviour must be covered? -->

Conventions: tests use `tempfile` roots and synthetic Unicode prose only. Core variants are asserted with `matches!`, never by message text. "Unchanged" means the bytes of every file under the book directory are compared before and after. Each new test is written first and observed failing where the toolchain can run it. Application-side tests compile the root package, so they need GTK 4.22 and run only in CI (OQ-11).

**Ported history coverage (FR-13; add green before the 6 tests are deleted, §4.4 step 3).** All are `editing_session::tests` over a book with at least two chapters holding `È 🌱` and `漢字`.

- [ ] `EditingSession::{execute,undo,redo}` — ports `mixed_commands_undo_and_redo_in_order`: run Split, Merge, rename, reorder and Delete; undo all five, then `undo()` is `Ok(false)`; manifest, chapter IDs and prose equal the start state; redo all five, then `redo()` is `Ok(false)`; a freshly loaded book equals the final manifest. Between the first and second Undo, save later prose to the restored chapter through a clone and assert that the session reports `Conflict` and requires reopening (later external prose is not overwritten). In a second run without the external save, the full round trip succeeds.
- [ ] `EditingSession` text edit after a structural command — after a Split and an Undo, edit a chapter through `replace` (the structural Redo is discarded), then Split again and undo everything: each Undo reverts exactly the latest action in reverse order and the end state equals the start (FR-12, single history).
- [ ] `EditingSession::replace` across a chapter boundary — ports `text_history_undo_redo_cross_chapter_preserves_ids_and_unicode`: replace from chapter 1 offset 2 to chapter 2 offset 3; Undo restores the initial projection; Redo restores the edited one; all three chapter IDs are unchanged and the reloaded files match.
- [ ] `EditingSession` invalid and no-op edits — ports `text_history_invalid_noop_and_new_edit_after_undo`: replacement `"\0"` is `UnsupportedText` with `requires_reopen() == false`; an empty replacement at a caret adds no history; after `A`, Undo, `B`, `redo()` is `Ok(false)` and exactly one Undo remains.
- [ ] `EditingSession::undo` failed inverse — ports `failed_inverse_leaves_cursor_and_prose_unchanged` (EC-11): Split, change the suffix chapter externally, `undo()` is `Conflict`; files unchanged by the call; `book()` manifest and in-memory prose unchanged; `requires_reopen()` true; `undo()`, `redo()` and `replace` return `ReopenRequired`.
- [ ] `EditingSession::execute` foreign command — ports the first half of `history_rejects_other_books_and_out_of_band_structure` (EC-12): a rename prepared for book A executed on a session for book B is `Conflict`; `can_undo()` false; both books unchanged; `requires_reopen()` true.
- [ ] `EditingSession` out-of-band structure change — ports the second half: after one successful rename, change a title through a clone; both a new `execute` and (in a separate session) `undo` return `Conflict`; the external title stays.
- [ ] `EditingSession::execute` and `undo` of Delete — delete a middle chapter with a title and Unicode prose; Undo restores the same UUID, title, position and prose; Redo removes it again; tampering with the retained archive before Undo yields `Conflict` and overwrites nothing.

**Typed errors (FR-15, §5.1.1).**

- [ ] `stesura_core::Error` — `From<io::Error>` yields `Io`; `source()` is `Some` with the same `ErrorKind` for `Io` and `None` for each of the other 12 variants; `Display` of every non-`Io` variant is non-empty and contains no path. A compile-time assertion checks `Error: Send + Sync + 'static`.
- [ ] `Library::open` — root path that is a regular file returns `Io`; a `books` symlink returns `InvalidBook`.
- [ ] `Library::list` — empty library returns `Ok(vec![])` (EC-01); a `book.toml` of broken TOML containing `SEGRETO-7f3a` returns `InvalidBook`, `format!("{e}")` and `format!("{e:?}")` do not contain the marker, and the file is unchanged (EC-04; regression for the `invalid(impl Display)` text leak).
- [ ] `Library::load` — same marker fixture returns `InvalidBook`; schema version 2, mismatched book ID, duplicate chapter ID and symlinked chapter each return `InvalidBook`; a chapter with unsupported Markdown returns `UnsupportedText`; a regular pending intent returns `RecoveryRequired` (EC-05).
- [ ] `Library::create` — `""`, `"   "` and `"a\u{7}b"` return `InvalidTitle` and `books/` stays empty (EC-15).
- [ ] `Library::set_chapter_title` / `move_chapter` / `append_chapter` — control character in a title is `InvalidTitle`; unknown chapter ID or destination equal to the chapter count is `InvalidLocation`; book unchanged.
- [ ] `Library::save` and `OpenedBook::prose` — two-chapter book returns `MultiChapterUnsupported` and writes nothing (EC-14); CR or NUL in prose returns `UnsupportedText`.
- [ ] `Library::save` — externally changed chapter returns `Conflict` twice in a row with the external bytes intact (EC-07; update the `ErrorKind` assertion in `detected_external_change_is_not_overwritten`).
- [ ] `Library::save` — externally deleted chapter file returns `Io` with kind `NotFound` and does not recreate the file (EC-06; see OQ-20).
- [ ] `Library::has_pending_save` / `recover_pending` — intent path that is a directory is `CorruptJournal`; broken TOML with a marker and unknown version are `CorruptJournal`, marker absent from `Display`/`Debug`, record byte-identical (EC-05; extends `malformed_or_unknown_journal_is_preserved_without_writes`). A non-regular `.write-lock` is `CorruptJournal`.
- [ ] `Library::recover_pending` — destination holding neither old nor new text returns `Conflict`; journal and external text unchanged (EC-08).
- [ ] `Manuscript` / `Projection` — offset one past the end and reversed selection are `InvalidLocation`; CR and NUL replacements are `UnsupportedText`; no chapter mutates (EC-10).
- [ ] `ChapterDeletion::prepare` — last remaining chapter returns `InvalidStructuralEdit` (EC-13); `ChapterMerge::prepare` on non-adjacent chapters returns `InvalidStructuralEdit`; an unknown chapter ID returns `InvalidLocation`.
- [ ] `markdown::{encode,decode}` — unsupported input returns `UnsupportedText`.
- [ ] `EditingSession::replace_projected` / `begin_projected_group` / `commit_projected_group` — a stale projection, committing a group invalidated by a rejected edit, and committing a group for another book each return `StaleProjection` (the rejected edit itself returns `InvalidLocation` or `UnsupportedText`); all write nothing, keep the redo tail and leave the session active (EC-10).
- [ ] `EditingSession` empty history and empty group — new book: `undo()`/`redo()` are `Ok(false)`, `can_undo`/`can_redo` false, directory unchanged (EC-02); empty and net-no-op groups keep the redo tail (EC-03).
- [ ] `EditingSession` storage failure — for a text persist, `execute`, `undo` and `redo` in turn, change a chapter externally first: the call returns `Conflict` (or `Io` when the chapter file is deleted), later mutating calls including `begin_projected_group` return `ReopenRequired`, `can_undo`/`can_redo` are false (EC-09).

**Application package.**

- [ ] `ui::error_text::message` — for a list of all 13 variants, `english` and `italian` equal the §5.1.3 table, are non-empty and differ from each other; the 13 English strings are pairwise distinct (FR-16, NFR-05). `Conflict` contains "copy your unsaved text" / "copia il testo non salvato" (FR-18).
- [ ] `ui::error_text::message` — `Io(io::Error::other("SEGRETO-7f3a /home/x/book.toml"))` yields a message containing neither the marker nor the path (FR-17).
- [ ] `ui::error_text::message` — exhaustiveness (EC-22): review check that the `match` has no `_` or binding catch-all arm and the enum lacks `#[non_exhaustive]`; once, on a scratch copy, add a variant and observe the compile error.
- [ ] `tests/test_flatpak.py` — `runtime-version` equals `"50"`; the existing permission, offline and `cargo build --frozen` assertions are unchanged (FR-10).

### 7.2 Integration tests

<!-- OWNER: sp-qa. -->

**Public core API across a real filesystem.**

- [ ] `Library` clones and a session — success (FR-14, EC-26): a function opens a `Library`, returns `EditingSession` and drops its handle; the session edits, undoes and redoes. Keep a clone, drop the session, then save through the clone successfully. Error (EC-23): the clone changes the book while the session is live; the session's next mutation is `Conflict` and the clone's bytes stay.
- [ ] Two independent `Library::open` values on one root (EC-24) — both load; the first saves; the second save is `Conflict` and writes nothing.
- [ ] Pending intent appearing after the check (EC-25) — `has_pending_save` is false, then write a valid intent, then `load` is `RecoveryRequired`; `recover_pending` succeeds and `load` returns the recovered prose.
- [ ] v1 compatibility (FR-11, EC-27) — a fixture book (`book.toml` v1, Unicode chapters) and a hand-written journal v1 as literal strings in the test, not produced by the candidate serialiser: load leaves all bytes identical; recovery yields the recorded new text; `SCHEMA_VERSION` and `JOURNAL_VERSION` stay 1. Error case: the same journal with a changed destination is `Conflict` and is retained.
- [ ] Existing journal interruption tests (13 in `storage/journal`, 9 in `journal/deletion`, 6 in `journal/merge_change`) — pass with their assertions no weaker: any `is_err()` or `ErrorKind` check that is touched asserts the variant.

**Application surfaces (`--smoke`, added assertions only; printed lines and order unchanged).**

- [ ] `AppState::flush` — change the open chapter externally, edit the buffer, call `flush()`: it returns `false`, `editor_status` equals `tr("Not saved", …) + ": " + tr(Conflict pair)`, Retry is visible, the buffer and the external file are unchanged; a second Retry gives the same result. Restore the fixture afterwards (EC-07, FR-18).
- [ ] `recovery_smoke` conflicting confirmation — `recovery_status` equals the retained-record prefix plus the `Conflict` pair; the journal and external text stay (EC-08).
- [ ] `open_book` / `refresh_library` — a book with broken `book.toml` containing the marker shows exactly the `InvalidBook` pair in the library status, without the marker; a broken journal shows the `CorruptJournal` pair on recovery; a two-chapter book shows the `MultiChapterUnsupported` pair and is not entered; a whitespace title shows the `InvalidTitle` pair and keeps the entry text (EC-04, EC-05, EC-14, EC-15). A deleted chapter file shows the `Io` pair (EC-06). Empty library shows "Create your first book." (EC-01).
- [ ] `projected_group_smoke` — runs with the owned-handle constructors and `ActionError` signatures; its existing stale and invalid-input assertions still hold (EC-03, EC-10).
- [ ] Source search over `src/` — no `to_string()`, `{error}` or `{e}` of a core error reaches a widget; the only remaining `Display` uses are on stderr (FR-17).

**Build, CI and container contract (§5.1.4). Evidence is the workflow run on the candidate SHA unless a local command is named.**

- [ ] `cargo metadata --locked --no-deps` (local) — lists exactly `stesura` and `stesura-core`; the spike manifest resolves its own workspace and root `cargo fmt --all` does not touch it. Error: without `exclude`, the spike command fails (FR-07, EC-21).
- [ ] `cargo tree --locked -p stesura-core -e normal,build,dev` (local) — no gtk, gdk, gio, glib, adw or pango package; direct runtime dependencies are the four of NFR-03 (EC-16, OQ-21).
- [ ] Counted core step — success: log prints `stesura-core tests passed: N` with N >= 67, and every `test result:` line shows `0 ignored`. Error: run the same shell snippet locally with a floor above the real count and with a failing test; both exit non-zero (EC-17, FR-02).
- [ ] Android step — `cargo build --locked -p stesura-core --target aarch64-linux-android` succeeds. Error: on a scratch change, a GTK dependency in the core makes it fail (EC-16, EC-28; compilation only).
- [ ] Workspace gates — `cargo test`, `clippy -D warnings` and `fmt --check` with the §5.1.4 strings pass with no GTK deprecation warning. Error: a scratch lint violation in the core fails Clippy from the root. A bare `cargo test --locked` also runs the core tests (`default-members`).
- [ ] Path filters — a push touching only `crates/**` starts `application.yml`; one touching only a member `Cargo.toml` starts `container.yml` (EC-17, EC-20). Both `push` and `pull_request` lists are inspected.
- [ ] Container image — build and smoke (`--project`, `--full`) pass with the seeded member manifest; removing the member seed on a scratch change breaks the build (EC-20). A package or `base-ubuntu.sh` failure is reported, not patched in `container/common` (EC-19).
- [ ] Version floor — success: CI prints GTK >= 4.22 and Libadwaita >= 1.9. Error (local, GTK 4.14.5): `pkg-config --atleast-version=4.22 gtk4` exits non-zero and `cargo build --locked -p stesura` fails in a `-sys` build script (EC-18). Note: `cargo test -p stesura-core` still passes on that machine.
- [ ] Identity — smoke exits 0 with the five lines in order; `python3 tests/test_packaging.py` passes; `target/debug/stesura`, `APP_ID` and the `stesura-development/library` path are unchanged; the Flatpak workflow succeeds offline (EC-29, FR-09, FR-10).

### 7.3 Acceptance tests

<!-- OWNER: sp-pm (initial draft), sp-qa (enrichment).
     Map each FR to at least one acceptance test.
     "Existing tests affected" lists tests that must break or be updated
     because the FR changes existing behaviour. Leave blank for net-new behaviour.

     UI-visible FRs: every FR that produces, modifies, or controls a user-visible
     surface (component, screen, state, motion, layout, copy that appears on
     screen) MUST have at least one acceptance test row whose Then clause asserts
     compliance with ${docs-root}/canon/ui-design-bible.md — e.g. "Then the empty
     state renders the EmptyState component in its `idle` variant per canon
     §components.EmptyState". Use canon vocabulary (component names, state IDs,
     token IDs) rather than generic prose. sp-qa enforces this in its
     UI-compliance coverage step. If the canon file is absent, sp-qa surfaces
     the canon-absent notice instead and tests fall back to feature-intrinsic
     assertions. -->

| FR | Given | When | Then | Existing tests affected |
|----|-------|------|------|------------------------|
| FR-01 | The candidate commit | `cargo tree -p stesura-core` runs | The core crate contains domain, storage and session code and the tree lists no gtk, gdk, gio, glib, adw or pango package | Core unit tests move with their modules |
| FR-01 | A runner or shell without GTK development libraries | `cargo test --locked -p stesura-core` runs | The core builds and its tests pass |  |
| FR-02 | The application workflow on the candidate commit | The core test step finishes | Its log shows a count of at least 67 passed and 0 failed | `application.yml` test steps |
| FR-02 | A deliberately failing core test on a scratch change | The core test step runs | The step and the workflow fail |  |
| FR-03 | The application workflow with the Android target installed | The Android step runs `stesura-core` for `aarch64-linux-android` | The step succeeds |  |
| FR-03 | A scratch change adding Android-incompatible code to the core | The Android step runs | The workflow fails |  |
| FR-04 | A change touching only a file under `crates/stesura-core/` | It is pushed to the pull request | The application workflow runs for that SHA | `application.yml` path filters |
| FR-04 | Both the `push` and `pull_request` path lists | They are inspected | Each includes `crates/**` |  |
| FR-05 | CI, container scripts and committed command documentation | Every `cargo test`, `clippy` and `fmt` command is listed | Each covers all members or names one package for a stated reason | `application.yml`, `container/smoke-test.sh` |
| FR-05 | A scratch change adding a lint violation in the core | The workspace Clippy gate runs from the repository root | It exits non-zero |  |
| FR-06 | The candidate commit | The container workflow builds the image and runs its smoke checks | The workflow succeeds and the checkout is detected | `container.yml`, `container/smoke-test.sh`, `.dockerignore` |
| FR-06 | A change touching only a member `Cargo.toml` | It is pushed to the pull request | The container workflow runs rather than being filtered out | `container.yml` path filters |
| FR-07 | The workspace at the repository root | `cargo metadata` runs on the spike manifest | It resolves as its own workspace without error |  |
| FR-07 | The repository root workspace | Its members are listed | The spike is not among them |  |
| FR-08 | The candidate commit | Manifests, sources, CI, container scripts and committed docs are searched for `gui` feature and `--no-default-features` uses | No use applying to the application remains; `cargo run -- --smoke` still launches the GUI | CI and `smoke-test.sh` no-default-features steps |
| FR-09 | The built application | `cargo run --locked -p stesura -- --smoke` runs under xvfb and dbus | It exits 0 and prints "Recovery UI smoke", "Projected signal smoke", "Projected selection smoke", "Projected group smoke", "Application smoke" in that order, with the library, manuscript and recovery surfaces still composed per `docs/canon/ui-design-bible.md` §1 (Libadwaita and GTK widgets only, no new custom chrome) | `ui/projected_group_smoke.rs` (types only) |
| FR-09 | An existing development library | The candidate application starts | The same books are listed from the same data path; package name, `target/debug/stesura` and application ID are unchanged, and `tests/test_packaging.py` passes |  |
| FR-10 | The candidate commit | The Flatpak workflow runs | Offline `cargo build --frozen` and the sandbox smoke succeed | `tests/test_flatpak.py` (adds runtime 50 assertion) |
| FR-10 | The Flatpak manifest | `python3 tests/test_flatpak.py` runs | Permissions, offline flag, vendored sources and runtime 50 all pass; a manifest with an added permission fails | `tests/test_flatpak.py` |
| FR-11 | A synthetic v1 book written by the pre-change code, with Unicode prose | The candidate core loads it | Manifest and chapter bytes are unchanged and prose matches |  |
| FR-11 | A hand-written v1 pending intent | Recovery runs | It replays as before; a conflicting external change leaves the intent and external text in place | Recovery smoke and journal tests |
| FR-12 | The candidate commit | The sources are searched for `TextHistory` and `StructuralHistory` | No definition, re-export or use remains and `StructuralCommand` still exists | 6 tests in `manuscript.rs` and `storage/structural_history.rs` are removed or ported |
| FR-12 | A session with one text edit and one structural change | Undo is invoked twice | Both are reverted in reverse order from the single session history |  |
| FR-13 | A book with several chapters containing Unicode text | Metadata, delete, split and merge are applied, undone and redone through the session | Each step restores titles, order, chapter IDs and prose exactly | Ported from removed history tests |
| FR-13 | A foreign-book command, an out-of-band structure change, a failed inverse, or an invalid or no-op edit | Each is exercised | It is rejected or adds no history, stored text is unchanged, and a failed inverse requires reopening |  |
| FR-14 | A function that creates a `Library` and opens a session | It returns the session and drops its own handle | The code compiles and the returned session can edit, Undo and Redo | Session tests and `projected_group_smoke.rs` constructors |
| FR-14 | A session owning its handle and a separate clone of the library changes the book externally | The session next mutates | It reports a conflict and overwrites nothing |  |
| FR-15 | Fixtures for conflict, pending recovery, unsupported Markdown, invalid title, multi-chapter save, corrupt journal, invalid book and OS I/O failure | Each core operation is executed | Each returns its expected variant, and I/O failures keep the underlying source | Assertions on `io::ErrorKind` or message text (for example `storage.rs`) |
| FR-15 | A failed session write that may have been partly published | A further edit is attempted | It returns the typed reopen-required error |  |
| FR-16 | Each core error variant | The application mapping is called in English and in Italian | Both return a non-empty, distinct-language message, shown in the existing status labels per `docs/canon/ui-design-bible.md` §1 and §2 (system chrome typeface, no literal colours, no custom widget) | `ui.rs`, `ui/projected_action.rs` |
| FR-16 | A new error variant added without a message | The application is compiled | Compilation fails |  |
| FR-17 | A book whose `book.toml` is invalid and contains a unique marker string | The author opens it or the library lists | The shown message is the translated one, contains neither the marker nor parser or OS text, and is plain text in the existing status label per `docs/canon/ui-design-bible.md` §1 and §8 |  |
| FR-17 | An I/O failure on list, create, save or recovery | The error is shown in each language | No `io::Error` Display text or internal path detail appears, and the surface follows `docs/canon/ui-design-bible.md` §1 |  |
| FR-18 | An open book whose chapter file was changed externally | Autosave or Retry runs | The message advises copying unsaved text, the Retry button is shown and keyboard reachable per `docs/canon/ui-design-bible.md` §8, closing is blocked, the buffer keeps the prose and the external file is untouched |  |
| FR-18 | A pending intent that conflicts with disk | The author confirms recovery | The translated message states the record is retained, the record and external text remain, and the flow keeps the existing explicit confirmation without a new dialog per `docs/canon/ui-design-bible.md` §1 | Recovery smoke |
| FR-19 | The candidate build on native CI and in the development image | Gates and smoke run | They compile against GTK 4.22 and Libadwaita 1.9 or later with 0 deprecation warnings, and the chrome uses Libadwaita widgets and named colours per `docs/canon/ui-design-bible.md` §2 | `ui.rs` CSS provider call |
| FR-19 | A system providing GTK 4.14 or Libadwaita 1.5 | A build or the container smoke version check runs | It fails with a version requirement rather than building; the toolkit baseline of `docs/canon/ui-design-bible.md` §2 is therefore enforced | `container/smoke-test.sh` |
| FR-20 | `DEVELOPMENT.md` on the candidate commit | The OQ-12 entry is read | It states the floor, the CI and image base, the deviation from the common rules and the owner decision date |  |
| FR-20 | The candidate commit | `container/common` is diffed against `main` | The submodule pointer and contents are unchanged |  |
| FR-21 | The committed documents of the pull request | Each documented command is run or checked against CI | Commands and library versions match, and none refers to a removed feature | `README.md`, `CONTAINER.md`, `AGENTS.md` §5 |
| FR-21 | The pull request diff | It is inspected | It contains no `STATUS.yaml`, `CLAUDE.md`, planning document or `AGENTS.md` status block |  |
| FR-07 | A scratch copy with the `exclude` entry removed | `cargo metadata` runs on the spike manifest | It fails, proving the exclusion is what keeps the spike independent |  |
| FR-08 | The candidate commit | `cargo test --locked -p stesura --no-default-features` is attempted | Cargo exposes no `gui` feature, so the option changes nothing and no non-GUI stub is built; no documented command relies on it |  |
| FR-09 | A two-chapter book in the development library | The author selects it | The book is not entered and the translated single-chapter message appears in the existing status label per `docs/canon/ui-design-bible.md` §1; no new widget |  |
| FR-11 | A v1 journal with an unknown version or broken TOML | The candidate core attempts recovery | It returns `CorruptJournal`; the record and chapters are byte-identical | `malformed_or_unknown_journal_is_preserved_without_writes` |
| FR-12 | A session whose storage operation has failed | Undo or Redo is invoked | Both return `ReopenRequired`; no other history exists that could still revert the change |  |
| FR-13 | A chapter archive or restored path altered externally after Delete or Split | Undo is invoked in the session | `Conflict`; external content and manifest unchanged; the session requires reopening |  |
| FR-14 | A session and a clone of its library | The session is dropped and the clone saves | The save succeeds; no lock or borrow outlives the session |  |
| FR-18 | A chapter file deleted externally while the book is open | Autosave runs | The `Io` pair appears after "Not saved", Retry is shown and keyboard reachable per `docs/canon/ui-design-bible.md` §8, closing is blocked, the buffer keeps the prose and no file is recreated |  |
| FR-20 | A `DEVELOPMENT.md` entry that omits the deviation or the decision date | The pull request is reviewed | FR-20 is not accepted until the entry states floor, base image, deviation and date |  |

---

## 8. Open Questions

<!-- All agents may append to this section. No agent removes another's entries.
     Mark resolved items with [RESOLVED] and the resolution, do not delete them. -->

Vision alignment: no conflict with any non-goal; the milestone supports B1, D1 and D5. Owner decisions of 2026-12-20 (milestone scope, GNOME 50 floor, `ubuntu:26.04` deviation with `container/common` untouched, draft pull request without merge) are settled and are not open questions. Items marked for architect review are grounded in `docs/specs/sp-20261220-core-crate-split-assessment/consolidated-inputs.md`.

- [ ] **OQ-01** — [ASSUMED] The crate is `crates/stesura-core`; the application stays the root package `stesura` rather than moving to its own directory, so package name, binary path and contract tests are unaffected.
- [ ] **OQ-02** — [ASSUMED] The `gui` feature and non-GUI stub are removed (FR-08, Should), as they only served to build the core without GTK.
- [ ] **OQ-03** — [ASSUMED] "Core test count not lower" means at least 67 tests in `stesura-core`, the baseline at 98056ac. Application-side tests (for the message mapping) do not count toward it.
- [ ] **OQ-04** — [ASSUMED] Typed errors add no third-party dependency. The exact variant list is the architect's choice after enumerating every current failure site (assessment `core-review.md` I1, `ui-review.md` I3).
- [ ] **OQ-05** — [ASSUMED] "Owned or shared library handle" may be met by either; the assessment proposes a cloneable `Library` stored by value. Needs architect review.
- [ ] **OQ-06** — [ASSUMED] The error mapping lives in an application-side module and stays on inline `tr()` pairs; Gettext catalogs are M2.
- [ ] **OQ-07** — [ASSUMED] Existing messages keep their wording where one exists; where only raw error text was shown, new short English and Italian messages say what failed and, where possible, what to do. The owner reviews wording in the pull request.
- [ ] **OQ-08** — [ASSUMED] The Android check proves compilation only; runtime behaviour there, including `File::lock` in the journal, is unverified and not claimed.
- [ ] **OQ-09** — [ASSUMED] R-19 is met in M1 by keeping all file access inside the core storage boundary; a new file-access trait (PORT-02) and portal validation are not added now. Needs architect review.
- [ ] **OQ-10** — [ASSUMED] The floor is GTK 4.22 and Libadwaita 1.9 (GNOME 50), with Ubuntu 26.04 for native CI and the image. Package availability and `base-ubuntu.sh` behaviour on 26.04 are unverified until CI runs; if they fail, the alternative base is an owner decision. Needs architect review.
- [ ] **OQ-11** — [ASSUMED] The local machine (GTK 4.14.5, no podman or docker) cannot build the GUI or image after the floor change, so FR-06, FR-09, FR-10 and FR-19 are evidenced by CI on the candidate SHA.
- [ ] **OQ-12** — [ASSUMED] `docs/SPECIFICATION.md` ADR-08 (provisional GNOME 50) is not edited in M1; the ADR entry in `DEVELOPMENT.md` satisfies the parent's write-back rule.
- [ ] **OQ-13** — [ASSUMED] `CLAUDE.md` is updated locally to match the new commands but not committed, per the delivery decision.
- [ ] **OQ-14** — [ASSUMED] `clippy` and `fmt` gates may use `--all` or `--all-targets` alongside workspace coverage; the Android build, the counted core test step and `cargo run` name one package on purpose.
- [ ] **OQ-15** — [CANON GAP] The design bible §6.8 requires save and I/O errors in a persistent `AdwBanner` with "Show details". The current app uses status labels and a Retry button, which M1 keeps. The banner is parent FR-12. "Show details" must be designed there without exposing raw internal text (FR-17). Deviation logging follows parent OQ-18.
- [ ] **OQ-16** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Parent FR-01 also names layout logic; none exists in the application crate, and the spike layout core is promoted in M10.
- [ ] **OQ-17** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] `refresh_library` hides an error from the pending-save check as "no recovery" (`ui.rs`). M1 keeps that behaviour; revisit with M4 library resilience (parent FR-10).
- [ ] **OQ-18** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] A reopen path after session invalidation that keeps in-memory prose (parent R-12) belongs to M5 and M6.
- [ ] **OQ-19** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Splitting `ui.rs`, translation catalogs and keyboard smoke belong to M2; pinning GitHub Actions is also left to M2 or later.
- [ ] **OQ-20** — [QA] A chapter file deleted (not edited) externally yields `Io`, not `Conflict`, because the baseline read fails first; the `Io` message blames the disk and gives no "copy your unsaved text" advice. The same applies to a `book.toml` corrupted while the book is open (`InvalidBook`). This matches today's guidance (raw text, no advice), so it does not block FR-18; the owner may want the save-site wording to carry the advice for every variant.
- [ ] **OQ-21** — [QA] EC-16 and NFR-03 name a `cargo tree -p stesura-core` check as a CI failure, but the §5.1.4 command contract has no such step. Until the plan adds one, it is a manual acceptance check; the Android step is the only automated guard.
- [ ] **OQ-22** — [QA] NFR-01 requires 0 ignored, but the §5.1.4 counted step asserts only `passed >= 67`. §7.2 checks the ignored count from the log; the plan may add the assertion to the step.
- [ ] **OQ-23** — [QA] `Error::Serialization` cannot be provoked through the public API with the current types, so it is tested only for its message and `Display`; FR-15's per-variant operation fixture does not cover it. Not blocking.
- [ ] **OQ-24** — [CANON GAP] `docs/canon/spec/` does not exist, so there is no spec canon to check against and the spec has no §6.2 Spec Impact. The user-visible message changes (FR-16, FR-17) and the platform floor (FR-19) are therefore not recorded as canon deltas.
- [ ] **OQ-25** — [QA] Application-side tests and smoke assertions cannot run locally after the floor raise (OQ-11), so their red/green cycle is observable only in CI. Report them as authored, not executed, until a candidate run shows them.

---

## 9. Glossary

**Conditional** — omit this section if `parent_spec` is set and its §9 covers every domain term used in this spec.

<!-- If a parent_spec exists, inherit its glossary (spec §9).
     Only add terms here that are new to THIS spec or that refine
     a parent definition for this specific context.
     Do not redefine terms from the parent — reference them. -->


| Term | Definition |
|------|------------|
| | |
