"""Tests for the AT-SPI readback driver (M3 TASK-02). Stdlib unittest only."""
import io
import os
import sys
import tempfile
import threading
import time
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import atspi_readback  # noqa: E402

# (expected caret, text length); chosen around "è", "e"+U+0301 and "🌱" (astral).
STEPS = [(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 5),
         (6, 6), (7, 7), (8, 8), (9, 9), (10, 10), (11, 11)]

STUB_APP = """
import sys
steps = %r
for k, (caret, length) in enumerate(steps):
    print("ready step %%d %%d %%d" %% (k, caret, length), flush=True)
    if sys.stdin.readline().strip() != "next":
        sys.exit(3)
print("done", flush=True)
"""


class FakeAtspi:
    """Returns a scripted (caret, length) per snapshot, in step order."""

    def __init__(self, values, connect_blocks=False):
        self._values = iter(values)
        self._connect_blocks = connect_blocks

    def connect(self):
        if self._connect_blocks:
            threading.Event().wait()

    def snapshot(self):
        return next(self._values)


class ReadbackTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.app = [sys.executable, "-c", STUB_APP % (STEPS,)]
        self.out = io.StringIO()

    def drive(self, atspi, timeout=10.0):
        return atspi_readback.run(self.app, atspi, registry_timeout=timeout, out=self.out)

    def test_should_exit_0_when_all_twelve_steps_match(self):
        self.assertEqual(self.drive(FakeAtspi(STEPS)), 0)

    def test_should_exit_1_when_one_caret_is_off_by_one(self):
        bad = list(STEPS)
        bad[7] = (bad[7][0] + 1, bad[7][1])
        self.assertEqual(self.drive(FakeAtspi(bad)), 1)

    def test_should_name_the_failing_step_in_output(self):
        bad = list(STEPS)
        bad[7] = (bad[7][0] + 1, bad[7][1])
        self.drive(FakeAtspi(bad))
        self.assertIn('"step": 7', self.out.getvalue())

    def test_should_exit_1_when_text_length_differs(self):
        bad = list(STEPS)
        bad[3] = (bad[3][0], bad[3][1] + 1)
        self.assertEqual(self.drive(FakeAtspi(bad)), 1)

    def test_should_exit_69_when_registry_never_answers(self):
        self.assertEqual(self.drive(FakeAtspi([], connect_blocks=True), timeout=0.3), 69)

    def test_should_not_print_pass_when_registry_unreachable(self):
        self.drive(FakeAtspi([], connect_blocks=True), timeout=0.3)
        self.assertNotIn("pass", self.out.getvalue().lower())

    def test_should_give_up_within_ten_seconds_by_default(self):
        self.assertEqual(atspi_readback.REGISTRY_TIMEOUT_S, 10.0)

    def test_should_return_promptly_when_registry_unreachable(self):
        start = time.monotonic()
        self.drive(FakeAtspi([], connect_blocks=True), timeout=0.3)
        self.assertLess(time.monotonic() - start, 5.0)

    def test_should_exit_1_when_fewer_than_ten_steps_sampled(self):
        self.app = [sys.executable, "-c", STUB_APP % (STEPS[:5],)]
        self.assertEqual(self.drive(FakeAtspi(STEPS[:5])), 1)

    def test_should_emit_one_json_line_per_step(self):
        self.drive(FakeAtspi(STEPS))
        self.assertEqual(len(self.out.getvalue().strip().splitlines()), 12)


if __name__ == "__main__":
    unittest.main()
