# Verdict: experiment c

| Field | Value |
|---|---|
| Date | 2026-12-21 |
| Experiment | c |
| Parent criteria | MC-03 (spec 6.1 phase 3, R-06) |
| Commit | f1b37296be6fed8a9e33eab3144d0d2f65d0ceb7 plus the uncommitted, untracked working tree of spikes/text-input-a11y (no commit of the experiment exists yet, so no exact-SHA CI run) |
| GTK / Libadwaita | GTK 4.22.4 / libadwaita 1.9.1 (host pkg-config); gtk4-rs 0.11.5, libadwaita-rs 0.9.2 (Cargo.lock) |
| Other versions | rustc 1.100.1 (20ddd0171 2026-11-25), cargo 1.100.1; Python 3.14 without PyGObject; no IBus, no Orca, no at-spi-bus-launcher on the host |
| Backend and renderer | X11 under Xvfb (xvfb-run), default GSK renderer; scripted IM context and gtk-im-context-simple; not Wayland, not IBus |
| Build profile | debug (cargo run --locked, CARGO_PROFILE_DEV_DEBUG default) |
| Time box | One widget; IM paths: scripted context, gtk-im-context-simple; one AT-SPI readback suite; one manual session (spec 4.3.4) |
| Stop rule | gtk4-rs 0.11 lacks a binding for AccessibleText or IMContext subclassing that needs unsafe FFI, or a part cannot be shown on GTK 4.22 (spec 4.3.4) |
| Stop rule hit | no |
| Outcome | PENDING |

| Criterion | FR | Kind | Result | Evidence | Notes |
|---|---|---|---|---|---|
| C-PREEDIT | FR-23 | automated | pass | local: xvfb-run -a dbus-run-session -- cargo run --locked --quiet -- --check preedit, 3 runs, byte-identical, exit 0 (not CI-verified) and xvfb-run -a dbus-run-session -- cargo run --locked --quiet -- --check dead-key, 3 runs, byte-identical, exit 0 (not CI-verified) | Scripted IM context (preedit drawn at caret, cancel, commit-before-end) and real gtk-im-context-simple dead key; Xvfb; not IBus evidence |
| C-SURROUNDING | FR-24 | automated | pass | local: xvfb-run -a dbus-run-session -- cargo run --locked --quiet -- --check surrounding, 3 runs, byte-identical, exit 0 (not CI-verified) | 27 of 27 surrounding samples match the model (accents, combining mark, emoji); delete-surrounding clamped; scripted context only, so the ibus-typing-booster path is not shown |
| C-ATEXT | FR-25 | not tested | not tested | - | AT-SPI registry unreachable on this host (atspi_readback.py exit 69: no PyGObject, no at-spi-bus-launcher); 6 unit tests incl. the a11y script pass under xvfb-run but are not a readback; the CI workflow step (ubuntu-26.04) has not run, so no accessible-text evidence exists yet |
| C-MANUAL | FR-26 | not tested | not tested | - | path: owner session, cargo run --locked -- --manual on GNOME 50 Wayland with an IBus composing engine, ibus-typing-booster and Orca; reason: no named person performed it and the host has no IBus or Orca |

Evidence: automated = CI run URL + artifact + criterion line, or "local: <command>" (not CI-verified);
manual = "performer: <name>; date: YYYY-MM-DD; session: <GNOME version, Wayland or X11, IM engine, Orca version>".

Automated versus manual: preedit (C-PREEDIT) and surrounding text (C-SURROUNDING) were automated locally with scripted and simple IM contexts; accessible text (C-ATEXT) is automated only through the AT-SPI readback and that step did not run here; the IBus engine, ibus-typing-booster and Orca checks are manual and not performed.

## Decision

MC-03: pending because C-ATEXT (accessible text read back over AT-SPI) is not tested on this host and a Must criterion cannot be passed unevidenced; the stop rule was not hit, so no alternative is proposed.

## Consequences

No ADR is written: gtk4-rs 0.11.5 provides AccessibleTextImpl and IMContextImpl subclassing without unsafe code (grep for unsafe in src finds none), and preedit and surrounding text are shown on GTK 4.22.4. The outcome becomes PASS only when the AT-SPI readback step passes in CI or locally (3 identical runs, 0 mismatches); if it fails, the outcome is ALTERNATIVE (hidden GtkTextView accessibility proxy) with an ADR in Status Proposed that needs owner approval before the verdict can be final. Until then `verdict_lint.py --experiment c --final` exits 1 on Outcome PENDING, which is the recorded outstanding item.

## History (not evidence)

Earlier results such as 2026-12-07 go here and are never cited in the Evidence column. Observations of this run: `cargo test --locked` without a display fails check_scenarios (needs Xvfb) while the workflow step runs it without xvfb-run; `cargo fmt --check` reports differences in src/text_model.rs.
