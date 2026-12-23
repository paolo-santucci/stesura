# Packaging and CI review: M6 pre-implementation assessment

Scope: `flatpak/`, `data/`, `Cargo.toml`, `application.yml`, `flatpak.yml`, `tests/test_packaging.py`, `tests/test_flatpak.py`, at `22d4aa8`, read-only and static.

I ran no tests and inspected no CI logs. Where I say "no override seen", that comes from a grep of `src/`, not a full read.

## Summary

The packaging layer is small and well pinned. Every behaviour M6 must change is frozen by an exact-match contract test, so the build-command change is a coordinated edit across manifest, test and docs. There is no release profile anywhere. The Flatpak builds and installs `target/debug/stesura`, and `Cargo.toml` has no `[profile.*]` section.

The isolated test library has no mechanism today. The library path is hard-coded in `src/ui/window.rs`, and the only injection point I found is the `--keyboard-smoke <library>` argument.

No code defect is Critical. The Critical items below are plan-required gaps, and each blocks MC-02.

## Critical (blocks MC-02 or R-14)

**C1. The Flatpak ships a debug build, so the R-14 bundle does not exist.**
- Files: `flatpak/io.github.paolo_santucci.Stesura.json` (build-commands, `build-options.env`), `tests/test_flatpak.py` L30-46 and L48-57, `Cargo.toml` (no `[profile.release]`).
- The commands are `cargo build --frozen` and `sh data/install.sh target/debug/stesura /app`.
- `CARGO_PROFILE_DEV_DEBUG=0` in the manifest only tunes the dev profile and does nothing for a release build.
- `test_offline_locked_build` and `test_build_commands_are_pinned` assert the exact four-command list. Both must change in the same commit as the manifest.
- Fix: use `cargo build --frozen --release` and `sh data/install.sh target/release/stesura /app`. Update both tests to the same strings, and keep the `--features` and `--all-features` negative loop.
- Add a test that no build command contains `target/debug`, so the debug path cannot return silently.
- Decide the profile explicitly in `Cargo.toml` (`[profile.release]`: `lto`, `codegen-units`, `debug`). If LTO is enabled, the Flatpak job, which runs at `CARGO_BUILD_JOBS=2`, gets noticeably slower. Its timeout is 45 minutes and it has never been measured on release.

**C2. There is no isolated test library for the owner check.**
- File: `src/ui/window.rs` L213-216, `run()`. The path is fixed at `glib::user_data_dir()/stesura-development/library`.
- I saw no environment variable or CLI override. `std::env` appears only in `main.rs` (`args`) and `i18n.rs` (`current_exe`).
- In the Flatpak this resolves to `~/.var/app/io.github.paolo_santucci.Stesura/data/stesura-development/library`. That is isolated from the host only because of the sandbox.
- If the owner runs the release bundle on the same machine as other installs of the same app ID, nothing separates throw-away data from real data except the `stesura-development` subdirectory.
- Fix: add an explicit, documented override. Candidates are `--library <dir>` or `STESURA_LIBRARY`, validated at the boundary, with the default unchanged. Seed it with a deterministic synthetic book (Unicode, several chapters).
- Cover it with a contract test. The existing `keyboard_smoke.py` already passes a tempdir library, so extend that pattern.
- State clearly that the Flatpak ID is the future stable ID. A stable app would share `~/.var/app/<id>/data`, so a distinct subdirectory (or distinct ID) must stay the rule.

**C3. No CI gate exists for the save-failure smoke (MC-02), and the CI contract style requires one.**
- `application.yml` runs `--smoke`, `--smoke --features fixture` (diffed against `tests/golden/smoke-en*.txt`, 4 and 5 lines) and two keyboard smokes.
- `tests/test_packaging.py` does not just trust the workflow. Each gate has a `*_violations` function plus mutation tests that must be rejected: `gate_violations`, `golden_violations`, `smoke_violations`.
- A new M6 smoke step (banner, save path, and the failure injection that needs the `fixture` feature) will pass or fail CI silently unless a matching contract entry and "missing step is rejected" test are added.
- Follow the existing pattern: constants for the command, a violations function, and positive and negative tests.
- The golden files will change when M6 alters the `--smoke` output. A golden mismatch fails the diff step, so regenerate them deliberately in the same commit.

## Important

**I1. Release-profile verification is absent from every workflow.**
- The CI `checks` job builds only debug (`cargo run`/`cargo build`). The plan says NFR-01 is re-measured in M6 on the release profile.
- `markdown::performance` asserts time only without debug assertions (DEVELOPMENT.md L748, OQ-36). CI never runs it in release.
- The Flatpak sandbox smoke is the only release-profile execution, and `--smoke` does not exercise the editing path.
- Options: add a bounded `cargo build --locked --release` step, or accept that only the Flatpak run covers release and record that explicitly.
- Do not weaken or skip the guarded assertion to make release runs pass.

**I2. The bundle name and CLAUDE.md are coupled to development naming.**
- The Flatpak job builds `stesura-development.flatpak` and uploads the artifact `stesura-development-flatpak`.
- CLAUDE.md and AGENTS.md "Testing the Flatpak" use exactly those names (`gh run download -n stesura-development-flatpak`).
- Renaming for "release-profile" breaks that documented procedure. Nothing in `test_flatpak.py` or `test_packaging.py` pins the bundle step or the artifact name.
- Recommendation: keep the artifact name and say in the bundle step and README that it is now a release-profile build. Do not mark it as a release (AGENTS.md section 3, no release claims).
- If you do rename, update CLAUDE.md, AGENTS.md and README together.
- Pin the bundle and checksum step in a contract test, as the Italian smoke already is (`FlatpakWorkflowTests`).

**I3. The "install steps" deliverable has no home yet.**
- README L63 says "Do not install for real manuscript work" and gives no install instructions. `data/install.sh` is a build-time staging script with a fixed `STAGING_PREFIX`, not a user install step.
- Install steps for the owner belong in README or a dedicated section. They should cover `flatpak install --user --bundle`, synthetic data only, the library override from C2, how to uninstall, and where the data lives.
- This mirrors the CLAUDE.md procedure and must not contradict it.
- Add a test that the documented commands match the artifact name, if you want them pinned.

**I4. The core test floor will go stale.**
- `application.yml` requires `passed >= 873` and `ignored == 0`. `CORE_TEST_FLOOR = 873` in `test_packaging.py` must match.
- A static `#[test]` count of `crates/stesura-core/src` is 877, which is only indicative.
- The floor is only meaningfully checked by `test_core_test_floor_covers_the_measured_count`. That test skips unless `$SCRATCH/core-count.txt` exists, so it is silently inactive by default.
- M6 mostly adds UI tests, so the core floor may not move. If the M5/M6 work adds core tests, raise both numbers together in the same commit.

**I5. The two workflows use different runner images.**
- `application.yml` uses `ubuntu-26.04` and `flatpak.yml` uses `ubuntu-24.04`. The spike workflows are not compared here.
- A GTK or libadwaita behaviour difference between the Rust CI build and the Flatpak runtime (GNOME 50) is plausible. M6 depends on text widget and accessibility behaviour.
- This is not necessarily wrong, but record it as a known comparison gap. Do not assume the application smoke predicts the sandbox smoke.

**I6. Application CI filter and the `changes` gate.**
- The `changes` job's regex must list every path M6 touches. It includes `flatpak/`, `data/`, `src/`, `crates/` and `tests/` today.
- If M6 adds `docs`-only PRs, the required `checks` job is skipped, which satisfies a required check.
- If M6 adds a new top-level directory that matters (for example a seeded fixture library), update both the `on.push.paths` list and the regex. `test_packaging.py` pins both through `REQUIRED_PATHS` and mutation tests.

**I7. The Flatpak workflow runs on every PR with a 45-minute budget and no path filter.**
- It is a heavy gate for a draft PR. Authorization covers push and draft PR only. Dispatching the Flatpak workflow is not authorized.
- But the `pull_request` trigger runs it automatically on push, so merely opening the draft PR fires it. This is existing behaviour, not an M6 dispatch.
- The caller should know this before pushing. A failed Flatpak run on the PR will be red, and per AGENTS.md section 5 it must be inspected, not inferred.

## Suggestion

**S1. Manifest source `skip` list.**
- It omits `docs`, `tests`, `.github` and `spikes` is skipped. The sandbox copies `docs/`, which holds large Pandoc references. This is a build-time cost, not a correctness issue.
- Keep `po/` and `design/` (both are needed by `data/install.sh`). Do not add `skip` entries for them.

**S2. `flatpak/prepare.sh` is 10 lines and fine.**
- It vendors `--locked`, rewrites the vendor path and asserts the rewrite with `grep -Fx`.
- It has no test of its own, but `test_offline_locked_build` covers its output contract. Release builds use the same vendor set, so no change is needed.

**S3. Catalog lookup relative to the executable.**
- `src/ui/i18n.rs` L61 uses `current_exe`. In the sandbox `/app/bin/stesura` resolves to `/app/share/locale`. Application CI places `.mo` files in `target/share/locale`, which is the same relative location for `target/release/stesura`.
- This should work unchanged on a release build, but I did not read the function. Verify it with the Italian smoke on the release bundle (the existing "Sandbox Italian smoke" step does).

**S4. SDK extension is unpinned.**
- `rust-stable` follows whatever the extension ships. DEVELOPMENT.md already notes this as open. It is not an M6 blocker, but a release-profile bundle makes compiler-version drift more visible.
- At minimum, keep the `rustc --version` and `cargo --version` build commands, which the contract already pins.

**S5. `fixture` feature and the Flatpak.**
- `test_build_commands_are_pinned` forbids `--features` and `--all-features`. Keep that. The save-failure smoke needs fault injection, so it must live in `application.yml` under `--features fixture`, never in the sandbox.
- A fixture-gated failure path must remain compiled out of the release bundle. Add a check that the shipped binary has no fixture symbols only if it is cheap. Otherwise rely on the build-command pin.

## What was done well

- The contract-test style in `test_packaging.py` (`gate_violations` with mutation tests that must be rejected) makes workflow regressions concrete. M6 can extend it rather than invent a new method.
- `data/install.sh` refuses `/` and an empty prefix and writes through a temporary directory. `test_staged_install` checks that nothing lands outside the staging prefix and compares installed bytes to the sources.
- Minimal, pinned Flatpak permissions (Wayland, fallback X11, IPC), offline frozen builds, and a counted core test floor with `ignored == 0`.

## Verdict

APPROVE WITH NOTES for starting M6. The plan-required packaging items (C1, C2, C3) are absent and must land in M6 with their tests. There is no existing defect that would block starting.

## Spec Inputs

**Components and files affected**
- `flatpak/io.github.paolo_santucci.Stesura.json`: switch to `--release`, install from `target/release`.
- `Cargo.toml`: explicit `[profile.release]`.
- `tests/test_flatpak.py`: update the pinned build commands, `test_offline_locked_build` and `test_build_commands_are_pinned`.
- `.github/workflows/flatpak.yml`: bundle step wording, optional contract for the artifact name.
- `.github/workflows/application.yml`: new save-failure smoke step, possible release build step, and the filter regex if new paths are added.
- `tests/test_packaging.py`: new gate constants and mutation tests, `CORE_TEST_FLOOR` if core tests change.
- `tests/golden/smoke-en.txt` and `smoke-en-fixture.txt`: regenerate if the smoke output changes.
- `src/ui/window.rs` `run()`: the library override (C2).
- `README.md` L41 and L63, and DEVELOPMENT.md: install steps and the "development, not release" wording.
- Possibly CLAUDE.md and AGENTS.md, if the artifact name changes.

**Patterns to follow**
- Contract tests that read the real file and have mutation tests that must be rejected.
- Exact-string pins for manifest build commands.
- Fixture-gated fault injection in `application.yml`, never in the Flatpak.
- A synthetic, deterministic library, and a staged install prefix.
- Update docs in the same commit as the code (AGENTS.md section 2.1).

**Anti-patterns to avoid**
- Weakening `test_build_commands_are_pinned` instead of updating it.
- Marking the release-profile bundle as a release.
- Adding `--features` to the Flatpak build.
- Hard-coding another path in the UI instead of a validated override.
- Raising the CI test floor without matching `CORE_TEST_FLOOR`.
- Claiming Flatpak results without a run on the exact SHA. Dispatch is not authorized.

**Integration constraints**
- The Flatpak workflow triggers on every PR, so opening the draft PR starts it automatically.
- The app ID is shared with any future stable build, so the data-directory separation rule stays.
- `flatpak-builder` cannot run on the dev host, so release-bundle verification is CI-only.
- The owner check needs real GNOME Wayland and Orca. Xvfb or the application smoke does not establish that.

**Tech debt that blocks**
- No release profile and no release build in any workflow (C1, I1).
- No library override (C2).
- The core floor skip when `$SCRATCH` is unset (I4).
- Different runner images (I5).

**Test coverage baseline**
- Packaging, Flatpak and workflow contracts are covered: identity, permissions, runtime 50, the four build commands, the staged install, and the workflow gates with mutation tests.
- Not covered: the bundle and checksum step, the artifact name, install documentation, a release build, and the library path or override.
- Core tests: floor 873 (static `#[test]` count 877), `ignored == 0`, Pandoc oracle guard.
- Smokes: `--smoke` golden (4 lines), fixture golden (5 lines), Italian smoke, keyboard smoke (60 s budget), and the Flatpak sandbox smokes (English and Italian).

## Memory reflection (proposed lesson, not persisted)

When reviewing Stesura packaging, check `tests/test_flatpak.py` and `tests/test_packaging.py` first. They pin exact manifest and workflow strings, so any build-profile or CI-step change is a paired code-and-test edit, and a missing mutation test is the usual gap.