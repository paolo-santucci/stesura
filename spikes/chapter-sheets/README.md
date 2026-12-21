# chapter-sheets spike (experiment a)

Throwaway experiment of milestone M3: one sheet per chapter, drawn in a single `GtkTextView`, with chapter titles outside the text buffer. It is not production code and is not part of the root workspace (own `[workspace]`, own `Cargo.lock`).

Result: see [VERDICT.md](VERDICT.md). Lint it with
`python3 -I ../m3-common/verdict_lint.py VERDICT.md --experiment a [--final]`.

## Run it

Needs GTK 4.22 and libadwaita 1.9 (the GNOME 50 floor); otherwise the binary exits 69. Run the GTK modes on X11 under Xvfb, never in a Wayland session:

```sh
cargo test --locked --no-default-features          # GTK-free domain tests
env -u WAYLAND_DISPLAY GDK_BACKEND=x11 xvfb-run -a dbus-run-session -- cargo test --locked   # GTK tests, about 3 minutes
env -u WAYLAND_DISPLAY GDK_BACKEND=x11 GDK_DEBUG=no-vsync xvfb-run -a dbus-run-session -- cargo run --locked -- --smoke
# one of: scroll boundary resize zoom empty-trailing large titles ime-dead-key
env -u WAYLAND_DISPLAY GDK_BACKEND=x11 GDK_DEBUG=no-vsync xvfb-run -a dbus-run-session -- cargo run --locked -- --check scroll
#   --check resize --width 500      one window width      --check zoom --zoom 150     one zoom step
cargo build --release --locked && SKIP_BUILD=1 tools/latency_drive.sh      # A-LARGE-LATENCY, needs xdotool
xvfb-run -a dbus-run-session -- python3 -I ../m3-common/atspi_readback.py -- target/release/stesura-chapter-sheets-spike --a11y-probe
cargo run --locked -- --manual                     # real session: IBus and Orca by hand
```

`--check large` and `--check scroll` walk the 100-chapter fixture (about 40 seconds in a debug build); the process stops itself above 2 GiB resident memory.

Exit codes: 0 pass, 1 a check failed, 64 usage error or debug build for `--latency`, 69 floor or AT-SPI registry unavailable (recorded as "not tested", never as pass).

## Rules of the experiment

- Attempt budget: strategies S1 and S2, at most 3 fix attempts each; stop rule and outcome rules are in the verdict header.
- Evidence labelled "local" is not CI-verified. Xvfb results are not Wayland evidence, and a run without Orca says nothing about Orca.
- Synthetic fixture only (seed 1, 100 chapters, 150,000 words, chapter 37 empty); no real manuscripts.
