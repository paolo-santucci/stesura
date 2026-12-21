# Verdict: experiment c

| Field | Value |
|---|---|
| Date | 2026-12-21 |
| Experiment | c |
| Parent criteria | MC-03 (spec 6.1 phase 3, R-06) |
| Commit | eba5c14ec4f5b0cbf259bf55f44fc639c84d6bcd (PR #14 head; the pull_request runs check out its merge ref, so records carry that SHA) |
| GTK / Libadwaita | GTK 4.22.4 / libadwaita 1.9.1 (CI records); gtk4-rs 0.11.5, libadwaita-rs 0.9.2 (Cargo.lock) |
| Other versions | rustc 1.100.1 (20ddd0171 2026-11-25); python3-gi and at-spi2-core from the runner; no IBus, no Orca |
| Backend and renderer | X11 under Xvfb; scripted IM context and gtk-im-context-simple; AT-SPI session bus for the readback; not Wayland, not IBus |
| Build profile | debug (cargo run --locked, CARGO_PROFILE_DEV_DEBUG default) |
| Time box | One widget; IM paths: scripted context, gtk-im-context-simple; one AT-SPI readback suite; one manual session (spec 4.3.4) |
| Stop rule | gtk4-rs 0.11 lacks a binding for AccessibleText or IMContext subclassing that needs unsafe FFI, or a part cannot be shown on GTK 4.22 (spec 4.3.4) |
| Stop rule hit | no |
| Outcome | PASS |

| Criterion | FR | Kind | Result | Evidence | Notes |
|---|---|---|---|---|---|
| C-PREEDIT | FR-23 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423249, artifact text-input-a11y-evidence: preedit and dead-key checks, 3 byte-identical runs each, C-PREEDIT pass | Scripted IM context and real gtk-im-context-simple dead key; not IBus evidence |
| C-SURROUNDING | FR-24 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423249, artifact text-input-a11y-evidence: surrounding check, 3 byte-identical runs, C-SURROUNDING pass | Scripted context only, so the ibus-typing-booster path is not shown |
| C-ATEXT | FR-25 | automated | pass | CI https://github.com/paolo-santucci/stesura/actions/runs/50792423249, artifact text-input-a11y-evidence: atspi_readback.py, 3 byte-identical runs of 13 steps (a11y-1 to a11y-3.jsonl), all ok | Automated AT-SPI, Xvfb, no Orca. Checks caret offset and character count over accents, a combining mark and an emoji |
| C-MANUAL | FR-26 | not tested | not tested | - | path: owner session, cargo run --locked -- --manual on GNOME 50 Wayland with an IBus composing engine, ibus-typing-booster and Orca; reason: no named person performed it and the host has no IBus or Orca |

Evidence: automated = CI run URL + artifact + criterion line, or "local: <command>" (not CI-verified);
manual = "performer: <name>; date: YYYY-MM-DD; session: <GNOME version, Wayland or X11, IM engine, Orca version>".

Automated versus manual: preedit (C-PREEDIT) and surrounding text (C-SURROUNDING) were automated locally with scripted and simple IM contexts; accessible text (C-ATEXT) is automated only through the AT-SPI readback and that step did not run here; the IBus engine, ibus-typing-booster and Orca checks are manual and not performed.

## Decision

MC-03: pass. Preedit, surrounding text and accessible text are demonstrated on GTK 4.22.4 by automated checks, so no alternative and no ADR is needed. C-MANUAL is outstanding under the allowance in spec 5.2.3: no IBus engine, ibus-typing-booster or Orca session has been performed (FR-26: the automated and manual parts are as listed above).

## Consequences

gtk4-rs 0.11.5 provides AccessibleTextImpl and IMContextImpl subclassing without unsafe code. The manual session remains the check that a real input method and screen reader behave as the automated ones suggest.

## History (not evidence)

Earlier results such as 2026-12-07 go here and are never cited in the Evidence column. Observations of this run: `cargo test --locked` without a display fails check_scenarios (needs Xvfb) while the workflow step runs it without xvfb-run; `cargo fmt --check` reports differences in src/text_model.rs.
