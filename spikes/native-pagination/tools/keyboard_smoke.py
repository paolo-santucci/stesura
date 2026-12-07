#!/usr/bin/env python3
"""Real X11 key events into the GTK prototype; synthetic fixture only.
Run under Xvfb/dbus with xdotool and the built debug executable.
This does not validate Wayland, real IME preedit or Orca.
"""
import os
from pathlib import Path
import subprocess
import tempfile
import time

BINARY = Path("target/debug/stesura-pagination-spike").resolve()


def xdo(*args):
    return subprocess.check_output(["xdotool", *args], text=True, timeout=8).strip()


def key(*keys):
    xdo("key", "--clearmodifiers", "--delay", "45", *keys)
    time.sleep(0.18)


def capture(path, previous):
    key("ctrl+alt+s")
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        data = path.read_bytes()
        if len(data) > previous:
            newline = data.find(b"\n", previous)
            if newline != -1:
                size, cursor, anchor = map(int, data[previous:newline].split())
                end = newline + 1 + size
                if len(data) > end and data[end:end + 1] == b"\n":
                    return data[newline + 1:end].decode("utf-8"), cursor, anchor, end + 1
        time.sleep(0.05)
    raise AssertionError("GTK did not capture test state")


with tempfile.TemporaryDirectory() as work:
    report = Path(work) / "report.bin"
    proc = subprocess.Popen([str(BINARY), "--surface-e2e", str(report)], env={**os.environ, "GDK_BACKEND": "x11", "GTK_IM_MODULE": "simple"})
    try:
        # xdotool search --sync has no timeout on its own.
        window = xdo("search", "--sync", "--onlyvisible", "--name", "^Stesura facing pages spike$").splitlines()[-1]
        xdo("windowfocus", "--sync", window)
        time.sleep(0.25)

        original, cursor, anchor, pos = capture(report, 0)
        assert original.startswith("Elisa") and cursor == anchor == 0

        # Cross-page selection: whole manuscript, no synthetic page characters.
        key("ctrl+Home", "ctrl+shift+End")
        text, cursor, anchor, pos = capture(report, pos)
        assert text == original and (cursor, anchor) == (len(original), 0)

        key("ctrl+c", "ctrl+x")
        text, cursor, anchor, pos = capture(report, pos)
        assert text == "" and cursor == anchor == 0
        key("ctrl+v")
        text, cursor, anchor, pos = capture(report, pos)
        assert text == original

        # Keep a nonempty selection through both view transitions.
        key("ctrl+Home", "shift+Right", "shift+Right", "shift+Right")
        text, cursor, anchor, pos = capture(report, pos)
        assert text == original and (cursor, anchor) == (3, 0)
        key("ctrl+shift+p")
        text, cursor, anchor, pos = capture(report, pos)
        assert text == original and (cursor, anchor) == (3, 0)
        key("ctrl+shift+p")
        text, cursor, anchor, pos = capture(report, pos)
        assert text == original and (cursor, anchor) == (3, 0)

        # A single typed character is a single undoable replacement.
        xdo("type", "--clearmodifiers", "Q")
        time.sleep(0.2)
        expected = "Q" + original[3:]
        text, cursor, anchor, pos = capture(report, pos)
        assert text == expected and cursor == anchor == 1
        key("ctrl+z")
        text, cursor, anchor, pos = capture(report, pos)
        assert text == original
        key("ctrl+shift+z")
        text, cursor, anchor, pos = capture(report, pos)
        assert text == expected
        key("ctrl+alt+q")
        assert proc.wait(timeout=5) == 0
        print("X11 keyboard E2E PASS: cross-page selection, native clipboard, view switch, typing, Undo/Redo")
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=5)
