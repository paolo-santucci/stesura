# Build/CI/container review (LP M1), HEAD 98056ac ([V] verified, [I] inferred)

## Findings
- C1 [V]: application.yml:6-24 has no crates/** filter; lines 56-62 and container/smoke-test.sh:117-123 lack --workspace.
- C2 [V/I]: a root workspace breaks spikes/native-pagination (no [workspace] table; its path-filtered workflow will not run). Add exclude = ["spikes/native-pagination"].
- C3 [V]: removing histories drops 6 tests (src/manuscript.rs:366,397; src/storage/structural_history.rs:132,184,218,240). Port behaviours to EditingSession/StructuralCommand tests first.
- C4 [I]: image build fails after split. Seed crates/core/Cargo.toml + stub lib.rs at Containerfile:113-116, add !crates/core/Cargo.toml to .dockerignore, add crates/**/Cargo.toml to container.yml after lines 36 and 46.
- I1 [V]: GNOME 50 floor needs gtk4 0.11 (v4_22) and libadwaita 0.9 (v1_9) instead of 0.9/0.7 (Cargo.toml:14-15). Separate commit.
- I2 [V]: container/common/RULES.md:89-90 sets ubuntu:24.04 as base. Moving to 26.04 needs an owner-approved deviation or a change in common-container. Never edit the submodule.
- I3: keep Android target out of rust-toolchain.toml (offline container smoke may try to download it).
- I4 [V]: local GTK 4.14.5, no podman/docker: upgraded GUI only provable in CI.
- I6: File::lock (journal.rs:79) on Android unverified.

## Exact changes
- Keep root package stesura; members=["crates/core"], default-members=[".","crates/core"], the exclude above. Core package: stesura-core.
- Imports: src/ui.rs:9,563,584; src/ui/projected_action.rs:8; src/ui/projected_group_smoke.rs:7-9.
- application.yml: line 32 ubuntu-26.04; --workspace at 56,58,62; line 60 cargo run --locked -p stesura -- --smoke; after 56: rustup target add aarch64-linux-android && cargo build --locked -p stesura-core --target aarch64-linux-android.
- Container: Containerfile:32 ubuntu:26.04; smoke-test.sh:13,74-78 require GTK 4.22 / libadwaita 1.9; --workspace at 117,121,123.
- Docs: CONTAINER.md:37,39; README.md:27,33-35; AGENTS.md §5; CLAUDE.md; ADR in DEVELOPMENT.md for OQ-12.

## GNOME 50 options
Recommended: ubuntu-26.04 runner + ubuntu:26.04 image (runner listed, Docker tag exists, archive has GTK 4.22.4, libadwaita 1.9.1 [V]). Fallback: container: ubuntu:26.04 job. Not recommended: 26.10, Fedora 44, CI inside SDK 50 (flatpak run failed locally).
Local tools [V]: Rust 1.100.1, rustup, xvfb-run, dbus-run-session, flatpak, flatpak-builder, shellcheck, desktop validators, gh. No podman/docker. Only x86_64 Linux target installed.

## Spec Inputs
**Affected**: Cargo.toml, Cargo.lock, crates/core/, src/, application.yml, container.yml, .dockerignore, Containerfile, smoke-test.sh, tests/test_flatpak.py (assert runtime 50), docs, ADR-08 in the specification with owner approval.
**Follow**: explicit --workspace, --locked, stub-target dependency seeding, CONTAINER.md updated with container changes. **Avoid**: virtual workspace (breaks name greps), editing container/common/, deleting tests with dead code.
**Constraints**: keep package name stesura, target/debug/stesura, --smoke, APP_ID in src/ui.rs, on-disk format, StructuralCommand.
**Blocking debt**: C2, C3, I1, I2. **Order in one PR**: split + CI/image; errors, handle, ported tests, removals; GNOME 50 + bindings.
**Baseline**: 67 lib tests, 2 packaging + 2 Flatpak tests, GTK only via --smoke; no Android/coverage/audit gate. CI green on 98056ac.
