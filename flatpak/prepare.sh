#!/bin/sh
# Fetch locked dependencies before entering the network-disabled build sandbox.
set -eu
cd "$(dirname "$0")/.."
cargo vendor --locked flatpak/vendor > flatpak/cargo-config.toml.tmp
# Cargo emits paths relative to the checkout; the vendor source is mounted
# at the module root inside the sandbox.
sed 's|directory = "flatpak/vendor"|directory = "/run/build/stesura/vendor"|' flatpak/cargo-config.toml.tmp > flatpak/cargo-config.toml
rm flatpak/cargo-config.toml.tmp
grep -Fx 'directory = "/run/build/stesura/vendor"' flatpak/cargo-config.toml
