# Consolidated assessment inputs: M3 risk experiments

Per-module reports: spike-pagination-review.md, gtk-editor-review.md, packaging-ci-review.md (same folder).

## Spec Inputs
### spike-pagination


### Components and files affected
- `spikes/native-pagination/Cargo.toml` — bump to the main crate's gtk4/libadwaita versions and GNOME 50 floor. Add `Cargo.lock`.
- `spikes/native-pagination/src/surface.rs` — read-only reference. Do not extend it. IM wiring is at lines 227-233 and 321-330. `update_im_location` is at 357.
- New module (suggested) `spikes/native-pagination/src/ime_widget.rs` — experiment (c) widget subclass. This is where preedit, surrounding text and `AccessibleText` go.
- `spikes/native-pagination/src/publication.rs` and `publication.typ` — extend for (b): bundled fonts, `--ignore-system-fonts`, chapter fixture.
- New spell-check experiment module (suggested `src/spellcheck.rs`) — a Hunspell-compatible checker per OQ-14. A separate job, not part of `publication.rs`.
- `.github/workflows/native-pagination-spike.yml` — add `--locked` and a Flatpak or sandbox job. Replace the unchecksummed Typst download.
- `spikes/native-pagination/RESULTS.md` and `VALIDATION.md` — add dated M3 verdict sections. Do not rewrite the 2026-12-07 history.
- `flatpak/io.github.paolo_santucci.Stesura.json` and `flatpak/prepare.sh` — reference for how offline sources are vendored. Neither mentions Typst or a dictionary yet.
- Experiment (a) lives in `src/ui.rs` and `src/geometry.rs`. A chapter and title fixture is needed.

### Patterns to follow
- Pure logic goes in `lib.rs` modules with `#[cfg(test)]`. Add GTK checks as CLI flags that `assert!` and exit non-zero.
- Manuscript text is data. Keep the `#eval(` literal check and `create_new` output.
- Exact source-coverage and cache-versus-full equivalence assertions.
- Synthetic, deterministic fixtures with Unicode. Record exact versions and backend in every verdict.

### Anti-patterns to avoid
- Extending `surface.rs` or letting `Surface` grow further.
- `curl` with no checksum and `sudo install` in CI.
- Counting a synthetic `commit` signal, Xvfb or the paragraph-tag editor as preedit, accessibility or Orca evidence.
- Reusing the 2026-12-07 evidence as an M3 verdict.
- Copying `Command::new("typst")` with `PATH` lookup, system fonts and no timeout into production.
- Shipping experiment code into `src/`. Spikes are not production code (spec §9).

### Integration constraints
- Experiments must run on the M1 GNOME 50 floor. Today the spike and the CI runner are older.
- (b) needs the Flatpak sandbox with no network. The Typst binary and dictionaries must be vendored with checksums (R-09, R-10).
- Typst has no spell check, so OQ-14 needs a separate Rust checker. Record the Typst mode (CLI process versus library) and the checker in the verdict.
- A real IM, Orca and AT-SPI need a real session. Xvfb in CI gives none of them, so the verdict must state which part was manual.
- The spike must stay out of the main workspace. It builds with `cargo +stable` and has its own workflow.

### Tech debt that blocks the feature
- Dependency version mismatch with the main crate. Blocking for (c).
- No lockfile and no `--locked`. Blocks repeatable evidence.
- No Flatpak or offline Typst and spell-check route. Blocks (b).
- Commit-only IM design. Blocks (c) until a new widget exists.
- Not blocking, but fix on the way: `main.rs` repeated cfg arms and `surface.rs` size.

### Test coverage baseline
- About 15 unit tests, all on the GTK-free core. The GTK layer has no `#[test]`s, only CLI smoke flags.
- Typst: one CI shell step. IME: commit signal only. Accessibility and spelling: none.
- Targets for M3: a Rust test for `export_pdf` failure paths, a preedit and surrounding-text test with a scripted IM context, an AT-SPI readback of text and caret, and a sandbox smoke that flags a misspelled Italian word offline.

**Verdict:** this is an assessment, not a code review, so there is no APPROVE or REQUEST CHANGES.

**Handoffs for the caller:**
- Save the report above to the requested path.
- Experiment (c) needs a domain specialist for GTK accessibility and input methods.
- The licence audit of the Italian dictionaries (R-10) needs separate review.

**Evolving-agent reflection (proposed lessons, not persisted):**
- When assessing a spike for an experiment that has a version floor, compare its `Cargo.toml` GTK and libadwaita versions with the main crate first. The spike's results do not carry over across a version gap.
- When RESULTS.md reports "PASS" on IME or accessibility, check whether the code only emits `commit` by hand. Count it as evidence only if preedit and `AccessibleText` are exercised.
- A workflow step that downloads a binary with `curl` and no checksum cannot be reused for R-09 work. Flag it before it is copied into the Flatpak build.
### gtk-editor


### Components and files affected
- **New**: `spikes/chapter-sheets/` (Cargo project with a GTK-free module for fixtures and offset checks).
- **Edit**: root `Cargo.toml:4` (`exclude` list).
- **New CI file**: a workflow modelled on `.github/workflows/native-pagination-spike.yml`.
- **Docs**: a spike `RESULTS.md` with the pass/fail verdict, and `DEVELOPMENT.md` checkpoint (AGENTS.md §4).
- **Read-only dependencies**:
  - `crates/stesura-core/src/manuscript.rs` (`Manuscript`, `Projection`, `Span`, `Position`, `replace`)
  - `src/ui/projected_action.rs`
  - `src/ui/projected_group_smoke.rs`
- **Reference-only, not modified**: `spikes/native-pagination/` (`sample.rs`, the 150k corpus, `surface.rs`, `tools/keyboard_smoke.py`).
- **Not touched**: `src/ui.rs`, `src/main.rs`, `Workspace`, and the app `--smoke` run.

### Patterns to follow
- Own `--smoke` flag plus named experiment flags, as in `spikes/native-pagination/src/main.rs:49-65`.
- One GTK-free library target (feature-gated `gui`) so fixtures and the offset policy run with `cargo test --no-default-features`.
- Weak references in signal closures. Synthetic deterministic fixtures with Unicode (Italian accents, `«»`, emoji such as 🌱).
- A written verdict per criterion with a status column: automated, manual, or not tested.

### Anti-patterns
- Do not add spike code to `Workspace`, `build_window` or `ui::smoke`.
- Do not insert chapter titles into the buffer.
- Do not claim IME or Orca pass from signal emission or from Xvfb.
- Do not copy `Manuscript` offset logic into the spike.
- Do not mix persistence latency into the widget measurement.
- Do not compare debug and release timings.

### Integration constraints
- GTK floor: gtk4 0.11 with `v4_22`, adw 0.9 with `v1_9`. The spike toolchain and CI image must match the GNOME 50 runtime, not distro `libgtk-4-dev` with gtk4 0.9.
- `stesura-core` stays GTK-free (`--no-default-features` builds).
- The virtual chapter separator cannot be removed by edits (`manuscript.rs` doc). Offsets are scalar values, not bytes or UTF-16.
- The Flatpak and `application.yml` gates must remain unaffected, and the spike workflow must be path-filtered.
- The 3a verdict feeds M6 via plan §8 (fail → custom-widget fallback, pulling 3c forward).

### Tech debt that blocks the feature
- None blocks a spike.
- Worth resolving before M6: `ui.rs` split (editor extraction from the ~200-line `build_window`), `EditingSession` per-commit synchronous persistence, and the lack of a pre-mutation edit-interception design for cross-chapter delete.

### Test coverage baseline
- `manuscript.rs`: unit tests (GTK-free).
- GTK UI: no `#[test]`. Coverage is `--smoke` only (create, insert, save, reopen, recovery, projected adapter, failure smoke).
- Untested: real key-path edits, IME preedit, accessibility (no a11y bus in CI), scroll/zoom/resize, large-document latency in the app.
- Pagination spike has the closest prior evidence: realised-widget smokes, a keyboard smoke via Python, and a 150k-word viewport smoke. It is commit-only for IME and has no accessible-text implementation.

## Memory lessons (proposed, for the caller to persist)
- When asked to assess a spike on a GTK floor, compare the spike's gtk4/adw crate versions and CI image with the app's before accepting any verdict, because the pagination spike pins gtk4 0.9 / GTK 4.8 while the app is 0.11 / 4.22.
- When a workflow asks code-reviewer to write a report file, return the content inline and state it was not written (this role has no write grant). This recurred.

Files read: `/home/stesura-dev/stesura/src/ui.rs`, `/home/stesura-dev/stesura/src/main.rs`, `/home/stesura-dev/stesura/crates/stesura-core/src/manuscript.rs`, `/home/stesura-dev/stesura/spikes/native-pagination/README.md`, `/home/stesura-dev/stesura/docs/specs/lp-20261217-stesura-1-0-assessment/gtk-ui-assessment.md`, `/home/stesura-dev/stesura/.github/workflows/native-pagination-spike.yml`.
### packaging-ci


**Components and files affected**
- `flatpak/io.github.paolo_santucci.Stesura.json`: Typst module (`archive` source with `sha256`, `only-arches`), install to `/app/bin`, possibly a release-profile command for the experiment crate.
- `flatpak/prepare.sh`: picks up a new workspace member automatically. Needs a change only if option (ii) is chosen.
- `.github/workflows/flatpak.yml`: new export and spell smoke steps, `poppler-utils`, optional `--unshare=network` run.
- `.github/workflows/application.yml`: no change needed if the experiment is under `crates/**`. If it is not, the path filter must be extended.
- `tests/test_flatpak.py` (or a new `tests/test_experiment_b.py`): permissions stay unchanged; Typst module and checksum asserted for the experiment.
- New `crates/stesura-experiment-publish` or equivalent (workspace member, or a spike), a `.typ` fixture, Italian fixture words, and the written verdict document.
- `Cargo.toml` and `Cargo.lock`: new Typst or spell-checker crates if library mode or a Rust checker is chosen.
- `DEVELOPMENT.md`: checkpoint with evidence. `container/Containerfile` and `CONTAINER.md` need a change only if the Typst version or checksum moves.

**Patterns to follow**
- Pin Typst by url and sha256 as in `container/Containerfile:35-36,69-75`; reuse the spike's PDF assertions (`native-pagination-spike.yml:59-70`: page size, `pdffonts` embedded = yes, `pdftotext` content, overwrite refusal).
- Vendor through `prepare.sh` and build with `--frozen`. Keep `CARGO_NET_OFFLINE=true`.
- Keep the core GTK-free and Android-buildable. Keep the experiment code out of `stesura-core`.
- Record Typst mode (process or library) and the checker crate plus version in the verdict (OQ-14). State pass/fail per MC-02 in one sentence.

**Anti-patterns to avoid**
- Widening `finish-args` to make the sandbox smoke pass. A pass that needs more permissions is a fail or a recorded exception.
- Treating `--smoke` green as evidence of export or spelling.
- A smoke that asserts only "no error": it needs a flagged misspelling and an unflagged correct word, and fonts with `emb = yes`.
- Adding network fetches (`curl` without checksum, `@preview` Typst packages) to any build or run step.
- Presenting a local container run, or a debug-build size, as CI-verified evidence.
- Claiming Orca, Wayland or release readiness from this experiment.

**Integration constraints**
- Flatpak CI is unfiltered, so a manifest change always runs it. Application CI is path-filtered, so experiment code must live under `crates/**` or `src/**` to be gated. `spikes/**` is gated only by its own workflow.
- The Flatpak module skips `spikes/`, so spike code cannot be built in the sandbox without a manifest change (C1).
- GNOME 50 runtime provides dictionaries (`it_IT`, `it_CH`, `en_US`) and fonts at `/usr/share`, so no new permission is needed in principle.
- `ignored == 0` and `passed ≥ 67` hold for core tests. Core must keep building for `aarch64-linux-android`.
- Typst is x86_64-only in every existing pin. Any aarch64 plan must be stated as untested.

**Tech debt that blocks the feature**
- No place for sandbox-run experiment code (C1) and no decision on Typst integration mode or checker crate (C2, C3). These need a short decision, not a refactor.
- The Flatpak job lacks `poppler-utils`, and no smoke covers export or spelling (I1).
- Not blocking, but record: no licence tooling, unchecksummed spike download, mutable Action tags, debug-only Flatpak build.

**Test coverage baseline**
- Python contract tests cover the manifest shape only; Rust tests are core unit tests (≥ 67 counted); GTK is covered by `--smoke` only.
- The only Typst and PDF evidence is the spike CI step, outside the Flatpak. Sandbox export, embedded fonts, offline spelling, dictionary licences and runtime-offline behaviour are all unproven.

## What was done well
- `flatpak.yml` runs unfiltered and builds from vendored sources with `--frozen` and `CARGO_NET_OFFLINE`. The experiment can reuse this mechanism unchanged.
- The spike's PDF smoke already asserts the right properties, and the container pins Typst with a checksum, so the evidence pattern and a verified source hash already exist.
- `test_flatpak.py` locks the permission set, which makes a permission-widening shortcut visible.

## Verdict
**APPROVE WITH NOTES** on starting M3 (b), conditional on deciding C1 to C3 first. This is a pre-implementation assessment, not a diff review, and no Critical item is a defect in existing code.

**Not run (static review only)**: Flatpak build, CI, any Typst export, any spell check, `cargo tree` or licence inventory. All **[I]** items stay unverified until the experiment runs them.

**Memory lessons proposed for the caller to persist** (this role cannot write):
- When assessing a Stesura experiment that must run in the Flatpak, check the manifest `skip` list first: `spikes/` is excluded from the sandbox build, so spike code cannot be exercised there.
- The `ignored == 0` gate in `application.yml` means experiment tests may not be marked `#[ignore]`.

The report file path I could not write is `/home/stesura-dev/stesura/docs/specs/sp-20261220-m3-risk-experiments-assessment/packaging-ci-review.md`.

## Cross-module concerns
- The spike pins gtk4 0.9 / libadwaita 0.7 while the app uses gtk4 0.11 / libadwaita 0.9 (GNOME 50 floor); spike verdicts do not carry over, and AccessibleText needs the newer bindings.
- Spike RESULTS.md IME evidence is a hand-emitted commit; no preedit, surrounding-text or AccessibleText path was exercised.
- spikes/ is excluded from the workspace and the Flatpak build; experiments (a)-(c) that must run in the sandbox need a workspace member or separate manifest.
- Application CI requires ignored == 0; experiment tests cannot use #[ignore].
