I could not save the report to `docs/specs/sp-20261220-translatable-shell-assessment/ui-review.md`. This role has no edit grant and report files are not allowed, so the full text is below for the caller to write. I did not run cargo or any GUI build. GUI facts come from reading `src/` and `.github/workflows/application.yml`.

# UI review: translatable, modular shell (LP M2)

**Scope:** `src/main.rs` (17 lines), `src/ui.rs` (658), `src/ui/{error_text 188, failure_smoke 183, projected_action 183, projected_group_smoke 153}.rs`. There is no `po/` directory and no `deny.toml`.

**Summary:** The shell is a single 658-line file where `Workspace` mixes widget construction, library orchestration, autosave and status wording. Localisation is a hand-rolled EN/IT pair selected by `glib::language_names()`. There is no feature registry or `library.toml` anywhere. M2 is feasible but needs the split first. Gettext lookups must not change smoke output. Every user-facing string sits behind one `tr()` seam, so the swap is mechanical.

## (a) User-visible string inventory

**How strings are produced**
- `tr(en, it)` at `ui.rs:26` returns `&'static str` based on `italian()` (line 20). That function checks only whether the first of `glib::language_names()` starts with "it".
- `tr_message(Message)` at `ui.rs:34` calls `tr` with the pair held in `error_text::Message { english, italian }`.
- `error_text::message(&Error)` is an exhaustive match with no wildcard arm. It has about 14 variant messages (`rg "english:"` gives 15, including the struct field). It deliberately never reads `Display` or `source()`, which keeps OS text and paths out of widgets.

**Production strings**, 28 `tr(` hits in `ui.rs` including the definition:

| Kind | Strings | Where |
|---|---|---|
| Window title | "Stesura" (literal, 3 places) | `ui.rs:293`, `ui.rs:507`, `ui.rs:512` (`WindowTitle` and window titles) |
| Subtitle | Library / Libreria | `ui.rs:293`, `ui.rs:262` |
| Labels | "Book title" (placeholder and accessible label, duplicated), "Your books", "Manuscript" (accessible label) | `build_window` |
| Buttons | `_New book`, `_Cancel`, `_Recover save`, `_Library` (mnemonics); "Retry save" (no mnemonic) | `build_window` |
| Status | "Create your first book.", "Recovery required", "Unsaved changes", "Saved", "Not saved", "words" | `refresh_library`, `update_status`, `schedule`, `flush` |
| Recovery text | explanation paragraph, "interrupted save" notice, "Recovery postponed…", "Interrupted save recovered…", "No interrupted save remains…", "Recovery stopped. The recovery record is retained" | `open_book`, `cancel_pending_recovery`, `recover_selected` |
| Error window | "Cannot open library" | `run` |

**Problems for gettext**
- **Plurals:** the word count is `format!("{} {} · {}", n, tr("words"), tr("Saved"))` at `ui.rs:204`. It is one composed sentence, so it needs `ngettext("{} word", "{} words", n)` with a context for the "Saved" suffix. Italian "parola/parole" needs plural form 1 versus n≠1. This is the only plural case I found.
- **Composed strings:** `"{}: {}"` concatenates a prefix and a message in three places (`ui.rs:~172`, `~246`, `~508`). Prefix and message are translated separately, which gives bad word order in some languages. Use a single translatable `"Not saved: {reason}"`.
- **Book title entry:** the placeholder and the accessible label are two identical `tr` calls (`ui.rs:~303`). Collapse them into one msgid.
- **Wording clash:** "Library" is both a subtitle and a button, with different mnemonics (`_Library`). Use `pgettext` contexts, or you will get conflicting translations.
- **Locale as a language code:** `create_book` derives the book language from `italian()` (`ui.rs:~96`: "it-IT" or "en"). This is data, not UI text. It must not follow gettext's catalog. Take it from an explicit locale source.
- **Shortcuts:** only one accelerator exists, `win.library` bound to `<Alt>Left` (`ui.rs:~452`). There is no shortcuts window or help overlay yet. Mnemonics live inside the label strings, so translators must keep an underscore.
- **Not strings:** `ActionError` Display (`projected_action.rs`) is smoke-only and documented as untranslated.
- **Smoke tests assert against `tr()`:** `failure_smoke.rs` has 9 `tr(` calls and `recovery_smoke` asserts with `tr`, so the tests compare translated output to translated output. They would stay green with a broken catalog. For MC-01, add direct Italian-literal assertions in an Italian-locale run.
- **Hardcoded strings outside `ui.rs`:** `main.rs:7` "Usage: stesura [--smoke]". `data/*.desktop` has `Comment[it]`, and `metainfo.xml` has `<summary xml:lang="it">`. These are hand-written pairs, not gettext. Convert them with `msgfmt --desktop/--xml`. The metainfo description paragraph (`metainfo.xml:10`) has no Italian version.
- **Packaging:** `data/install.sh` installs only the binary, desktop file, metainfo and icons. There is no `share/locale` install, no `msgfmt` step, and `flatpak/` and `container/Containerfile` have no `gettext` or `msgfmt` reference. `.mo` installation is greenfield. `tests/test_packaging.py` and `test_flatpak.py` will need new contract checks.

## (b) Proposed `ui.rs` split

Current `Workspace` has 15 fields and every method touches `self.library`. The split below keeps `Workspace` as the composition owner (AGENTS.md 2.2) and moves behaviour out.

| New module | Owns | Moves from |
|---|---|---|
| `ui/i18n.rs` | `init()` (bindtextdomain, textdomain), `gettext`/`ngettext`/`pgettext` wrappers, book-language helper. Replaces `tr`, `italian`, `tr_message`. | `ui.rs:20-36` |
| `ui/error_text.rs` | Keep as the error-to-msgid map, returning `String` through gettext. Drop the `Message` pair. | existing |
| `ui/style.rs` | `install_style`, `margin` | `ui.rs:272-290` |
| `ui/library_view.rs` | shelf widgets (entry, create button, list, status, recovery box), `refresh_library`, `create_book`, `open_book`, `recover_selected` and the recovery handlers | `ui.rs:57-181` and the shelf half of `build_window` |
| `ui/editor_view.rs` | `TextView`, status, retry, footer, `enter_book`, `update_status`, `schedule`, `flush` (autosave with the 800 ms timeout as a named const) | `ui.rs:183-256` and the editor half of `build_window` |
| `ui/window.rs` | `build_window` (now about 60 lines instead of 200), actions and accelerators, close request, `run` | `ui.rs:291-525` |
| `ui/smoke.rs` | `smoke()`, `recovery_smoke` and the existing smoke submodules | `ui.rs:528-658` |

**Constraints for the split**
- `smoke()` calls `state.entry`, `state.stack`, `state.current`, `state.recovery`, `state.confirm_recovery` and others directly. Moving those fields behind view modules means `pub(super)` accessors or smoke living inside the module. Keep field names and `pub(super)` visibility so the printed smoke lines stay identical. The final `println!` lines are the only contract (`ui.rs:556`, `ui.rs:~650`).
- `flush` holds `current.borrow_mut()` while it calls `library.save` and `update_status`. Preserve that scope when moving (AGENTS.md 2.4).
- `build_window` currently registers closures with the repeated `weak.upgrade()` pattern 7 times. Do not wrap it in a helper that hides ownership (AGENTS 2.3). Local duplication is fine here.

## (c) `--smoke` structure and keyboard smoke

**Current flow** (`ui.rs:528`, `main.rs:6`):
- `adw::init`, tempdir, `NON_UNIQUE` app, `app.register`, `build_window`.
- `create_book` → buffer insert → `flush` → `shelf` → `open_book` → byte-exact UTF-8 check.
- `failure_smoke::run`, `recovery_smoke`, `projected_group_smoke::run`, `window.close()`, then one `println!`.
- Everything is driven by direct method calls or `emit_clicked()`. No key events go through GTK input. The window is built with `present()` under Xvfb and `dbus-run-session`, so there is no AT-SPI bus. CI step "Application smoke" runs `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke`.

**Where a real keyboard smoke fits**
- Add `ui/keyboard_smoke.rs` called from `smoke()` after `projected_group_smoke::run` and before `window.close()`. The window is already presented, so the realised widgets and focus chain exist.
- **Focus path:** after `build_window`, assert `window.focus()` is `state.entry` (`ui.rs:~456` calls `entry.grab_focus`). Then drive `window.child_focus(gtk::DirectionType::TabForward)` and check the order (entry, create, recovery, list). Open a book and assert the editor has focus.
- **Activation path:** `state.entry.activate()` creates a book (`connect_activate`). `create.activate()` and `back.activate()` use the real `clicked` path.
- **Shortcut path:** `gio::ActionGroup::activate_action("library", None)` on the window covers `win.library`. The accelerator binding itself needs `app.accels_for_action("win.library")` equal to `["<Alt>Left"]`. Real key events via `gtk::test_*` need a device and are fragile, so prefer the action route first and add a synthetic `EventControllerKey` with `gdk::Event` later.
- **Mnemonics:** `Label::mnemonic_keyval()` is non-zero for each `with_mnemonic` button, which catches a translation that drops the underscore.
- Run the same smoke twice in CI, once with `LANGUAGE=en_US.UTF-8` and once with `LANGUAGE=it_IT.UTF-8`, then check the Italian run's output.
- **GTK 4.14 host cannot build:** the crate asks for `v4_22` and `v1_9`. I cannot run any of this here. CI on `ubuntu-26.04` is the only verifier.

## (d) Where a feature registry would hide things

- The core registry (library.toml, stable ID, label, description, default off, platforms) belongs in `stesura-core`, GTK-free (CI gate "Core stays GTK-free" already enforces this), with no `gtk` types. The UI composition layer asks it "is feature X enabled" and builds the surface accordingly. Feature modules must not call each other.
- Only one action exists today, `win.library`, plus the accelerators set at `ui.rs:~452` and the buttons in `build_window`. The registry gate therefore has to be at action registration time, with the same condition on the matching accelerator and on the button's visibility. A disabled feature hides its actions but never content (FR-05).
- There are no panes, side panels or menus yet. Panes appear in the `gtk::Stack` (`library`, `manuscript`). Add a place in `window.rs` where feature-owned pages register themselves with the stack.
- Settings persistence: `library.toml` does not exist. `storage::Library` owns the on-disk layout (`books/<uuid>/book.toml`). Add `library.toml` at the library root, written with the same atomic durable write path. Do not hand-roll a second writer in the UI.
- Cargo features: the root crate has no `[features]` and no optional dependencies. The workspace has `stesura-core` and the GUI binary only. Each optional feature needs a Cargo feature, and CI needs a `--no-default-features` build (R-17 in the LP plan).

## Findings by severity

**Critical**
- None in the existing code. M2 cannot be validated on this host (GTK 4.14), and I could not observe any test result.

**Important**
1. `ui.rs` (whole file, 658 lines): `Workspace` mixes widget layout, orchestration, autosave and wording. `build_window` is about 200 lines with 7 near-identical `weak.upgrade()` closures. Fix: the split in (b).
2. `ui.rs:204`: plural-unsafe word count composed from fragments. Fix: `ngettext("{n} word", "{n} words", n)`, with the "Saved" suffix as its own msgid.
3. `ui.rs` (three `"{}: {}"` sites): prefix and message translated separately. Fix: one msgid with a placeholder.
4. `failure_smoke.rs`, `recovery_smoke`: tests assert against `tr()`, so they cannot detect a missing or wrong catalog. Fix: add literal Italian assertions in an Italian-locale run.
5. No `.po`/`.mo`, no packaging or Flatpak step for `msgfmt` or locale install, no LINGUAS or POTFILES list. This is all new work and the contract tests need extending.
6. `ui.rs:~96`: `create_book` ties a book's stored language to the UI locale via `italian()`. Fix: pass it in from a locale setting independent of gettext.
7. No `deny.toml`. The `cargo-deny` step does not exist in `application.yml` and needs adding. The workflow's path filters will also need `po/**` and `deny.toml`.
8. Registry and `library.toml` are absent from `stesura-core`. They have to be built before any hiding logic.

**Suggestion**
- Name the magic numbers: 800 ms autosave, 560 and 720 clamp sizes, 1000×760 window, 6/12/24 spacing.
- Window title "Stesura" appears three times as a literal. Use one constant.
- `Error::MultiChapterUnsupported` is still shown to users, because `Library::save` refuses multi-chapter books. This is current behaviour and does not affect M2.

## What was done well
- `error_text.rs` has an exhaustive match with no wildcard, so a new `Error` variant cannot ship without wording, and it never leaks OS text.
- The GTK-free core is enforced in CI (`cargo tree` gate), which the registry should keep using.
- Smoke covers create, save, reopen, failure and recovery with byte-exact UTF-8, so the split has a real regression net.

## Spec Inputs

**Components and files affected**
- `src/ui.rs` split into the modules in (b). `src/main.rs` usage string. `src/ui/error_text.rs`, `failure_smoke.rs`.
- New: `po/` (POTFILES, LINGUAS, it.po, `.pot`), a core feature module and registry in `crates/stesura-core`, `library.toml` handling in `storage`.
- `data/*.desktop`, `data/*.metainfo.xml` (gettext-driven), `data/install.sh`, `flatpak/io.github.paolo_santucci.Stesura.json`, `container/Containerfile` (`gettext`), `tests/test_packaging.py`, `tests/test_flatpak.py`.
- `.github/workflows/application.yml` (keyboard smoke step, Italian-locale run, `cargo-deny`, `po/**` and `deny.toml` in path filters), `Cargo.toml` (`gettext-rs`, features).

**Patterns to follow**
- One abstraction level per function, guard-clause style, `pub(super)` visibility, `Rc::downgrade` closures as already used.
- Exhaustive `match` with no wildcard (the `error_text` approach) for any new enum that carries wording.
- Core stays GTK-free. The composition layer owns orchestration and feature modules know nothing about one another.
- **Avoid:** composing translated fragments, duplicating one msgid, `tr()` self-comparison in tests, helper wrappers around lock or ownership flow.

**Integration constraints**
- `Library::open(root)`, `create(title, language)`, `list`, `load`, `save`, `has_pending_save`, `recover_pending`. The registry must be a lower-level core contract, not something that calls `Library` internals.
- Smoke stdout lines are the contract (the final `println!` in `smoke`, `failure_smoke`, `recovery_smoke`, `projected_group_smoke`).
- Offline Flatpak build: any new gettext crate must be vendored through `flatpak/prepare.sh`.
- `gettext-rs` needs `libintl` at build time and the system gettext tools in CI images.

**Tech debt that blocks or complicates**
- A 200-line `build_window` and a 15-field `Workspace` with no seams. The split must come first.
- Smoke tests tied to `tr()`. They reach into `Workspace` fields directly.
- No existing locale install path, no `deny.toml`, and no library-level settings file.

**Test coverage baseline**
- All Rust tests are unit tests in `src/`. GUI code has no `#[test]`s and is covered only by the `--smoke` run.
- `error_text.rs` has 3 tests (`#[test]` at lines 152, 169, 177). `stesura-core` CI floor is 67 passing, 0 ignored.
- Python contract tests: `test_packaging.py`, `test_flatpak.py`. No tests for keyboard focus or shortcuts, no locale test, no registry test, and no plural test.
- Nothing was executed in this review. Counts come from reading the workflow and sources.

**Handoff:** the caller needs to write this report to the requested path. Lessons for the evolving-agent store:
- When assessing Stesura GUI, count tr() sites by module and check whether smoke tests assert against `tr()` itself.
- When the workflow asks for a file save, return the content inline since this role has no edit grant.