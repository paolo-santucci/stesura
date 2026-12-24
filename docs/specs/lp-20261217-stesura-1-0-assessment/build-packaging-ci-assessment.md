# [LP-ASSESS] Stesura 1.0: build, packaging and CI

```yaml
project: stesura
request_type: feature
assessed_modules: 1
```

**Date**: 2026-12-17
**Author**: code-reviewer
**Initiative**: "Plan Stesura from the current code to 1.0"

---

## Module: build-packaging-ci

**Path**: `Cargo.toml, rust-toolchain.toml, data/, flatpak/, tests/, .github/workflows/`
**Agent**: code-reviewer

Tags: **[V]** read or observed at HEAD 98056ac; **[I]** inferred, not executed. No builds or tests were run.

### Findings

**Current state**
- [V] One package with a default `gui` feature (`Cargo.toml:1-19`); Rust pinned to 1.100.1 (`rust-toolchain.toml:2`); no workspace.
- [V] The latest main-push application, Flatpak, spike and container runs for 98056ac succeeded (`gh run list`).
- [V] Application CI runs contract tests, domain and native tests, smoke, Clippy and fmt (`application.yml:44-64`). Flatpak CI runs on every PR, builds offline, smokes and uploads a bundle (`flatpak.yml:4,30-47`). Sandbox permissions are Wayland, fallback-X11 and IPC only (`flatpak/...Stesura.json:10-14`).

**Crate split (foundation)**
- [V] Both application workflow path filters list `src/**` but no member-crate directory (`application.yml:6-24`). [I] After a move to e.g. `crates/core/`, core-only PRs would skip the application gates silently.
- [V] The image seed copies only root `Cargo.toml`/`Cargo.lock` and stubs `src/{lib,main}.rs` (`container/Containerfile:113-116`); `.dockerignore` admits no member manifests; `container.yml:33-50` watches root manifests only. [I] The image build fails once members exist.
- [V] Bootstrap and smoke detect the checkout by `^name = "stesura"$` in the root manifest (`container/bootstrap.sh:29-30`, `smoke-test.sh:32-33`). [I] A virtual workspace breaks both.
- [V] CI and smoke commands pass no `--workspace` (`application.yml:56-62`, `smoke-test.sh:117-123`). [I] With a root package plus members, core tests and Clippy would silently not run.
- [V] `test_packaging.py:16` reads `APP_ID` from `src/ui.rs`; `AGENTS.md` section 5 and `CLAUDE.md` document single-crate commands.
- [V] PORT-01 (`SPECIFICATION.md:521`) also requires CI to compile the core for `aarch64-linux-android`; neither the workflows nor `rust-toolchain.toml` provides that target.

**Translation catalogs**
- [V] Strings are compiled-in en/it pairs through `tr()` (`src/ui.rs:17-29`, about 39 call sites). No `po/` or `.mo` installation exists. LNG-01 requires Gettext, 17 languages and plurals (`SPECIFICATION.md:282`); PORT-06 requires catalogs not tied to GTK (`:526`).
- [V] `data/install.sh:10-15` installs five files and `test_packaging.py:41-49` asserts that exact set. Desktop and metainfo translations are inline `it` entries.
- [V] `msgfmt` exists in the GNOME 50 SDK but not on this environment's PATH. [I] The dev image, application CI and local setup need `gettext`; `install.sh` needs a `.mo` step; a new `po/` must join the CI path filters.

**Feature registry**
- [I] No packaging impact if it is plain Rust in the core. A GSettings schema or new data file would change `install.sh`, its test and the path filters. Persisted feature state should not depend on GSettings (PORT-02, `:522`).

**Spellcheck (first user test)**
- [V] GNOME Platform 50 as installed here ships enchant-2, hunspell and dictionaries including `it_IT` and `en_US`; no `libspelling` library appears in its lib directory, and the dev environment has no `libspelling-1.pc`.
- [I] Libspelling would need a new Flatpak module. PORT-06 prefers a Rust Hunspell-compatible checker, which could read the runtime dictionaries without new permissions. Full LNG-04 coverage is not verified (several locale variants and licences unchecked). CI needs an Italian dictionary package for tests.

**PDF export (first user test)**
- [V] The manifest has no Typst module (`flatpak/...json:24-58`). The spike spawns a `typst` process (`spikes/native-pagination/src/publication.rs:10`). Typst 0.13.1 is downloaded without checksum in the spike CI (`native-pagination-spike.yml:53-58`) and with checksum in the image (`container/Containerfile:35-36,69-75`).
- [I] The biggest packaging unknown: choose bundled binary (sha256-pinned source per architecture), source build, or library; then vendor offline, bundle OFL/GUST fonts (bible line 77), audit licences (SEC-02) and add a sandbox export smoke. The current `--smoke` would not detect a missing `typst`.

**Fidelity of the test build**
- [V] Flatpak builds and installs the **debug** binary (`flatpak/...json:31-32`), and `test_flatpak.py:27` enforces it. [I] A user test of long-manuscript editing on a debug build would give misleading performance.
- [V] CI apt targets Ubuntu 24.04 (this environment has GTK 4.14.5, libadwaita 1.5.0) while the Flatpak uses GNOME 50. [I] Any API newer than 4.14/1.5 breaks application CI and the dev image; either cap features or move native CI into the GNOME 50 SDK.
- [V] The manifest copies the tree and calls the SDK extension's `cargo` (`json:29-32`). [I] The `rust-toolchain.toml` pin is not honoured in Flatpak (no rustup), against CI-01 version coherence.

**Test and gate coverage**
- [V] The first-user-test bar requires a real GTK keyboard smoke and an audit (`IMPLEMENTATION.md:25`). Application CI has neither; keyboard E2E exists only in the spike (`native-pagination-spike.yml:45-46`). No `cargo audit`/`deny` or coverage step exists (CI-04, CI-06).
- [V] Actions use mutable tags in the application, Flatpak and spike workflows (`application.yml:38`, `flatpak.yml:17,42`), while `container.yml:105-107` requires SHAs. Dependabot covers only the submodule, not Cargo or Actions.
- [V] Branch protection could not be read (HTTP 403); the rulesets list is empty. [I] CI-07 is probably unmet; path-filtered workflows cannot be required checks without an always-reporting job.
- [I] Xvfb cannot prove sheet drawing under real Wayland scroll/resize; the owner hands-on checks need an installable bundle. The upload exists; install steps and the isolated-library note (`IMPLEMENTATION.md:21,26`) do not yet exist in these files.

### Affected files

- `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` - workspace, new dependencies, Android target.
- `.github/workflows/application.yml` - path filters, `--workspace`, Android check, audit, keyboard smoke.
- `.github/workflows/flatpak.yml`, `native-pagination-spike.yml` - export smoke, pins; spike retirement once promoted.
- `flatpak/io.github.paolo_santucci.Stesura.json`, `flatpak/prepare.sh` - Typst, fonts, spelling, release profile.
- `data/install.sh`, desktop, metainfo - catalogs, fonts, translated metadata.
- `tests/test_packaging.py`, `tests/test_flatpak.py` - hard-coded paths, file set and debug target.
- Outside the module but coupled: `container/Containerfile`, `container/{bootstrap,smoke-test}.sh`, `.dockerignore`, `container.yml`, `AGENTS.md`, `CLAUDE.md`.

### Risks

- **High**: the crate split silently narrows CI (path filters, missing `--workspace`) while staying green.
- **High**: Typst in an offline Flatpak (size, architecture, fonts, licences) is unproven and blocks the first user test.
- **High**: the crate split breaks the development image and bootstrap detection unless changed in the same PR.
- **Medium**: debug-profile bundle distorts the user test; GTK/libadwaita skew between CI and runtime.
- **Medium**: spelling library choice affects Flatpak modules, core portability and CI dependencies.
- **Medium**: missing audit and keyboard smoke leave the stated user-test bar unmeetable.

### Tech debt

- Unpinned Actions; narrow Dependabot; unverified Typst download in the spike workflow.
- Flatpak toolchain not tied to the Rust pin; bundle built in debug.
- `test_packaging.py` couples packaging to a UI source file.
- No audit, licence, coverage or branch-protection gate; spike uses floating `stable` without `--locked`.

### Suggested ordering and acceptance gates (planning input)

1. **Workspace split**, one PR: update filters, commands (`--workspace`), image seed, detection greps and tests. Gate: the PR's application, Flatpak and container runs are green, the logged core test count does not drop, and a core-only change triggers application CI.
2. **Catalogs**, after the split: gate is no hard-coded UI strings, `.mo` installed in the sandbox, and an Italian-locale smoke.
3. **Early packaging experiment**, parallel to the editor experiment: Typst plus one spell check inside the offline Flatpak. Gate: sandbox smoke exports a PDF with embedded fonts and flags a misspelled Italian word.
4. **Before the first owner hands-on check**: release-profile bundle, install and isolation instructions.
5. **Before the first user test**: keyboard smoke, audit, licence inventory. Later (outline only): SemVer tag release pipeline (CI-08/09), more architectures, remaining catalogs and dictionaries.
