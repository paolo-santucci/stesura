#!/usr/bin/env bash
# Runs `--latency` of the chapter-sheets spike under Xvfb (FR-07, NFR-01).
#
# Release build only: the mode refuses a debug build with exit 64. xdotool
# types into the spike's window, so Xvfb and xdotool must be installed.
# stdout carries only the EvidenceRecord line; diagnostics go to stderr.
#
#   STESURA_LATENCY_INJECT_MS=60 tools/latency_drive.sh   # must exit 1
#   SKIP_BUILD=1 tools/latency_drive.sh                   # reuse the binary
set -euo pipefail

spike="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
binary="${spike}/target/release/stesura-chapter-sheets-spike"

for tool in xdotool xvfb-run dbus-run-session; do
    command -v "${tool}" >/dev/null || { echo "latency_drive: ${tool} is required" >&2; exit 69; }
done

if [[ -z "${SKIP_BUILD:-}" ]]; then
    (cd "${spike}" && cargo build --release --locked >&2)
fi

# xdotool drives X11 only; a Wayland session in the environment would make GTK
# open a Wayland window that Xvfb never sees.
unset WAYLAND_DISPLAY
export GDK_BACKEND=x11

# Without a window manager the GTK frame clock stalls; repaint instantly.
export GDK_DEBUG="${GDK_DEBUG:-no-vsync}"
exec xvfb-run -a -s "-screen 0 1280x1024x24" dbus-run-session -- "${binary}" --latency
