> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-SPEC] M2 — Translatable, modular shell

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_spec: docs/specs/lp-20261217-stesura-1-0-spec.md
milestone: 2
```

**Date**: 2026-12-20
**Authors**: sp-pm · sp-architect · sp-qa
**Approved by**: pending
**Status**: archived
**Archived-date**: 2026-12-21
**Plan ref**: `docs/plans/sp-20261220-translatable-shell-plan.md`
**Revised**: 2026-12-21, sp-architect, against main 7866a5d (M3 PR #14 and #16, M4 PR #13 merged after the first version, written against f1b3729)

> **Revision note (2026-12-21).** Facts re-read from the code at main 7866a5d; owner decisions unchanged (gettext-rs, cargo-deny, OQ-01 to OQ-05, OQ-14, OQ-23, OQ-25, OQ-27).
> - String inventory: 33 `tr()` call sites (22 in `src/ui.rs`, 11 in `failure_smoke.rs`; the earlier 3 in `projected_action.rs` and `projected_group_smoke.rs` were false matches of `as_str(` and `write_str(`), 19 `Message` pairs in `error_text.rs` (one per variant), and the new `src/ui/library_text.rs` with 8 `Text { english, italian }` pairs, a second plural (kept-both count) and an `{id}` placeholder. Four composed strings, not three. `library_text.rs` joins the migration (4.1, 4.4 S3, 5.1.4, 5.2.3, EC-42, EC-43, 7.1).
> - `Error` has 19 variants (M4 added `ExternalChange`, `ProtectedContent`, `InvalidDocument`, `DuplicateIdentifier`, `InvalidEncoding`, `UnsupportedVersion`, `InvalidSidecar`; `Conflict` is gone). The registry's external-change error is `Error::ExternalChange` (5.1.3, EC-20, 7.1); `error_text` grows to 21 arms.
> - Storage layout: `storage.rs` (1,326 lines) plus submodules; the per-book lock is `journal/lock.rs` and the fault seam `journal/fault.rs` (5.1.3, OQ-17, OQ-23). `ui.rs` is 728 lines.
> - Test counts: core 402 passed, 0 ignored (was 92); application 11 (was 3). CI floor still 67; it rises to 402 (NFR-02, OQ-14, 5.1.7, 7.2).
> - The M4 rebase rule is moot: M2 builds on main (4.4).
> - S0 spike replaced by the owner-approved local gettext check; of the spike's gettext-rs questions only loading the app's `.mo` in the Flatpak sandbox, with an Italian locale, remains unverified and is proved by the feature branch's `flatpak.yml` run (the 0.9.0 offline vendor build is repeated in S2; `xgettext`, `msgfmt --xml` and `cargo-deny` are proved by their first CI step) (4.4, EC-40, OQ-06 resolved, OQ-10).
> - gettext-rs version decided: 0.9.0 with `gettext-system` and one documented `unsafe` `setlocale` call (4.4, 5.1.4, 5.2.2, OQ-30).
> - Local verification limits updated: GTK 4.22.4 host builds the GUI and runs the xvfb smoke; `msgfmt`, `xgettext`, `cargo-deny` and an it_IT locale are missing, so those gates are CI-only (1.1, 4.4).
> - M3 evidence added: the GNOME 50 Flatpak runs on `ubuntu-24.04`; Italian runtime data comes from the Locale extension, which says nothing about the app's own catalogs (OQ-05, OQ-10, EC-41).

---

## 1. Context & Problem

<!-- OWNER: sp-pm. No other agent modifies this section.
     Why does this work exist? What user or system problem does it solve?
     Be specific: who is affected, how often, what breaks or is missing.
     If parent_spec is set, ground this section in the parent's §1 and the
     relevant milestone's FRs — do not reinvent context. -->

The parent specification (`docs/specs/lp-20261217-stesura-1-0-spec.md`) plans Stesura to 1.0 and sets Milestone 2 (parent FR-03, FR-04, FR-05 and FR-30; phase 2 of its §6) after the core-crate split (M1, done), in parallel with M3 and M4. M3 and M4 have since merged into main; this spec builds on main 7866a5d. This SP-spec details M2 only. Its parent decisions are D-03 (foundations first: catalogs and feature registry before feature work) and the vision bet B2 (every optional feature is a module, off by default, switchable at runtime and omittable from a build; never per book) and promise P6 (switching a feature off never hides what the author wrote).

### 1.1 Current state (from the code assessment)

- **Strings** (main 7866a5d). 33 `tr(english, italian)` call sites: 22 in `src/ui.rs` and 11 in `failure_smoke.rs`; `projected_action.rs` and `projected_group_smoke.rs` have none (the `ActionError` `Display` texts in `projected_action.rs` are developer text reached only by the smoke, and the smoke's book titles are fixture data). `error_text.rs` holds 19 `Message { english, italian }` pairs, one per `Error` variant. `library_text.rs` (added by M4, 173 lines) holds 8 `Text { english, italian }` pairs built with `format!`: 4 for `DamageReason` (with the first eight characters of the book UUID) and 4 for `RecoveryOutcome` (`KeptBoth` has a singular arm for 1 and a plural arm), and it calls `super::italian()` itself. A string extractor sees none of these pairs. There are two plural cases (word count, kept-both file count), four composed strings ("Not saved: …", "Cannot open library: …", "Recovery stopped. The recovery record is retained: …" and "<title> · Recovery required"), one msgid used twice (book title placeholder and accessible label), and "Library" used both as a subtitle and as a mnemonic button label. The book language ("it-IT" or "en") is derived from `italian()`, which is data, not UI text.
- **Hand-written translations outside the UI.** `data/*.desktop` (`Comment[it]`, `Keywords[it]`), the AppStream metainfo (`xml:lang="it"`; the description paragraph has no Italian) and the usage string in `main.rs`.
- **Tests prove nothing about catalogs.** The smoke tests compare `tr()` with `tr()` (and the recovery smoke compares `recovery_text` with itself), so they stay green with a broken catalog; no locale, plural, keyboard, registry or audit test exists.
- **Shell.** `src/ui.rs` is 728 lines (`failure_smoke.rs` 386, `error_text.rs` 233, `library_text.rs` 173); `Workspace` has 15 fields and `build_window` is about 200 lines. The printed smoke lines are the behavioural contract, and `tests/test_packaging.py` reads `const APP_ID` from `src/ui.rs`.
- **Registry.** There is no feature registry, no `library.toml` and no `[features]` table. `Library::open` drops the library root (`Library` holds only `books`), so a root-level file has no path to be named. Storage is now `storage.rs` (1,326 lines) with the submodules `acceptance`, `baseline`, `book_file`, `journal` (with `lock.rs` for the per-book `.write-lock` and `fault.rs` for test-only fault points), `listing` (`Library::list` ignores every entry that is not a canonical UUID directory), `manifest`, `metadata_change`, `sidecar` and `structural_command`; `prepared_file` and `sync_directory` are still private functions of `storage.rs`.
- **Delivery.** The application workflow path filters omit `po/**`, `deny.toml` and `flatpak/**`; `cargo-deny` exists nowhere; the counted core-test floor is 67 against 402 tests actually passing (0 ignored, main 7866a5d; it was 92 at f1b3729); the application crate has 11 tests (3 in `ui.rs`, 3 in `error_text.rs`, 5 in `library_text.rs`). The application workflow runs on `ubuntu-26.04`, the Flatpak workflow on `ubuntu-24.04`. The only keyboard-smoke precedent is the spike (`xdotool` under Xvfb, X11). The development host (Ubuntu 26.04, GTK 4.22.4, libadwaita 1.9.1, rustc 1.100.1) builds `stesura` and passes the xvfb `--smoke`, and has `xvfb-run` and `xdotool`; it lacks `msgfmt`, `xgettext`, `cargo-deny` and any Italian locale (only C, C.utf8, POSIX), so catalog, Italian-locale, audit and Flatpak results come from CI only.

### 1.2 Problem

Every author-visible string is an inline English/Italian pair, so a third language, a plural form or a translator's review is impossible, and nothing checks that a catalog is complete. Optional features cannot be switched on or off, persisted or omitted from a build, although bet B2 and 15 modules depend on that (parent risks R-17 and R-18: a large feature matrix rots, and missing keyboard smoke and audit leave the first-test and CI bars unmet). `ui.rs` holds nearly every UI responsibility, and the string migration and the registry would both land in it. Doing this later, after the continuous editor (M6) and the modules (M7 to M10), would multiply the strings and actions to migrate.

### 1.3 Who is affected

The author, who reads Italian or English in every window, desktop launcher and software-centre entry (every session); the translator, who has no catalog today; the maintainers, who need a registry before any module is built, a CI that proves keyboard operation and dependency health, and a split shell to place M6 work in. Downstream milestones M6 to M10 consume the catalogs, the registry and the split modules.

### 1.4 Scope boundary

**In scope:** gettext catalogs (`gettext-rs`, system libintl, application crate only) for English and Italian, with plurals and contexts, replacing every inline pair, including error messages, smoke-test texts, desktop and AppStream text and the usage string; a GTK-free core feature registry and library-level `library.toml`; the Cargo-feature omission mechanism with a fixture feature and its CI matrix; the split of `src/ui.rs`; a real GTK keyboard smoke; a `cargo-deny` audit; the build, install, container, workflow and contract-test changes these need.

**Out of scope** (see section 8, tagged `[OUT-OF-SCOPE-FOR-THIS-MILESTONE]`): any real optional feature module (Cards, Page views and the rest of the 15 arrive in M8, M10 and M14); the Features page in Preferences and any new window layout (M6, M8); the shortcuts window; interface languages other than Italian and English (parent FR-33); any change to the on-disk book format (delivered by M4; M2 does not change it); spellcheck; the multi-chapter editor; `gettext-rs` or any GTK dependency inside `stesura-core`.

**Vision alignment.** The work serves B2 (modules, off by default, omittable from a build, library-level never per book), P4 (keyboard) and P6 (hiding actions, never content), and moves toward B1 and D5 by keeping the registry in the GTK-free core. No non-goal (NG1 to NG7) is touched: the registry loads no external code (NG1) and nothing is sent anywhere (NG5). No vision conflict was found.

---

## 2. Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Each requirement: one sentence, uniquely identified, testable (pass/fail).
     Priority column is the single authority — do not use RFC 2119 verbs
     (SHALL/SHOULD/MAY) in the requirement text. -->

Parent FRs in scope: FR-03 (FR-01 to FR-10 here), FR-04 (FR-11 to FR-18), FR-05 (FR-19 to FR-22), FR-30 (FR-24, FR-25). The milestone criteria MC-01 (FR-01, FR-08, FR-10), MC-02 (FR-12, FR-21, FR-23) and MC-03 (FR-24, FR-26) are covered by these rows. FR-27 to FR-29 are enabling requirements derived from the parent's constraints in §5.3. "NFR-xx" inside a row refers to the parent's NFRs; this spec's NFRs are in section 3.

| ID | Requirement | Priority |
|----|-------------|----------|
| FR-01 | Every user-visible string of the application crate (window, buttons, labels, tooltips, accessible names, usage text and smoke-test texts) is a Gettext msgid in English resolved at run time through the active catalog, and no inline English/Italian pair remains. (parent FR-03) | Must |
| FR-02 | Each core error maps to a translated message through an exhaustive, wildcard-free match in the application crate, and no raw internal error text reaches the author. (parent FR-03, FR-02) | Must |
| FR-03 | The word count and any other count-dependent message use Gettext plural forms that are correct in English and Italian. (parent FR-03) | Must |
| FR-04 | A msgid that has different roles in different places (for example "Library" as subtitle and as mnemonic button label) is separated with a message context, and translated fragments are not concatenated into composed sentences. (parent FR-03) | Must |
| FR-05 | The language recorded for a new book comes from the active locale code, not from a comparison of translated strings. (parent FR-03) | Should |
| FR-06 | The repository holds translation sources under `po/` (`POTFILES.in`, `LINGUAS`, the template `stesura.pot`, `it.po` and `en.po`), a documented command regenerates the template from the sources including the error-message table, and compiled `.mo` files are generated at build or install time and are not committed. (parent FR-03) | Must |
| FR-07 | The desktop entry and the AppStream metainfo, including the description paragraph, take their Italian and English text from the same catalogs, generated at build or install time. (parent FR-03) | Must |
| FR-08 | The native install script and the Flatpak build install the compiled Italian and English catalogs in the locale directory the application binds, and the application binds its text domain to that directory at start. (parent FR-03) | Must |
| FR-09 | A catalog gate fails the build when the template is out of date with the sources, or when `it.po` or `en.po` has an untranslated or fuzzy entry. (parent FR-03; NFR-06) | Must |
| FR-10 | An Italian-locale smoke run asserts literal Italian strings for fixed UI elements and plural cases, and fails when the Italian catalog or the locale is missing instead of passing in English. (parent FR-03; NFR-06) | Must |
| FR-11 | The core defines each optional feature as a descriptor with a stable ID, a label msgid, a description msgid, a default of off and a set of platforms, with no translated text and no gettext dependency. (parent FR-04) | Must |
| FR-12 | The registry state (enabled or not, by feature ID) is stored in `library.toml` at the library root, with a schema version, through an atomic durable replace that re-verifies the file before writing. (parent FR-04) | Must |
| FR-13 | When `library.toml` does not exist, every registered feature reads as its default (off) and reading does not create the file. (parent FR-04) | Must |
| FR-14 | Feature IDs found in `library.toml` that the build does not register are ignored for behaviour and are written back unchanged on the next save. (parent FR-04) | Must |
| FR-15 | When `library.toml` is damaged, unreadable or of an unsupported version, the session runs with defaults, reports a typed error, writes nothing, and leaves the file byte-identical on disk. (parent FR-04; vision D1) | Must |
| FR-16 | Writers of `library.toml` are serialised by a library-level lock, so two concurrent writers cannot lose a change made by the other writer. (parent FR-04) | Must |
| FR-17 | The registry reports the actions of each feature, and an action of a disabled feature is not offered (not registered in the application, not in menus, no accelerator) while the book content of that feature stays readable and unchanged. (parent FR-04; vision P6) | Must |
| FR-18 | Registry failures (invalid registry file, unknown feature on a state change) are typed core errors with a translated message in the application. (parent FR-04, FR-02) | Must |
| FR-19 | Each optional feature is a Cargo feature that a build can omit, and a test-only fixture feature exists so the omission path is exercised before a real module exists. (parent FR-05) | Must |
| FR-20 | No optional Cargo feature depends on another optional Cargo feature, and a CI check fails when one does. (parent FR-05) | Must |
| FR-21 | A build with no optional feature compiles and passes its tests, run as a separate invocation from the all-features build. (parent FR-05; MC-02) | Must |
| FR-22 | CI builds and tests the core alone, each optional feature alone and all features together. (parent FR-05; risk R-17) | Should |
| FR-23 | `src/ui.rs` is split into modules by responsibility (at least i18n, style, library view, editor view, window and smoke) with the printed smoke lines unchanged in the English locale. (MC-02) | Must |
| FR-24 | A real GTK keyboard smoke in the application workflow drives every action the shell has today using key events only, and fails when an action does not respond. (parent FR-30; MC-03) | Must |
| FR-25 | Every action in the registry has a keyboard path, and a test fails when an action is registered without one. (parent FR-30) | Must |
| FR-26 | A `cargo-deny` audit of advisories, licences, bans and sources runs in the application workflow with a committed `deny.toml` and fails the workflow on a violation. (NFR-08; MC-03) | Must |
| FR-27 | The application workflow path filters cover every directory and file this milestone adds (`po/**`, `deny.toml`, `flatpak/**`, the keyboard-smoke script), so a change to any of them triggers it. (parent §5.3) | Must |
| FR-28 | The development container and CI install the gettext tools, and the container smoke test detects them. (parent §5.3) | Must |
| FR-29 | The packaging and Flatpak contract tests are extended to pin the new staged files and build commands, without loosening any existing assertion. (parent §5.3; NFR-07) | Must |

Priority key — **Must**: blocks acceptance. **Should**: included if it does not jeopardise the deadline. **Could**: deferred unless trivial.

---

## 3. Non-Functional Requirements

<!-- OWNER: sp-pm. No other agent modifies this section.
     Omit rows that do not apply — do not fill placeholder rows. -->

<!-- Canon present: `docs/canon/ui-design-bible.md` exists, so no canon-absent notice applies. -->

| ID | Category | Requirement | Metric |
|----|----------|-------------|--------|
| NFR-01 | Localization | No untranslated or hardcoded user-visible string remains in the application, and both catalogs are complete (parent NFR-06). | Static scan for literal user-visible strings outside catalogs: 0 hits; `it.po` and `en.po`: 0 untranslated and 0 fuzzy entries; Italian-locale smoke passes on CI. |
| NFR-02 | Maintainability | Existing and new core tests do not shrink and every `AGENTS.md` section 5 gate passes (parent NFR-07). | Core tests at least 402 passed (main 7866a5d) and 0 ignored plus the tests this milestone adds; application tests at least 11, each replaced test named against its replacement; all section 5 gates green on the exact candidate commit; no new or split source file measured above 500 aggregate cyclomatic complexity (disclose if unmeasured). |
| NFR-03 | Maintainability | The shell split leaves no oversized unit. | [ASSUMED] No resulting `src/ui*` file above 400 lines and no function above 80 lines (from 728 lines and about 200 lines today). |
| NFR-04 | Portability | `stesura-core` stays GTK-free and gettext-free and still builds for Android. | `cargo tree -p stesura-core` lists 0 of gtk, gio, glib, libadwaita, gettext-rs; `cargo check --target aarch64-linux-android -p stesura-core` exits 0. |
| NFR-05 | Security and licensing | Dependencies are audited and the sandbox is not widened (parent NFR-08). | `cargo deny check` exits 0 for advisories, bans, licences and sources; licence allow-list contains only licences found in the lock file; Flatpak `finish-args` diff is 0 lines. |
| NFR-06 | Reproducibility | The Flatpak still builds offline with the new dependency and catalogs. | 0 network accesses after dependency preparation; `gettext-rs` vendored by the existing `cargo vendor --locked` step; 0 `.mo` files tracked by git; installed `.mo` files for it and en present in the sandbox. |
| NFR-07 | Reliability | `library.toml` writes are atomic and a damaged file is never rewritten (vision D1). | Fault injection at each write step leaves either the old or the new complete file, 0 truncated files; after a run with a damaged file its bytes are identical (hash equal). |
| NFR-08 | Compatibility | The split changes no observable behaviour. | Smoke stdout in the English locale: diff of 0 lines against the output at the milestone start; `tests/test_packaging.py` APP_ID check passes unchanged in meaning. |
| NFR-09 | Reliability | The keyboard smoke is deterministic and fast enough for every run. | [ASSUMED] Completes in under 60 s on the CI runner and passes 10 consecutive runs with 0 failures before it is made required. |
| NFR-10 | Accessibility | Keyboard operation covers every delivered action (parent NFR-04, vision P4). | Keyboard smoke covers 100% of actions listed in the registry and in the shell today; every control driven has an accessible name in both locales. |

---

## 4. Architecture Overview

<!-- OWNER: sp-architect. Do not modify sections 1, 2, 3, 7, 8. -->

<!-- Canon present: docs/canon/ui-design-bible.md exists. M2 adds no component, layout or token: the widgets below are the ones the shell already uses, named as Libadwaita and the bible (§2, §6.6) name them. -->

### 4.1 Components involved

| Component | New / Existing | Role in this feature |
|-----------|---------------|----------------------|
| `stesura-core::features` (`crates/stesura-core/src/features.rs`) | New | I/O-free and gettext-free registry: `FeatureDescriptor`, `ActionDescriptor`, `Platform`, `FeatureRegistry` (the compiled-in descriptors), `FeatureStates` (enabled flags by ID, unknown IDs retained) and `validate` for descriptor faults. Decides which actions are offered (FR-11, FR-14, FR-17, FR-25). |
| `stesura-core::features::fixture` (`features/fixture.rs`) | New, `#[cfg(feature = "fixture")]` | Test-only optional feature with two actions and no content (OQ-07). Exists only so the omission path and the action hiding are exercised (FR-19). Never in a default or Flatpak build. |
| `stesura-core::storage::library_state` (`storage/library_state.rs`) | New | Reads and writes `library.toml` at the library root under `.library-lock`: regular-file check, `deny_unknown_fields`, `schema_version`, byte baseline, re-verification, atomic durable replace through the existing private `prepared_file` and `sync_directory` of `storage.rs` (reached as `super::` items), a library lock written like `journal/lock.rs` `lock_book`, and its own test-only fault points written like `journal/fault.rs` (FR-12, FR-13, FR-15, FR-16; OQ-23). |
| `stesura-core::storage::Library` | Existing, changed | Gains a private `root: PathBuf` set in `open` (OQ-08). No change to `books/` handling; `list` already ignores non-UUID names, so `library.toml` and `.library-lock` are never read as books. |
| `stesura-core::Error` | Existing, changed | Two fieldless variants, `InvalidRegistry` and `UnknownFeature` (FR-18). External change reuses the existing `Error::ExternalChange` (see 5.2). |
| Core and application `Cargo.toml` `[features]` | New | Core: `default = []`, `fixture = []`. Application: `default = []`, `fixture = ["stesura-core/fixture"]`. Each optional feature lists only its own core counterpart (FR-19, FR-20). |
| `src/ui.rs` (module root) | Existing, reduced | Keeps `const APP_ID` (read by `tests/test_packaging.py`), `const APP_NAME`, the `mod` declarations and the re-exports `run`, `smoke`, `keyboard_smoke` used by `main.rs`. No widget code. |
| `ui/i18n.rs` | New | Binds the text domain `stesura` to `<exe>/../share/locale` at start, reports binding failures, and derives the book language tag from the locale code (FR-05, FR-08). Call sites use `gettextrs::{gettext, ngettext, pgettext}` directly; there is no wrapper (AGENTS.md 2.3). Holds the application's only `unsafe` block, the `setlocale` call of gettext-rs 0.9.0, with its safety invariant (5.1.4). |
| `ui/error_text.rs` | Existing, changed | Same exhaustive wildcard-free `match`, now returning `String` from `gettext("…")` literals that `xgettext` extracts; `Message { english, italian }` is removed; 21 arms: the 19 variants on main plus the two new ones (FR-02, FR-18). |
| `ui/library_text.rs` | Existing (M4), changed | Keeps its job, wording the library listing (why a book directory cannot be opened, what recovery did), and its wildcard-free matches on `DamageReason` and `RecoveryOutcome`. `Text { english, italian }` and the `super::italian()` calls are removed: `damage_text` returns `gettext` with an `{id}` placeholder (first eight UUID characters), `recovery_text` uses `ngettext` with `{count}` for one `KeptBoth { retained }` arm. The stale `#![allow(dead_code)]` goes, because `ui.rs` already calls both functions (FR-01, FR-03). |
| `ui/style.rs` | New (moved) | `install_style`, `margin` and the named spacing constants. Chrome CSS stays layout-only (bible §9). |
| `ui/library_view.rs` | New (moved) | `ShelfWidgets` (title `GtkEntry`, New book `GtkButton`, book list, status `GtkLabel`, recovery box) and an `impl Workspace` block for refresh, create, open, recover and cancel recovery. This is the current minimal Bookshelf (bible §6.6 is delivered later). |
| `ui/editor_view.rs` | New (moved) | `EditorWidgets` (`GtkTextView`, status `GtkLabel`, Retry save `GtkButton`, _Library `GtkButton`) and an `impl Workspace` block for enter, status, schedule and flush; `AUTOSAVE_DELAY` named. `flush` keeps its `current.borrow_mut()` scope (AGENTS.md 2.4). |
| `ui/window.rs` | New (moved) | `struct Workspace` (library, current book, pending timer, `GtkStack`, `AdwWindowTitle`, `ShelfWidgets`, `EditorWidgets`, `FeatureRegistry`, the session's `LibraryState` and its load error), `build_window` (composition and signal wiring, the `weak.upgrade()` closures stay written out), shell actions and accelerators, close request, `run`. |
| `ui/feature_actions.rs` | New | Composition layer between the registry and GTK: asks `FeatureRegistry::offered_actions` and registers only those as `win.<name>` `GSimpleAction`s with their accelerators. Maps each action name to an application handler through an exhaustive enum (FR-17). |
| `ui/smoke.rs` and `ui/smoke/` | New (moved) | `smoke()` (unchanged lines), `smoke/recovery.rs` (was `recovery_smoke`), `smoke/failure.rs` and `smoke/projected_group.rs` (moved files), `smoke/locale_check.rs` (literal Italian assertions, FR-10), `smoke/keyboard.rs` (keyboard-smoke mode and its report channel, FR-24). |
| `ui/projected_action.rs` | Existing | Unchanged. It has no user-visible string: the `ActionError` `Display` texts are developer text, reached only by the projected-group smoke. |
| `src/main.rs` | Existing, changed | Calls `i18n::init` before GTK, parses the modes of 5.1.6, usage text through gettext. |
| `po/` (`POTFILES.in`, `LINGUAS`, `stesura.pot`, `it.po`, `en.po`, `update-pot.sh`) | New | Translation sources and the documented regeneration command (FR-06). |
| `data/*.desktop`, `data/*.metainfo.xml` | Existing, changed | Become English-only templates (still valid for `desktop-file-validate` and `appstreamcli`); `install.sh` merges the catalogs into the staged copies with `msgfmt --desktop` and `msgfmt --xml` (FR-07). |
| `data/install.sh` | Existing, changed | Single owner of catalog compilation: `msgfmt` for each `LINGUAS` entry into `<prefix>/share/locale/<lang>/LC_MESSAGES/stesura.mo`, plus the merged desktop and metainfo files (FR-08). |
| `flatpak/io.github.paolo_santucci.Stesura.json` | Existing, changed | `"separate-locales": false` so the catalogs stay in the app (and in the development bundle) instead of a `.Locale` extension; `finish-args` unchanged (NFR-05). Build commands unchanged unless the first `flatpak.yml` run on the feature branch proves a step is needed (4.4). |
| `tests/test_catalogs.py` | New | Catalog gate (FR-09), source scan for hardcoded strings (NFR-01), mnemonic and placeholder consistency between msgid and msgstr. |
| `tests/test_features.py` | New | Parses both `Cargo.toml` files and fails when an optional feature enables another optional feature (FR-20). |
| `tests/keyboard_smoke.py` | New | Launches `stesura --keyboard-smoke` under Xvfb, sends real X11 key events with `xdotool`, reads the report channel (FR-24, FR-25; OQ-12). |
| `tests/test_packaging.py`, `tests/test_flatpak.py` | Existing, extended | Pin the `.mo` files, the merged desktop and metainfo files, `separate-locales` and the absence of `--features` in Flatpak builds; no assertion removed (FR-29). |
| `deny.toml` | New | `cargo-deny` policy for advisories, licences, bans and sources (FR-26). |
| `.github/workflows/application.yml` | Existing, changed | Path filters, gettext and xdotool packages, catalog gate, feature matrix, counted floor raised, Italian smoke, keyboard smoke, cargo-deny (FR-21, FR-22, FR-24, FR-26, FR-27). |
| `.github/workflows/flatpak.yml` | Existing, changed | Italian-locale sandbox smoke and a check that the `.mo` files are inside the installed app (MC-01). |
| `container/Containerfile`, `container/smoke-test.sh` | Existing, changed | `gettext` package; `msgfmt xgettext msgmerge` in the detected tools (FR-28). `container/common/` is not edited. |

### 4.2 Component interactions

Start-up and action registration (the main path for FR-08, FR-13, FR-15 and FR-17):

```mermaid
sequenceDiagram
    participant Main as main.rs
    participant I18n as ui::i18n
    participant Win as ui::window
    participant Lib as core storage Library
    participant State as core library_state
    participant Reg as core FeatureRegistry
    participant FA as ui::feature_actions
    participant Gtk as GTK application

    Main->>I18n: init()
    I18n->>I18n: setlocale, bindtextdomain to exe/../share/locale, textdomain
    I18n-->>Main: Ok(locale dir) or I18nError (English msgids, stderr notice)
    Main->>Win: run()
    Win->>Lib: Library::open(root)
    Lib-->>Win: Library (root kept)
    Win->>Lib: library_state()
    Lib->>State: read root/library.toml (no lock, no create)
    alt file absent
        State-->>Win: Ok(LibraryState) all off, baseline Absent
    else valid v1 file
        State-->>Win: Ok(LibraryState) flags plus retained unknown IDs, baseline Bytes
    else damaged, unsupported version, symlink
        State-->>Win: Err(InvalidRegistry), file untouched
        Win->>Win: keep error, use LibraryState::default for the session
    end
    Win->>FA: register(window, app, registry, state, platform)
    FA->>Reg: offered_actions(states, GnomeDesktop)
    Reg-->>FA: actions of enabled, compiled-in, platform-matching features
    FA->>Gtk: add win.name action and set its accelerator, for offered actions only
    Win->>Gtk: present window, focus title entry
```

A state change (exercised by core tests and the fixture in M2; the Features page arrives in M6 to M8, OQ-19):

```mermaid
sequenceDiagram
    participant Caller as application or test
    participant States as core FeatureStates
    participant Lib as core Library
    participant FS as library root

    Caller->>States: set(registry, id, enabled)
    alt id not compiled in
        States-->>Caller: Err(UnknownFeature), nothing changed
    else registered id
        States-->>Caller: Ok
    end
    Caller->>Lib: save_library_state(state)
    Lib->>FS: lock .library-lock (blocking, exclusive)
    Lib->>FS: re-read library.toml
    alt not a regular file, invalid TOML or version
        Lib-->>Caller: Err(InvalidRegistry), nothing written
    else bytes differ from baseline
        Lib-->>Caller: Err(external change), external bytes kept
    else matches baseline
        Lib->>FS: prepared temp file in root, sync, persist, sync root
        Lib-->>Caller: Ok, baseline replaced by the written bytes
    end
    Lib->>FS: lock released at end of scope
```

Module dependencies (arrows point to what a module uses; no optional feature module points at another):

```mermaid
flowchart LR
    main[main.rs] --> ui[ui.rs root]
    ui --> window[ui::window]
    window --> library_view[ui::library_view]
    window --> editor_view[ui::editor_view]
    window --> feature_actions[ui::feature_actions]
    window --> style[ui::style]
    library_view --> error_text[ui::error_text]
    editor_view --> error_text
    window --> i18n[ui::i18n]
    feature_actions --> features[core::features]
    window --> storage[core::storage]
    storage --> library_state[core::storage::library_state]
    library_state --> features
    features --> fixture[core::features::fixture cfg]
    error_text --> core_error[core::Error]
```

### 4.3 Data flow

**Strings.** Source literals are English msgids inside `gettext`, `ngettext` and `pgettext` calls (and in the English-only desktop and metainfo templates). `po/update-pot.sh` runs `xgettext` over `POTFILES.in` with the keywords `gettext`, `ngettext:1,2` and `pgettext:1c,2`, then `msgmerge --update` on each `LINGUAS` entry; translators edit `it.po` and `en.po` (identity text plus English plural forms, OQ-11). `tests/test_catalogs.py` regenerates the template into a temporary file and compares it with the committed `stesura.pot` ignoring the `POT-Creation-Date` header, and fails on untranslated or fuzzy entries (FR-09). At install, `data/install.sh` compiles each `.po` to `share/locale/<lang>/LC_MESSAGES/stesura.mo` and merges the catalogs into the staged desktop and metainfo files. At run time `i18n::init` binds the domain to the directory next to the executable (`/app/share/locale` in the Flatpak, `<prefix>/share/locale` for a native install, `target/share/locale` for `cargo run`, which the CI Italian step fills with `msgfmt` before running). Placeholders are named (`{count}`, `{reason}`, `{title}`, `{id}`) and substituted with `str::replace` after lookup, because `format!` needs a literal; no sentence is assembled from translated fragments (FR-04).

**Registry.** `library.toml` (5.2.1) is read on demand. The window holds one `LibraryState` per session and passes its `FeatureStates` to `feature_actions` when the window is built; in M2 nothing toggles a feature at run time in the UI, so re-registration after a toggle is specified by the contract (5.1.5) and tested in the core, and is wired into the UI with the Features page. Actions are filtered at registration time: an action that is not offered has no `GAction`, no accelerator and no menu entry, so GTK cannot reach it. Book content is never read or filtered by the registry (vision P6).

**Language of a new book.** `i18n::book_language` takes the first `glib::language_names()` entry and converts it with the pure function `language_tag` (5.1.4) into a BCP 47-style tag; it never compares translated strings (FR-05).

**Keyboard smoke.** `tests/keyboard_smoke.py` creates a temporary directory, starts `stesura --keyboard-smoke <tmp>/library <tmp>/report`, finds the window with `xdotool search --sync`, sends key events, and after each event waits (bounded) for the matching report line (5.3). The report is written by `ui/smoke/keyboard.rs` from GTK signals (focus changes, stack page, status, action activations), so the script checks effects, not key delivery.

### 4.4 Sequencing

The `ui.rs` split and the string migration touch the same lines. M3 and M4 are merged, so M2 builds directly on main (7866a5d at this revision) and has no parallel milestone to reconcile with. The order below moves each string once and rewrites it once.

| Step | Work | Depends on | Why here |
|------|------|-----------|----------|
| S0 Local gettext check (done) | Replaces the spike branch (owner approved). Result: `gettext-rs` 0.7.7 and 0.9.0 with `gettext-system` build on glibc without linking a separate libintl, and `cargo vendor` followed by `cargo build --frozen --offline` works (observed for 0.7.7; repeat for 0.9.0 in S2, see the version decision below). Still unverified: the `xgettext` language option on `ubuntu-26.04` and in the GNOME 50 SDK (`--language=Rust` exists from GNU gettext 0.24; else `--language=C` with the keywords above), `msgfmt --desktop` and `--xml` with the metainfo ITS rules, the pinned `cargo-deny`, and loading the app's `.mo` in the Flatpak sandbox with an Italian locale. Each is proved by the first CI run of the step that needs it, and recorded in `DEVELOPMENT.md` (OQ-05, OQ-10). | M1 | The host lacks `msgfmt`, `xgettext`, `cargo-deny` and an Italian locale, so no further local check is possible. A failure in the Flatpak step changes S2 only. |
| S1a Pure move split | Split `src/ui.rs` into the modules of 4.1 with the `tr()` pairs moved verbatim (temporarily in `ui/i18n.rs`), field names kept, smoke files moved under `ui/smoke/`. `library_text.rs` and `error_text.rs` stay where they are. One commit, no other change. Proof: English smoke stdout identical (golden captured first, OQ-25), `test_packaging.py` green; both can run on the development host. | M1 | A pure move keeps the diff reviewable. It is the one move of each string. |
| S1b Core registry | `features.rs`, `features/fixture.rs`, `storage/library_state.rs`, `Library.root`, the two error variants, core `[features]`; the two new `error_text` arms are added in the file's current style so the application still compiles. | M1 | Core only, verifiable on the development host (`cargo test --locked -p stesura-core`). Disjoint from S1a except `error_text.rs` (two added arms; S1a does not edit that file). |
| S1c CI and tooling | Path filters, apt `gettext` and `xdotool`, container `gettext` and smoke detection, `deny.toml` and the `cargo-deny` step, counted floor 67 to 402, `tests/test_features.py`. | M1 | Independent files. `cargo-deny` cannot run on the host; its first CI run is its proof. |
| S2 Gettext plumbing | `gettext-rs` 0.9.0 with `gettext-system` in the application crate (repeat the vendor and offline build check for 0.9.0); the first `flatpak.yml` run on the feature branch proves `.mo` loading in the sandbox; `i18n::init` and `language_tag`; `po/` skeleton and `update-pot.sh`; `install.sh` catalogs; desktop and metainfo templates; Flatpak `separate-locales`; contract tests extended. | S0, S1a | Infrastructure exists before any string is rewritten. |
| S3 String migration | Rewrite each `tr()` pair in place, one task per file (`library_view`, `editor_view`, `window`, `error_text`, `library_text`, `smoke/*`, `main.rs`), using plurals, contexts and named placeholders; then delete `tr`, `italian`, `tr_message`, `Message` and `Text`. | S1a, S1b, S2 | Strings are rewritten in their final file, so none moves again. Files are disjoint, so the tasks can run in parallel. |
| S4 Catalogs | Generate `stesura.pot`, write `it.po` (from the removed Italian literals) and `en.po`; the catalog gate passes. | S3 | `po/` files are shared by every string, so one task owns them after all code changes. |
| S5 Registry wiring and smokes | `ui/feature_actions.rs`; `smoke/locale_check.rs`; `smoke/keyboard.rs` and `tests/keyboard_smoke.py`; the `main.rs` modes. | S1b, S3, S4 | Needs final strings (the Italian smoke asserts them) and the registry. |
| S6 Workflows and docs | Italian smoke, keyboard smoke (default and `--features fixture`), feature matrix, Flatpak Italian sandbox smoke; `DEVELOPMENT.md`, `README.md`, `CONTAINER.md`, `CLAUDE.md` (OQ-16). | S1c, S5 | Gates turn on when their subject exists. The keyboard smoke becomes required only after 10 consecutive green runs (NFR-09). |

**Rebase rule with M4 (moot).** M4 merged first (PR #13), so there is nothing to rebase: M2 branches from main. What the old rule protected is now a plain fact of the base: `error_text.rs` already has an arm for each of the 19 variants, `Conflict` no longer exists, `library_text.rs` is part of the migration, `Library.root` is still a one-field additive change in `open`, and `prepared_file` and `sync_directory` are still in `storage.rs`.

**gettext-rs version: 0.9.0.** 0.8.0 marked `setlocale` (and `TextDomain::init`) `unsafe` as a security fix: calling `setlocale` while another thread runs can corrupt memory. 0.7.7 has the same hazard behind a safe signature, so choosing it would hide a real thread-safety contract to avoid one `unsafe` block, which AGENTS.md 2.4 forbids. 0.9.0 is the maintained line (it also maps `LocaleCategory` to platform values). Its new dependency, `libc`, is already in `Cargo.lock` (0.2.191). Both lines are MIT and pull `gettext-sys` (0.27.1 for 0.9.0), `locale_config` 0.3 (MIT, with `lazy_static` and `regex`), and the build dependencies `cc` and `temp-dir` (Apache-2.0); `deny.toml` is derived from the lock file after the addition (OQ-15). `gettext-sys` 0.27.1 carries a 10 MB `gettext-1.0.tar.xz` that `cargo vendor` copies into the Flatpak sources; with `gettext-system` its build script does not build it. The one `unsafe` block and its invariant are in 5.1.4. If the 0.9.0 offline vendor build fails in S2, fall back to 0.7.7, keep the same call-once rule written as a comment, and record why (OQ-30).

---

## 5. API / Contracts / Data Model

<!-- OWNER: sp-architect. -->

Stesura has no network API. The contracts are the Rust interfaces between the core and the application, the on-disk `library.toml`, the command-line modes of the binary, the translation sources and the keyboard-smoke report. Every public item below gets Rustdoc with an `# Errors` section where it is fallible (AGENTS.md 2.1).

### 5.1 New or changed interfaces

#### 5.1.1 `stesura_core::features` (new, I/O-free)

```rust
/// A platform an optional feature can run on. Closed set; a descriptor names
/// at least one. The application passes the platform it is built for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    GnomeDesktop,
    Android,
}

/// One action of an optional feature. All text is a msgid (English source),
/// translated by the application; the core never translates.
#[derive(Debug, PartialEq, Eq)]
pub struct ActionDescriptor {
    /// GAction name without the "win." prefix: [a-z][a-z0-9-]*, at most 64 bytes,
    /// unique across every compiled-in feature and the shell actions.
    pub name: &'static str,
    /// msgid of the action label.
    pub label: &'static str,
    /// The keyboard path (FR-25): an accelerator in GTK accelerator syntax,
    /// for example "<Primary><Alt>1". Never empty.
    pub accelerator: &'static str,
}

/// One optional feature. Every feature is off until the author enables it
/// (vision B2), so there is no per-feature default to get wrong.
#[derive(Debug, PartialEq, Eq)]
pub struct FeatureDescriptor {
    /// Stable ID stored in library.toml: [a-z][a-z0-9-]*, at most 64 bytes.
    /// Never renamed once released.
    pub id: &'static str,
    /// msgid of the feature name.
    pub label: &'static str,
    /// msgid of the one-line description.
    pub description: &'static str,
    /// Non-empty, no duplicates.
    pub platforms: &'static [Platform],
    /// May be empty for a feature that only shows content.
    pub actions: &'static [ActionDescriptor],
}

/// The features compiled into this build, fixed for the life of the process.
#[derive(Clone, Copy, Debug)]
pub struct FeatureRegistry { /* descriptors: &'static [FeatureDescriptor] */ }

impl FeatureRegistry {
    /// Every descriptor whose Cargo feature is enabled in this build, in a
    /// fixed order. With no optional feature the slice is empty.
    pub fn compiled() -> Self;
    pub fn descriptors(&self) -> &'static [FeatureDescriptor];
    pub fn get(&self, id: &str) -> Option<&'static FeatureDescriptor>;
    /// True when the feature is compiled in and enabled in states.
    pub fn is_enabled(&self, states: &FeatureStates, id: &str) -> bool;
    /// Actions of features that are compiled in, enabled and available on
    /// platform, in descriptor order. The only source the UI may register.
    pub fn offered_actions(&self, states: &FeatureStates, platform: Platform)
        -> Vec<&'static ActionDescriptor>;
}

/// Enabled flags by feature ID. Keeps IDs this build does not register, with
/// their values, so a save writes them back unchanged (FR-14, OQ-01).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeatureStates { /* values: BTreeMap<String, bool> */ }

impl FeatureStates {
    /// The stored flag; false when the ID is absent.
    pub fn enabled(&self, id: &str) -> bool;
    /// # Errors
    /// Error::UnknownFeature when registry does not hold id. Nothing changes.
    pub fn set(&mut self, registry: &FeatureRegistry, id: &str, enabled: bool)
        -> crate::Result<()>;
}

/// A programmer fault in the compiled-in descriptors. Not an Error variant:
/// it is found by a core test over FeatureRegistry::compiled(), never by an
/// author. Each variant names the offending ID or action.
#[derive(Debug, PartialEq, Eq)]
pub enum DefinitionFault {
    InvalidId(&'static str),
    DuplicateId(&'static str),
    NoPlatform(&'static str),
    InvalidActionName(&'static str),
    DuplicateAction(&'static str),
    MissingAccelerator(&'static str),
    DuplicateAccelerator(&'static str),
    EmptyText(&'static str),
}

/// Checks ID syntax and uniqueness, platforms, action names, non-empty msgids
/// and accelerators, and accelerator uniqueness against reserved, the
/// accelerators of the shell (passed by the application test).
/// # Errors
/// The first DefinitionFault in descriptor order.
pub fn validate(descriptors: &[FeatureDescriptor], reserved: &[&str])
    -> Result<(), DefinitionFault>;
```

`FeatureRegistry::compiled` builds its slice with one `#[cfg(feature = "...")]` element per optional feature; the fixture element is `#[cfg(feature = "fixture")] fixture::DESCRIPTOR`. Feature modules never import each other, and `features.rs` imports no feature module except to list it here.

#### 5.1.2 `stesura_core::features::fixture` (new, test-only Cargo feature)

```rust
#[cfg(feature = "fixture")]
pub const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "fixture",
    label: "Fixture feature",            // test-only msgids, not in the catalogs
    description: "Exercises the omission path",
    platforms: &[Platform::GnomeDesktop, Platform::Android],
    actions: &[
        ActionDescriptor { name: "fixture-first",  label: "First fixture action",  accelerator: "<Primary><Alt>1" },
        ActionDescriptor { name: "fixture-second", label: "Second fixture action", accelerator: "<Primary><Alt>2" },
    ],
};
```

The fixture's msgids are excluded from `POTFILES.in` (the file lives in the core crate and is never shown in a production build); the source scan exempts it by path.

#### 5.1.3 `stesura_core::storage` (changed) and `storage::library_state` (new)

```rust
// storage.rs
pub struct Library {
    root: PathBuf,   // + set in open; never derived from books.parent()
    books: PathBuf,
}

// storage/library_state.rs
/// The library-level settings read from root/library.toml, with the bytes
/// they were read from. Default is the state of a library with no file.
#[derive(Clone, Debug, Default)]
pub struct LibraryState { /* features: FeatureStates, baseline: Baseline */ }

impl LibraryState {
    pub fn features(&self) -> &FeatureStates;
    pub fn features_mut(&mut self) -> &mut FeatureStates;
}

impl Library {
    /// Reads root/library.toml. Takes no lock and creates nothing.
    /// A missing file gives LibraryState::default() (FR-13).
    /// # Errors
    /// Error::InvalidRegistry: not a regular file (symlink, directory),
    ///   not UTF-8, invalid TOML, missing or unsupported schema_version,
    ///   unknown top-level key, non-boolean feature value. The file is not
    ///   touched and the parser text is dropped.
    /// Error::Io: the read failed for another reason.
    pub fn library_state(&self) -> Result<LibraryState>;

    /// Writes state to root/library.toml under root/.library-lock: re-reads the
    /// file, validates it as library_state does, compares its bytes with the
    /// baseline, then replaces it atomically and durably. On success the
    /// baseline becomes the written bytes. Writing the same bytes again is a
    /// no-op apart from the directory sync.
    /// # Errors
    /// Error::InvalidRegistry: the file on disk is damaged or .library-lock
    ///   is not a regular file. Nothing is written (FR-15).
    /// Error::ExternalChange: the file was created, changed or
    ///   removed since state was read. External bytes are kept (FR-12, FR-16).
    /// Error::Serialization: the state could not be serialised. Nothing written.
    /// Error::Io: lock, write, rename or sync failed; the old file or the new
    ///   complete file is on disk, never a partial one (NFR-07).
    pub fn save_library_state(&self, state: &mut LibraryState) -> Result<()>;
}
```

The lock follows `Library::lock_book` in `storage/journal/lock.rs` (which returns `CorruptJournal` for a non-regular `.write-lock`; the library lock returns `InvalidRegistry` instead and lives in `library_state.rs`, so `lock.rs` is not edited): `symlink_metadata` check, `OpenOptions` with `create(true)` and `truncate(false)`, `File::lock()`, held by a local binding until the end of `save_library_state`. Reading takes no lock because the replace is an atomic rename. Interruption tests (NFR-07, OQ-23) use fault points private to `library_state.rs`, written like `storage/journal/fault.rs` (a `reach(point)?` after each durable step, a thread-local plan under `cfg(test)`, an empty `Ok(())` otherwise). The journal's `FaultPoint` enum is not reused, because its variants name journal steps.

#### 5.1.4 Application `ui::i18n` (new, `pub(super)`)

```rust
pub(crate) const TEXT_DOMAIN: &str = "stesura";

/// Why the catalogs are not bound. Printed to stderr in English (the catalog
/// may be what is missing); the application continues with the msgids.
#[derive(Debug)]
pub(crate) enum I18nError {
    /// setlocale(LC_ALL, "") failed: the locale named by the environment is
    /// not installed.
    LocaleUnavailable,
    /// The executable path, and so the locale directory, is unknown.
    ExecutableUnknown(std::io::Error),
    /// bindtextdomain, bind_textdomain_codeset or textdomain failed.
    Bind(std::io::Error),
}

/// setlocale, then binds TEXT_DOMAIN to <dir of exe>/../share/locale with
/// UTF-8 output. Called once from main before GTK starts.
/// # Errors
/// I18nError as above; nothing else is changed.
pub(crate) fn init() -> Result<std::path::PathBuf, I18nError>;
//  Inside init, the application's only unsafe block (gettext-rs 0.9.0):
//      // SAFETY: setlocale mutates process-global locale state and reads the
//      // environment unsynchronised. init is the first statement of main and
//      // runs once, before GTK, GLib or any other thread starts and before any
//      // signal handler exists; no other Stesura code calls setlocale.
//      let locale = unsafe { gettextrs::setlocale(LocaleCategory::LcAll, "") };

/// Pure: "it_IT.UTF-8" -> "it-IT", "en" -> "en", "sr_RS@latin" -> "sr-RS";
/// "C", "POSIX" and "" -> "en". Codeset and modifier are dropped.
pub(crate) fn language_tag(locale_name: &str) -> String;

/// language_tag of the first glib::language_names() entry (FR-05).
pub(super) fn book_language() -> String;
```

Lookups are direct calls: `gettext("Your books")`, `pgettext("window subtitle", "Library")`, `pgettext("button", "_Library")`, `ngettext("{count} word", "{count} words", n).replace("{count}", &n.to_string())`. The word count status becomes two msgids, the count and the save state, placed by one translatable pattern `"{count} · {state}"` with context `"word count status"`, so word order belongs to the translator. The four composed strings become whole translatable patterns: `"Not saved: {reason}"`, `"Cannot open library: {reason}"`, `"Recovery stopped. The recovery record is retained: {reason}"` and `"{title} · Recovery required"` (context `"book row"`). In `library_text.rs` the damaged-row texts keep one msgid per `DamageReason` with an `{id}` placeholder (for example `"Book {id} cannot be opened: its manifest cannot be read. Nothing was changed."`), and the kept-both outcome becomes one `ngettext("… Your version of {count} file was kept next to the book.", "… Your versions of {count} files were kept next to the book.", retained)`, replacing the two match arms. The book-title placeholder and its accessible label share one msgid. Number formatting stays `u64::to_string` in M2 (no locale grouping); this is recorded, not hidden.

#### 5.1.5 Application `ui::error_text` and `ui::feature_actions`

```rust
// error_text.rs  (changed: returns the translated text, no Message struct)
/// Words error without reading its Display or source. Exhaustive, no wildcard.
pub(super) fn message(error: &stesura_core::Error) -> String;
//  Error::InvalidRegistry => gettext("The library settings file is damaged. \
//      Stesura is using default settings and will not change the file."),
//  Error::UnknownFeature  => gettext("This feature is not part of this \
//      version of Stesura. Nothing was changed."),

// feature_actions.rs  (new)
/// An application handler for a registry action. Exhaustive: a compiled-in
/// action name with no variant fails the app test every_offered_action_has_a_handler.
enum FeatureAction {
    #[cfg(feature = "fixture")] FixtureFirst,
    #[cfg(feature = "fixture")] FixtureSecond,
}

impl FeatureAction {
    fn from_name(name: &str) -> Option<Self>;
}

/// Registers win.<name> with its accelerator for each action in
/// registry.offered_actions(states, platform) and nothing else. Called when
/// the window is built; a later caller that changes states first removes the
/// actions it registered (window.remove_action and an empty accelerator list),
/// then calls register again.
pub(super) fn register(
    window: &adw::ApplicationWindow,
    app: &adw::Application,
    registry: &FeatureRegistry,
    states: &FeatureStates,
    platform: Platform,
);
```

The application test `every_offered_action_has_a_handler` (GTK-free, runs in the `--all-features` step) asserts `FeatureAction::from_name` is `Some` for each compiled-in action, and `validate(FeatureRegistry::compiled().descriptors(), SHELL_ACCELERATORS)` is `Ok`, where `SHELL_ACCELERATORS` is the application's list (today `["<Alt>Left"]`). Fixture handlers only write the `action` report line (5.3) in keyboard-smoke mode and do nothing otherwise.

#### 5.1.6 Command-line modes of `stesura` (changed)

| Arguments | Behaviour | Exit |
|-----------|-----------|------|
| (none) | Normal run on the development library. | 0 |
| `--smoke` | Existing smoke; stdout unchanged in the English locale (NFR-08). | 0 on success, 1 on any assertion or error |
| `--smoke --expect-locale it` | Same smoke, then `smoke/locale_check.rs` compares a fixed table of lookups (plain, context and plural at n = 0, 1, 2) with literal Italian strings; prints one extra line `Locale smoke: it, <N> strings and plural forms match`. Only `it` is accepted in M2. | 1 naming the first msgid that does not match, or when `i18n::init` failed |
| `--keyboard-smoke <library-dir> <report-file>` | Seeds a synthetic library in `<library-dir>` (one book, one book with an interrupted save, as the recovery smoke builds it), shows the real window and writes the report (5.3) until the window closes. Refuses a `<library-dir>` that already exists, so it can never run on a real library. | 0 on close, 1 on usage error or existing directory (the current failure code) |
| anything else | Usage text through `gettext` on stderr. | 1, as today |

The keyboard smoke covers every action of today's shell (OQ-13), all by key events:

| Action | Keyboard path |
|--------|---------------|
| Create a book | type into the title entry, Enter (entry activate); and Alt+N (mnemonic of _New book) |
| Open a book | Tab to the book row, Enter |
| Write and autosave | type in the `GtkTextView`; after the autosave delay status reports saved and focus is still in the text (vision P5) |
| Back to the library | Alt+Left (`win.library`) and Alt+L (mnemonic of _Library) |
| Recover an interrupted save | Tab to the recovery row, Enter, then Alt+R (_Recover save) |
| Postpone recovery | Alt+C (_Cancel) |
| Retry a failed save | the script changes the chapter file externally, types, the save fails; Tab to Retry save, Enter; status stays not saved and the external bytes are kept |
| Fixture actions (fixture build only) | Primary+Alt+1 and Primary+Alt+2 with the fixture enabled in `library.toml`; with it disabled the same keys produce no `action` line |

Mnemonic keys depend on the locale; the script runs in the English locale, and `tests/test_catalogs.py` checks that every msgstr of a msgid with one underscore has exactly one underscore.

#### 5.1.7 Build and CI contracts

- `po/update-pot.sh`: the documented regeneration command (FR-06). Exits non-zero when a tool is missing.
- `data/install.sh BINARY PREFIX`: unchanged arguments; additionally installs `PREFIX/share/locale/{it,en}/LC_MESSAGES/stesura.mo` and writes the merged desktop and metainfo files. Needs `msgfmt` and fails if it is missing; `.mo` files are never committed.
- Application workflow steps added or changed: path filters gain `po/**`, `deny.toml`, `flatpak/**` and `tests/keyboard_smoke.py` (already under `tests/**`; listed for the FR-27 check) in both `push` and `pull_request`; apt adds `gettext xdotool`; "Catalogs" (`python3 tests/test_catalogs.py`); "Core tests (counted)" floor 402 plus the tests M2 adds, run as `-p stesura-core --no-default-features` (core alone); "Core with fixture" (`-p stesura-core --features fixture`); "Feature graph" (`python3 tests/test_features.py`); "Workspace tests, no optional feature" (`--workspace --no-default-features`) and "Workspace tests, all features" (`--workspace --all-features`) as separate steps (FR-21); "Application smoke" unchanged; "Italian smoke" (catalogs compiled into `target/share/locale`, then `LANGUAGE=it LANG=it_IT.UTF-8 ... --smoke --expect-locale it`, after `locale -a` shows an Italian locale, else the step fails); "Keyboard smoke" (default and `--features fixture` builds); "Dependency audit" (pinned `cargo-deny`, `cargo deny --locked check advisories bans licenses sources`, no `continue-on-error`).
- Flatpak workflow: after install, assert `/app/share/locale/it/LC_MESSAGES/stesura.mo` exists in the installed app and run the smoke in the sandbox with `--env=LANGUAGE=it --env=LANG=it_IT.UTF-8` and `--expect-locale it`; the Platform's Italian locale data is installed as the first feature-branch run establishes (for example `flatpak config --set extra-languages "en;it"` before the runtime install). M3's publish-offline run (GNOME 50 on `ubuntu-24.04`) found the runtime's Italian data through its Locale extension (B-DICT-SOURCE); that does not show that `setlocale` accepts `it_IT.UTF-8` in the sandbox or that the app's own `.mo` loads, so both are asserted here.

### 5.2 Data model changes

#### 5.2.1 `library.toml` (new file at the library root)

```
File: <library root>/library.toml        (new; sibling of books/)
+ schema_version: integer = 1           (required; any other value is InvalidRegistry)
+ [features]: table of id -> boolean    (optional; absent means every feature off)
    unknown ids are retained and written back unchanged; their order and any
    comments are not preserved on save (keys are written sorted)
  unknown top-level keys                (rejected: InvalidRegistry, deny_unknown_fields)

File: <library root>/.library-lock      (new; empty, created on first save,
                                          never removed; advisory lock only)

Example:
    schema_version = 1

    [features]
    fixture = true

Migration: none. A library without the file reads as all features off; the
           file is created only by the first save.
Reversible: yes. Deleting library.toml returns every feature to off; no book
            file references it.
Backfill:  no
Downtime:  none
```

Serde shape (private to `library_state.rs`): `#[serde(deny_unknown_fields)] struct LibraryFile { schema_version: u32, #[serde(default)] features: BTreeMap<String, bool> }`. Serialisation uses `toml::to_string_pretty`, as the manifest does.

#### 5.2.2 Core types

```
Type: stesura_core::storage::Library
+ root: PathBuf                         (private; additive, Clone kept)

Type: stesura_core::Error               (exhaustive by design, not #[non_exhaustive])
+ InvalidRegistry                       (added; fieldless; Display "the library settings file cannot be trusted")
+ UnknownFeature                        (added; fieldless; Display "the feature is not part of this build")
  Breaking for exhaustive matchers: the only one outside error.rs is
  ui::error_text (19 arms on main, 21 after), updated in the same change.
  In error.rs the exhaustive kind() match and the hand-listed tests
  (other_errors_have_a_message_without_paths_and_no_source,
  new_variants_are_fieldless_and_path_free) gain both.

Module: stesura_core::features          (added; public)
Module: stesura_core::storage::library_state (added; types re-exported from storage)

Cargo: crates/stesura-core/Cargo.toml
+ [features] default = [], fixture = []
Cargo: Cargo.toml (application)
+ [features] default = [], fixture = ["stesura-core/fixture"]
+ gettext-rs = { version = "0.9.0", features = ["gettext-system"] }   (lock: gettext-rs 0.9.0, gettext-sys 0.27.1; see 4.4)
```

#### 5.2.3 Application-side removals

```
- ui::tr, ui::italian, ui::tr_message   (removed; private)
- ui::error_text::Message               (removed; private; replaced by String)
~ ui::error_text::message               (modified: returns String; private to ui)
- ui::library_text::Text                (removed; private; replaced by String)
~ ui::library_text::recovery_text       (modified: one ngettext arm for KeptBoth)
~ data/<id>.desktop                     (modified: Comment[it] and Keywords[it] removed; merged at install)
~ data/<id>.metainfo.xml                (modified: xml:lang="it" lines removed; merged at install)
```

None of these is a public contract outside the application crate. The installed desktop and metainfo files keep the same paths and gain an English and an Italian translation of every translatable element, including the description paragraph.

### 5.3 Events / Messages

GAction registration is synchronous at window build and has no event bus. The one message contract is the keyboard-smoke report, written only in `--keyboard-smoke` mode:

```
Message: keyboard-smoke report line
Payload: one UTF-8 line, "<kind> <value>\n", locale-independent:
  ready                                   window presented and focused
  focus <widget-name>                     focus moved; names set with set_widget_name
                                          (title-entry, new-book, book-row, recovery-row,
                                           recover, cancel-recovery, editor, retry, library-button)
  focus-visible <true|false>              the focused widget has the focus-visible state flag
  page <library|manuscript>               GtkStack visible child changed
  books <n>                               shelf refreshed with n books
  status <unsaved|saved|not-saved|recovery-required|recovered|recovery-postponed>
  action <name>                           a win.* action or a mnemonic-activated button ran
Producer: ui::smoke::keyboard (GTK signal handlers on the main thread)
Consumers: tests/keyboard_smoke.py

Ordering: global, append order of one process; each line written with one
          write call followed by flush. The script reads from its last offset
          and waits at most 5 s per expected line, then fails naming the action.
Idempotency: not required; the script matches the next expected line after its
             offset, so repeated lines (for example two focus changes) are skipped.
```

---

## 6. Edge Cases, Spec Impact & Help Impact

<!-- OWNER: sp-architect for all three subsections (§6.1, §6.2, §6.3).
     sp-qa MUST cover §6.1 with tests in §7.1/§7.2 but MUST NOT modify §6.2 or §6.3.
     §6.2 is conditional — see spec-impact-trigger.md for inclusion rules.
     §6.3 is conditional — see help-impact-trigger.md for inclusion rules. -->

### 6.1 Edge Cases

<!-- CANON GAP: the bible defines no state IDs for the current single-chapter shell (title entry, book list, recovery box, editor status), and its I/O-error surface (§6.8 AdwBanner) and Features page (§6.9 AdwSwitchRow) arrive in M5 to M8. In M2 a damaged library.toml has no on-screen surface: the error is kept by the window and its translated message goes to stderr. Proposed for section 8: decide whether M2 shows it in the existing library status label or waits for the banner. -->

**Registry, empty states**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-01 | Library with no `library.toml` (every library today) | `library_state` returns the default: every feature off, baseline absent. No file, lock or directory is created by reading (FR-13). |
| EC-02 | Build with no optional feature | `FeatureRegistry::compiled()` is empty, `offered_actions` is empty, `feature_actions::register` adds nothing; IDs in `library.toml` are all unknown and kept on save. |
| EC-03 | `library.toml` is a zero-byte file, or has only `schema_version = 1` | Zero bytes: missing `schema_version`, so `InvalidRegistry`. Version only: valid, every feature off. |
| EC-04 | `[features]` names an ID this build does not register (newer build, or feature compiled out) | No effect on behaviour; the ID and its value are written back unchanged on the next save (FR-14). Comments and key order are not kept, because Stesura owns this file; this is a settings file, not author text. |
| EC-05 | Feature enabled in the file but not available on the running platform | Its actions are not offered; the stored flag is kept. |

**Registry, error states**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-06 | `library.toml` is invalid TOML, not UTF-8, has `schema_version = 2`, an unknown top-level key, or a non-boolean feature value | `InvalidRegistry`, parser text dropped; the session runs with defaults; the file bytes are unchanged at the end of the session (FR-15, NFR-07). |
| EC-07 | `library.toml` is a symlink, a directory or a FIFO | `InvalidRegistry` without following or opening it for reading as text. |
| EC-08 | `.library-lock` is a symlink or a directory | `save_library_state` fails with `InvalidRegistry` before anything is written; reads still work. |
| EC-09 | Toggle while the file on disk is damaged | `save_library_state` re-reads, sees the damage, returns `InvalidRegistry`, writes nothing (FR-15). The in-memory `FeatureStates` may differ from disk; the caller does not apply it to the UI as saved. |
| EC-10 | `set` with an ID not compiled in | `UnknownFeature`; `FeatureStates` unchanged; nothing written. |
| EC-11 | Disk full, read-only root or failed `fsync` during save | `Io`; the old file stays (the temp file is removed by its drop); the baseline is not updated, so a retry re-verifies. |
| EC-12 | Crash between temp write and rename, or between rename and directory sync | Old complete file or new complete file; a stray temp file in the root is ignored by `library_state` and by `Library::list` (non-UUID name). |
| EC-13 | Compiled-in descriptor fault: duplicate ID, duplicate action, empty accelerator, accelerator equal to a shell accelerator (`<Alt>Left`), empty msgid | The core test over `validate` fails naming it (FR-25); never reaches an author. |
| EC-14 | A compiled-in action has no `FeatureAction` variant | `every_offered_action_has_a_handler` fails in the `--all-features` step. |

**Registry, concurrency**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-15 | Two `Library` handles (or two processes) read the same state and both save different features | Saves are serialised by `.library-lock`; the second sees bytes that differ from its baseline and gets the external-change error; no update is lost. It may re-read and apply its change again (FR-16). |
| EC-16 | External editor or sync tool changes `library.toml` after it was read | Save refused with the external-change error; external bytes kept (FR-12). |
| EC-17 | File deleted externally after it was read, or created externally when it was absent at read | Both count as external change (baseline absent and present are compared, not only contents). |
| EC-18 | Lock held by a crashed process | The OS releases an advisory `flock` when the process ends; the lock file stays and is reused. |
| EC-19 | A save while the GUI is also autosaving a chapter | Independent locks (`.library-lock` and the per-book `.write-lock`); never nested, so no lock order to get wrong. |
| EC-20 | External change on main after M4 | Resolved by M4's merge: the registry reports `Error::ExternalChange`, which `error_text` already words; no rebase rule applies (4.4). |

**Translation**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-21 | Locale with no catalog (for example `de_DE.UTF-8`) | English msgids shown; the new book's language is `de-DE` (from the locale, FR-05). |
| EC-22 | `LANG=it_IT.UTF-8` but the locale is not installed (setlocale fails), or `LC_ALL=C` | glibc ignores `LANGUAGE` under the C locale, so English is shown; `i18n::init` reports `LocaleUnavailable` on stderr; `--expect-locale it` fails instead of passing in English (FR-10). |
| EC-23 | `.mo` missing or the executable path unknown | English msgids, stderr notice; the Italian smoke fails naming the first msgid. |
| EC-24 | A translation drops or doubles the mnemonic underscore | `test_catalogs.py` fails; the keyboard smoke would also fail on the mnemonic. |
| EC-25 | A translation drops, renames or adds a placeholder (`{count}`, `{reason}`) | `test_catalogs.py` fails: the placeholder set of msgstr equals that of msgid (every plural form). |
| EC-26 | Word count 0, 1 and 2 | English "0 words", "1 word", "2 words"; Italian "0 parole", "1 parola", "2 parole" (Italian plural rule `n != 1`); all three are rows of the locale check. |
| EC-27 | "Library" as subtitle and as mnemonic button | Two msgids separated by context (`window subtitle`, `button`); translators see both (FR-04). |
| EC-28 | A msgid whose Italian text equals the English (for example a proper name) | The locale check uses only strings whose Italian differs, so it cannot pass in English by accident. |
| EC-29 | A `gettext` call with a raw string `r"..."`, a `concat!` or a non-literal argument | Not extracted by `xgettext`; the source scan in `test_catalogs.py` rejects it. |
| EC-30 | Template out of date after a code change | Catalog gate fails until `po/update-pot.sh` is run and the `.po` files are complete (FR-09). |
| EC-31 | A `.mo` file added to git | `test_packaging.py` fails (0 tracked `.mo` files, NFR-06). |

**Shell, smoke and build**

| ID | Scenario | Expected behaviour |
|----|----------|-------------------|
| EC-32 | Empty shelf after the split | Status shows the translated "Create your first book."; English smoke stdout identical to before the split (NFR-08). |
| EC-33 | `--keyboard-smoke` given an existing directory | Exit 1 with usage text; nothing is read or written there. |
| EC-34 | Autosave fires while the keyboard smoke types | Focus stays in the `GtkTextView` (report shows no focus change) and status reaches saved (vision P5). |
| EC-35 | The keyboard smoke waits for a line that never comes (action broken, accelerator removed) | Fails after 5 s naming the action; the app process is killed in a `finally` block so CI does not hang (NFR-09). |
| EC-36 | Fixture feature in a production build | Application default features are empty and the Flatpak builds with `cargo build --frozen` and no `--features`; `test_flatpak.py` pins that. |
| EC-37 | Cargo feature unification: `--workspace` test enables a feature that the no-feature build lacks | No-feature and all-feature tests are separate invocations and separate CI steps (FR-21). |
| EC-38 | An optional feature (or the application's forward) enables another optional feature | `test_features.py` fails naming both (FR-20). |
| EC-39 | Advisory database unreachable, or a new advisory against an existing dependency | `cargo-deny` fails and the workflow is red; an exception is a dated `ignore` entry in `deny.toml` with a reason, reviewed by the owner, never `continue-on-error`. |
| EC-40 | `gettext-rs` build script tries to build bundled gettext in the offline Flatpak | The local check showed `gettext-system` skips the bundled `gettext-1.0.tar.xz` on glibc and builds offline from a vendor directory; the first `flatpak.yml` run on the feature branch is the proof inside the GNOME 50 SDK. If it fails, S2 stops and the feature choice is revisited. |
| EC-41 | The Platform has no Italian locale data in CI | The Flatpak Italian smoke fails (not skipped) until the workflow installs it; recorded under OQ-05 and OQ-10. M3 found Italian runtime data through the Locale extension, which makes this unlikely but does not prove the app's catalogs load. |
| EC-42 | A recovery keeps 1 or 2 files (`RecoveryOutcome::KeptBoth`) | One `ngettext` msgid pair: English "Your version of 1 file was kept…", "Your versions of 2 files were kept…"; Italian "La tua versione di 1 file è stata conservata…", "Le tue versioni di 2 file sono state conservate…" (`n != 1`). Both counts are rows of the locale check. |
| EC-43 | A damaged book row | The `{id}` placeholder is replaced after lookup by the first eight characters of the UUID; the text holds no path, file name or full UUID in either language, as `library_text.rs` tests today. |

### 6.2 Spec Impact

The trigger in `spec-impact-trigger.md` fires: M2 changes user-visible text (every string goes through catalogs, the desktop and AppStream entries gain Italian text for the description), adds a public on-disk contract (`library.toml`) and adds enumerated dependencies (`gettext-rs`, `cargo-deny`). This project has no spec canon: `docs/canon/spec/` does not exist (`docs/canon/` holds only the product vision, the narrative and the UI bible). Under `spec-impact-trigger.md` §5.2 a delta needs a slice to transcribe `old:` from, so no delta is written. Canon gap for the orchestrator to record in section 8: domains `localization`, `library-settings` and `build-and-audit` have no slice.

```yaml
spec-deltas: []
```

### 6.3 Help Impact

The project has no user help set: `AGENTS.md` declares no `help-root` and no `docs/help/` directory exists, so no existing page can go stale. No help-impact entry applies.

---

## 7. Test Strategy

<!-- Section 7.3 is initially written by sp-pm.
     Sections 7.1 and 7.2 are written by sp-qa.
     sp-qa enriches 7.3 but does not remove existing tests. -->

### 7.1 Unit tests

<!-- OWNER: sp-qa. Which units need new tests? What behaviour must be covered? -->

- [ ] `FeatureRegistry::compiled` — with no optional feature the descriptor slice is empty (EC-02); with `--features fixture` it holds exactly one descriptor with id `fixture`, default off, two actions, platforms GnomeDesktop and Android. Failure path: `get("not-a-feature")` is `None`. Run in three invocations (`--no-default-features`, `--features fixture`, `--all-features`); the fixture assertions are `#[cfg(feature = "fixture")]`, the empty-registry assertions `#[cfg(not(feature = "fixture"))]`. (FR-11, FR-19, FR-21)
- [ ] `FeatureRegistry::get` and `is_enabled` — `get("fixture")` returns the descriptor and `is_enabled` is false for a default `FeatureStates`; failure paths: an ID stored as `true` in the states but not compiled in (newer build or feature omitted, EC-02, EC-04) is not enabled, and an empty or uppercase ID is `None`. (FR-11, FR-14)
- [ ] `FeatureStates::enabled` and `Default` — a default state reports false for every ID, including IDs never seen; after loading `[features] fixture = true` it reports true for `fixture` and false for a different ID. (FR-13)
- [ ] `FeatureStates::set` — happy path: `set(registry, "fixture", true)` then `enabled("fixture")` is true, `set(..., false)` returns it to false. Failure paths: an ID not compiled in returns `Error::UnknownFeature` and the state is byte-equal to before (EC-10); a retained unknown ID (`future-thing = true`) is neither dropped nor changed by setting `fixture`; the error text contains no feature list. Fixture-dependent assertions need `--features fixture`; the unknown-ID assertion runs in every configuration. (FR-14, FR-18)
- [ ] `FeatureRegistry::offered_actions` — fixture off: empty (FR-17); fixture on, GnomeDesktop: `fixture-first` then `fixture-second` in descriptor order; fixture on but platform not in the descriptor (a test-local descriptor with only `Android`, asked for `GnomeDesktop`, EC-05): empty while the stored flag stays true; no optional feature compiled: empty even when the states say `fixture = true` (EC-02); a feature with no actions yields nothing and does not panic. (FR-17, FR-25)
- [ ] `validate` — a valid descriptor set returns `Ok`; one case per `DefinitionFault`: `InvalidId` (uppercase, leading digit, empty, 65 bytes, underscore), `DuplicateId`, `NoPlatform`, `InvalidActionName`, `DuplicateAction` (same name in two features), `MissingAccelerator` (empty string), `DuplicateAccelerator` (equal to another action and equal to the reserved `<Alt>Left`), `EmptyText` (empty label, description or action label). Each returns the first fault in descriptor order and names the offending ID or action (EC-13). Boundary: 64-byte ID is accepted. (FR-25)
- [ ] `features::fixture::DESCRIPTOR` — `validate(FeatureRegistry::compiled().descriptors(), &["<Alt>Left"])` is `Ok`; both fixture actions have non-empty accelerators (`<Primary><Alt>1`, `<Primary><Alt>2`) and the descriptor has default-off semantics through `FeatureStates::default`. Under `--no-default-features` the same test compiles to nothing and the descriptor symbol is absent. (FR-19, FR-25)
- [ ] `Library::library_state`, missing file — returns `LibraryState::default()`, every compiled feature off; the library directory listing (names and modification times) is identical before and after the call, and neither `library.toml` nor `.library-lock` exists (EC-01). (FR-13)
- [ ] `Library::library_state`, valid files — `schema_version = 1` alone gives every feature off (EC-03); `schema_version = 1` plus `[features] fixture = true` gives fixture enabled; a retained unknown ID (`future-thing = false`) is kept in the `FeatureStates`. (FR-12, FR-14)
- [ ] `Library::library_state`, invalid content — each of these returns `Error::InvalidRegistry`: zero-byte file (EC-03), invalid TOML, bytes `0xFF 0xFE` (not UTF-8), missing `schema_version`, `schema_version = 0`, `schema_version = 2`, an unknown top-level key (`theme = "dark"`), a non-boolean feature value (`fixture = "yes"`, `fixture = 1`) (EC-06). For every case: the file bytes (SHA-256) are unchanged after the call, no lock file is created, and the error's `Display` and `Debug` contain no parser text, no line number and no path (security-baseline error exposure; FR-15). Table-driven.
- [ ] `Library::library_state`, non-regular file — a symlink to a valid `library.toml` elsewhere, a symlink to a missing target, a directory and a FIFO (created with `mkfifo`, read guarded by a 5 s watchdog thread so a regression fails instead of hanging) all return `InvalidRegistry`; the symlink target bytes are unchanged and the FIFO is never opened for reading as text (EC-07). (FR-15)
- [ ] `Library::save_library_state`, happy path — from no file, `set fixture true` then save creates `library.toml` containing `schema_version = 1` and `fixture = true`, creates `.library-lock`, leaves no temp file in the root, and a fresh `library_state()` equals the saved state. A second save with unchanged state succeeds without an external-change error (baseline replaced by the written bytes) and leaves identical bytes. (FR-12)
- [ ] `Library::save_library_state`, unknown IDs and ordering — start from a file with `zeta = true`, `future-thing = false` and a comment line; set `fixture` and save; the written file keeps both unknown IDs with their values, keys are sorted, the comment is gone (EC-04, documented). A build with no optional feature (EC-02) saves a file whose IDs are all unknown and returns the same bytes semantically. (FR-14)
- [ ] `Library::save_library_state`, external change — after reading: (a) overwrite the file with different valid bytes, (b) delete it, (c) when it was absent at read, create it. Each returns `Error::ExternalChange` (EC-20), the external bytes are kept, and no temp file remains (EC-16, EC-17). After re-reading, the same change saves successfully. (FR-12, FR-16)
- [ ] `Library::save_library_state`, damaged disk file — the file is made invalid after read (invalid TOML, then `schema_version = 2`): save returns `InvalidRegistry`, bytes unchanged (hash equal), in-memory state untouched (EC-09, NFR-07). A `.library-lock` that is a symlink or a directory returns `InvalidRegistry` before anything is written, and `library_state()` still reads (EC-08). (FR-15)
- [ ] `Library::save_library_state`, I/O failure — on a read-only root (permissions 0500, skipped when the test runs as root, reported as skipped-by-precondition not green) save returns `Error::Io`, an existing `library.toml` keeps its bytes, no temp file is left, and after restoring permissions the same state saves successfully because the baseline was not updated (EC-11). (FR-12, NFR-07)
- [ ] `Library::save_library_state`, interruption at each write step — with a test seam that fails after each of: temp write, temp fsync, rename (persist), directory sync (see OQ-23), the library is left with either the complete old file or the complete new file, never a truncated one; `library_state()` succeeds after every injected failure; a stray temp file left in the root by a simulated crash is ignored by `library_state` and by `Library::list` (EC-12). (NFR-07, FR-12)
- [ ] `Library::save_library_state`, locking — a test thread holds an exclusive `flock` on `.library-lock`: a save from another handle blocks (does not return within 200 ms) and completes after the lock is released; the lock is released when the save returns, including on the error paths above (a following save is not blocked); a lock file left by a finished process is reused (EC-18). (FR-16)
- [ ] `Library::save_library_state`, concurrency — two `Library` handles on the same root read the same state; two threads set different features (`fixture` and a test-local ID kept as unknown) and save at once: the result is either both changes in the final file, or exactly one `Ok` and one external-change error with the file holding the first writer's change; never a lost update and never a corrupt file. Repeated 50 times with a barrier to vary interleaving (EC-15). (FR-16)
- [ ] `Library::save_library_state` and the per-book lock — a chapter save that holds the per-book `.write-lock` runs concurrently with a registry save; both finish within a timeout, no deadlock, neither blocks the other (EC-19). (FR-16)
- [ ] `Library::list` and `Library::open` — with `library.toml`, `.library-lock` and a stray temp file in the root, `list` returns only the real books and `open` still works; `Library` keeps its root so `library_state` reads `<root>/library.toml` for a root given with and without a trailing slash and for a relative path. Failure path: a root that is a file is rejected as before. (FR-12; OQ-08)
- [ ] `Error::InvalidRegistry` and `Error::UnknownFeature` — the exhaustive `kind` match and the hand-listed variant tests in `error.rs` gain both; `Display` is the fixed text of 5.2.2, with no fields, no path and no parser text; both are `Debug`-printable without leaking a path. (FR-18)
- [ ] `ui::i18n::language_tag` (GTK-free, application test) — table: `it_IT.UTF-8` to `it-IT`, `en` to `en`, `en_US.UTF-8` to `en-US`, `de_DE.UTF-8` to `de-DE` (EC-21), `sr_RS@latin` to `sr-RS`, `C`, `POSIX` and the empty string to `en`. Failure paths: `_`, `it_`, `_IT` and a non-ASCII string return without panicking and return `en` (OQ-24 records that the parent text does not state this). (FR-05)
- [ ] `ui::error_text::message` (GTK-free application test, English, no catalog bound) — constructs one value of every `stesura_core::Error` variant including `InvalidRegistry` and `UnknownFeature` and asserts a non-empty message that contains none of: `Io(`, a variant name such as `ExternalChange`, `{`, a path separator, the constructed IO error's text, a UUID; the listing of constructed variants equals the variant list of `error.rs` (the match has no wildcard, so adding a variant breaks the build, FR-02). Replaces the three tests of `error_text.rs` on main (`every_variant_has_its_own_english_and_italian_message`, which lists only 12 of the 19 variants, `new_document_format_errors_name_cause_and_safe_state_without_paths` and `io_message_never_carries_the_source_text`); each removed test is named against its replacement in the task notes, and the "Nothing was changed." safe-state wording of the seven M4 messages is kept as an assertion. (FR-02, FR-18)
- [ ] `ui::library_text` (GTK-free application test, English, no catalog bound) — replaces the five pair tests on main, each named against its replacement: every `DamageReason` and `RecoveryOutcome` text is non-empty; damaged texts contain the first eight UUID characters, not the full UUID, differ per reason and end with "Nothing was changed." (EC-43); `KeptBoth` for 1 and 2 gives different texts and the 2 text contains "2" (EC-42); no text contains `/`, `\` or `.toml`; no `{id}` or `{count}` is left unsubstituted. (FR-01, FR-03)
- [ ] `ui::feature_actions::FeatureAction::from_name` — returns `Some` for `fixture-first` and `fixture-second` under `--features fixture` and `None` for `""`, `"win.fixture-first"` and an unknown name; `every_offered_action_has_a_handler` asserts `from_name` is `Some` for every action of a registry with every feature enabled (EC-14), and `validate(compiled descriptors, SHELL_ACCELERATORS)` is `Ok`. Under `--no-default-features` the registry is empty and the test passes vacuously but still compiles (EC-02). (FR-17, FR-25)
- [ ] `SHELL_ACCELERATORS` — contains `<Alt>Left` and equals the set of accelerators the window registers (single constant used by both the registration code and the test); a fixture action whose accelerator equals a shell one fails `validate` (EC-13). (FR-25)
- [ ] `ui::smoke::locale_check` table (GTK-free data test) — every entry's expected Italian text differs from its English msgid (EC-28), covers one plain msgid, one context msgid (`window subtitle` "Library" and `button` "_Library", EC-27) and plural counts 0, 1 and 2 (EC-26), and each expected string contains no placeholder left unsubstituted. Failure path: an entry whose Italian equals its English makes the test fail naming the msgid. (FR-10, FR-03)
- [ ] `tests/test_features.py` — passes on the repository manifests (core `default = []`, `fixture = []`; application `default = []`, `fixture = ["stesura-core/fixture"]`); fixture manifests in a temp directory: feature A enabling B fails naming both (EC-38), the application forwarding only its own core counterpart passes, a non-empty `default` list fails, a feature enabling a dependency's feature of another optional feature fails. (FR-20)
- [ ] `tests/test_catalogs.py` template gate — regenerating into a temp file equals the committed `stesura.pot` ignoring `POT-Creation-Date`; a source tree copy with an added `gettext("New text")` fails reporting an out-of-date template (EC-30); the error-message table msgids and the smoke texts are present in the template (FR-06). (FR-06, FR-09)
- [ ] `tests/test_catalogs.py` completeness gate — mutated copies of `it.po` and `en.po` fail when: an entry is untranslated, an entry is `#, fuzzy`, a plural form is missing (Italian needs `nplurals=2; plural=(n != 1);` and two forms), the Italian metainfo description msgid is untranslated (FR-07). The failure message names the entry. (FR-09, FR-07)
- [ ] `tests/test_catalogs.py` consistency — placeholder set of msgstr equals msgid's, per plural form (`{count}`, `{reason}`, `{title}`), mutated copies that drop, rename or add one fail (EC-25); a msgid with one underscore must have exactly one underscore in msgstr (EC-24); the two "Library" entries carry distinct `msgctxt` (`window subtitle`, `button`) (EC-27); no msgid appears in two different roles without a context. (FR-04)
- [ ] `tests/test_catalogs.py` source scan — over the application sources, excluding `ui/i18n.rs`, catalogs, tests and the core fixture path, it fails on: a `tr(` call, `Message {` with `english`/`italian`, a string literal passed to a widget text setter (`set_label`, `set_title`, `set_tooltip_text`, `set_placeholder_text`, `set_subtitle`, accessible label) that is not a gettext call, a raw-string or `concat!` or non-literal argument to `gettext`/`ngettext`/`pgettext` (EC-29), and `+` or `format!` joining two gettext results (FR-04). Each failing case is a mutated source fixture; the real tree reports 0 hits (NFR-01). (FR-01, FR-04)
- [ ] `tests/test_packaging.py` additions — staged file list contains `share/locale/it/LC_MESSAGES/stesura.mo` and `share/locale/en/LC_MESSAGES/stesura.mo` and the merged desktop and metainfo files; `git ls-files` has 0 `*.mo` (EC-31); a staged list without the `.mo` files fails (FR-29); `install.sh` with a staging prefix writes only under the prefix (compare a before/after tree of the surrounding temp directory) and exits non-zero naming `msgfmt` when it is removed from `PATH`, leaving no partial `.mo`; every pre-existing assertion text is still present (diff against the milestone start). (FR-08, FR-29, NFR-06)
- [ ] `tests/test_packaging.py` workflow contract — parses `.github/workflows/application.yml`: both `push` and `pull_request` path filters contain `po/**`, `deny.toml`, `flatpak/**` and `tests/**` (covering `keyboard_smoke.py`); neither contains `docs/**` or `**.md` (FR-27); apt step lists `gettext` and `xdotool`; the counted core floor is at least 402 (OQ-14); the deny step exists, runs `cargo deny --locked check advisories bans licenses sources` and has no `continue-on-error` (EC-39); the no-feature and all-feature workspace test steps are separate steps (EC-37). A mutated workflow copy missing any of these fails. (FR-21, FR-22, FR-26, FR-27)
- [ ] `tests/test_flatpak.py` additions — manifest has `"separate-locales": false`; `finish-args` equal the pinned list (0-line diff, NFR-05); no `--features` and no `--all-features` in any build command and the cargo build uses `--frozen` (EC-36); build commands pinned exactly, none removed. (FR-08, FR-29)
- [ ] `tests/keyboard_smoke.py` report waiting (pure Python, host-runnable) — against a temp report file: finds the next expected line after the stored offset and skips repeated `focus` lines; times out after 5 s with a message naming the missing action and exits non-zero (EC-35); the app process is terminated in a `finally` block even when the wait raises; refuses a library directory that already exists (EC-33); a line split across two reads is not misparsed. (FR-24, NFR-09)
- [ ] `container/smoke-test.sh` contract — the script's tool list contains `msgfmt`, `xgettext` and `msgmerge`, and `container/Containerfile` installs `gettext`; a run with a `PATH` that hides `msgfmt` exits non-zero naming it (the container workflow is the proof for the image itself). (FR-28)
- [ ] `cargo tree -p stesura-core` check (run in CI beside the core steps; host-runnable) — 0 hits for gtk, gio, glib, libadwaita, gettext-rs, with default features and with `--all-features` (NFR-04, FR-11); `cargo check --target aarch64-linux-android -p stesura-core` exits 0 where the target is installed (CI). (NFR-04)

### 7.2 Integration tests

<!-- OWNER: sp-qa. -->

- [ ] Core crate feature matrix — `cargo test --locked -p stesura-core --no-default-features` (core alone), `-p stesura-core --features fixture` (each optional feature alone) and `-p stesura-core --all-features` pass; counts: no-feature run reports at least 402 plus the registry tests that need no feature, 0 ignored; each run is its own CI step reported separately (EC-37). Error scenario: a deliberately broken fixture-only test fails only the fixture step and leaves the no-feature step green, proving the runs do not mask each other. (FR-19, FR-21, FR-22)
- [ ] Workspace no-optional-feature build — `cargo build --locked --workspace --no-default-features` and `cargo test --locked --workspace --no-default-features` pass as their own invocations before and independent of `--all-features`; the application with no feature has an empty registry and registers no feature action (EC-02). Error scenario: a `cfg(feature)` leak (fixture symbol referenced without its cfg) fails this step at compile time. (FR-19, FR-21, MC-02)
- [ ] Registry on a real library with books — a temp library with two synthetic books and a stray temp file: toggling `fixture` off and on through `save_library_state` leaves the whole `books/` tree byte-identical (hash of every file) and `Library::load` of each book returns the same text before and after; `offered_actions` is empty while off and contains both actions while on (P6: hide actions, never content). Error scenario: the same run with a damaged `library.toml` still lists and loads every book. (FR-17, FR-15)
- [ ] `--smoke` in the English locale — stdout equals the golden pre-split stdout line for line (0 diff lines; the golden is captured at the start of S1a, see OQ-25) after S1a, again after S3, and again at the end; exit 0. Error scenario: removing one smoke line in a mutated build makes the diff step fail naming the first differing line. Empty shelf (EC-32): the status line reads "Create your first book." in the same stdout. Also runs with `LANGUAGE=de LANG=de_DE.UTF-8` and prints the same English lines (EC-21). (FR-23, FR-01, NFR-08)
- [ ] `--smoke` structure check (CI shell step) — `wc -l src/ui*.rs src/ui/**/*.rs` shows no file above 400 lines; a function-length check finds none above 80 lines (NFR-03 is [ASSUMED]; report the measured maximum); `i18n`, `style`, `library_view`, `editor_view`, `window` and `smoke` exist as modules; `const APP_ID` is in `src/ui.rs` and `python3 tests/test_packaging.py` APP_ID check passes. Error scenario: moving `APP_ID` out of `ui.rs` makes the packaging test fail. (FR-23, NFR-03, NFR-08)
- [ ] Italian smoke, success — catalogs compiled with `msgfmt` into `target/share/locale`, then `LANGUAGE=it LANG=it_IT.UTF-8 stesura --smoke --expect-locale it` exits 0 and prints `Locale smoke: it, <N> strings and plural forms match` with N at least the table size; literal Italian is asserted for the window title, one button, the subtitle versus button contexts, plural 0/1/2 (`0 parole`, `1 parola`, `2 parole`) and one translated error (EC-26, EC-27). (FR-10, FR-03, FR-04, MC-01)
- [ ] Italian smoke, failure modes — each exits non-zero with a message naming the cause, none passes in English: (a) `LC_ALL=C` with `LANGUAGE=it` (EC-22); (b) a locale that is not installed (`LANG=it_IT.UTF-8` without it in `locale -a`) reports `LocaleUnavailable` on stderr (EC-22); (c) `stesura.mo` removed or the executable path unknown, naming the first msgid (EC-23); (d) a msgid deleted from `it.po` before compiling, naming that msgid (FR-01); (e) `--expect-locale de` or no argument after the flag exits 1 with usage text. Also: `--smoke` alone under the same environment still prints English and exits 0 when no catalog exists, with a stderr notice. (FR-10, FR-08)
- [ ] CI step "Italian smoke" precondition — the step runs `locale -a` and fails (does not skip) when no Italian locale is installed; an Italian locale is the first line of the step's log evidence. (FR-10, OQ-10)
- [ ] `--smoke` error text path — the failure smoke (storage failure raised by a fixture) in English and under `--expect-locale it`: the shown text is translated, contains no path, no `Debug` text and no OS error string, and the existing failure surface is unchanged (canon §6.8 banner arrives in M5/M6). (FR-02)
- [ ] Desktop and metainfo generation — `install.sh` run into a staging prefix: `desktop-file-validate` and `appstreamcli validate --no-net` pass on the merged files; `Comment[it]`, `Keywords[it]` and the `xml:lang="it"` description paragraph come from `it.po` (check a literal Italian sentence); English elements unchanged; both English-only templates also validate on their own. Error scenario: `it.po` without the description msgid makes the catalog gate or the generation fail rather than emit an English paragraph under `xml:lang="it"`. (FR-07)
- [ ] Flatpak build and sandbox — offline build with `gettext-rs` 0.9.0 succeeds (EC-40: the local check covered the vendor and offline build on the host only; this run is the first proof in the GNOME 50 SDK, and if it builds bundled gettext the step fails and the feature choice is revisited); the installed app contains `/app/share/locale/it/LC_MESSAGES/stesura.mo` and `.../en/...`; the sandbox smoke with `--env=LANGUAGE=it --env=LANG=it_IT.UTF-8 --expect-locale it` passes; the development bundle contains the catalogs (`separate-locales: false`); `finish-args` diff is 0 lines; 0 network access after `flatpak/prepare.sh` (NFR-05, NFR-06). Error scenario: an image whose Platform lacks Italian locale data fails the sandbox smoke (EC-41), it is never skipped. (FR-08, FR-10, MC-01)
- [ ] Keyboard smoke, all shell actions — `python3 tests/keyboard_smoke.py` under Xvfb in the English locale drives with `xdotool` key events only: create a book (type title, Enter; and Alt+N), open a book (Tab to row, Enter, `page manuscript`), write and autosave (`status saved` after the autosave delay, no `focus` line while typing, EC-34), back to the library (Alt+Left and Alt+L), recover an interrupted save (Alt+R) and postpone it (Alt+C), retry a failed save after an external chapter change (status stays `not-saved`, external bytes kept, Enter on Retry). Each step waits at most 5 s for its report line; after each focus change the report shows `focus-visible true`; every driven control has an accessible name in the English and Italian catalogs (NFR-10). Completes in under 60 s. (FR-24, NFR-09, NFR-10, MC-03)
- [ ] Keyboard smoke, error scenarios — (a) an accelerator removed from a mutated build makes the script fail after 5 s naming that action and the process is killed (EC-35); (b) `--keyboard-smoke` on an existing directory exits 1 with usage text and the directory is untouched (EC-33); (c) a damaged `library.toml` in the seeded library: window opens, shell actions work, the damaged file's hash is identical afterwards, a translated registry message reaches stderr (EC-06, FR-15); (d) the script is run 10 times in a row in CI before it becomes required (NFR-09). (FR-24, FR-15)
- [ ] Keyboard smoke, fixture build — with `--features fixture` and `library.toml` enabling `fixture`: Primary+Alt+1 and Primary+Alt+2 each produce one `action fixture-first` / `action fixture-second` line; with the fixture disabled or the file absent the same keys produce no `action` line within 2 s and the actions are absent from the window (`win.fixture-first` not registered); with a registry-enabled feature on a platform it does not support the keys do nothing (EC-05). Error scenario: an action added to the descriptors without a `FeatureAction` variant fails `every_offered_action_has_a_handler` in the all-features step (EC-14). (FR-17, FR-25, FR-24)
- [ ] `cargo deny` audit — `cargo deny --locked check advisories bans licenses sources` exits 0 on the committed `Cargo.lock`; the `[licenses] allow` list contains only licences found by `cargo deny list` (no unused or wildcard entries); sources allow crates.io only. Error scenarios (run in CI against a temporary copy, never the committed policy): a `deny.toml` copy with `[bans] deny = [{ name = "toml" }]` exits non-zero; a copy whose allow-list omits `MIT` exits non-zero; an `[advisories]` check against an unreachable database exits non-zero and the workflow step is red, not `continue-on-error` (EC-39). (FR-26, NFR-05, MC-03)
- [ ] Application workflow trigger contract — path filters in `push` and `pull_request` cover `po/**`, `deny.toml`, `flatpak/**`, `tests/**`; a docs-only change set matches none of the filters (evaluated by the Python contract test against the YAML). Real trigger proof: the first PR touching `po/it.po` shows the workflow run on that commit (exact-SHA CI evidence, not inferred; a workflow that did not run is not green). (FR-27)
- [ ] Container image workflow — `container.yml` on the pull request builds the image with `gettext`, `container/smoke-test.sh` reports `msgfmt xgettext msgmerge`; `container/common/` shows no diff. Error scenario: the smoke test run against the previous image tag fails naming the missing tool. (FR-28)
- [ ] NFR verification map — NFR-01: `test_catalogs.py` source scan 0 hits + catalog gate 0 untranslated/fuzzy + Italian smoke; NFR-02: counted core floor 402 plus new tests, application at least 11, 0 ignored, all `AGENTS.md` section 5 gates on the exact candidate SHA, complexity disclosed as unmeasured (OQ-17); NFR-03: structure check above; NFR-04: tree and Android checks; NFR-05: cargo-deny and `finish-args` pin; NFR-06: offline Flatpak, 0 tracked `.mo`, `.mo` in sandbox; NFR-07: interruption and damaged-file hash tests; NFR-08: English smoke diff; NFR-09: 10 consecutive runs and 60 s budget (assert the time inside the script and log it); NFR-10: keyboard smoke coverage plus accessible-name check in both locales.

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

<!-- CANON GAP: `docs/canon/ui-design-bible.md` exists, but §6.8 (AdwBanner for I/O errors) and §6.9 (Features page with AdwSwitchRow) describe surfaces delivered by M5 to M8. M2 changes no layout or component: UI rows assert that the current Libadwaita-only chrome (§1 rule 3, §2, §5) and the keyboard and accessible-name rules (§8) hold, not banner or Features-page compliance. -->

| FR | Given | When | Then | Existing tests affected |
|----|-------|------|------|------------------------|
| FR-01 | The application built with the Italian catalog and an Italian locale | the window is presented | every label, tooltip and accessible name comes from `it.po`; chrome stays Libadwaita-only with no hardcoded colour or custom header style (bible §1 rule 3, §2 chrome typeface), and every control keeps an accessible name (bible §8) | `ui.rs` smoke assertions that compare `tr()` with `tr()` |
| FR-01 | The same build in the English locale | the window is presented | the same widgets show the msgid text and the smoke stdout is unchanged |  |
| FR-01 | The source tree | a static scan for `tr(` pairs, `Message { english, italian }` and string literals passed to widget setters runs | it finds 0 hits outside `i18n`, catalogs and tests |  |
| FR-01 | A msgid removed from `it.po` | the Italian smoke runs | the run fails naming the msgid instead of showing English silently |  |
| FR-02 | Every core error variant | its message is requested in Italian and in English | each returns a non-empty translated message with no `Debug` text, and the match has no wildcard arm (adding a variant fails to compile) | The hand-listed error tests in `error_text.rs` |
| FR-02 | A storage failure raised by a fixture | the application shows the failure | the existing failure surface is kept with translated text and no path or internal text in the body (the banner of bible §6.8 arrives in M5/M6) |  |
| FR-03 | A book of 1 word and a book of 2 or 5 words | the corner count text is built in Italian and in English | the singular and plural forms are chosen by `ngettext` and read correctly in both languages; the count label keeps the `type.stats` role (bible §5) |  |
| FR-03 | The count 0 in Italian | the text is built | the Italian plural rule for 0 is applied and the text is grammatical |  |
| FR-04 | The "Library" subtitle and the "Library" mnemonic button | both are translated | each has its own context entry in the catalogs and may differ in Italian; the mnemonic key still activates the button (bible §8 keyboard) |  |
| FR-04 | A search of the sources for translated strings joined with `+` or `format!` | the scan runs | no sentence is assembled from separately translated fragments |  |
| FR-05 | The Italian locale and then the English locale | a new book is created | its manifest language is `it-IT` then `en`, derived from the locale code |  |
| FR-05 | An unknown locale such as C | a new book is created | the language falls back to `en` and creation succeeds |  |
| FR-06 | A clean checkout | the documented extraction command runs | `stesura.pot` is regenerated and contains the msgids of the error table and the smoke texts; git shows no diff when the sources are unchanged |  |
| FR-06 | The git index | it is listed for `*.mo` | 0 files are tracked |  |
| FR-07 | The generated desktop entry and metainfo | they are inspected in Italian and English | Name, Comment, Keywords and the description paragraph carry the catalog text in both languages, and `desktop-file-validate` and `appstreamcli validate --no-net` pass |  |
| FR-07 | The Italian catalog without the description paragraph | the metainfo is generated | the build or catalog gate fails rather than shipping an English paragraph under `xml:lang="it"` |  |
| FR-08 | The Flatpak build | it is installed in the sandbox | `it` and `en` `.mo` files exist in the bound locale directory and the application resolves a msgid through them | `tests/test_flatpak.py` pinned `build-commands` |
| FR-08 | The install script run with a staging prefix | it completes | the `.mo` files appear under the prefix and nothing is written outside it | `tests/test_packaging.py` staged file list |
| FR-09 | A source string added without regenerating the template | the catalog gate runs | it fails reporting an out-of-date template |  |
| FR-09 | A fuzzy entry in `it.po` | the catalog gate runs | it fails naming the entry |  |
| FR-10 | The Italian locale present in the sandbox | the smoke runs with `LANGUAGE=it` | it matches literal Italian text for the window title, one button, the plural count and one error, and exits 0 |  |
| FR-10 | The Italian catalog or locale absent | the Italian smoke runs | it exits non-zero with a message that the locale is missing |  |
| FR-11 | A feature descriptor with ID, label msgid, description msgid, default off and platforms | it is registered | the registry returns it with default state off, and a duplicate ID is rejected with a typed error |  |
| FR-11 | The core crate | its dependency tree is inspected | it contains no gettext, GTK, GIO or GLib crate |  |
| FR-12 | A library with the fixture feature switched on | the state is saved and the library is reopened | `library.toml` holds `schema_version` and the feature as enabled, and the reopened registry reports it enabled |  |
| FR-12 | `library.toml` changed on disk after it was read | a state change is saved | the save is refused with a typed error and the external bytes are kept (no silent overwrite) |  |
| FR-13 | A library with no `library.toml` | the registry is read | every feature is off and the file is still absent afterwards |  |
| FR-14 | A `library.toml` that lists an ID this build does not register | a registered feature is changed and saved | the unknown ID and its value are present unchanged in the saved file and the unknown ID has no effect on behaviour |  |
| FR-15 | A `library.toml` with invalid TOML, an unsupported `schema_version` or a symlink in its place | the library is opened | the session runs with defaults, a typed registry error is available, and the file hash is identical after the session |  |
| FR-15 | The same damaged file | a feature is toggled | the toggle is refused with the typed error and nothing is written |  |
| FR-16 | Two writers that change different features in the same library | both save | the final file holds both changes, or the second writer is refused with a typed conflict, never a lost update |  |
| FR-17 | A fixture feature with two actions, switched off | the action list is built for the window | neither action is registered, shown or bound to an accelerator, and the feature content in the book is unchanged (bible §6.9 intent: switch rows control visibility, vision P6) |  |
| FR-17 | The same feature switched on | the action list is built | both actions are present and reachable |  |
| FR-18 | A corrupt registry and a state change on an unknown feature ID | each error is shown | each has a distinct typed error, a translated message in Italian and English, and an entry in the exhaustive error tests |  |
| FR-19 | The workspace | `cargo build --no-default-features` and `cargo build --features <fixture>` run | both succeed and the fixture descriptor exists only in the second |  |
| FR-19 | The fixture feature | it is omitted | its descriptors, actions and code are absent from the binary and the registry lists no fixture entry |  |
| FR-20 | The Cargo manifests | the dependency-graph check runs | every optional feature lists no other optional feature |  |
| FR-20 | A manifest in which feature A enables feature B | the check runs | it fails naming both features |  |
| FR-21 | The workspace with no optional feature | `cargo test --locked --no-default-features` runs as its own invocation | it compiles and all tests pass |  |
| FR-21 | The all-features test run | it runs in a separate invocation | its result does not mask the no-feature result (two CI steps, each reported) |  |
| FR-22 | A CI run | the matrix completes | jobs exist and pass for core alone, each optional feature alone and all features |  |
| FR-23 | The split source tree | the English-locale smoke runs | its stdout equals the pre-split stdout line for line (0 diff lines) | The three smoke files and `tests/test_packaging.py` (`const APP_ID` location) |
| FR-23 | The listing of `src/ui*` | file and function sizes are measured | no file exceeds 400 lines and no function exceeds 80 lines, and `i18n`, `style`, `library_view`, `editor_view`, `window` and `smoke` each exist as a module |  |
| FR-24 | The application running under Xvfb in CI | the keyboard smoke sends key events for every action the shell has | each action takes effect and the smoke prints a line per action; focus stays in the text during autosave (vision P5), and the Libadwaita focus ring is present on the focused control (bible §8) |  |
| FR-24 | An action whose accelerator is removed | the keyboard smoke runs | it fails naming the action |  |
| FR-25 | The registry with the fixture feature enabled | the test enumerates its actions | each has a key path and the keyboard smoke can invoke it |  |
| FR-25 | An action registered without a key path | the test runs | it fails naming the action |  |
| FR-26 | The committed `deny.toml` | the application workflow runs | a `cargo deny check` step runs and exits 0 on the current lock file |  |
| FR-26 | A dependency with a disallowed licence or a known advisory (fixture lock file) | the audit runs | the step fails and the workflow is red |  |
| FR-27 | A change that touches only `po/it.po` | the pull request is opened | the application workflow runs; the same holds for `deny.toml`, `flatpak/**` and the keyboard-smoke script |  |
| FR-27 | A change to documentation only | the pull request is opened | the application workflow does not run (filters not over-broad) |  |
| FR-28 | The development image and the CI job | `msgfmt`, `xgettext` and `msgmerge` are looked up | all three are found, and `container/smoke-test.sh` reports them |  |
| FR-28 | An image without gettext | the container smoke test runs | it fails naming the missing tool |  |
| FR-29 | The extended contract tests | `python3 tests/test_packaging.py` and `tests/test_flatpak.py` run | both pass and pin the catalog files and build commands, and no pre-existing assertion was removed or weakened (diff reviewed) | Both Python contract tests |
| FR-29 | A staged file list without the `.mo` files | the packaging test runs | it fails |  |
| FR-01 | The Italian locale and a build with the Italian catalog | every control of the library and manuscript pages is inspected for its accessible name | every control has a non-empty accessible name in Italian and in English (bible §8), none is a raw msgid with an underscore or a placeholder such as `{count}`, and the usage text of an unknown argument is the translated text on stderr |  |
| FR-01 | A locale with no catalog (for example de_DE.UTF-8) or a missing `.mo` | the application starts | English msgids are shown, a stderr notice names the missing catalog, the process does not abort, and a new book gets the language `de-DE` (EC-21, EC-23) |  |
| FR-02 | A core error carrying an OS path and OS error text (fixture `Io`) | its message is built in English and Italian | neither text contains the path, the OS error string, `Debug` output or a UUID (security-baseline error exposure) |  |
| FR-03 | A book of 0, 1 and 2 words in English | the corner count text is built | "0 words", "1 word", "2 words" are shown, the count label keeps `type.stats` (bible §5), and the text uses the single translatable pattern for count and save state so the order can differ in Italian (EC-26) |  |
| FR-04 | The Italian catalog | the `button` context "_Library" is read | its msgstr has exactly one underscore, and a mutated catalog with none or two fails the catalog gate; the mnemonic activates the button in the keyboard smoke (EC-24, bible §8 keyboard) |  |
| FR-05 | The locale de_DE.UTF-8 and the locale `sr_RS@latin` | a new book is created | its manifest language is `de-DE` and `sr-RS`; a malformed locale name falls back to `en` and creation still succeeds (OQ-24) |  |
| FR-07 | The Italian catalog with `Comment[it]`, `Keywords[it]` and the description paragraph | the merged files are built and `LANGUAGE=it` is used by the software centre check (`appstreamcli`) | a literal Italian sentence appears in the paragraph under `xml:lang="it"`, and the English-only templates also validate on their own |  |
| FR-08 | The binary run with its locale directory absent | the application starts | English msgids are shown and a stderr notice is printed; nothing is written outside the library and the temp directory (EC-23) |  |
| FR-10 | An environment with `LC_ALL=C` and `LANGUAGE=it` | the Italian smoke runs | it exits non-zero naming `LocaleUnavailable` or the first untranslated msgid instead of passing in English (EC-22); the compared table uses only strings whose Italian differs from English (EC-28) |  |
| FR-10 | The Italian smoke running with the canon-governed chrome | it prints the window title and buttons in Italian | the Libadwaita chrome is unchanged (AdwApplicationWindow with AdwWindowTitle per bible §2), only text differs, and the focus ring still shows on the focused control (bible §8) |  |
| FR-12 | A saved `library.toml` | its bytes are read | they contain `schema_version = 1`, a `[features]` table with sorted keys and no temp file remains; a simulated failure after temp write, after rename and after directory sync each leaves a complete old or new file (NFR-07) |  |
| FR-13 | A library with no `library.toml` and a read-only root | the registry is read | every feature is off, no `library.toml`, `.library-lock` or temp file is created, and no error is raised (EC-01) |  |
| FR-14 | A `library.toml` with `future-thing = true` and a build that compiles in only `fixture` | the registry is read and `fixture` is saved | `future-thing` stays disabled in behaviour (no action, no handler) and is still `true` in the saved file; the same holds for a build with no optional feature (EC-02, EC-04) |  |
| FR-14 | A `library.toml` that holds only unknown IDs and a damaged line after a valid read | a save is attempted | the save is refused with `InvalidRegistry` and the unknown IDs on disk are untouched (EC-09) |  |
| FR-15 | A `library.toml` that is a zero-byte file, a directory, a FIFO or a symlink to a valid file | the library is opened | `InvalidRegistry` is reported, defaults are used, the target of the symlink is not read or changed, the FIFO read does not hang, and the hashes are identical after the session (EC-03, EC-07) |  |
| FR-16 | Two writers that each read the state, and a lock held by a third party | the writers save | the writers wait for the lock, then one succeeds and the other gets the external-change error, or both changes land; a crashed lock holder does not block them (EC-15, EC-18) |  |
| FR-16 | A registry save and a chapter autosave at the same time | both run | both complete, neither blocks the other and focus stays in the text (EC-19, vision P5) |  |
| FR-17 | A build with no optional feature, or a feature enabled for another platform | the action list is built | no feature action is registered or bound, and the stored flag stays true for the other platform (EC-02, EC-05) |  |
| FR-17 | A book with content, and the fixture feature switched off then on | the content is loaded before and after | the text of every chapter is byte-identical and no file under `books/` changed (vision P6) |  |
| FR-18 | A corrupt registry file and an unknown feature ID | the application shows each error in Italian and in English | the two messages differ from each other, contain no parser text, path or feature list, and are the exact texts of `error_text` for `InvalidRegistry` and `UnknownFeature` (the I/O error banner of bible §6.8 arrives in M5/M6) |  |
| FR-19 | The default production build and the Flatpak build commands | the build commands are read | no `--features` or `--all-features` appears and the application default features are empty, so the fixture is not in a shipped binary (EC-36) | `tests/test_flatpak.py` pinned `build-commands` |
| FR-22 | A pull request that touches only `po/it.po` | the workflow matrix runs | the core-alone, fixture-alone, all-features and no-feature steps are each reported; a failure in one is not masked by another (EC-37) |  |
| FR-23 | An empty library | the shell is shown after the split | the status reads the translated "Create your first book." and the stdout equals the pre-split output; the Libadwaita-only chrome, `AdwWindowTitle` and the recovery box are unchanged (bible §1 rule 3, §2, §6.6 minimal bookshelf) (EC-32) |  |
| FR-24 | A damaged `library.toml` in the seeded keyboard-smoke library | the keyboard smoke runs | the window opens and every shell action still responds, the file hash is unchanged, and the failure of a wait names the action and kills the app after 5 s (EC-06, EC-35) |  |
| FR-24 | `--keyboard-smoke` and an existing directory | it is started | it exits 1 with the usage text and the directory is untouched (EC-33) |  |
| FR-25 | The fixture feature switched off | Primary+Alt+1 and Primary+Alt+2 are pressed | no `action` line is reported and the actions are absent; with it on each key reports its action (EC-13, EC-14) |  |
| FR-26 | A temporary copy of `deny.toml` that bans a crate present in the lock file | `cargo deny check` runs on the copy | it exits non-zero, while the committed policy still exits 0; the workflow step has no `continue-on-error` (EC-39) |  |
| FR-27 | The workflow file | its path filters are parsed | `po/**`, `deny.toml`, `flatpak/**` and `tests/**` are in both `push` and `pull_request`, and `docs/**` is in neither (parsed by `test_packaging.py`) |  |

---

## 8. Open Questions

<!-- All agents may append to this section. No agent removes another's entries.
     Mark resolved items with [RESOLVED] and the resolution, do not delete them. -->

- [ ] **OQ-01** — [ASSUMED] Owner decision, unknown feature IDs in `library.toml`: retain and ignore (recommended), written back unchanged, so a file saved by a newer build keeps its settings (FR-14). Alternative, reject, would turn a newer file into a startup failure.
- [ ] **OQ-02** — [ASSUMED] Owner decision, corrupt `library.toml`: run with defaults for the session without writing and report a typed error (recommended); never auto-reset (FR-15; vision D1). Alternative, refuse to start, blocks the author for a non-manuscript file.
- [ ] **OQ-03** — [ASSUMED] Owner decision, translation ownership: the core stores IDs and msgids only (recommended); labels and descriptions are translated in the application, which keeps the core gettext-free (FR-11; NFR-04).
- [ ] **OQ-04** — [ASSUMED] Owner decision, concurrency: a library-level lock for `library.toml` writes (recommended, matches the per-book lock) rather than a documented single-writer assumption (FR-16).
- [ ] **OQ-05** — [ASSUMED] Owner decision, Flatpak runner: the `flatpak.yml` runner stays on `ubuntu-24.04` in M2 and moves to `ubuntu-26.04` only if the Italian-locale check or libintl proves to need it. The recommended answer is to record the mismatch and decide on evidence, not by default. Revision 2026-12-21: M3's publish-offline CI built and ran a GNOME 50 Flatpak on `ubuntu-24.04`, so no runner change is expected.
- [x] **OQ-06** — [RESOLVED 2026-12-21 by the owner-approved local check, replacing the spike] The feature is `gettext-system`; with it 0.7.7 and 0.9.0 build on glibc without a separate libintl and without building the bundled sources, and the vendored offline build works (observed for 0.7.7). Version chosen: 0.9.0 (4.4, OQ-30). Original text: [ASSUMED] The feature flag of `gettext-rs` that selects the system libintl, and whether its build script skips bundled sources on glibc, are unknown; an early CI spike settles it before the migration starts. The GNOME 50 SDK ships `msgfmt`, `xgettext`, `msgmerge` and `libintl.h`.
- [ ] **OQ-07** — [ASSUMED] The fixture feature is a test-only Cargo feature of the core, not shown to authors; real optional features arrive in M8 (Cards) and M10 (Page views). Without it the no-feature build is trivially true.
- [ ] **OQ-08** — [ASSUMED] `Library` gains a `root` field so the root-level `library.toml` has a path; this is a small additive core change.
- [ ] **OQ-09** — [ASSUMED] `library.toml` has `schema_version = 1` and a `[features]` table mapping ID to a boolean; the top level rejects unknown keys while unknown IDs inside `[features]` are retained (OQ-01). Platforms are a set of known platform names, validated when a descriptor is created.
- [ ] **OQ-10** — [ASSUMED] The Italian smoke sets `LANGUAGE=it` with a locale that exists in the test environment, and fails when none does; the assessment could not verify which locales the GNOME 50 Platform ships, so CI establishes it. Revision 2026-12-21: the development host has no Italian locale (C, C.utf8, POSIX only), so no Italian-locale result can be local. M3 found the Platform's Italian data through the Locale extension (VERDICT.md, B-DICT-SOURCE); app `.mo` loading is still unproved.
- [ ] **OQ-11** — [ASSUMED] The English catalog `en.po` is a real file (identity translations plus English plural forms), so a third language can be added the same way and the English text is also reviewable; msgids are English.
- [ ] **OQ-12** — [ASSUMED] The keyboard smoke uses `xdotool` under Xvfb on X11, as the spike does. It does not establish real GNOME Wayland behaviour or Orca access (`AGENTS.md` section 5); those stay with the owner checks.
- [ ] **OQ-13** — [ASSUMED] "Every action the shell has today" means the actions of the current single-chapter shell; actions delivered later each add their own keyboard rows (parent FR-30 is cumulative).
- [ ] **OQ-14** — [ASSUMED] The counted core-test floor in CI rises from 67 to the measured count so deletions cannot hide in the slack: 402 at main 7866a5d (92 when first written). The raise is recorded in `DEVELOPMENT.md`.
- [ ] **OQ-15** — [ASSUMED] `cargo-deny` is installed in CI at a pinned version; it is not part of the offline Flatpak build. The licence allow-list is derived from the lock file at milestone start (MIT/Apache family, Unicode-3.0, Unlicense, GPL-3.0-only own crates) and widened only with a stated reason. Revision 2026-12-21: derive it after `gettext-rs` 0.9.0 is in the lock, which adds MIT (`gettext-rs`, `gettext-sys`, `locale_config`), Apache-2.0 (`temp-dir`) and the `regex` family; `cargo-deny` cannot run on the development host, so its first CI run is the evidence.
- [ ] **OQ-16** — [ASSUMED] The `CLAUDE.md` text about the `gui` feature, `CONTAINER.md` and `README.md` are updated in the same change; their edits are documentation, not a requirement.
- [ ] **OQ-17** — [ASSUMED] Aggregate cyclomatic complexity of `storage.rs` (1,326 lines at 7866a5d, beside nine submodules) and `editing_session.rs` (1,433) has never been measured against the 500-per-file rule; M2 does not claim compliance and keeps registry I/O in its own file (`storage/library_state.rs`).
- [ ] **OQ-18** — [ASSUMED] Parent risk R-18 (branch protection) is only recorded in M2, not resolved; it needs owner action before release.
- [ ] **OQ-19** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] The Features page of Preferences (bible §6.9, `AdwSwitchRow` per feature) and any UI to toggle a feature: M6 to M8 (parent OQ-09). In M2 the registry is exercised by tests and the fixture only.
- [ ] **OQ-20** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] A place for each action in the shortcuts window (named in parent FR-30): it needs the project window of M6. M2 delivers the automated keyboard test and the registry rule that an action has a key path.
- [ ] **OQ-21** — [OUT-OF-SCOPE-FOR-THIS-MILESTONE] Interface languages and dictionaries beyond Italian and English (parent FR-33, phase 15); any real optional feature module (M8, M10, phase 14); format changes (M4); the multi-chapter editor and Enter gestures (M6).
- [ ] **OQ-22** — Vision alignment: no conflict with a non-goal. Bet B2 says features are switchable at runtime and omittable, never per book; the state therefore lives in a library-level file, which matches. A flag for the reviewer only if the owner prefers per-book state.
- [ ] **OQ-23** — [ASSUMED] Interruption tests for `save_library_state` (NFR-07: fault at each write step) need a test seam: `prepared_file` and `sync_directory` are free functions in `storage.rs` and the spec does not name an injection point. sp-qa assumes a private `#[cfg(test)]` hook in `library_state.rs` that fails after a named step, like the one in `journal.rs`. Revision 2026-12-21: on main that pattern is `storage/journal/fault.rs` (`FaultPoint`, `reach`, `fail_at`); `library_state.rs` copies the pattern with its own points (5.1.3). If the architect prefers none, NFR-07 is verified only by read-only-root, stray-temp and process-kill tests. Testability: this blocks the "100% of write steps" reading of NFR-07 until decided.
- [ ] **OQ-24** — [ASSUMED] §5.1.4 defines `language_tag` for well-formed names only. sp-qa assumes a malformed name (`_`, `it_`, non-ASCII) returns `en` without panicking (FR-05 rows, §7.1). Owner or architect to confirm.
- [ ] **OQ-25** — [ASSUMED] NFR-08 and FR-23 require a diff of 0 lines against the "pre-split" smoke stdout but no file holds that baseline. sp-qa assumes S1a captures the English stdout into a committed golden file (for example `tests/golden/smoke-en.txt`) compared by a CI step; without it the check cannot be repeated. Testability-blocking for FR-23 until a place is chosen.
- [ ] **OQ-26** — [ASSUMED] FR-26's negative row ("a fixture lock file with a disallowed licence or advisory") is verified in CI by running `cargo deny` against temporary copies of `deny.toml` (ban a present crate, drop `MIT` from the allow-list), never by committing a vulnerable lock file. The advisory-database-unreachable case (EC-39) is observed on the first CI run that has no network, not simulated.
- [ ] **OQ-27** — [ASSUMED] The path-filter claims of FR-27 are checked by a Python contract test that parses `application.yml` (added to `tests/test_packaging.py`), because a workflow that did not run cannot be asserted from inside itself; the first real PR touching `po/it.po` supplies the exact-SHA evidence. Confirm that extending `test_packaging.py` (not a new file) is the owner's choice.
- [ ] **OQ-28** — [ASSUMED] Mnemonic collisions: `test_catalogs.py` checks the underscore count (EC-24) but cannot know which buttons share a view, so two translations could give the same Alt+key in one view. The keyboard smoke runs in English only. A per-view mnemonic uniqueness check in Italian is not planned for M2 and is recorded as a gap, not a requirement. Confirm.
- [ ] **OQ-29** — [ASSUMED] Rows that need a non-root user (read-only root, unreadable file) are skipped by precondition when the tests run as root (the development container is not root, CI is not root). A skipped-by-precondition test is reported by name and is not counted as green; zero ignored tests (NFR-02) still applies, so the precondition is a runtime early return that logs, not `#[ignore]`.
- [ ] **OQ-30** — [ASSUMED] Architect decision (revision 2026-12-21), for the owner to confirm at the spec gate: `gettext-rs` 0.9.0 with one `unsafe` `setlocale` call in `ui::i18n::init`, documented with a `// SAFETY:` invariant (first statement of `main`, once, before any thread or signal handler), rather than 0.7.7, which exposes the same thread-safety hazard as a safe function (4.4, 5.1.4). Fallback to 0.7.7 only if the 0.9.0 offline vendor build fails, with the reason recorded.
- [ ] **OQ-31** — [ASSUMED] `projected_action::ActionError`'s `Display` texts stay untranslated developer text, because they reach no widget (only the projected-group smoke). If a later milestone shows them to the author, they move to gettext then.
- [ ] **OQ-CANON-GAP** — The bible has no state IDs for the current single-chapter shell (title entry, book list, recovery box, editor status) and §6.8, §6.9 arrive in M5 to M8 (see the CANON GAP comments in §6.1 and §7.3). The UI rows of §7.3 therefore assert Libadwaita-only chrome, the `type.stats` role and the keyboard and accessible-name rules (§8), not banner or Features-page compliance. No canon-absent notice is needed: the bible exists.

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
