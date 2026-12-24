# Revision inputs (2026-12-21, main 7866a5d)

## Why
M3 (PR #14, #16) and M4 (PR #13) merged after the spec and plan were written against f1b3729. Re-read the current code; do not trust old line numbers, counts or file lists.

## Observed on main
- M4 already changed src/ui.rs (728 lines), src/ui/error_text.rs (233), src/ui/failure_smoke.rs, added src/ui/library_text.rs (173; its own english/italian `Text` pairs). stesura-core Error gained variants; storage was split into submodules.
- cargo test --locked -p stesura-core: 402 passed, 0 ignored (was 92; recheck the CI counted floor).
- M2 lands second, so the "whoever merges second rebases" rule is moot: build on main.

## Development host (changed)
Ubuntu 26.04, GTK 4.22.4, libadwaita 1.9.1, rustc 1.100.1. cargo build -p stesura and the xvfb --smoke pass locally. xvfb-run, xdotool present. Missing: msgfmt, xgettext, cargo-deny, it_IT locale (only C, C.utf8, POSIX). CI stays the acceptance evidence.

## gettext-rs local check (replaces the spike branch; owner approved)
- Feature `gettext-system` with 0.7.7 and 0.9.0: builds on glibc, no separate libintl linked; `cargo vendor` then `cargo build --frozen --offline` works (0.7.7 verified; see result below for 0.9.0).
- 0.9.0 (latest, gettext-sys 0.27.1): setlocale is `unsafe`. 0.7.7 exposes it as safe. AGENTS.md 2.4 requires a narrowly documented safety invariant for any unsafe (call once in main before any thread exists).
- Not checked: loading a .mo in the Flatpak sandbox, Italian locale there. Left to the feature branch's flatpak.yml run.

## M3 evidence
- publish-offline CI built and ran a GNOME 50 Flatpak on ubuntu-24.04, so no runner change is expected.
- The runtime's Italian data resolves via its Locale extension (spikes/publish-offline/VERDICT.md, B-DICT-SOURCE). Says nothing about the app's own .mo files.
