I did not write the report file, because this role has no write access. The full content is below for you to save to `/home/stesura-dev/stesura/docs/specs/sp-20261220-m3-risk-experiments-assessment/spike-pagination-review.md`. This was a static review. I ran nothing and did not run the spike's CI.

# Spike review: `spikes/native-pagination` (M3 risk experiments)

## Summary

The spike is about 2,300 lines in one crate. It holds a GTK-free layout core (`pagination`, `line_pages`, `incremental`, `sample`, `publication`) and a GTK-only layer (`ui`, `surface`, `geometry`, `line_probe`, `line_benchmark`). It can host experiment (b) only partly. The Typst export exists but does not meet the MC-02 sandbox and spell-check bar. It cannot host experiment (c) as it stands. The IM context is commit-only and no accessible text exists. It is also pinned to an older GTK stack than the main crate. RESULTS.md and VALIDATION.md state these gaps honestly.

## What the spike already gives M3

| Experiment | Reusable | Missing |
|---|---|---|
| (a) GtkTextView chapter sheets | `sample::manuscript(true)`, a 150,043-word fixture. `geometry.rs` realizes a `GtkTextView` and reads line y positions. `ui.rs` is the paragraph-tag editor. The pure pagination and cache logic is tested. | Chapter model, empty and trailing chapter, titles outside the buffer, zoom, IME preedit and Orca checks. Gaps are recorded for scroll and resize only as owner-reported manual checks. |
| (b) Typst and spell check | `publication::export_pdf` and `publication.typ`. CI checks 432 x 648 pt, `pdffonts` embedding, literal-text safety (`#eval(` stays literal) and refusal to overwrite. | Flatpak sandbox run, offline pinned or checksummed binary, spell checker, font control, multi-page and chapter output. |
| (c) Custom widget IME and accessibility | `Surface` (`surface.rs`) is a `DrawingArea` with `IMMulticontext` bound to an `EventControllerKey`. It already calls `set_cursor_location`. A commit-signal test exists. | Preedit, surrounding text, `AccessibleText`, a real widget subclass and an AT-SPI check. |

## Findings

### Critical (for the M3 plan, not for the spike itself)

1. **`spikes/native-pagination/Cargo.toml:10-13` — stack mismatch with the product crate.**
   - The spike uses `gtk4 0.9` with `v4_8` and `libadwaita 0.7`. The main crate (`/home/stesura-dev/stesura/Cargo.toml:27-28`) uses `gtk4 0.11` with `v4_22` and `libadwaita 0.9`.
   - MC-03 asks for results "on the chosen GTK floor", which is GNOME 50 after M1. A verdict on gtk4 0.9 / 4.8 does not count.
   - `gtk::AccessibleText` and the matching text-accessible APIs are GTK 4.14 and later (my recollection). I did not check the gtk4-rs docs.
   - Fix: bump the spike to the main crate's versions before any (c) work. Treat the bump as part of M3 setup. Expect API churn in `surface.rs`.

2. **`src/surface.rs:232-233` — preedit is disabled.**
   - The code is `im.set_use_preedit(false)` with the comment "Commit-only spike". `retrieve_surrounding` and `delete_surrounding` are not connected.
   - The smoke test emits `commit` by hand (`surface.rs:~672`). It exercises no real IM.
   - Experiment (c) needs preedit handlers: `preedit-start`, `preedit-changed` and `preedit-end`. It also needs surrounding-text handlers and a way to draw the preedit string with its `PangoAttrList`.
   - Fix: build these on a new small widget module (see Spec Inputs), not inside `Surface::new`.

3. **No Typst or spelling path matches MC-02, and the CI use of Typst is unsafe to copy.**
   - `.github/workflows/native-pagination-spike.yml:56-59` downloads Typst v0.13.1 with `curl` and no checksum, then installs it with `sudo install`. R-09 needs a pinned and checksummed source that works offline. This step must not be copied into the Flatpak work.
   - `publication.rs:11-17` calls `Command::new("typst")` from `PATH`. This is the "controlled process" mode that OQ-14 assumes. It is not the library mode. The mode has never been run inside a sandbox, where `PATH` and system fonts differ.
   - Typst has no spell checker. OQ-14's Rust Hunspell-compatible checker has no code anywhere. The only matches for `typst|hunspell|spell|fonts` in `Cargo.toml` and `flatpak/` came back empty.

### Important

4. **`publication.typ` and `src/publication.rs:5-31` — export cannot show embedded-font determinism.**
   - The template does not set `font:`. Typst falls back to whatever is on the host (Noto Serif in CI). The compile call has no `--font-path` or `--ignore-system-fonts`.
   - A sandbox PDF could embed a different font than the CI one, and nothing would catch it.
   - Fix: pass a bundled font directory and `--ignore-system-fonts`. Keep the existing `pdffonts` embedded-column check.

5. **`src/publication.rs:12-30` — export has no timeout or output limit.**
   - It uses `.output()` with no timeout, and it spawns a subprocess. Stderr is returned verbatim as an `io::Error`, which can leak paths.
   - This is acceptable in a spike, but a production brief should not copy it.
   - The input handling is safe: the manuscript goes in as data via `read("manuscript.txt")`. The CI `#eval(` check proves it. Keep that check.

6. **`src/publication.rs:5-31` and `publication.typ` — export is not chapter-aware.**
   - Chapters are not modelled. Blank lines are dropped and `\n` splits paragraphs. Headings, page-break-per-chapter and the empty or trailing chapter are untested.
   - Experiment (a) needs those cases. For (b), a two-chapter Italian fixture with accents, guillemets and `#` would be a better smoke input than the 7-line `fixtures/manuscript.md`.

7. **`src/surface.rs` — 746 lines, three responsibilities.**
   - It holds `Snapshot` and hit-testing, `Surface` input, key and IM handling, and the smoke, e2e and large_smoke harnesses. `Surface` has 9 fields and `key()` is a long match.
   - This breaks AGENTS.md §2.2 (new job gets a new module). The plan already says M10 rewrites the widget and reuses only the layout core.
   - Fix: for M3, add `src/ime_widget.rs` (the experiment (c) widget) and do not extend `surface.rs`. Leave `surface.rs` frozen as evidence.

8. **`src/lib.rs` — the reusable core is split unevenly.**
   - `lib.rs` exports `pagination`, `publication`, `sample`, `line_pages` and `incremental`. `geometry`, `surface` and `ui` live in `main.rs` and cannot be called from a library test.
   - `sample::manuscript` and `publication::export_pdf` are therefore the only pieces reachable without GTK. `cargo test --no-default-features` passes in CI.
   - `main.rs:5-14` repeats `#[cfg(feature = "gui")]` on every arm. That is noise to remove when adding more flags.

9. **Reproducibility.**
   - There is no committed `Cargo.lock`. The workflow uses unpinned `cargo +stable` and never passes `--locked`. AGENTS.md §2 says to preserve a committed lockfile.
   - `.gitignore` lists only `/target/` and `/manuscript.pdf`. The lock file is simply missing, so every CI run resolves fresh dependencies.
   - Fix: commit a lockfile and add `--locked` before any M3 evidence is taken. Evidence from unlocked builds is not repeatable.

10. **`.github/workflows/native-pagination-spike.yml` — CI cannot give M3 evidence.**
    - It is path-filtered and runs on Ubuntu 24.04 apt GTK, which is GTK 4.14 (my recollection), not the GNOME 50 runtime. It uses Xvfb with no AT-SPI bus; the RESULTS.md log shows the accessibility bus is missing.
    - There is no Flatpak step. Experiments (b) and (c) need `flatpak-builder` or the existing `flatpak.yml` to run under the GNOME 50 runtime. Orca and IME cannot be checked on Xvfb.
    - Fix: add a manually triggered job in the existing container or Flatpak workflow. Record the exact versions in the verdict file.

11. **`RESULTS.md` and `VALIDATION.md` — old evidence, easy to misread.**
    - The status table header says 2026-12-07 and the file is chronological, so the top table supersedes the narrative below it. The two files disagree on small points (708/709 pages versus 1,699 pages, depending on page geometry). There is also a "Third experiment" paragraph saying CI "must be checked".
    - The six "owner-reported" local checks apply to an earlier non-virtualized surface, not the latest candidate. The Wayland versus X11 backend was never recorded.
    - Do not reuse any of it as MC-01 or MC-03 evidence. MC-01 needs a fresh written verdict against each spec §6.1 criterion.

### Suggestions

12. `src/pagination.rs`, `src/incremental.rs` and `src/line_pages.rs` follow AGENTS.md style: small functions, `Result` with a static message and `#[cfg(test)]` modules. Reuse them as is.
13. `src/sample.rs` is a deterministic synthetic fixture. Add a Unicode and chapter variant rather than editing `manuscript(true)`, since the benchmarks depend on it.
14. `tools/keyboard_smoke.py` is X11/xdotool based. Reuse the pattern for typing into the new widget, but note xdotool does not drive an IM.

## Test coverage baseline

| Area | Coverage |
|---|---|
| Pure logic (`pagination`, `incremental`, `line_pages`, `sample`) | About 15 `#[test]`s, run in CI with and without the `gui` feature. Good. |
| `geometry.rs`, `line_probe.rs`, `line_benchmark.rs`, `ui.rs`, `surface.rs` | No `#[test]`s. They are exercised as CLI flags (`--smoke`, `--geometry`, `--surface-smoke` and so on) with `assert!`s. A failure exits non-zero. |
| Typst export | One CI step: page size, embedded fonts, literal text, no-overwrite. There is no Rust test for `export_pdf`, and no negative test for a failing `typst`. |
| IME | `commit` signal only. Preedit, surrounding text and `delete_surrounding` are untested. |
| Accessibility | None. There is no `AccessibleText`, no AT-SPI query and no Orca run. |
| Spell check | None. |

## What was done well

- The experiments are honest about their limits. RESULTS.md says "partial experimental evidence" and refuses to count the commit-only IME as a pass.
- The Typst call treats the manuscript as data. The tempdir, `--root`, `create_new` output and the `#eval(` literal check form a safe pattern worth keeping.
- The layout core has real invariants. Exact source-coverage checks, cache-versus-full-recompute equivalence and bounded viewport drawing are tested in both feature configurations.

## Spec Inputs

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