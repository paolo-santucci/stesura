> **⚠ ARCHIVED — NOT current truth.** This document captured state at planning time. Current behavior may have diverged. Consult the current codebase or active spec docs.

# [SP-PLAN] M2 — Translatable, modular shell

```yaml
# metadata
project: stesura
version: 1.0.0
context-priority: high
parent_plan: docs/plans/lp-20261217-stesura-1-0-plan.md
parent_milestone: 2
```

**Date**: 2026-12-21
**Author**: sp-planner
**Status**: archived
**Archived-date**: 2026-12-21
**Spec ref**: `docs/specs/sp-20261220-translatable-shell-spec.md`

---

## 1. Context

This plan implements Milestone 2 of the Stesura 1.0 long-plan (parent FR-03, FR-04, FR-05, FR-30) as specified in the spec revised 2026-12-21 against main 7866a5d: gettext catalogs replace every inline pair (33 `tr()` sites, 19 `Message` pairs, 8 `Text` pairs in `library_text.rs`, desktop and AppStream text), a GTK-free core feature registry persists its state in `library.toml`, `src/ui.rs` (728 lines) is split by responsibility with unchanged smoke output, and a keyboard smoke and a `cargo-deny` audit join the application workflow. Contracts and edge cases are in the spec; inputs are `revision-inputs.md` and `consolidated-inputs.md` (the latter predates M3 and M4; this plan uses the current code). M3 and M4 are merged, so M2 builds directly on main. Work happens on `feature/m2-translatable-shell` with a draft PR into main and no merge. There is no spike branch: the owner-approved local gettext check replaced S0, and what it left open is proven on the feature branch (TASK-12 offline vendor build, TASK-16 Flatpak run).

**What can be verified locally** (Ubuntu 26.04, GTK 4.22.4, libadwaita 1.9.1, rustc 1.100.1): core and application build, tests, Clippy, xvfb smoke and, once TASK-26 lands, the keyboard smoke. Missing: `msgfmt`, `xgettext`, `cargo-deny`, an Italian locale; Flatpak cannot be built. Those results are CI-only. Baselines at 7866a5d: core 402 passed, 0 ignored; application 11 tests; CI counted floor 67.

**Shared tree.** All tasks share one working tree. A wave has at most one Rust-compiling task, except wave 10, whose tasks start from the committed Gate 2 HEAD and build in private copies (rule 8). Gates verify an export of the commits they push (rule 9).

**Delivery.** Planning documents, `STATUS.yaml` and `CLAUDE.md` are not committed. No help-update wave (spec §6.3 has no help impact) and no spec-canon delta (§6.2 is empty).

⚠️ **Spec gaps**: none blocking. Accepted [ASSUMED] answers are kept (OQ-01 to OQ-05, OQ-14, OQ-23, OQ-25, OQ-27). One assumption is added: the GNOME 50 SDK ships the `gettext` command used by the Gate 2 sandbox probe (TASK-14). Spec 4.4 S2 expects the first Flatpak run to prove `.mo` loading; before the string migration it can prove it only through that probe, and the application's own binding is proven at Gate 4. FR-30 shortcuts-window placement is out of scope (OQ-20).

---

## 2. Dependency Graph

```mermaid
graph TD
    T02["TASK-02: S1a: capture the golden smoke stdout, then pure-move split o"]
    T04["TASK-04: S1c: development container gets gettext and its smoke test d"]
    T05["TASK-05: Catalog gate tests: tests/test_catalogs.py (template, comple"]
    T06["TASK-06: Keyboard smoke driver: tests/keyboard_smoke.py (Xvfb, xdotoo"]
    T03["TASK-03: S1b: core feature registry, fixture feature, Cargo features "]
    T07["TASK-07: Gate 1: branch, commits (pure-move split first), draft PR an"]
    T08["TASK-08: Core: Library.root and library_state read path (LibraryState"]
    T09["TASK-09: Feature-graph gate: tests/test_features.py (no optional feat"]
    T13["TASK-13: S2b: po/ skeleton (POTFILES.in, LINGUAS, seed it.po, en.po h"]
    T14["TASK-14: S2c: install.sh catalogs and merged desktop/metainfo; Flatpa"]
    T10["TASK-10: Core: save_library_state (library lock, baseline re-verifica"]
    T12["TASK-12: S2a: gettext-rs in the application crate, i18n::init, langua"]
    T11["TASK-11: CI: path filters, packages, counted floor, feature matrix, g"]
    T31["TASK-31: S1a2: ShelfWidgets and EditorWidgets, build_window split int"]
    T20["TASK-20: S3 lead: error_text returns a translated String; call sites "]
    T22["TASK-22: Workflow contract tests in tests/test_packaging.py (filters,"]
    T15["TASK-15: S5a: feature_actions module registers only offered actions; "]
    T16["TASK-16: Gate 2: push core, CI, tooling, shell restructure and gettex"]
    T17["TASK-17: S3a: library_view strings (12 tr sites), book language from "]
    T18["TASK-18: S3b: editor_view strings (7 tr sites): ngettext word count, "]
    T19["TASK-19: S3c: window strings (3 tr sites)"]
    T21["TASK-21: S3e: smoke texts (11 tr sites in smoke/failure.rs) and the f"]
    T32["TASK-32: S3f: library_text pairs (8 Text pairs) to gettext and ngette"]
    T33["TASK-33: S3 close: delete tr and italian, repository-wide scan"]
    T23["TASK-23: Gate 3: push the string migration; observe application and f"]
    T24["TASK-24: S4a: commit po/stesura.pot from the Gate 3 CI artifact"]
    T25["TASK-25: S5b: Italian locale check table, --expect-locale mode and it"]
    T28["TASK-28: S6: workflows for catalogs, Italian smoke, keyboard smoke (d"]
    T26["TASK-26: S5c: --keyboard-smoke mode and report channel, verified loca"]
    T27["TASK-27: S4b: Italian and English catalogs (it.po complete, en.po ide"]
    T29["TASK-29: Gate 4: push the remaining work, observe Italian and keyboar"]
    T30["TASK-30: Checkpoint: DEVELOPMENT.md entry with CI evidence, final pus"]
    T02 --> T03
    T02 --> T07
    T03 --> T07
    T04 --> T07
    T03 --> T08
    T03 --> T09
    T08 --> T10
    T02 --> T12
    T03 --> T12
    T09 --> T11
    T10 --> T11
    T12 --> T11
    T02 --> T31
    T07 --> T31
    T12 --> T31
    T03 --> T20
    T12 --> T20
    T31 --> T20
    T11 --> T22
    T14 --> T22
    T03 --> T15
    T08 --> T15
    T20 --> T15
    T31 --> T15
    T07 --> T16
    T08 --> T16
    T09 --> T16
    T10 --> T16
    T11 --> T16
    T12 --> T16
    T13 --> T16
    T14 --> T16
    T15 --> T16
    T20 --> T16
    T22 --> T16
    T31 --> T16
    T16 --> T17
    T16 --> T18
    T16 --> T19
    T16 --> T21
    T16 --> T32
    T17 --> T33
    T18 --> T33
    T19 --> T33
    T20 --> T33
    T21 --> T33
    T32 --> T33
    T33 --> T23
    T23 --> T24
    T23 --> T25
    T05 --> T28
    T06 --> T28
    T11 --> T28
    T14 --> T28
    T22 --> T28
    T23 --> T28
    T06 --> T26
    T15 --> T26
    T25 --> T26
    T05 --> T27
    T24 --> T27
    T05 --> T29
    T06 --> T29
    T24 --> T29
    T25 --> T29
    T26 --> T29
    T27 --> T29
    T28 --> T29
    T29 --> T30
```

---

## 3. Execution Waves

### Wave 1 — Pure-move split, container, test drivers

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-02 | S1a: capture the golden smoke stdout, then pure-move split of src/ui.rs into modules (gnome-app-developer) | ✓ | — |
| TASK-04 | S1c: development container gets gettext and its smoke test detects msgfmt, xgettext, msgmerge (infra-ops) | ✓ | — |
| TASK-05 | Catalog gate tests: tests/test_catalogs.py (template, completeness, consistency, source scan) (test-writer-fixer) | ✓ | — |
| TASK-06 | Keyboard smoke driver: tests/keyboard_smoke.py (Xvfb, xdotool, report channel reader) (test-writer-fixer) | ✓ | — |

### Wave 2 — Core feature registry

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-03 | S1b: core feature registry, fixture feature, Cargo features and the two new error variants (rust-engineer) | — | TASK-02 |

### Wave 3 — Gate 1, core read path, po skeleton, packaging

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-07 | Gate 1: branch, commits (pure-move split first), draft PR and first CI run (infra-ops) | ✓ | TASK-02, TASK-03, TASK-04 |
| TASK-08 | Core: Library.root and library_state read path (LibraryState, regular-file check, deny_unknown_fields) (rust-engineer) | ✓ | TASK-03 |
| TASK-09 | Feature-graph gate: tests/test_features.py (no optional feature enables another) (test-writer-fixer) | ✓ | TASK-03 |
| TASK-13 | S2b: po/ skeleton (POTFILES.in, LINGUAS, seed it.po, en.po header, update-pot.sh) (gnome-app-developer) | ✓ | — |
| TASK-14 | S2c: install.sh catalogs and merged desktop/metainfo; Flatpak separate-locales, sandbox catalog proof; contract tests (gnome-app-developer) | ✓ | — |

### Wave 4 — Core save path

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-10 | Core: save_library_state (library lock, baseline re-verification, atomic durable replace, fault seam) (rust-engineer) | — | TASK-08 |

### Wave 5 — Gettext plumbing

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-12 | S2a: gettext-rs in the application crate, i18n::init, language_tag and book_language, main.rs binding (gnome-app-developer) | — | TASK-02, TASK-03 |

### Wave 6 — Shell restructure and CI

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-11 | CI: path filters, packages, counted floor, feature matrix, golden smoke diff, template artifact, cargo-deny and deny.toml (infra-ops) | ✓ | TASK-09, TASK-10, TASK-12 |
| TASK-31 | S1a2: ShelfWidgets and EditorWidgets, build_window split into functions of at most 80 lines (gnome-app-developer) | ✓ | TASK-02, TASK-07, TASK-12 |

### Wave 7 — error_text lead, workflow contract

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-20 | S3 lead: error_text returns a translated String; call sites updated; Message and tr_message removed (gnome-app-developer) | ✓ | TASK-03, TASK-12, TASK-31 |
| TASK-22 | Workflow contract tests in tests/test_packaging.py (filters, packages, floor, separate steps, audit) (test-writer-fixer) | ✓ | TASK-11, TASK-14 |

### Wave 8 — Feature actions

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-15 | S5a: feature_actions module registers only offered actions; SHELL_ACCELERATORS (gnome-app-developer) | — | TASK-03, TASK-08, TASK-20, TASK-31 |

### Wave 9 — Gate 2 (includes the Flatpak catalog proof)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-16 | Gate 2: push core, CI, tooling, shell restructure and gettext plumbing; prove the catalog path in the Flatpak (infra-ops) | — | TASK-07, TASK-08, TASK-09, TASK-10, TASK-11, TASK-12, TASK-13, TASK-14, TASK-15, TASK-20, TASK-22, TASK-31 |

### Wave 10 — String migration (isolated builds)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-17 | S3a: library_view strings (12 tr sites), book language from locale, widget names (gnome-app-developer) | ✓ | TASK-16 |
| TASK-18 | S3b: editor_view strings (7 tr sites): ngettext word count, single status pattern, widget names (gnome-app-developer) | ✓ | TASK-16 |
| TASK-19 | S3c: window strings (3 tr sites) (gnome-app-developer) | ✓ | TASK-16 |
| TASK-21 | S3e: smoke texts (11 tr sites in smoke/failure.rs) and the final usage text of main.rs (gnome-app-developer) | ✓ | TASK-16 |
| TASK-32 | S3f: library_text pairs (8 Text pairs) to gettext and ngettext, {id} placeholder (gnome-app-developer) | ✓ | TASK-16 |

### Wave 11 — Legacy helper removal

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-33 | S3 close: delete tr and italian, repository-wide scan (gnome-app-developer) | — | TASK-17, TASK-18, TASK-19, TASK-20, TASK-21, TASK-32 |

### Wave 12 — Gate 3 (produces the template artifact)

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-23 | Gate 3: push the string migration; observe application and flatpak runs (infra-ops) | — | TASK-33 |

### Wave 13 — Template, Italian locale check, workflows

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-24 | S4a: commit po/stesura.pot from the Gate 3 CI artifact (infra-ops) | ✓ | TASK-23 |
| TASK-25 | S5b: Italian locale check table, --expect-locale mode and its wiring (gnome-app-developer) | ✓ | TASK-23 |
| TASK-28 | S6: workflows for catalogs, Italian smoke, keyboard smoke (default and fixture), Flatpak Italian sandbox smoke (infra-ops) | ✓ | TASK-05, TASK-06, TASK-11, TASK-14, TASK-22, TASK-23 |

### Wave 14 — Catalogs and keyboard smoke mode

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-26 | S5c: --keyboard-smoke mode and report channel, verified locally with the driver (gnome-app-developer) | ✓ | TASK-06, TASK-15, TASK-25 |
| TASK-27 | S4b: Italian and English catalogs (it.po complete, en.po identity plus English plurals) (en-it-software-translator) | ✓ | TASK-05, TASK-24 |

### Wave 15 — Gate 4

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-29 | Gate 4: push the remaining work, observe Italian and keyboard smokes, repeat keyboard runs 10 times (infra-ops) | — | TASK-05, TASK-06, TASK-24, TASK-25, TASK-26, TASK-27, TASK-28 |

### Wave 16 — Checkpoint

| Task | Description | Parallel | Depends on |
|------|-------------|----------|------------|
| TASK-30 | Checkpoint: DEVELOPMENT.md entry with CI evidence, final push and draft PR update (infra-ops) | — | TASK-29 |

---

## 4. Tasks

### TASK-02 — S1a: capture the golden smoke stdout, then pure-move split of src/ui.rs into modules

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-23, NFR-08
**Files in scope**:
- tests/golden/smoke-en.txt (new, captured before any edit)
- src/ui.rs
- src/ui/i18n.rs (new)
- src/ui/style.rs (new)
- src/ui/library_view.rs (new)
- src/ui/editor_view.rs (new)
- src/ui/window.rs (new)
- src/ui/smoke.rs (new)
- src/ui/smoke/recovery.rs (new)
- src/ui/smoke/failure.rs (moved from src/ui/failure_smoke.rs)
- src/ui/smoke/projected_group.rs (moved from src/ui/projected_group_smoke.rs)
**Agent**: gnome-app-developer
**Tech context**: GTK4/libadwaita Rust module split; pure code move; local build and xvfb smoke work on this host

**Description**:
Spec 4.4 S1a. FIRST, on the untouched tree, capture the English smoke stdout byte-exact into `tests/golden/smoke-en.txt` (OQ-25; six `println!` lines today: `ui.rs` 603 and 667, `projected_group_smoke.rs` 50, 113, 151, plus any the run shows). THEN move code only. From `src/ui.rs` (728 lines): `italian`, `tr`, `tr_message` to `i18n`; `install_style`, `margin` to `style`; `RowKind`, `row_kinds`, `is_empty_library`, `refresh_library`, `create_book`, `open_book`, the recovery methods and the 3 unit tests to `library_view`; `enter_book`, `update_status`, `schedule`, `flush` to `editor_view`; `Workspace`, `build_window` (198 lines, moved whole; TASK-31 splits it), `shelf`, shell action, close request and `run` to `window`; `smoke` to `smoke`, `recovery_smoke` to `smoke/recovery.rs`; `git mv` the two smoke files. `ui.rs` keeps `const APP_ID`, the `mod` declarations and the re-exports `run`, `smoke`, and imports `i18n::{italian, tr, tr_message}` privately so `super::italian()` in `library_text.rs` still resolves. `error_text.rs`, `library_text.rs` and `projected_action.rs` are not edited. Allowed changes besides moves: `use` paths and the minimum `pub(super)` visibility. Field names, string literals and control flow do not change.

**Test to write first** (TDD):
```
Red: before the move src/ui/window.rs does not exist. After: `--smoke` stdout diff against tests/golden/smoke-en.txt = 0 lines.
python3 tests/test_packaging.py -> passes (const APP_ID still in src/ui.rs).
wc -l src/ui.rs src/ui/*.rs src/ui/smoke/*.rs -> each <= 400.
cargo test --locked --workspace -> application tests still 11.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] `git diff -M` shows moved blocks, `use` lines and visibility only (reviewed line by line)
- [x] Local gates pass: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] The golden file was produced by the pre-move binary (stated with the command used)
- [x] No file under `src/ui*` above 400 lines
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-04 — S1c: development container gets gettext and its smoke test detects msgfmt, xgettext, msgmerge

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-28
**Files in scope**:
- container/Containerfile
- container/smoke-test.sh
- CONTAINER.md
- README.md (container section only)
**Agent**: infra-ops
**Tech context**: Container image packages; shell smoke test; container/common is a submodule and is never edited

**Description**:
Add the `gettext` package to `container/Containerfile` (`xdotool` and `xvfb` are already there) and `msgfmt xgettext msgmerge` to `CC_EXTRA_TOOLS` in `container/smoke-test.sh`; keep `CONTAINER.md` (tables and sections listed in `container/common/RULES.md` section 12) and the README container section in sync. No change under `container/common/`. Run `shellcheck container/*.sh`, `bash -n` on changed scripts and parse `.github/workflows/container.yml`. The `Container image` workflow on the draft PR is the proof (TASK-07). TASK-14 makes `tests/test_packaging.py` need `msgfmt`, and `smoke-test.sh --project` runs it, so this package must land first.

**Test to write first** (TDD):
```
Host has no gettext, so the negative case is runnable: run the tool-detection loop for CC_EXTRA_TOOLS with the real PATH -> msgfmt reported missing (red); CI image run -> msgfmt, xgettext, msgmerge found.
shellcheck container/*.sh -> 0; bash -n container/smoke-test.sh -> 0; git diff --stat container/common -> empty.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] `container/smoke-test.sh` names the missing tool when one is absent
- [x] `CONTAINER.md` and README container section updated in the same commit
- [x] 0 changes under `container/common/`

---

### TASK-05 — Catalog gate tests: tests/test_catalogs.py (template, completeness, consistency, source scan)

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-01, FR-04, FR-06, FR-07, FR-09, NFR-01
**Files in scope**:
- tests/test_catalogs.py (new)
**Agent**: test-writer-fixer
**Tech context**: Python unittest over .po/.pot files and Rust sources; mutation fixtures in a temp directory

**Description**:
Writes the catalog gate of spec 4.3 and 7.1 before the catalogs exist (TDD red on the real tree is expected and recorded). Checks: (1) template gate, regenerate with `po/update-pot.sh` into a temp file and compare with committed `po/stesura.pot` ignoring `POT-Creation-Date`; (2) completeness, `po/it.po` and `po/en.po` have 0 untranslated and 0 `#, fuzzy` entries, Italian header has `nplurals=2; plural=(n != 1);` and two forms for every plural entry, and the AppStream description msgid is translated; (3) consistency, placeholder set of msgstr equals msgid per plural form, a msgid with one underscore keeps exactly one in msgstr, the two `Library` entries carry distinct `msgctxt` (`window subtitle`, `button`), no msgid appears in two roles without a context; (4) source scan over `src/` excluding `src/ui/i18n.rs`, `src/ui/smoke/locale_check.rs` (literal Italian expectations), the core fixture path and `#[cfg(test)]` modules: 0 hits for `tr(` calls, `Message {` with english/italian, a literal passed to `set_label`, `set_title`, `set_tooltip_text`, `set_placeholder_text`, `set_subtitle`, accessible label that is not a gettext call, raw-string/`concat!`/non-literal arguments to gettext, and `+` or `format!` joining two gettext results. Every rule is also proven by a mutated copy in a temp directory. The script skips the tool-dependent regeneration with a loud message only when `xgettext` is absent on the host and fails on CI. The scan also fails on `Text {` with english/italian and on `italian()` calls (the pairs of `library_text.rs`), and the placeholder set includes `{id}`. The template comparison expects `--add-location=file` references (TASK-13).

**Test to write first** (TDD):
```
Mutated fixtures (run on the host): a copy of it.po with one entry untranslated -> test fails naming the entry; with "#, fuzzy" -> fails naming it; with nplurals=1 -> fails; msgstr dropping "{count}" or "{id}" -> fails; "_Library" msgstr with no underscore -> fails; a source copy containing gettext("a") + gettext("b") -> fails; containing tr("a","b") -> fails; containing gettext(concat!("a","b")) -> fails.
Real tree today (expected red, recorded): po/ missing, tr( pairs present -> the scan reports today's 33 tr() call sites, 19 Message pairs and 8 Text pairs; after S3 and TASK-33 it is 0.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Every rule has a passing positive case and a failing mutated case runnable on the host without gettext tools
- [x] Red status of the real-tree checks and their reasons are recorded in the report
- [x] The file is not pushed before TASK-29 (real-tree checks are red until the catalogs exist)

---

### TASK-06 — Keyboard smoke driver: tests/keyboard_smoke.py (Xvfb, xdotool, report channel reader)

**Wave**: 1
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-24, FR-25, NFR-09, NFR-10
**Files in scope**:
- tests/keyboard_smoke.py (new)
**Agent**: test-writer-fixer
**Tech context**: Python, xdotool under Xvfb (X11, GDK_BACKEND=x11), report-file protocol of spec 5.3; precedent in spikes/native-pagination

**Description**:
Writes the driver of spec 4.3 and 5.1.6 against the report contract of spec 5.3 (the Rust side is TASK-26; both follow the spec, neither imports the other). It creates a temp directory, starts `stesura --keyboard-smoke <tmp>/library <tmp>/report`, finds the window with `xdotool search --sync`, sends key events only, and after each event waits at most 5 s for the expected report line read from its last offset (repeated `focus` lines are skipped, a line split across two reads is not misparsed). Scenario table of spec 5.1.6: create a book (type title, Enter; Alt+N), open a book (Tab, Enter, `page manuscript`), write and autosave (`status saved`, no `focus` line while typing), back (Alt+Left and Alt+L), recover (Tab to recovery row, Enter, Alt+R), postpone (Alt+C), retry a failed save after an external chapter change, and the fixture keys Primary+Alt+1/2 (only with `--features fixture`). The app process is terminated in a `finally` block. The waiting and parsing logic is a separate pure function set with host-runnable unit tests; the end-to-end run is proven by CI after TASK-26. `xvfb-run` and `xdotool` are present on the host, so the end-to-end run can be executed locally once TASK-26 exists.

**Test to write first** (TDD):
```
Host unit tests (no display needed): a report file with lines "focus title-entry","focus title-entry","page library","books 2" and expected next line "books 2" after offset 0 -> found, repeated focus lines skipped; a line written in two chunks "pag" + "e library\n" -> not matched until complete, then matched; expected line absent for 5 s -> raises with a message naming the action and exit code non-zero; app subprocess is terminated when the wait raises; `<library-dir>` that already exists -> script refuses before starting the app (exit 1).
End to end (locally in TASK-26, then CI): xvfb-run python3 tests/keyboard_smoke.py -> exit 0 in under 60 s, one `action`/`page`/`status` line per scenario step.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Host-runnable unit tests for offset reading, repeated-line skipping, timeout message and process cleanup pass
- [x] Every driven control name matches the `set_widget_name` list of spec 5.3
- [x] Not pushed before TASK-29 (the Rust side lands in TASK-26)
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-03 — S1b: core feature registry, fixture feature, Cargo features and the two new error variants

**Wave**: 2
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: no
**Depends on**: TASK-02
**Spec refs**: FR-11, FR-17, FR-18, FR-19, FR-25, NFR-04
**Files in scope**:
- crates/stesura-core/src/features.rs (new)
- crates/stesura-core/src/features/fixture.rs (new)
- crates/stesura-core/src/lib.rs
- crates/stesura-core/src/error.rs
- crates/stesura-core/Cargo.toml
- Cargo.toml ([features] table only)
- src/ui/error_text.rs (two new arms only, in the current `Message` style)
**Agent**: rust-engineer
**Tech context**: I/O-free Rust registry design; Cargo features; typed errors; exhaustive match

**Description**:
Implements spec 5.1.1, 5.1.2 and 5.2.2. `features.rs`: `Platform`, `ActionDescriptor`, `FeatureDescriptor`, `FeatureRegistry::{compiled, descriptors, get, is_enabled, offered_actions}`, `FeatureStates` (unknown IDs retained; `enabled`, `set`), `DefinitionFault`, `validate(descriptors, reserved)`. `features/fixture.rs` (cfg `fixture`): the two-action descriptor. Feature modules never import each other. `lib.rs` (17 lines) gains `pub mod features;`. `error.rs` (231 lines, 19 variants): add fieldless `InvalidRegistry` and `UnknownFeature` with the Display texts of 5.2.2, and extend the exhaustive `kind()` match and the hand-listed tests (`other_errors_have_a_message_without_paths_and_no_source`, `new_variants_are_fieldless_and_path_free`). Core `Cargo.toml` and root `Cargo.toml`: `[features]` as in 5.2.2 (no dependency change; TASK-12 adds gettext-rs). `src/ui/error_text.rs` (233 lines, 19 arms): add the two arms in the current style so the application compiles (TASK-20 rewrites the file). No gettext, GTK, gio or glib in the core. Verify in the four feature configurations, then `cargo build -p stesura`.

**Test to write first** (TDD):
```
FeatureRegistry::compiled(): --no-default-features -> descriptors() is empty; --features fixture -> exactly one descriptor id "fixture", two actions, platforms [GnomeDesktop, Android]; get("not-a-feature") -> None; get("") and get("Fixture") -> None.
FeatureStates::default().enabled("fixture") == false; set(registry,"fixture",true) then enabled == true (fixture build); set(registry,"future-thing",true) -> Err(Error::UnknownFeature) and states unchanged (every build).
offered_actions: fixture off -> []; fixture on, GnomeDesktop -> ["fixture-first","fixture-second"]; test-local descriptor with only Android asked for GnomeDesktop -> []; no optional feature but states say fixture=true -> [].
validate: one case per DefinitionFault (InvalidId for "Bad","1x","","a_b", 65-byte id; DuplicateId; NoPlatform; InvalidActionName; DuplicateAction across two features; MissingAccelerator ""; DuplicateAccelerator equal to another action and to reserved "<Alt>Left"; EmptyText); 64-byte id -> Ok; fixture DESCRIPTOR validates Ok against ["<Alt>Left"].
Error::InvalidRegistry.to_string() and Error::UnknownFeature.to_string() equal the fixed texts, no path or parser text.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] `cargo test --locked -p stesura-core` at least 402 passed plus the new ones, 0 ignored, in each of the four feature configurations
- [x] `cargo tree -p stesura-core` lists 0 of gtk, gio, glib, libadwaita, gettext-rs, with default and `--all-features`
- [x] Public items have Rustdoc with `# Errors` where fallible; no wildcard arm added
- [x] `cargo build --locked -p stesura` and `cargo test --locked --workspace` pass

---

### TASK-07 — Gate 1: branch, commits (pure-move split first), draft PR and first CI run

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-02, TASK-03, TASK-04
**Spec refs**: FR-23, NFR-02, NFR-08
**Files in scope**:
- Git operations only: branch `feature/m2-translatable-shell` from main, commits of the paths owned by TASK-02, TASK-03, TASK-04
- GitHub draft pull request into main
**Agent**: infra-ops
**Tech context**: Git writes, gh CLI, exact-SHA CI evidence; pathspec commits in a shared working tree

**Description**:
Creates `feature/m2-translatable-shell` from main (`git switch -c`; the tree also holds unrelated deleted and untracked planning files, which stay out). Commit 1: TASK-02 only, including `tests/golden/smoke-en.txt` (explicit pathspecs; `git diff --cached -M` reviewed as moves). Commit 2: TASK-03. Commit 3: TASK-04. Never committed: `docs/**` planning files, `STATUS.yaml`, `CLAUDE.md`, `tests/test_catalogs.py`, `tests/keyboard_smoke.py`, and the files of tasks running in the same wave. Before pushing, run the local gates on an export of the new HEAD (rule 9): `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`, core tests in the four configurations, `python3 tests/test_packaging.py`, `python3 tests/test_flatpak.py`. Push without force, open the draft PR into main (not ready, not merged), read the exact-SHA runs of `application.yml`, `container.yml`, `flatpak.yml` and `publish-offline-spike.yml` (triggered by `container/Containerfile`). A red run stops the next gate and reopens the owning task.

**Test to write first** (TDD):
```
git log --stat: commit 1 = renames/moves under src/ui* plus the golden file; commits 2 and 3 = owned paths only.
gh run list --commit <sha> -> each workflow conclusion quoted with URL; a path-filtered workflow is reported "not run".
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Three commits in the stated order; commit 1 is a pure move
- [x] Draft PR open into main, not merged, not marked ready
- [x] Exact-SHA status of every triggered workflow reported
- [x] `origin/main` checked for drift since 7866a5d in `src/`, `crates/`, workflows

---

### TASK-08 — Core: Library.root and library_state read path (LibraryState, regular-file check, deny_unknown_fields)

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-03
**Spec refs**: FR-12, FR-13, FR-14, FR-15, NFR-07
**Files in scope**:
- crates/stesura-core/src/storage.rs
- crates/stesura-core/src/storage/library_state.rs (new)
**Agent**: rust-engineer
**Tech context**: Rust storage layer, serde + toml 0.8, symlink/FIFO-safe reads, parser text dropped from errors

**Description**:
Implements the read half of spec 5.1.3 and 5.2.1. `Library` (`storage.rs` line 113, today `books` only; 1,326 lines) gains a private `root: PathBuf` set in `open` (never derived from `books.parent()`). New `storage/library_state.rs` (declared and re-exported from `storage.rs`): `LibraryState` (features + byte `Baseline` absent|bytes), `features()`, `features_mut()`, private serde shape `LibraryFile { schema_version: u32, #[serde(default)] features: BTreeMap<String,bool> }` with `deny_unknown_fields`, and `Library::library_state()`: `symlink_metadata` first, only a regular file is read, no lock, nothing created, missing file gives `LibraryState::default()`. Any damage (not UTF-8, invalid TOML, missing/unsupported `schema_version`, unknown top-level key, non-boolean value, symlink, directory, FIFO) returns `Error::InvalidRegistry` with parser text dropped. Unknown feature IDs are retained in `FeatureStates`. `Library::list` keeps ignoring `library.toml`, `.library-lock` and stray temp files. Write path is TASK-10. Verify locally with `cargo test --locked -p stesura-core` in the four feature configurations. `prepared_file` and `sync_directory` stay private in `storage.rs`. `storage/journal/lock.rs` is not edited.

**Test to write first** (TDD):
```
Missing file -> LibraryState::default(), all off; directory listing (names + mtimes) identical before and after; library.toml and .library-lock do not exist afterwards.
Table (each -> Err(InvalidRegistry), file SHA-256 unchanged, no lock file, Display/Debug contain no parser text, line number or path): empty file; "not = [toml"; bytes FF FE; no schema_version; schema_version = 0; = 2; theme = "dark" at top level; fixture = "yes"; fixture = 1.
Valid: "schema_version = 1" alone -> all off; plus "[features]\nfixture = true" -> fixture enabled (fixture build); "future-thing = false" retained in states.
Symlink to a valid file, symlink to a missing target, directory, FIFO (mkfifo, 5 s watchdog thread so a regression fails instead of hanging) -> InvalidRegistry; target bytes unchanged.
Library::list with library.toml, .library-lock and stray temp file present -> only real books; root given with and without trailing slash and as a relative path -> library_state reads <root>/library.toml; root that is a file -> rejected as before.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] `Library` stays `Clone`; no change to `books/` handling
- [x] Parser text never reaches `Display`/`Debug` of the error (asserted)
- [x] Aggregate cyclomatic complexity of the new file disclosed or stated unmeasured (OQ-17)
- [x] Prior core tests (402 at 7866a5d) unchanged and passing

---

### TASK-09 — Feature-graph gate: tests/test_features.py (no optional feature enables another)

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-03
**Spec refs**: FR-20
**Files in scope**:
- tests/test_features.py (new)
**Agent**: test-writer-fixer
**Tech context**: Python tomllib over Cargo.toml manifests; fixture manifests in a temp directory

**Description**:
Parses the root and core `Cargo.toml` and fails when an optional feature enables another optional feature, when `default` is non-empty, or when the application forwards anything but its own core counterpart (spec 5.2.2, EC-38). Wired into the workflow by TASK-11.

**Test to write first** (TDD):
```
Repository manifests (core default=[], fixture=[]; application default=[], fixture=["stesura-core/fixture"]) -> exit 0.
Temp fixtures: feature a=["b"] with b optional -> exit 1 naming both a and b; application feature that forwards "stesura-core/other" for a different feature -> exit 1; default=["fixture"] -> exit 1; a feature enabling a dependency's feature that belongs to another optional feature -> exit 1.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Passes on the committed manifests
- [x] Each failing fixture names both features
- [x] No dependency outside the Python standard library

---

### TASK-13 — S2b: po/ skeleton (POTFILES.in, LINGUAS, seed it.po, en.po header, update-pot.sh)

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-06, FR-07, FR-09
**Files in scope**:
- po/POTFILES.in (new)
- po/LINGUAS (new)
- po/update-pot.sh (new)
- po/it.po (new; header plus the one entry "Your books" -> "I tuoi libri")
- po/en.po (new, header only)
**Agent**: gnome-app-developer
**Tech context**: gettext tooling: xgettext keywords gettext/ngettext:1,2/pgettext:1c,2, msgmerge, POTFILES for Rust, desktop and AppStream templates

**Description**:
`POTFILES.in` lists every application source that will hold gettext calls (`src/main.rs`, `src/ui/library_view.rs`, `editor_view.rs`, `window.rs`, `error_text.rs`, `library_text.rs`, `src/ui/smoke.rs`, `smoke/recovery.rs`, `smoke/failure.rs`) and the desktop and metainfo templates; not the core fixture, not `projected_action.rs` or `smoke/projected_group.rs` (no author-visible string). `update-pot.sh` runs `xgettext` with the keywords of spec 4.3 and `--add-location=file` (so line moves do not stale the template), `--language=Rust` when the tool is GNU gettext 0.24 or newer, else `--language=C`, then `msgmerge --update` per `LINGUAS` entry; it exits non-zero naming a missing tool. The seed entry exists so the Gate 2 Flatpak run can prove catalog loading. The README "Translations" section is written by TASK-30, because TASK-04 changes the README and Gate 1 stages it in this wave. The host has no gettext tools: extraction is first proven by the artifact step of TASK-11 on CI.

**Test to write first** (TDD):
```
Host: po/update-pot.sh -> non-zero exit, stderr names xgettext (negative proof); bash -n and shellcheck -> 0.
Every path in POTFILES.in exists; po/LINGUAS == "it\nen"; both .po headers carry the plural rule.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] No `.mo` file committed

---

### TASK-14 — S2c: install.sh catalogs and merged desktop/metainfo; Flatpak separate-locales, sandbox catalog proof; contract tests

**Wave**: 3
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: —
**Spec refs**: FR-07, FR-08, FR-29, NFR-05, NFR-06
**Files in scope**:
- data/install.sh
- data/io.github.paolo_santucci.Stesura.desktop
- data/io.github.paolo_santucci.Stesura.metainfo.xml
- flatpak/io.github.paolo_santucci.Stesura.json
- .github/workflows/flatpak.yml
- tests/test_packaging.py
- tests/test_flatpak.py
**Agent**: gnome-app-developer
**Tech context**: GNOME app packaging: msgfmt --desktop/--xml, install staging prefix, Flatpak manifest, contract tests

**Description**:
`install.sh BINARY PREFIX` (arguments unchanged) additionally compiles each `po/LINGUAS` entry into `PREFIX/share/locale/<lang>/LC_MESSAGES/stesura.mo` with `msgfmt` and writes the merged desktop and metainfo into the staging prefix (`msgfmt --desktop`, `msgfmt --xml`); it fails naming `msgfmt` if the tool is missing and never leaves a partial `.mo`. The two `data/` templates become English-only (remove `Comment[it]`, `Keywords[it]`, `xml:lang="it"` lines) and must still pass `desktop-file-validate` and `appstreamcli validate --no-net` on their own. Flatpak manifest: `"separate-locales": false`; `finish-args` unchanged; build commands unchanged unless the Gate 2 run proves a step is needed. Extend `tests/test_packaging.py` (staged list pins the two `.mo` files and merged files, `git ls-files` has 0 `*.mo`, install into a staging prefix writes only under it and exits non-zero naming `msgfmt` when it is hidden from PATH) and `tests/test_flatpak.py` (separate-locales false, pinned `finish-args`, no `--features`/`--all-features`, `--frozen` build, build commands pinned exactly); no existing assertion is removed or weakened. Tests are written first. Today `data/install.sh` is 15 lines, `test_packaging.py` 58, `test_flatpak.py` 36. In `flatpak.yml` (runner stays `ubuntu-24.04`, OQ-05) add the S2 sandbox proof that replaces the spike: install the Italian locale data (`flatpak config --set extra-languages "en;it"` before the runtime install), assert `it` and `en` `stesura.mo` exist under `/app/share/locale`, and check that `flatpak run --devel --command=gettext --env=LANG=it_IT.UTF-8 --env=LANGUAGE=it --env=TEXTDOMAINDIR=/app/share/locale <app-id> -d stesura "Your books"` prints `I tuoi libri` ([ASSUMED] the GNOME 50 SDK ships the `gettext` command). The application's own binding is proven by the Italian smoke at Gate 4. A manifest change also triggers `publish-offline-spike.yml`, whose probe test compares runtime and `finish-args` with this manifest; neither changes.

**Test to write first** (TDD):
```
test_packaging.py (red first): staged file list without share/locale/it/LC_MESSAGES/stesura.mo -> fails; with it -> passes; git ls-files '*.mo' -> 0 lines; install.sh with PATH lacking msgfmt (the host lacks it, so this negative path runs here; the positive staged-install tests need msgfmt and are CI-only from this task on) -> non-zero exit, output contains "msgfmt", no .mo written; install.sh output under a temp prefix only (before/after tree compare of the parent temp dir).
test_flatpak.py: separate-locales true -> fails, false -> passes; adding "--share=network" to finish-args -> fails; "--features" in a build command -> fails; build-commands list compared exactly to the pinned list.
CI (TASK-16): sandbox gettext probe -> "I tuoi libri"; desktop-file-validate and appstreamcli validate --no-net on the merged and on the English-only templates -> exit 0.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Every pre-existing assertion text is still present (`git diff` of the test files reviewed)
- [x] Flatpak `finish-args` diff is 0 lines
- [x] Italian text of Comment, Keywords and the description paragraph is produced only from `it.po` (content arrives with TASK-27)
- [x] The local failure of the staged-install tests (no `msgfmt`) is reported, not hidden or skipped

---

### TASK-10 — Core: save_library_state (library lock, baseline re-verification, atomic durable replace, fault seam)

**Wave**: 4
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: no
**Depends on**: TASK-08
**Spec refs**: FR-12, FR-14, FR-15, FR-16, NFR-07
**Files in scope**:
- crates/stesura-core/src/storage/library_state.rs
- crates/stesura-core/src/storage.rs
**Agent**: rust-engineer
**Tech context**: Rust atomic file replace, advisory flock, test-only fault points like storage/journal/fault.rs, concurrency tests

**Description**:
Write half of spec 5.1.3. `Library::save_library_state(&self, &mut LibraryState)` takes `.library-lock` following `Library::lock_book` in `storage/journal/lock.rs` (`symlink_metadata` check, `OpenOptions` create without truncate, `File::lock()`, guard in a local binding until function end) but returns `InvalidRegistry` for a non-regular entry; `lock.rs` is not edited. Re-reads and validates `library.toml`, compares bytes (absent vs present counts) with the baseline and returns `Error::ExternalChange` on mismatch, serialises with `toml::to_string_pretty`, then `prepared_file`, persist, `sync_directory`; the baseline changes only on success. Fault points private to `library_state.rs`, written like `storage/journal/fault.rs` (`reach(point)?` after each durable step, thread-local plan under `cfg(test)`); the journal `FaultPoint` enum is not reused (OQ-23). Reading takes no lock. Tests needing a non-root user return early with a logged message (OQ-29).

**Test to write first** (TDD):
```
From no file: set fixture true, save -> library.toml holds "schema_version = 1" and "fixture = true", .library-lock exists, no temp file in root, fresh library_state() equals saved state; second save unchanged -> Ok, identical bytes.
Start from "zeta = true", "future-thing = false", a comment; set fixture; save -> both unknown ids kept, keys sorted, comment gone.
External change after read: (a) overwritten, (b) deleted, (c) created when absent -> Err(Error::ExternalChange), external bytes kept, no temp file; after re-read the same change saves.
Disk damaged after read (invalid TOML; schema_version = 2) -> Err(InvalidRegistry), SHA-256 unchanged; .library-lock as symlink or directory -> InvalidRegistry before anything is written.
Read-only root (0500) -> Err(Io), old bytes intact, retry succeeds after chmod (baseline not updated).
Fault hook after each of the four steps -> disk holds complete old or complete new file, library_state() succeeds, stray temp ignored by library_state and Library::list.
Lock: a thread holding flock -> save blocks > 200 ms and completes after release; lock released on every error path.
Two handles, two threads, 50 barrier-varied rounds: either both changes in the final file or one Ok + one external-change error with the first writer's change; never a lost update or corrupt file.
A chapter save holding the per-book .write-lock and a registry save run concurrently -> both finish within a timeout.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] No `unsafe`; guard scope visible in the function (AGENTS.md 2.4)
- [x] Rustdoc with `# Errors` on the public methods
- [x] Core tests at least 402 plus those of TASK-03, TASK-08 and this task, 0 ignored, in all four feature configurations

---

### TASK-12 — S2a: gettext-rs in the application crate, i18n::init, language_tag and book_language, main.rs binding

**Wave**: 5
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: no
**Depends on**: TASK-02, TASK-03
**Spec refs**: FR-05, FR-08, NFR-04, NFR-06
**Files in scope**:
- Cargo.toml (dependencies only)
- Cargo.lock
- src/main.rs
- src/ui/i18n.rs
- src/ui.rs (re-export of init only)
**Agent**: gnome-app-developer
**Tech context**: gettext-rs 0.9.0 gettext-system, unsafe setlocale, bindtextdomain, glib::language_names, BCP 47 tags, cargo vendor offline

**Description**:
Adds `gettext-rs = { version = "0.9.0", features = ["gettext-system"] }` to the application crate only and updates `Cargo.lock` locally (gettext-rs 0.9.0, gettext-sys 0.27.1; `libc` is already locked). Repeats the offline vendor check for 0.9.0 (spec 4.4 S2; only 0.7.7 was observed): `cargo vendor --locked` into a scratch directory, then `cargo build --frozen --offline` in a scratch copy. Fallback to 0.7.7 only if that fails, with the reason recorded (OQ-30). In `src/ui/i18n.rs` add `TEXT_DOMAIN`, `I18nError`, `init()` with the application's only `unsafe` block and its `// SAFETY:` invariant (5.1.4), the pure `language_tag` and `book_language()`. `src/main.rs` (17 lines) calls `init` as its first statement and prints an `I18nError` in English on stderr, then continues. No wrapper around `gettext`/`ngettext`/`pgettext`.

**Test to write first** (TDD):
```
language_tag table (cargo test): "it_IT.UTF-8"->"it-IT"; "en"->"en"; "en_US.UTF-8"->"en-US"; "de_DE.UTF-8"->"de-DE"; "sr_RS@latin"->"sr-RS"; "C", "POSIX", ""->"en"; "_", "it_", "_IT", non-ASCII -> "en" without panic.
Local: LANG=it_IT.UTF-8 (not installed on this host) smoke -> one English LocaleUnavailable line on stderr, stdout equal to the golden file.
Local: vendored build with --frozen --offline -> exit 0.
cargo tree -p stesura-core -> no gettext-rs.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Local gates pass: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] Offline vendored build result for 0.9.0 recorded
- [x] Exactly one `unsafe` block, documented; `init` never panics on a missing locale (EC-22, EC-23)
- [x] Rustdoc with `# Errors` on `init`
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-11 — CI: path filters, packages, counted floor, feature matrix, golden smoke diff, template artifact, cargo-deny and deny.toml

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-09, TASK-10, TASK-12
**Spec refs**: FR-21, FR-22, FR-23, FR-26, FR-27, NFR-04, NFR-05, NFR-08
**Files in scope**:
- .github/workflows/application.yml
- deny.toml (new)
**Agent**: infra-ops
**Tech context**: GitHub Actions YAML, cargo-deny policy, apt packages, golden-file comparison step

**Description**:
Edits `application.yml` (87 lines). Both `push` and `pull_request` filters gain `po/**`, `deny.toml`, `flatpak/**` (`tests/**` is there). Apt adds `gettext xdotool`. "Core tests (counted)" runs `-p stesura-core --no-default-features` and its floor rises from 67 to the count measured at this point (at least 402 plus the tests of TASK-03, 08, 10; OQ-14). Add "Core with fixture" (`-p stesura-core --features fixture`) and "Feature graph" (`python3 tests/test_features.py`); replace "Workspace tests" by the two separate steps `--workspace --no-default-features` and `--workspace --all-features`. The existing "Core stays GTK-free" step gains `gettext` in its pattern and an `--all-features` pass; the existing Android step stays. "Application smoke" diffs stdout against `tests/golden/smoke-en.txt`. Add a "Translation template" step (`sh po/update-pot.sh`, upload `po/stesura.pot`, `it.po`, `en.po` as an artifact) so TASK-24 needs no extra branch or dispatch. Add "Dependency audit" with a pinned `cargo-deny` version (`cargo deny --locked check advisories bans licenses sources`, no `continue-on-error`). `deny.toml`: licence allow-list derived from `cargo metadata --locked` on the lock file that contains gettext-rs (OQ-15), crates.io sources only, exceptions dated with a reason. `cargo-deny` is not on the host: the first CI run is its proof.

**Test to write first** (TDD):
```
Local Python check: parsed filters contain po/**, deny.toml, flatpak/** in push and pull_request and no docs/**; apt line has gettext and xdotool; floor equals the measured count; no-feature and all-features steps are distinct; deny step has no continue-on-error.
Each new cargo command in the workflow run locally -> exit 0 (cargo-deny excepted).
CI: a temporary deny.toml copy with [bans] deny = [{ name = "toml" }] exits non-zero while the committed one exits 0.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Allow-list contains only licences found by `cargo deny list`; no wildcard or unused entry
- [x] Step names and order match spec 5.1.7
- [x] `continue-on-error` absent on the audit step
- [x] Floor value recorded in the report with the command that measured it
- [x] Pushed by TASK-16

---

### TASK-31 — S1a2: ShelfWidgets and EditorWidgets, build_window split into functions of at most 80 lines

**Wave**: 6
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-02, TASK-07, TASK-12
**Spec refs**: FR-23, NFR-03, NFR-08
**Files in scope**:
- src/ui/window.rs
- src/ui/library_view.rs
- src/ui/editor_view.rs
- src/ui/smoke.rs
- src/ui/smoke/recovery.rs
- src/ui/smoke/failure.rs
**Agent**: gnome-app-developer
**Tech context**: GTK4/libadwaita widget construction refactor; no behaviour change

**Description**:
Spec 4.1 and NFR-03. After the pure move, introduce `ShelfWidgets` (built in `library_view`) and `EditorWidgets` (built in `editor_view`), grouping the 15 `Workspace` fields, and split `build_window` (198 lines) into functions of at most 80 lines. The widget construction and its `tr` calls move to their final file here, so S3 rewrites each string once. `AUTOSAVE_DELAY` is named. `weak.upgrade()` closures stay written out and `flush` keeps its `current.borrow_mut()` scope (AGENTS.md 2.3, 2.4). Smoke modules change only their field access paths. No string literal changes. Report the `tr(` count per file (22 in total outside the smoke).

**Test to write first** (TDD):
```
Red: the longest function in src/ui* is build_window at about 198 lines. After: every function <= 80 lines (measured, reported).
--smoke stdout diff against the golden file = 0 lines; application tests 11 pass; every src/ui* file <= 400 lines.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Local gates pass: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] No string literal added, removed or changed
- [x] Committed by TASK-16 as its own commit
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-20 — S3 lead: error_text returns a translated String; call sites updated; Message and tr_message removed

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-03, TASK-12, TASK-31
**Spec refs**: FR-01, FR-02, FR-18
**Files in scope**:
- src/ui/error_text.rs
- src/ui/i18n.rs (delete tr_message only)
- src/ui/window.rs, src/ui/library_view.rs, src/ui/editor_view.rs, src/ui.rs imports (message call sites only)
**Agent**: gnome-app-developer
**Tech context**: gettext-rs gettext/ngettext/pgettext, named placeholders, GTK4/libadwaita Rust; GUI not buildable on host

**Description**:
The return type of `error_text::message` changes for every caller, so this goes alone, before the parallel S3 tasks. Remove `Message { english, italian }`; `message(&Error) -> String` stays an exhaustive wildcard-free `match` of `gettext("...")` literals, 21 arms (19 on main plus `InvalidRegistry`, `UnknownFeature`), with no Debug, path, OS text or UUID. Replace `tr_message(message(&e))` with `message(&e)` at each call site and delete `tr_message`; change no other string. Replace the three tests on main (`every_variant_has_its_own_english_and_italian_message`, which lists only 12 variants, `new_document_format_errors_name_cause_and_safe_state_without_paths`, `io_message_never_carries_the_source_text`), naming each replacement and keeping the "Nothing was changed." assertion for the seven M4 messages.

**Test to write first** (TDD):
```
Construct every Error variant (21) -> non-empty message without "Io(", a variant name such as ExternalChange, "{", a path separator, the IO error text or a UUID; the seven M4 messages contain "Nothing was changed."; adding a variant breaks the build (no wildcard).
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Local gates pass: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] Call-site edits are limited to the `message` expressions
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-22 — Workflow contract tests in tests/test_packaging.py (filters, packages, floor, separate steps, audit)

**Wave**: 7
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-11, TASK-14
**Spec refs**: FR-21, FR-22, FR-26, FR-27, FR-29
**Files in scope**:
- tests/test_packaging.py (new test class only)
**Agent**: test-writer-fixer
**Tech context**: Python stdlib workflow-text contract tests with mutated copies

**Description**:
Adds the workflow contract where spec OQ-27 puts it, `tests/test_packaging.py`, as its own test class (TASK-14 edited the file in an earlier wave). Asserts on `application.yml`: both path filters contain `po/**`, `deny.toml`, `flatpak/**`, `tests/**` and neither contains `docs/**` or `**.md`; apt lists `gettext` and `xdotool`; the counted floor is at least 402; the deny step runs `cargo deny --locked check advisories bans licenses sources` with no `continue-on-error`; the no-feature and all-features steps are separate. Standard library only (the file also runs in the container smoke). Italian and keyboard step assertions come with TASK-28.

**Test to write first** (TDD):
```
Real application.yml (after TASK-11) -> python3 tests/test_packaging.py <new class> exit 0 locally (the other classes need msgfmt and are CI-only).
Mutated copies, each -> fail naming the item: po/** removed; docs/** added; apt without gettext; floor 67; deny step continue-on-error; the two workspace steps merged.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Each mutation fails with a message naming the missing item
- [x] No existing assertion changed

---

### TASK-15 — S5a: feature_actions module registers only offered actions; SHELL_ACCELERATORS

**Wave**: 8
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: no
**Depends on**: TASK-03, TASK-08, TASK-20, TASK-31
**Spec refs**: FR-17, FR-25, EC-14
**Files in scope**:
- src/ui.rs (mod declaration only)
- src/ui/feature_actions.rs (new)
- src/ui/window.rs (register call, SHELL_ACCELERATORS constant)
**Agent**: gnome-app-developer
**Tech context**: GAction registration, accelerators, exhaustive enum from core registry to GTK handlers

**Description**:
Implements spec 5.1.5 `feature_actions`: `FeatureAction` enum (cfg `fixture` variants `FixtureFirst`, `FixtureSecond`) with `from_name`, and `register(window, app, registry, states, platform)` that adds `win.<name>` `GSimpleAction`s with accelerators for `registry.offered_actions(states, platform)` and nothing else; a later state change first removes the actions it registered (`remove_action`, empty accelerator list) then registers again. `window.rs` calls it at window build with the states from `Library::library_state()`; a damaged registry file keeps the error for the session, uses `LibraryState::default()`, writes nothing and sends the translated message to stderr (spec 6.1 canon-gap note). One constant `SHELL_ACCELERATORS` (`["<Alt>Left"]`) is used by both registration code and the test. Fixture handlers only write the `action <name>` report line in keyboard-smoke mode (TASK-26 adds the write) and do nothing otherwise. No feature module imports another. CI is the proof. Test `every_offered_action_has_a_handler` and the others run locally with `--all-features` and `--no-default-features`.

**Test to write first** (TDD):
```
every_offered_action_has_a_handler (GTK-free app test, --all-features): from_name is Some for every action of a registry with all features enabled; validate(compiled descriptors, SHELL_ACCELERATORS) is Ok.
from_name("fixture-first") and ("fixture-second") -> Some under --features fixture; from_name(""), ("win.fixture-first"), ("unknown") -> None.
SHELL_ACCELERATORS contains "<Alt>Left" and equals the set the window registers; a fixture action with "<Alt>Left" -> validate fails.
--no-default-features: registry empty, register adds nothing, test passes vacuously but compiles.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] An action not offered has no GAction, no accelerator and no menu entry
- [x] Book content is never read or filtered by the registry code
- [x] Guard/borrow scopes written out at the call site (AGENTS.md 2.3, 2.4)
- [x] Local gates pass: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`, plus `cargo test --locked --workspace --all-features` and `--no-default-features`
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-16 — Gate 2: push core, CI, tooling, shell restructure and gettext plumbing; prove the catalog path in the Flatpak

**Wave**: 9
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: no
**Depends on**: TASK-07, TASK-08, TASK-09, TASK-10, TASK-11, TASK-12, TASK-13, TASK-14, TASK-15, TASK-20, TASK-22, TASK-31
**Spec refs**: NFR-02, NFR-05, NFR-06, FR-21, FR-22, FR-26, FR-27
**Files in scope**:
- Git operations only: commits of the paths owned by TASK-08, 09, 10, 11, 12, 13, 14, 15 on `feature/m2-translatable-shell`
- draft PR updated
**Agent**: infra-ops
**Tech context**: Git writes by pathspec, gh run/pr checks, exact-SHA evidence, cargo-deny and flatpak job logs

**Description**:
Runs the local gates on an export of the new HEAD (rule 9), then commits by owner: core read, core save, feature test, po skeleton, install/Flatpak/contract tests, gettext plumbing, shell restructure (TASK-31, own commit), error_text, CI and deny.toml, feature_actions. Files touched by two tasks in successive waves (`test_packaging.py`, `window.rs`, `i18n.rs`) go in one commit naming both. Push without force and read the exact-SHA runs: application (feature matrix, counted floor, golden diff, template artifact, first cargo-deny result), container, flatpak, publish-offline. The flatpak run is the proof the removed spike would have given: offline build with gettext-rs 0.9.0 in the GNOME 50 SDK with no bundled gettext build (EC-40), `.mo` files installed, sandbox probe printing `I tuoi libri` (EC-41). If it fails, S3 does not start and TASK-12 or TASK-14 is reopened.

**Test to write first** (TDD):
```
gh run list --commit <sha> -> each conclusion quoted with URL; not-run reported as not run.
Flatpak log: offline build exit 0; both stesura.mo paths; "I tuoi libri". Audit: exit 0, and the temp ban copy exits non-zero.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] All new steps reported with conclusion and URL
- [x] EC-40 and catalog loading recorded as observed or failed, for `DEVELOPMENT.md`
- [x] Wave 10 is released only when application and flatpak runs are green on the exact SHA

---

### TASK-17 — S3a: library_view strings (12 tr sites), book language from locale, widget names

**Wave**: 10
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-16
**Spec refs**: FR-01, FR-04, FR-05
**Files in scope**:
- src/ui/library_view.rs
**Agent**: gnome-app-developer
**Tech context**: gettext-rs gettext/ngettext/pgettext, named placeholders, GTK4/libadwaita Rust; builds locally

**Description**:
Rewrite the 12 `tr` sites (5 in the list, create, open and recovery methods; 7 in the shelf widgets moved here by TASK-31). Placeholder and accessible label of the title entry share one msgid; "Cannot open library" belongs to `window.rs`, not here. "Recovery stopped. The recovery record is retained: {reason}" and "{title} · Recovery required" (context `book row`) are whole patterns filled with `str::replace`. The new book's language comes from `i18n::book_language()` instead of `italian()`. Add `set_widget_name` for `title-entry`, `new-book`, `book-row`, `recovery-row`, `recover`, `cancel-recovery` (5.3). Parallel build isolation (conformance rule 8): edit only the files in scope in the shared tree; build and test in a private copy (`git archive HEAD` into the session scratchpad, copy in only this task's files, own `CARGO_TARGET_DIR`).

**Test to write first** (TDD):
```
--smoke stdout unchanged; grep "tr(\|italian(" src/ui/library_view.rs -> 0; new book under the C locale has language "en".
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Every changed string is an English msgid in a `gettext`/`ngettext`/`pgettext` call; no sentence is assembled from translated fragments
- [x] Local gates pass in the private copy: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] Files outside scope untouched in the shared tree
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-18 — S3b: editor_view strings (7 tr sites): ngettext word count, single status pattern, widget names

**Wave**: 10
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-16
**Spec refs**: FR-01, FR-03, FR-04
**Files in scope**:
- src/ui/editor_view.rs
**Agent**: gnome-app-developer
**Tech context**: gettext-rs gettext/ngettext/pgettext, named placeholders, GTK4/libadwaita Rust; builds locally

**Description**:
Rewrite the 7 sites: `ngettext("{count} word", "{count} words", n)` and one pattern `"{count} · {state}"` with context `word count status`; "Not saved: {reason}" as one msgid; the Manuscript accessible label, Retry save, and `_Library` with context `button`. Add `set_widget_name` for `editor`, `retry`, `library-button`. `flush` keeps its borrow scope. Parallel build isolation (conformance rule 8): edit only the files in scope in the shared tree; build and test in a private copy (`git archive HEAD` into the session scratchpad, copy in only this task's files, own `CARGO_TARGET_DIR`).

**Test to write first** (TDD):
```
Unit test on the status formatting: 0, 1, 2 words -> "0 words · Saved", "1 word · Saved", "2 words · Saved"; grep "tr(" -> 0; --smoke stdout unchanged.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Every changed string is an English msgid in a `gettext`/`ngettext`/`pgettext` call; no sentence is assembled from translated fragments
- [x] Local gates pass in the private copy: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] Files outside scope untouched in the shared tree
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-19 — S3c: window strings (3 tr sites)

**Wave**: 10
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-16
**Spec refs**: FR-01, FR-04
**Files in scope**:
- src/ui/window.rs
**Agent**: gnome-app-developer
**Tech context**: gettext-rs gettext/ngettext/pgettext, named placeholders, GTK4/libadwaita Rust; builds locally

**Description**:
Rewrite the 3 sites: the "Library" subtitle twice (context `window subtitle`) and "Cannot open library: {reason}" as one msgid. Add window-level `set_widget_name` where the keyboard report needs it. The legacy helpers are deleted by TASK-33. Parallel build isolation (conformance rule 8): edit only the files in scope in the shared tree; build and test in a private copy (`git archive HEAD` into the session scratchpad, copy in only this task's files, own `CARGO_TARGET_DIR`).

**Test to write first** (TDD):
```
grep "tr(" src/ui/window.rs -> 0; --smoke stdout unchanged; the subtitle msgid carries context "window subtitle".
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Every changed string is an English msgid in a `gettext`/`ngettext`/`pgettext` call; no sentence is assembled from translated fragments
- [x] Local gates pass in the private copy: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] Files outside scope untouched in the shared tree
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-21 — S3e: smoke texts (11 tr sites in smoke/failure.rs) and the final usage text of main.rs

**Wave**: 10
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-16
**Spec refs**: FR-01, FR-02, FR-04
**Files in scope**:
- src/ui/smoke.rs
- src/ui/smoke/recovery.rs
- src/ui/smoke/failure.rs
- src/main.rs
**Agent**: gnome-app-developer
**Tech context**: gettext-rs gettext/ngettext/pgettext, named placeholders, GTK4/libadwaita Rust; builds locally

**Description**:
Rewrite the 11 `tr` pairs of the failure smoke as the same `gettext`/`pgettext` msgids the views use, so the smoke still passes under the Italian catalog (literal Italian expectations live only in `locale_check`, TASK-25). `projected_group.rs` and `projected_action.rs` have no author-visible string and are not touched. `main.rs` usage text becomes one `gettext` msgid already covering every mode of 5.1.6 (`--smoke [--expect-locale it]`, `--keyboard-smoke LIBRARY-DIR REPORT-FILE`), so no msgid appears after the template is generated. Printed smoke lines unchanged. `failure.rs` is 386 lines: stay at or below 400 (move fixtures to `smoke/fixture.rs` if rustfmt pushes it over). Parallel build isolation (conformance rule 8): edit only the files in scope in the shared tree; build and test in a private copy (`git archive HEAD` into the session scratchpad, copy in only this task's files, own `CARGO_TARGET_DIR`).

**Test to write first** (TDD):
```
--smoke stdout unchanged; grep "tr(" on these files -> 0; `stesura --bogus` prints usage on stderr and exits 1; wc -l smoke/failure.rs <= 400.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Every changed string is an English msgid in a `gettext`/`ngettext`/`pgettext` call; no sentence is assembled from translated fragments
- [x] Local gates pass in the private copy: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] Files outside scope untouched in the shared tree
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-32 — S3f: library_text pairs (8 Text pairs) to gettext and ngettext, {id} placeholder

**Wave**: 10
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-16
**Spec refs**: FR-01, FR-03
**Files in scope**:
- src/ui/library_text.rs
**Agent**: gnome-app-developer
**Tech context**: gettext-rs gettext/ngettext/pgettext, named placeholders, GTK4/libadwaita Rust; builds locally

**Description**:
Remove `Text { english, italian }`, both `super::italian()` calls and the stale `#![allow(dead_code)]`. `damage_text` returns a `gettext` msgid per `DamageReason` with `{id}` (first eight UUID characters); `recovery_text` uses one `ngettext` with `{count}` for `KeptBoth { retained }`; matches stay wildcard-free (5.1.4, EC-42, EC-43). Replace the 5 tests, naming each replacement. Parallel build isolation (conformance rule 8): edit only the files in scope in the shared tree; build and test in a private copy (`git archive HEAD` into the session scratchpad, copy in only this task's files, own `CARGO_TARGET_DIR`).

**Test to write first** (TDD):
```
Every DamageReason and RecoveryOutcome text non-empty; damaged texts contain the 8-character prefix, not the full UUID, differ per reason and end with "Nothing was changed."; KeptBoth 1 and 2 differ, the latter contains "2"; no "/", "\", ".toml", "{id}" or "{count}" in any output.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Every changed string is an English msgid in a `gettext`/`ngettext`/`pgettext` call; no sentence is assembled from translated fragments
- [x] Local gates pass in the private copy: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] Files outside scope untouched in the shared tree
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-33 — S3 close: delete tr and italian, repository-wide scan

**Wave**: 11
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: no
**Depends on**: TASK-17, TASK-18, TASK-19, TASK-20, TASK-21, TASK-32
**Spec refs**: FR-01, NFR-01
**Files in scope**:
- src/ui/i18n.rs
- src/ui.rs (imports only)
**Agent**: gnome-app-developer
**Tech context**: Dead-code removal after a parallel migration

**Description**:
Delete `tr` and `italian` and their imports. Build the combined S3 tree for the first time in the shared tree; a compile or smoke failure is fixed in the owning file and noted in section 6.

**Test to write first** (TDD):
```
grep -rn "tr(\|italian(\|tr_message\|Message {\|english:" src -> 0 hits outside locale_check and word matches such as as_str(.
python3 tests/test_catalogs.py source-scan tests -> 0 hits.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Local gates pass: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] No dead-code or clippy warning
- [x] Every `src/ui*` file at most 400 lines and every function at most 80 lines (measured)
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-23 — Gate 3: push the string migration; observe application and flatpak runs

**Wave**: 12
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: no
**Depends on**: TASK-33
**Spec refs**: FR-01, FR-23, NFR-08
**Files in scope**:
- Git operations only: commits of the paths owned by TASK-17 to TASK-22 on `feature/m2-translatable-shell`
- draft PR updated
**Agent**: infra-ops
**Tech context**: Git writes by pathspec, exact-SHA CI, clippy -D warnings dead-code diagnostics

**Description**:
Local gates on an export of the new HEAD, then one commit per S3 task plus the TASK-33 removal. Push without force and read the exact-SHA runs: build, clippy, golden smoke diff, contract tests, flatpak sandbox smoke and catalog probe, and the "Translation template" artifact that TASK-24 downloads. The first reproducible failure reopens its owner before wave 13.

**Test to write first** (TDD):
```
gh run list --commit <sha> -> application.yml and flatpak.yml green with URLs; artifact present.
grep on src for tr(/italian(/Message { -> no hits.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] English smoke stdout identical to the golden file on the exact SHA
- [x] Artifact name and run id recorded for TASK-24
- [x] Wave 13 is released only when the application workflow is green

---

### TASK-24 — S4a: commit po/stesura.pot from the Gate 3 CI artifact

**Wave**: 13
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-23
**Spec refs**: FR-06, FR-09, FR-07
**Files in scope**:
- po/stesura.pot (new)
- po/it.po, po/en.po (msgmerge output from the artifact; translation is TASK-27)
- po/POTFILES.in, po/update-pot.sh (fixes only)
**Agent**: infra-ops
**Tech context**: gh run download of the template artifact (the host has no xgettext)

**Description**:
Download the artifact of the "Translation template" step from the Gate 3 run (`gh run download <run-id>` into a new empty scratch directory) and copy the three files into `po/`. No temporary branch or extra dispatch. If a msgid is missing, fix `POTFILES.in` or `update-pot.sh`; the corrected template is then produced by the Gate 4 run and committed in a follow-up gate commit.

**Test to write first** (TDD):
```
pot holds: plural "{count} word"/"{count} words"; msgctxt "window subtitle", "button", "word count status", "book row"; all 21 error_text msgids; the library_text msgids including the kept-both plural; the usage text; desktop Comment and Keywords and the metainfo description.
Seed translation "I tuoi libri" survives msgmerge.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Run URL and SHA of the source artifact recorded
- [x] No `.mo` file committed

---

### TASK-25 — S5b: Italian locale check table, --expect-locale mode and its wiring

**Wave**: 13
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-23
**Spec refs**: FR-03, FR-04, FR-10, NFR-01
**Files in scope**:
- src/ui/smoke/locale_check.rs (new)
- src/ui/smoke.rs (mod and call)
- src/ui.rs (re-export)
- src/main.rs (--expect-locale parsing)
**Agent**: gnome-app-developer
**Tech context**: Gettext lookups in a smoke, literal Italian expectations independent of the catalog under test

**Description**:
Implements `smoke/locale_check.rs`: a fixed table of lookups (plain, context, plural n = 0, 1, 2 for the word count, 1 and 2 for kept-both, one translated error) compared with literal Italian strings that differ from the msgid (EC-26 to EC-28, EC-42), taken from the removed `tr` pairs (git history). Wires `--smoke --expect-locale it` (only `it`): runs the smoke, then the check, prints `Locale smoke: it, <N> strings and plural forms match`; fails naming the first mismatching msgid, or `LocaleUnavailable` when `i18n::init` failed. Introduces no new msgid. The positive path needs an Italian locale and is CI-only.

**Test to write first** (TDD):
```
GTK-free data test: every expected Italian differs from its msgid; covers plain, both Library contexts, plural 0/1/2; no unsubstituted placeholder.
Local: --smoke --expect-locale it under LANG=it_IT.UTF-8 (absent here) and under LC_ALL=C -> exit 1 naming the cause; --expect-locale de -> usage, exit 1; plain --smoke stdout unchanged.
CI (Gate 4): positive run prints the Locale smoke line.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] No assertion compares `gettext()` with `gettext()`
- [x] Local gates pass: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] Rustdoc with `# Errors` on `run`
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-28 — S6: workflows for catalogs, Italian smoke, keyboard smoke (default and fixture), Flatpak Italian sandbox smoke

**Wave**: 13
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-05, TASK-06, TASK-11, TASK-14, TASK-22, TASK-23
**Spec refs**: FR-09, FR-10, FR-24, FR-27, NFR-06, NFR-09
**Files in scope**:
- .github/workflows/application.yml
- .github/workflows/flatpak.yml
- tests/test_packaging.py (assertions for these steps)
**Agent**: infra-ops
**Tech context**: GitHub Actions: Xvfb + dbus-run-session keyboard smoke, locale -a precondition, msgfmt into target/share/locale, flatpak extra-languages

**Description**:
Adds to `application.yml`: "Catalogs" (`python3 tests/test_catalogs.py`); "Italian smoke" (on the runner: generate the `it_IT.UTF-8` locale, compile catalogs with `msgfmt` into `target/share/locale`, fail, never skip, when `locale -a` lists no Italian locale and print it first, then `LANGUAGE=it LANG=it_IT.UTF-8 ... --smoke --expect-locale it`); "Keyboard smoke" for the default and `--features fixture` builds (Xvfb, `dbus-run-session`, under 60 s). Keyboard runs become required only after 10 consecutive green runs (NFR-09). In `flatpak.yml` add the sandbox smoke `--env=LANGUAGE=it --env=LANG=it_IT.UTF-8 ... --smoke --expect-locale it` (the locale data and `.mo` checks exist from TASK-14). Extends the TASK-22 test class.

**Test to write first** (TDD):
```
Red: a workflow without the "Italian smoke" step, its locale -a check, either keyboard step, or the flatpak --expect-locale run fails the contract; the edited workflows pass it locally.
CI: Italian locale printed first, exit 0; keyboard smoke exit 0 in under 60 s in both builds.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] No `continue-on-error` on any new step
- [x] Italian precondition fails the step instead of skipping
- [x] Flatpak `finish-args` untouched (0-line diff)

---

### TASK-26 — S5c: --keyboard-smoke mode and report channel, verified locally with the driver

**Wave**: 14
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-06, TASK-15, TASK-25
**Spec refs**: FR-24, FR-25, NFR-09, NFR-10
**Files in scope**:
- src/ui/smoke/keyboard.rs (new)
- src/ui/smoke.rs (mod)
- src/ui.rs (re-export)
- src/main.rs (mode parsing)
- src/ui/feature_actions.rs, src/ui/window.rs, src/ui/library_view.rs, src/ui/editor_view.rs (report hooks only)
**Agent**: gnome-app-developer
**Tech context**: GTK signal handlers writing a line-oriented report; X11 key event driven smoke; accessible names

**Description**:
Spec 5.1.6 and 5.3: `--keyboard-smoke <library-dir> <report-file>` refuses an existing directory (exit 1, usage), seeds a synthetic library (one book, one with an interrupted save, reusing `smoke/failure.rs` `write_text_intent`), shows the real window and writes `ready`, `focus`, `focus-visible`, `page`, `books`, `status`, `action` lines, one write plus flush each, from main-thread signal handlers. Fixture handlers of TASK-15 write their `action` line. Every driven control has an accessible name. Run `tests/keyboard_smoke.py` locally under `xvfb-run` for the default and fixture builds (10 consecutive times), and the mutation (Alt+Left accelerator removed) in a scratch copy. Introduces no new msgid.

**Test to write first** (TDD):
```
Report formatting unit test: "<kind> <value>\n", ascii; unknown status not representable (enum).
--keyboard-smoke on an existing directory -> exit 1, directory untouched.
Local: python3 tests/keyboard_smoke.py -> exit 0 under 60 s; scratch copy without Alt+Left -> fails after 5 s naming the action.
Damaged library.toml seeded -> window opens, shell actions respond, file hash unchanged, translated registry message on stderr.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Focus stays in the text view while autosave runs (no `focus` line while typing)
- [x] `focus-visible true` reported after each focus change
- [x] Report channel exists only in `--keyboard-smoke` mode
- [x] Local gates pass: `cargo build --locked -p stesura`, `cargo test --locked --workspace`, `xvfb-run -a dbus-run-session -- cargo run --locked -p stesura -- --smoke` (stdout equal to `tests/golden/smoke-en.txt`), `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] Local keyboard runs: count and duration recorded (CI evidence is still TASK-29)
- [x] UI compliance — tokens, component anatomy, interactive states, motion, and accessibility for changes in scope all trace to `${docs-root}/canon/ui-design-bible.md` (per bible §1 rule 3 Libadwaita-only chrome, §2 AdwWindowTitle chrome, §5 `type.stats`, §8 keyboard and accessible names; §6.8 and §6.9 arrive in M5 to M8); any uncovered case is flagged with a `<!-- CANON GAP: ... -->` comment in the implementation or report.

---

### TASK-27 — S4b: Italian and English catalogs (it.po complete, en.po identity plus English plurals)

**Wave**: 14
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: yes
**Depends on**: TASK-05, TASK-24
**Spec refs**: FR-01, FR-03, FR-04, FR-06, FR-07, FR-09, NFR-01
**Files in scope**:
- po/it.po
- po/en.po
**Agent**: en-it-software-translator
**Tech context**: Italian GNOME software localisation: mnemonics, plural rule n != 1, named placeholders, contexts, AppStream/desktop text

**Description**:
Translates every entry of `po/stesura.pot` into `it.po` (starting from the Italian literals of the removed `tr`, `Message` and `Text` pairs in git history so wording is unchanged where it already existed; new entries such as the AppStream description paragraph, `Comment`, `Keywords`, `InvalidRegistry` and `UnknownFeature` messages are translated afresh) and completes `en.po` as identity translations with English plural forms (OQ-11). Keep exactly one underscore in the msgstr of every msgid that has one, preserve every named placeholder (`{count}`, `{reason}`, `{title}`, `{id}`) in each plural form, give the two `Library` contexts independent translations, and clear every `#, fuzzy`. Italian plural header `nplurals=2; plural=(n != 1);`. Do not edit the template. `msgfmt` is absent on the host; `tests/test_catalogs.py` completeness and consistency checks run locally, `msgfmt -c` runs on CI.

**Test to write first** (TDD):
```
python3 tests/test_catalogs.py (written by TASK-05, red until this task) -> passes completeness, consistency and template-up-to-date checks on the real tree.
Spot literal checks: "{count} words" it -> "{count} parole"/"{count} parola" forms; "0 parole", "1 parola", "2 parole" results once substituted; context "button" "_Library" msgstr has exactly one underscore; the AppStream description msgid is translated.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] 0 untranslated and 0 fuzzy entries in both files
- [x] Placeholder sets and mnemonic underscores match the msgid in every form
- [x] Tone and terminology consistent with the previous Italian literals

---

### TASK-29 — Gate 4: push the remaining work, observe Italian and keyboard smokes, repeat keyboard runs 10 times

**Wave**: 15
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: no
**Depends on**: TASK-05, TASK-06, TASK-24, TASK-25, TASK-26, TASK-27, TASK-28
**Spec refs**: FR-10, FR-24, FR-26, MC-01, MC-02, MC-03, NFR-09
**Files in scope**:
- Git operations only: commits of the paths owned by TASK-05, 06, 24 to 28 on `feature/m2-translatable-shell`
- draft PR updated
**Agent**: infra-ops
**Tech context**: Git writes by pathspec, gh run rerun, exact-SHA CI evidence, flatpak sandbox logs

**Description**:
Runs the local gates on an export of the new HEAD, then pushes `tests/test_catalogs.py`, `tests/keyboard_smoke.py`, `po/*`, the locale and keyboard smoke code and the workflows, then reads the exact-SHA runs of application, flatpak and container. Reruns the keyboard smoke on the same SHA 10 times (`gh run rerun`) and records each conclusion (NFR-09: 0 failures in 10). Collects the MC evidence: MC-01 (no hardcoded string: catalog gate and source scan green; `.mo` files installed in the sandbox; Italian-locale smoke green), MC-02 (feature state persisting is covered by core tests of TASK-08/10; no-feature build compiles and tests; `ui*` split with golden diff 0), MC-03 (keyboard smoke and cargo-deny in the workflow). A red run is fixed first (owner task reopened) before this gate closes; a workflow omitted by path filters is reported as not run. Also read `publish-offline-spike.yml` if triggered. A template change required by TASK-24 is taken from this run's artifact and pushed in a follow-up commit of this gate.

**Test to write first** (TDD):
```
gh run list --commit <sha>: application.yml, flatpak.yml, container.yml conclusions quoted with URLs.
Italian smoke step log: first line an Italian locale from locale -a; "Locale smoke: it, N strings and plural forms match" present; flatpak sandbox log shows the same line and the installed it/en .mo paths.
10 reruns of the keyboard smoke -> 10 green; if any fails the failing line, action and cause are reported and the owning task reopened.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] Every MC-01, MC-02, MC-03 criterion mapped to a run URL or marked unverified
- [x] Keyboard smoke 10 consecutive green runs, or the failures documented
- [x] No claim of GNOME Wayland or Orca acceptance (Xvfb/X11 only)

---

### TASK-30 — Checkpoint: DEVELOPMENT.md entry with CI evidence, final push and draft PR update

**Wave**: 16
**Status**: archived
**Archived-date**: 2026-12-21
**Parallel**: no
**Depends on**: TASK-29
**Spec refs**: MC-01, MC-02, MC-03, NFR-02
**Files in scope**:
- DEVELOPMENT.md
- README.md (short "Translations" section: how to regenerate and complete catalogs)
- CLAUDE.md (working-tree edit only, not committed)
- Git operations: final commit on `feature/m2-translatable-shell`, draft PR description
**Agent**: infra-ops
**Tech context**: Project checkpoint documentation with exact-SHA CI evidence; draft PR hygiene (no merge)

**Description**:
Adds the M2 checkpoint to `DEVELOPMENT.md` (requirement IDs, what changed, verified evidence with run URLs from Gate 4, assumptions OQ-01 to OQ-31 as accepted, the local gettext check and the Flatpak catalog evidence that replaced the S0 spike, the counted-floor raise 67 to the measured count, the Flatpak runner decision, remaining gaps: UAT/Orca/Wayland unproven, Features page and shortcuts window deferred to M6 to M8, mnemonic uniqueness per view in Italian not checked (OQ-28), R-18 recorded not resolved, complexity of `storage.rs` and `editing_session.rs` unmeasured), commits it (documentation-only, so the application workflow does not run, stated), and updates the draft PR body. Lists the local-only items that were not committed (`CLAUDE.md` edit, planning documents, `STATUS.yaml`, `AGENTS.md` block). Does not merge or mark ready. Also updates the `gui` feature text of `CLAUDE.md` in the working tree (OQ-16); it stays uncommitted and is listed.

**Test to write first** (TDD):
```
git show --stat HEAD -> only DEVELOPMENT.md and README.md; grep -n "passed" DEVELOPMENT.md lines each carry a run URL quoted in TASK-29; gh pr view shows draft state true and base main.
Every CI claim in the new entry is traceable to a run observed in TASK-29; none is inferred.
```

**Acceptance criteria**:
- [x] Test written and failing before implementation starts (where the host can observe it; otherwise stated as authored-not-executed)
- [x] Implementation makes the test pass (observed locally where the host can; Italian-locale, `msgfmt`/`xgettext`, `cargo-deny` and Flatpak results are CI-only and are never claimed before a run)
- [x] No regressions in existing tests (core 402 passed and 0 ignored at 7866a5d plus the new ones; application 11, each replaced test named against its replacement)
- [x] No CI result recorded as passed that was not observed
- [x] PR remains a draft into main, not merged
- [x] Local-only items listed

---

## 5. Conformance Rules

1. No task in wave N+1 may start before all tasks in wave N are `[x]`.
2. Any work not in this plan must be added to section 6 before it starts.
3. A task is complete only when all its acceptance criteria are checked.
4. Deviations are logged in section 6 before the deviating work begins.
5. Implementers must not act on assessment findings, tech debt, or code quality issues that are not listed in their task's spec refs and acceptance criteria.
6. Implementers must not modify files outside their task's "Files in scope" list; scopes are disjoint within a wave.
7. Local results and CI results are reported separately. Italian-locale, `msgfmt`/`xgettext`, cargo-deny and Flatpak results exist only as CI evidence on the exact pushed SHA; a workflow omitted by path filters is "not run", and a pending, skipped or cancelled run is not a pass. No agent reports an unobserved red or green.
8. Parallel Rust tasks (wave 10) edit only their own files in the shared tree and build in a private copy: `git archive HEAD` into the session scratchpad, their files copied over, their own `CARGO_TARGET_DIR`. No branch or worktree is created for this.
9. A gate task (TASK-07, 16, 23, 29) pushes without force, never merges, never marks the PR ready, stages only the paths of the tasks it names, and runs its local gates on a `git archive` export of the new HEAD so that unfinished work in the tree does not affect them (from TASK-14 on, the staged-install tests of `test_packaging.py` need `msgfmt` and are left to CI). TASK-07's first commit is a pure move. Gates and TASK-30 are the only pushes; no other branch, dispatch or workflow enablement. A wave after a gate starts only when that gate's required runs are green on the exact SHA; a red run reopens the owning task first.
10. The keyboard smoke becomes a required check only after 10 consecutive green CI runs on one SHA (NFR-09).
11. `tests/test_catalogs.py` and `tests/keyboard_smoke.py` are not pushed before Gate 4.
12. Before each gate, `origin/main` is checked for changes since the branch point in the files this plan touches; any rebase need is logged in section 6, with `[LP-IMPACT]` when it affects M5 to M8.

---

## 6. Plan Changes

- 2026-12-21 | TASK-10 / TASK-23 | fix | Gate 3 application run 50879740255 failed on a test race (lock probe vs a spawned mkfifo child); test-only fix in library_state.rs, pushed as a Gate 3 follow-up commit. |

- 2026-12-21 | TASK-08 | scope | Adds crates/stesura-core/src/features.rs (pub(crate) FeatureStates::from_stored only): storage cannot otherwise build states that retain unknown IDs. |

<!-- Append-only log. -->

- 2026-12-21 | plan | added | Gate waves (2, 4, 6, 8) alternate with GUI content waves so every GUI wave ends in a pushed commit and CI run; a gate also hosts tasks whose paths it does not stage. No `general-purpose` assignment: every task has a deployed specialist. |
- 2026-12-21 | TASK-22 | changed | spec OQ-27 puts the workflow contract in `tests/test_packaging.py`; the plan uses a new `tests/test_workflows.py` so no test file is owned by two tasks of different agents in one wave. Mechanical to move if the owner prefers. |
- 2026-12-21 | TASK-01, TASK-12 | added | The host cannot resolve `gettext-rs`; TASK-01 delivers `s0-cargo.patch` (Cargo.toml and Cargo.lock change) and TASK-12 applies it. |
- 2026-12-21 | TASK-24 | added | The host has no `xgettext`/`msgfmt`; the template is generated by a throwaway CI job and committed. [LP-IMPACT] none. |
- 2026-12-21 | TASK-19 | changed | NFR-03 (function <= 80 lines, [ASSUMED]) needs `build_window` refactored, which is not a pure move; it is a separate commit in TASK-19 after TASK-02's pure move. |
- 2026-12-21 | TASK-03 | changed | `src/ui/error_text.rs` receives only the two new arms in this task so the application compiles at Gate 1; TASK-20 rewrites the file. |
- 2026-12-21 | plan | changed | Revised against the spec revision and main 7866a5d. Supersedes the M4-parallel assumptions, the 92-test floor, the CI-only GUI rule and the entries above that name TASK-01, a throwaway pot job or a new `tests/test_workflows.py`. |
- 2026-12-21 | TASK-01 | removed | Owner: no spike branch. Offline vendor check moves to TASK-12, sandbox catalog proof to TASK-14/TASK-16, `xgettext`/`msgfmt`/cargo-deny proof to their first CI step, golden smoke capture to TASK-02. No spike worktree or branch existed at revision time. IDs are not renumbered. |
- 2026-12-21 | TASK-31, TASK-32, TASK-33 | added | Spec 4.1 widget structs and NFR-03 split before migration; `library_text.rs` migration (M4); removal of `tr`/`italian` after the parallel migration. |
- 2026-12-21 | TASK-19, TASK-20 | changed | `error_text` changes its return type, so it goes alone before the parallel S3 tasks; `build_window` split moved to TASK-31. |
- 2026-12-21 | TASK-22 | changed | Workflow contract returns to `tests/test_packaging.py` (OQ-27 as accepted). |
- 2026-12-21 | TASK-24 | changed | Template comes from a Gate 3 application-workflow artifact; no temporary branch or dispatch. |
- 2026-12-21 | TASK-11, TASK-13 | changed | `update-pot.sh` uses `--add-location=file`; TASK-21 writes the final usage text so no msgid appears after the template is generated. |
