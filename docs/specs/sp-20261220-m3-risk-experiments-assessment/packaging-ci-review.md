I could not save the report to `docs/specs/sp-20261220-m3-risk-experiments-assessment/packaging-ci-review.md`. This role has no write access, so the full text is below for you to save.

# [SP-ASSESS] M3 risk experiments: packaging, CI and experiment (b)

**Date**: 2026-12-20 · **Author**: code-reviewer · **Method**: static review only. No builds or CI runs were performed. Facts are tagged **[V]** (read or observed in the repo or local toolchain) or **[I]** (inferred, not executed).

The earlier [`build-packaging-ci-assessment.md`](/home/stesura-dev/stesura/docs/specs/lp-20261217-stesura-1-0-assessment/build-packaging-ci-assessment.md) is not repeated. Its M1 findings are now resolved: the workspace split, `--workspace` commands and the GNOME 50 floor are in. This report covers only what experiment (b) needs.

## Summary

The Flatpak pipeline is a single module that builds offline from `cargo vendor --locked` output and smokes only `--smoke`. Nothing in it can build, vendor or run Typst or a spell checker, and nothing proves either works inside the sandbox. The Flatpak manifest excludes `spikes/` and the `--smoke` flag does not exercise export or spelling. So experiment (b) cannot run as a spike under `spikes/` alone. It needs a throwaway experiment crate inside the workspace, or a new Flatpak module plus a dedicated smoke.

## Current state

- **[V] Flatpak module**: one `buildsystem: simple` module runs `cargo build --frozen` (debug profile). It uses the SDK extension `rust-stable` (`flatpak/io.github.paolo_santucci.Stesura.json:25-31`).
- **[V] Sources**: the module takes `..` with `skip: [.git, target, spikes, flatpak, .flatpak-builder]`, plus `vendor/` and `cargo-config.toml` from `flatpak/`. `prepare.sh` runs `cargo vendor --locked flatpak/vendor` and rewrites the vendor path. The vendor directory is not committed.
- **[V] Sandbox permissions**: only `--socket=wayland`, `--socket=fallback-x11` and `--share=ipc`. `tests/test_flatpak.py:19-21` asserts that exact set.
- **[V] Flatpak CI**: `flatpak.yml` runs on every PR and every push to main, with no path filter. It runs the manifest contract test, an offline build, installs, runs `flatpak run --user … --smoke`, and uploads a bundle.
- **[V] Path filters**: `application.yml` covers `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `src/**`, `crates/**`, `tests/**`, `data/**`, `design/icons/**` and its own file. It does not cover `flatpak/**`. That is acceptable only because `flatpak.yml` is unfiltered.
- **[V] Typst today**:
  - The spike CI downloads Typst 0.13.1 with `curl` and no checksum (`native-pagination-spike.yml:53-58`).
  - The dev image pins the same version with a sha256 check (`container/Containerfile:35-36,69-75`).
  - Both are x86_64-musl only.
  - The spike already has a PDF smoke: 6×9 in page size, `pdffonts` embedding check, extracted text, refusal to overwrite an existing output. It is the template to port.
- **[V] Runtime content (GNOME 50, installed locally)**: the Platform ships `share/hunspell` and `share/myspell` with `it_IT`, `it_CH` and `en_US` `.aff`/`.dic` files. It also ships fonts: tex-gyre, liberation, dejavu, gnu-free, Carlito and Caladea.
- **[V] Core**: `crates/stesura-core` depends on `serde`, `toml`, `uuid` and `tempfile` only. CI enforces GTK-free and an `aarch64-linux-android` build. A spell-checker crate added to core must build for Android, and `Cargo.lock` is 940 lines.
- **[V] Local tools**: `typst 0.13.1`, `cargo 1.100.1` and the GNOME 50 Platform, Sdk and `rust-stable` 25.08 extension are available here, so a local Flatpak sandbox run is feasible.

## Findings

### Critical (blocks a valid pass/fail verdict)

**C1. Experiment (b) has no place to run in the sandbox.** `flatpak/io.github.paolo_santucci.Stesura.json:35-41` skips `spikes/`, and `spikes/native-pagination` is excluded from the workspace (`Cargo.toml:3`). A spike under `spikes/` therefore never reaches the Flatpak build. The fix is to choose one of two homes before coding:
- **(i)** Add a small `crates/stesura-experiment-publish` workspace member, and a clearly temporary `--experiment-b` smoke path in the app or a separate binary installed via `/app/bin`. `prepare.sh` vendors it automatically because it is a workspace member.
- **(ii)** Keep the code in a spike and add a second manifest, `flatpak/experiment-b.json`, under its own workflow.

Option (i) is cheaper and reuses the offline-vendoring path, which is the thing being tested. Whichever is chosen, `test_flatpak.py` must be told so the experiment does not break or silently widen the production contract.

**C2. Typst cannot be built or vendored offline today, and the integration mode is undecided.** The decision (OQ-14) is between a controlled process (the binary) and a library crate. Evidence needed:
- **Process mode**:
  - Add a Flatpak module with an `archive` source pinned by url and `sha256`, per architecture via `only-arches`. The spike and image already use the x86_64-musl asset.
  - Install it to `/app/bin/typst`.
  - Record the unpacked and bundled size.
  - Confirm it runs under `flatpak run` with the three permissions above and no network.
- **Library mode** (`typst`, `typst-pdf`, `typst-kit`, with `typst-assets` and `typst-kit` `embed-fonts` for built-in fonts): `cargo vendor` would pull a large dependency graph into `Cargo.lock` and the Flatpak vendor tree. Record compile time and memory (the manifest sets `CARGO_BUILD_JOBS=2` for a reason), and check the Android core build is unaffected (keep it out of `stesura-core`).

Without a recorded choice the verdict does not satisfy MC-02 ("integration mode … recorded").

**C3. The spell-check smoke is untestable as written: no checker or dictionary path is decided.** Dictionaries are in the runtime (`/usr/share/hunspell` inside the sandbox) **[V locally]**, so no new permission or bundled data is needed in principle. The checker is the open choice: a Rust Hunspell-compatible crate (OQ-14 assumes this) or the runtime's enchant/hunspell via C bindings. The experiment must pick a crate that:
- reads `it_IT.aff`/`.dic` as installed, including affix flags and `ICONV`/`MAP` entries used by Italian (**[I]** unverified; test with real Italian words such as "l'università" and elisions);
- builds offline, so the crate and its transitive dependencies must appear in the vendor tree;
- does not break `cargo build --target aarch64-linux-android` if it is ever placed in core.

Record the crate name, version and licence, and the dictionary file checksums.

### Important

**I1. `--smoke` cannot detect a missing Typst or dictionary.** `src/main.rs` accepts only `--smoke` and prints usage otherwise. The CI step "Sandbox smoke" therefore does not prove export or spelling. Add a dedicated step after the existing smoke in `flatpak.yml`:
```
xvfb-run -a dbus-run-session -- flatpak run --user --command=<exp-bin> io.github.paolo_santucci.Stesura <args>
```
It should:
- export a PDF to a temp path;
- check `pdfinfo` and `pdffonts` (every font `emb` = yes);
- check `pdftotext` contains an Italian line with accents;
- spell-check a known misspelled Italian word and a known-correct one, asserting both outcomes, so "flagged nothing" cannot pass.

`poppler-utils` is not installed in the Flatpak job (`flatpak.yml:20-22` installs only flatpak tooling, xvfb, xauth and dbus-x11). Add it, or run `pdffonts` from the host after copying the file out of the sandbox.

**I2. Font embedding and availability inside the sandbox must be verified, not assumed.**
- Process mode finds fonts through fontconfig or `--font-path`. In the sandbox that is `/usr/share/fonts` from the runtime, which holds liberation, tex-gyre, dejavu and gnu-free.
- The Typst release binary embeds its own default fonts, but behaviour should be confirmed in the sandbox.
- Record exactly which font family ends up in `pdffonts` output. Bible and licence requirements (OFL/GUST) must apply to whatever is actually embedded, not what was intended.

**I3. Offline guarantee.** The manifest sets `CARGO_NET_OFFLINE=true` but the Flatpak build already has no network in the build sandbox. Experiment (b) must also show **runtime** offline: confirm Typst does not try to fetch packages (`@preview/...`) and that the experiment's `.typ` imports none. A fixture containing `#import "@preview/…"` should fail cleanly. Run the smoke with `--unshare=network` via `flatpak run --unshare=network` as an extra proof of no network dependence.

**I4. Licence check has no tool or location.** NFR-08 and SEC-02 need an inventory covering crates, Typst, fonts and dictionaries. There is no `deny.toml`, `cargo-about` config or licence directory **[V]**, and `tests/` has no licence test. For an experiment, record in the verdict note:
- `cargo tree --locked -e normal --prefix none` plus the licence field of each new crate (`cargo metadata` is read-only);
- Typst: Apache-2.0 (**[I]**, confirm from the source tarball);
- `it_IT` and `en_US` dictionary licences, read from the runtime's `README`/`license` files (**[I]**, `it_IT` is GPL-licensed upstream and must be confirmed compatible with `GPL-3.0-only`);
- font licences for the embedded family.

The deliverable is a written table. Do not add a blocking CI audit gate in M3; that is M12.

**I5. Debug build in the Flatpak.** `cargo build --frozen` builds debug (`json:31`, enforced by `test_flatpak.py:27`). For a Typst library link this inflates build time and size, and it distorts any size or latency figures recorded for the verdict. Either record that figures come from a debug build, or build the experiment crate with `--release` and leave the production command untouched.

**I6. The spike's Typst download has no checksum** (`native-pagination-spike.yml:53-58`). If experiment (b) reuses that workflow or copies its pattern, add `sha256sum -c` first, using the checksum already in `container/Containerfile:36`. Duplicating the hash across two files is acceptable for now. Store it once in the Flatpak source entry and cite it.

### Suggestions

- **S1.** Keep the experiment out of the production `test_flatpak.py` assertions. Add a separate `tests/test_experiment_b.py`, or extend the existing test with an explicit "experiment" section. Otherwise `set(finish-args)` equality will tempt someone to widen permissions to make the experiment pass. The verdict should state "no new permissions" as an explicit result.
- **S2.** Pin Actions by SHA for any new step, as `container.yml` already does. The Flatpak and application workflows use mutable `@v4` tags (`flatpak.yml:17,42`). Not an M3 blocker.
- **S3.** Dependabot covers only the submodule. A new vendored crate set raises the audit burden. Note it for M12.
- **S4.** `flatpak.yml` has a 45-minute timeout. Typst as a library plus vendored crates could add several minutes at `CARGO_BUILD_JOBS=2`. Record job duration in the verdict.
- **S5.** The container image already has `typst`, `poppler-utils` and the three Flatpak refs, so the experiment can be developed and rehearsed locally with `flatpak-builder` before any CI push. Record that a local run is not CI evidence.

## Test coverage baseline

- **Rust**: application CI counts core tests (`passed ≥ 67`, `ignored = 0`). A new experiment crate adds tests that raise the count and do not lower it. If the crate is a workspace member, `cargo test --locked --workspace` runs its unit tests. Do not mark any of them `#[ignore]`: the gate fails when `ignored` is not 0.
- **GTK**: there are no `#[test]`s. It is exercised only by `--smoke`.
- **Python contract tests**: `test_flatpak.py` covers identity, permissions, runtime version, offline and frozen build, and the vendor and config sources. It checks nothing about Typst, spelling, fonts or extra modules.
- **No existing test** covers PDF export from the Flatpak, spell checking, licences or runtime offline behaviour. The only PDF check is the spike's CI step, outside the Flatpak.
- **Gap that matters for the verdict**: nothing today fails if the Typst module or dictionary path is absent in the sandbox. The new smoke in I1 must be a hard failure, and must include a negative control (a correct word not flagged).

## Spec Inputs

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