#!/usr/bin/env python3
"""AT-SPI readback driver for the M3 spikes (FR-10, FR-25, NFR-04, NFR-05).

Starts the application under test (which must run its --a11y-probe mode),
reads protocol lines from its stdout

    ready step <k> <expected-caret> <text-length>

samples the accessible text widget through an AT-SPI layer, compares caret
offset and character count with the expected values and answers "next" on
the application's stdin. It emits one JSON line per step on `out`.

Exit codes: 0 all steps matched (and at least MIN_STEPS were sampled),
1 a mismatch or too few steps, 69 the AT-SPI registry was unreachable
within REGISTRY_TIMEOUT_S (never a pass).
"""
import argparse
import json
import subprocess
import sys
import threading
import time

REGISTRY_TIMEOUT_S = 10.0
MIN_STEPS = 10
TEXT_LOOKUP_TIMEOUT_S = 10.0
EXIT_OK, EXIT_MISMATCH, EXIT_UNAVAILABLE = 0, 1, 69


class GiAtspi:
    """Real AT-SPI layer; needs PyGObject with Atspi-2.0 and a session bus.

    Not exercised by the unit tests (no registry in CI): the tests inject a
    fake with the same two methods.
    """

    def __init__(self, app_name):
        self._app_name = app_name
        self._text = None

    def connect(self):
        import gi
        gi.require_version("Atspi", "2.0")
        from gi.repository import Atspi
        Atspi.init()
        # Registry reachability only: the application under test is started
        # after connect(), so its text widget is located lazily in snapshot().
        Atspi.get_desktop(0).get_child_count()

    def _locate_text(self):
        from gi.repository import Atspi, GLib
        # connect() listed the desktop before the application existed. libatspi
        # keeps that list and updates it from events, which need the main
        # context iterated (this script runs no loop); drop the cache as well,
        # so a registration it mishandled is fetched again.
        context = GLib.MainContext.default()
        while context.iteration(False):
            pass
        desktop = Atspi.get_desktop(0)
        desktop.clear_cache()
        for i in range(desktop.get_child_count()):
            app = desktop.get_child_at_index(i)
            if app is not None and app.get_name() == self._app_name:
                found = self._find_text(app)
                if found is not None:
                    return found
        return None

    def _describe(self):
        """Application names and the matching app's accessible tree, for the failure message."""
        from gi.repository import Atspi
        desktop = Atspi.get_desktop(0)
        names = []
        tree = []

        def walk(node, depth):
            if depth > 6:
                return
            tree.append("%s%s:%s text=%s" % ("  " * depth, node.get_role_name(), node.get_name(),
                                            node.get_text_iface() is not None))
            for i in range(node.get_child_count()):
                walk(node.get_child_at_index(i), depth + 1)

        for i in range(desktop.get_child_count()):
            app = desktop.get_child_at_index(i)
            if app is None:
                continue
            names.append(app.get_name())
            if app.get_name() == self._app_name:
                walk(app, 0)
        return "apps=%r wanted=%r tree=\n%s" % (names, self._app_name, "\n".join(tree[:60]))

    @staticmethod
    def _find_text(node):
        if node.get_text_iface() is not None:
            return node.get_text_iface()
        for i in range(node.get_child_count()):
            found = GiAtspi._find_text(node.get_child_at_index(i))
            if found is not None:
                return found
        return None

    def snapshot(self):
        deadline = time.monotonic() + TEXT_LOOKUP_TIMEOUT_S
        # What each failed look-up saw, kept while the application is alive: by
        # the time the deadline passes it may already have exited.
        seen = []
        while self._text is None:
            self._text = self._locate_text()
            if self._text is None:
                view = self._describe()
                if view not in seen:
                    seen.append(view)
                if time.monotonic() > deadline:
                    raise RuntimeError("accessible text widget not found; seen while waiting:\n" + "\n".join(seen))
                time.sleep(0.2)
        return self._text.get_caret_offset(), self._text.get_character_count()


def _connect_with_deadline(atspi, timeout):
    """True when atspi.connect() returns cleanly within `timeout` seconds."""
    outcome = []

    def attempt():
        try:
            atspi.connect()
            outcome.append(True)
        except Exception:
            outcome.append(False)

    worker = threading.Thread(target=attempt, daemon=True)
    worker.start()
    worker.join(timeout)
    return bool(outcome and outcome[0])


def run(app_cmd, atspi, registry_timeout=REGISTRY_TIMEOUT_S, out=sys.stdout):
    if not _connect_with_deadline(atspi, registry_timeout):
        print(json.dumps({"status": "unavailable", "reason": "AT-SPI registry unreachable"}), file=out)
        return EXIT_UNAVAILABLE
    app = subprocess.Popen(app_cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    mismatches = 0
    steps = 0
    try:
        for line in app.stdout:
            fields = line.split()
            if len(fields) != 5 or fields[:2] != ["ready", "step"]:
                continue
            step, want_caret, want_len = (int(f) for f in fields[2:])
            got_caret, got_len = atspi.snapshot()
            ok = (got_caret, got_len) == (want_caret, want_len)
            mismatches += 0 if ok else 1
            steps += 1
            print(json.dumps({
                "step": step, "status": "ok" if ok else "mismatch",
                "expected": {"caret": want_caret, "length": want_len},
                "observed": {"caret": got_caret, "length": got_len},
            }), file=out)
            app.stdin.write("next\n")
            app.stdin.flush()
    finally:
        app.stdin.close()
        app.stdout.close()
        app.wait()
    if mismatches or steps < MIN_STEPS:
        return EXIT_MISMATCH
    return EXIT_OK


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app-name", default="stesura")
    parser.add_argument("--registry-timeout", type=float, default=REGISTRY_TIMEOUT_S)
    parser.add_argument("app_cmd", nargs="+", help="application command, after --")
    args = parser.parse_args(argv)
    return run(args.app_cmd, GiAtspi(args.app_name), args.registry_timeout)


if __name__ == "__main__":
    sys.exit(main())
