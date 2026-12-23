# Consolidated assessment: LP M2 Translatable, modular shell

Sources: `ui-review.md`, `core-review.md`, `build-ci-review.md` in this directory (each ends with its own Spec Inputs). Evidence is from reading code and workflows; the core suite was run locally (92 passed, 0 ignored). Nothing in the GUI could be built on this host (GTK 4.14 against the GTK 4.22 floor): every GUI, Italian-locale, keyboard and Flatpak fact is for CI to establish.

## Key findings (deduplicated)

1. **Strings.** About 40 `tr(en, it)` call sites (28 in `ui.rs`, 9 in `failure_smoke.rs`, 2 in `projected_action.rs`, 1 in `projected_group_smoke.rs`), plus 15 `Message { english, italian }` pairs in `error_text.rs` that `xgettext` cannot see. One plural case (word count), three composed "prefix: message" strings, a duplicated msgid (book title placeholder and accessible label), "Library" used as subtitle and mnemonic button (needs `pgettext` contexts), and the book language ("it-IT"/"en") derived from `italian()`: data, not UI text.
2. **Hand-written translations outside the UI.** `data/*.desktop` (`Comment[it]`, `Keywords[it]`), `metainfo.xml` (`xml:lang="it"`, description paragraph has no Italian), `main.rs` usage string. Convert with `msgfmt --desktop/--xml`.
3. **Smoke tests compare `tr()` with `tr()`.** They stay green with a broken catalog. MC-01 needs literal Italian assertions in an Italian-locale run, plus a check that the locale really exists in the Flatpak Platform (else the check silently passes in English).
4. **`ui.rs` is 658 lines, `Workspace` has 15 fields, `build_window` about 200 lines.** The split and the string migration touch the same lines, so they should be sequenced so each string moves once. Proposed modules: `i18n`, `error_text` (kept), `style`, `library_view`, `editor_view`, `window`, `smoke`. The printed smoke lines are the contract; `tests/test_packaging.py` reads `const APP_ID` from `src/ui.rs` and breaks on a careless split.
5. **No registry, no `library.toml`, no `[features]`.** `Library::open` drops the library root, so a root-level file has no path to be named: add a `root` field. The no-optional-feature build is trivially true until a real optional feature exists (M8, M10), so M2 needs a fixture feature to exercise the omission path. Cargo unifies features across workspace members: the no-feature build and test must be separate invocations.
6. **Registry design (core).** New I/O-free module `features.rs` (descriptor with stable ID, default off, platforms; state; action hiding) and `storage/library_state.rs` (read/write `library.toml` with the existing `prepared_file`, `persist`, `sync_directory` pattern; `deny_unknown_fields`, `schema_version`, symlink rejection, parser text dropped). No journal needed for a single-file atomic replace. New typed errors `InvalidRegistry` and `UnknownFeature`; each requires an `error_text` message and entries in the hand-listed error tests. Core holds IDs and msgids, never user-facing English text. `gettext-rs` must stay out of `stesura-core` (GTK-free and Android CI steps).
7. **Gettext in the build.** `gettext-rs` must be vendored for the offline Flatpak (`flatpak/prepare.sh` runs `cargo vendor --locked`). Unknown: which feature flag selects the system libintl and whether its build script skips bundled sources on glibc; settle with an early CI spike. The GNOME 50 SDK ships `msgfmt`, `xgettext`, `msgmerge` and `libintl.h`. `install.sh` must own catalog compilation; `.mo` files are generated, not committed. The Containerfile and CI apt lines need `gettext`; `container/smoke-test.sh` should check `msgfmt`.
8. **CI gaps.** `application.yml` path filters omit `po/**`, `deny.toml`, `flatpak/**`; the counted core-test floor is 67 against 92 actual (25 tests of slack). `cargo-deny` is absent everywhere; licences in the tree are MIT/Apache family plus Unicode-3.0, Unlicense and the project's own GPL-3.0-only crates; policy must allow them. Keyboard smoke precedent exists only in the spike (`keyboard_smoke.py`, xdotool, Xvfb, X11). The Flatpak workflow runs on `ubuntu-24.04` while the application workflow is on 26.04.
9. **Contract tests pin exact sets.** `test_packaging.py` pins the staged file list; `test_flatpak.py` pins exact `build-commands`. Both must be extended in the same change, not loosened.
10. **Complexity.** `storage.rs` (715 lines) and `editing_session.rs` (1,400) have never had their aggregate cyclomatic complexity measured against the 500-per-file rule: do not claim compliance; keep registry I/O in its own file.

## Owner decisions surfaced (to be written as [ASSUMED] in the spec, reviewed at the spec gate)

- Unknown feature IDs in `library.toml`: retain and ignore (recommended) or reject.
- Corrupt `library.toml`: run with defaults for the session without writing (recommended) or refuse to start; never auto-reset.
- Core stores IDs and msgids only (recommended); labels and descriptions are translated in the GUI.
- Library-level lock for `library.toml` writes (recommended, about 10 lines, matches `lock_book`) or a documented single-writer assumption.
- Move the Flatpak workflow runner to `ubuntu-26.04`?

## Spec Inputs (merged)

**Affected:** `src/ui.rs` and `src/ui/*` (split, gettext), `src/main.rs`, `crates/stesura-core` (`lib.rs`, `storage.rs`, new `features.rs`, `storage/library_state.rs`, `error.rs`, `Cargo.toml` features), workspace and application `Cargo.toml`/`Cargo.lock`, new `po/` (`POTFILES.in`, `LINGUAS`, `stesura.pot`, `it.po`, `en.po`), new `deny.toml`, keyboard smoke script, `data/*.desktop`, `data/*.metainfo.xml`, `data/install.sh`, `flatpak/*`, `container/Containerfile`, `container/smoke-test.sh`, `.github/workflows/application.yml` and `flatpak.yml`, `tests/test_packaging.py`, `tests/test_flatpak.py`, `CONTAINER.md`, `README.md`, `CLAUDE.md` (stale `gui` feature text), `DEVELOPMENT.md`.

**Follow:** exhaustive wildcard-free `match` from `Error` to message; atomic write with re-verification; new job gets a new module; extend contract tests rather than loosen them; `install.sh` keeps the explicit staging prefix.

**Avoid:** inline EN/IT pairs and `italian()` sniffing; composed translated fragments; tests that compare `tr()` with `tr()`; committed `.mo` binaries; features depending on each other; auto-resetting a corrupt registry; `gettext-rs` in the core crate.

**Constraints:** GUI is verifiable only in CI; smoke stdout is the behavioural contract; the Flatpak build is offline; core must build for `aarch64-linux-android` and stay GTK-free.

**Coverage baseline:** core 92 passed/0 ignored (floor 67); app 3; Python contract tests 2 + 3; no locale, plural, keyboard, registry or audit tests exist.
