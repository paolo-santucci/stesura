# Text input and accessible text spike (experiment c)

Feasibility spike for risk R-06 (milestone M3, criterion MC-03): can a custom `gtk::Widget` show IME preedit inline, supply surrounding text and expose accessible text on the GNOME 50 floor (GTK 4.22, libadwaita 1.9)? It is a standalone Cargo project (own `[workspace]`), not part of the application build, and it touches nothing under `src/` or `crates/`.

The result is in [VERDICT.md](VERDICT.md). Its outcome is PENDING until the AT-SPI readback has run (see "Automated versus manual").

## Layout

- `src/text_model.rs`: GTK-free text model (scalar offsets, surrounding text, delete-surrounding clamping).
- `src/widget.rs`, `src/accessible.rs`: `ProbeTextWidget`, role TextBox, `AccessibleText` implementation; the `IMContext` is injected.
- `src/scripted_im.rs`: test-only `IMContext` subclass that replays preedit and commit sequences.
- `src/checks/`: the `--check` modes and the `--a11y-probe` mode.

## Commands

```sh
cargo test --locked --no-default-features                     # model only, no GTK
xvfb-run -a dbus-run-session -- cargo test --locked           # with GTK; check_scenarios needs a display
xvfb-run -a dbus-run-session -- cargo run --locked --quiet -- --check preedit      # also: surrounding, dead-key
# AT-SPI readback: needs PyGObject with Atspi-2.0 and at-spi-bus-launcher; exit 69 means "not tested"
xvfb-run -a dbus-run-session -- bash -c 'at-spi-bus-launcher --launch-immediately & sleep 2; GTK_A11Y=atspi python3 -I ../m3-common/atspi_readback.py --app-name text-input-a11y-probe -- cargo run --locked --quiet -- --a11y-probe'
python3 -I ../m3-common/verdict_lint.py VERDICT.md --experiment c --final   # run from this directory
```

## Automated versus manual

| Part | Criterion | How it is checked | Status |
|---|---|---|---|
| Preedit | C-PREEDIT | scripted IM context and gtk-im-context-simple (xdotool dead key) under Xvfb | automated, local run recorded |
| Surrounding text | C-SURROUNDING | scripted IM context, 27 samples, delete-surrounding clamping | automated, local run recorded |
| Accessible text | C-ATEXT | `--a11y-probe` read back by `atspi_readback.py` over AT-SPI | automated, not run yet (no registry on the host); CI step pending |
| IBus engine, ibus-typing-booster, Orca | C-MANUAL | `cargo run --locked -- --manual` in an owner session on GNOME 50 Wayland | manual, not performed |

Xvfb and the scripted IM context are not evidence for IBus, Orca or Wayland. Exit 69 from the readback means "not tested", never a pass.

## Verdict rules

The workflow `.github/workflows/text-input-a11y-spike.yml` runs `verdict_lint.py --experiment c --final`. PASS needs every Must row passing (C-MANUAL may stay "not tested" with path and reason in Notes). If a stop rule is hit, the outcome is ALTERNATIVE (hidden `GtkTextView` accessibility proxy) with an ADR in `docs/decisions/` whose Status is Proposed; the final lint fails until the owner sets it to Approved.
