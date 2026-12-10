#!/bin/sh
# Execute from the repository root in the prebuilt image, without network.
set -eu
test "$(id -u)" -ne 0

# Developer CLI tools must be available to the non-root user offline.
vim --version
gh --version
git --version
git filter-repo --version
rg --version

version=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
rustc --version | grep -F "rustc $version "
cargo fmt --version
cargo clippy --version
pkg-config --atleast-version=4.8 gtk4
pkg-config --modversion gtk4 libadwaita-1 pango pangocairo
typst --version | grep -F 'typst 0.13.1'
pdfinfo -v
xdotool --version
flatpak-builder --version
flatpak info --user org.gnome.Platform//50
flatpak info --user org.gnome.Sdk//50
flatpak info --user org.freedesktop.Sdk.Extension.rust-stable//25.08

python3 tests/test_packaging.py
python3 tests/test_flatpak.py
desktop-file-validate data/io.github.paolo_santucci.Stesura.desktop
appstreamcli validate --no-net data/io.github.paolo_santucci.Stesura.metainfo.xml
cargo test --offline --locked --no-default-features
cargo test --offline --locked
runtime=$(mktemp -d)
trap 'rm -rf "$runtime"' EXIT
export XDG_RUNTIME_DIR="$runtime"
xvfb-run -a dbus-run-session -- cargo run --offline --locked -- --smoke
cargo clippy --offline --locked --all-targets -- -D warnings
cargo fmt --all -- --check
