"""Rules of tests/together.sh and tests/module_smoke.sh, with stand-ins for the programs."""
import os
import pathlib
import subprocess
import tempfile
import time
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
TOGETHER = ROOT / "tests/together.sh"
MODULE_SMOKE = ROOT / "tests/module_smoke.sh"


def together(commands):
    return subprocess.run(["sh", TOGETHER], input=commands, capture_output=True, text=True)


class TogetherTests(unittest.TestCase):
    def test_all_passed(self):
        done = together("echo one\n\necho two\n")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("::group::echo one\none\n::endgroup::", done.stdout)
        self.assertIn("::group::echo two\ntwo\n::endgroup::", done.stdout)

    def test_any_failure_fails_wherever_it_stands(self):
        for commands in ("false\ntrue\ntrue\n", "true\nfalse\ntrue\n", "true\ntrue\nexit 7\n"):
            with self.subTest(commands):
                done = together(commands)
                self.assertEqual(done.returncode, 1)
                self.assertEqual(done.stdout.count("::error::"), 1)

    def test_a_failure_does_not_hide_the_others(self):
        done = together("echo broken >&2; exit 3\nsleep 0.2; echo later\n")
        self.assertIn("broken", done.stdout)
        self.assertIn("later", done.stdout)
        self.assertIn("::error::status 3: echo broken", done.stdout)

    def test_a_last_line_without_an_end_counts(self):
        self.assertEqual(together("true\nfalse").returncode, 1)

    def test_nothing_to_run_is_a_failure(self):
        self.assertEqual(together("\n").returncode, 1)

    def test_a_command_cannot_read_the_others(self):
        done = together("cat\necho second\n")
        self.assertIn("::group::echo second\nsecond\n", done.stdout)

    def test_each_starts_when_its_line_arrives(self):
        done = subprocess.Popen(
            ["sh", TOGETHER], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True
        )
        with tempfile.TemporaryDirectory() as folder:
            first = pathlib.Path(folder) / "first"
            done.stdin.write(f"touch '{first}'\n")
            done.stdin.flush()
            deadline = time.monotonic() + 5
            while not first.exists() and time.monotonic() < deadline:
                time.sleep(0.01)
            self.assertTrue(first.exists(), "the first waits for the whole list")
            done.communicate("true\n")
        self.assertEqual(done.returncode, 0)

    def test_they_run_at_the_same_time(self):
        start = time.monotonic()
        self.assertEqual(together("sleep 1\n" * 4).returncode, 0)
        self.assertLess(time.monotonic() - start, 3)


class ModuleSmokeTests(unittest.TestCase):
    """A stand-in `cargo` builds a program that prints GOLDEN; `python3` records its arguments."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = pathlib.Path(folder.name)
        self.binaries = self.root / "binaries"
        (self.root / "tests/golden").mkdir(parents=True)
        (self.root / "target/debug").mkdir(parents=True)
        self.calls = self.root / "calls"
        self.stub(
            "cargo",
            'echo "cargo $*" >> "$CALLS"\n'
            """printf '#!/bin/sh\\necho "%s"\\nexit ${SMOKE_STATUS:-0}\\n' "$*" > target/debug/stesura\n"""
            "chmod +x target/debug/stesura",
        )
        self.stub("xvfb-run", 'shift\nexec "$@"')
        self.stub("dbus-run-session", 'shift\nexec "$@"')
        self.stub("python3", 'echo "python3 $*" >> "$CALLS"\nexit ${KEYS_STATUS:-0}')
        self.golden("smoke-en", "build --locked -p stesura")
        self.golden("smoke-en-poetry", "build --locked -p stesura --features poetry")

    def stub(self, name, body):
        program = self.root / "bin" / name
        program.parent.mkdir(exist_ok=True)
        program.write_text(f"#!/bin/sh\n{body}\n")
        program.chmod(0o755)

    def golden(self, name, text):
        (self.root / f"tests/golden/{name}.txt").write_text(text + "\n")

    def smoke(self, *arguments, **environment):
        path = f"{self.root / 'bin'}{os.pathsep}{os.environ['PATH']}"
        return subprocess.run(
            ["sh", MODULE_SMOKE, *arguments],
            cwd=self.root,
            env={**os.environ, "PATH": path, "CALLS": str(self.calls), **environment},
            capture_output=True,
            text=True,
        )

    def built(self):
        for name in ("none", "poetry"):
            self.assertEqual(self.smoke("build", self.binaries, name).returncode, 0)

    def test_each_run_uses_its_own_build(self):
        self.built()
        for name, flags in (("none", ""), ("poetry", " --features poetry")):
            done = self.smoke("run", self.binaries, name)
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            keys = f"python3 tests/keyboard_smoke.py --binary {self.binaries}/stesura-{name}{flags}\n"
            self.assertIn(keys, self.calls.read_text())

    def test_other_output_than_the_golden_file_fails(self):
        self.built()
        self.golden("smoke-en-poetry", "something else")
        self.assertNotEqual(self.smoke("run", self.binaries, "poetry").returncode, 0)

    def test_a_missing_golden_file_fails(self):
        self.built()
        (self.root / "tests/golden/smoke-en-poetry.txt").unlink()
        self.assertNotEqual(self.smoke("run", self.binaries, "poetry").returncode, 0)

    def test_a_failed_application_smoke_fails(self):
        self.built()
        self.assertEqual(self.smoke("run", self.binaries, "none", SMOKE_STATUS="4").returncode, 4)

    def test_a_failed_keyboard_smoke_fails(self):
        self.built()
        self.assertEqual(self.smoke("run", self.binaries, "none", KEYS_STATUS="5").returncode, 5)

    def test_a_failed_build_fails(self):
        self.stub("cargo", "exit 6")
        self.assertEqual(self.smoke("build", self.binaries, "none").returncode, 6)


if __name__ == "__main__":
    unittest.main()
