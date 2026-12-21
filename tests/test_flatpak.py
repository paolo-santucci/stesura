"""Manifest contract checks independent of a Flatpak installation."""
import json
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
APP_ID = "io.github.paolo_santucci.Stesura"


class FlatpakTests(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads(
            (ROOT / "flatpak" / f"{APP_ID}.json").read_text()
        )

    def test_identity_and_minimal_permissions(self):
        self.assertEqual(self.manifest["id"], APP_ID)
        self.assertEqual(self.manifest["command"], "stesura")
        self.assertEqual(set(self.manifest["finish-args"]), {
            "--socket=wayland", "--socket=fallback-x11", "--share=ipc"
        })

    def test_runtime_version(self):
        self.assertEqual(self.manifest["runtime-version"], "50")

    def test_offline_locked_build(self):
        self.assertEqual(self.manifest["build-options"]["env"]["CARGO_NET_OFFLINE"], "true")
        module = self.manifest["modules"][0]
        self.assertIn("cargo build --frozen", module["build-commands"])
        self.assertIn("sh data/install.sh target/debug/stesura /app", module["build-commands"])
        self.assertTrue(any(s.get("dest") == "vendor" for s in module["sources"]))
        self.assertTrue(any(s.get("dest-filename") == "config.toml" for s in module["sources"]))

    def test_translations_ship_inside_the_application(self):
        self.assertIs(self.manifest.get("separate-locales"), False)

    def test_permissions_are_pinned(self):
        self.assertEqual(self.manifest["finish-args"], [
            "--socket=wayland", "--socket=fallback-x11", "--share=ipc"
        ])

    def test_build_commands_are_pinned(self):
        commands = self.manifest["modules"][0]["build-commands"]
        self.assertEqual(commands, [
            "rustc --version",
            "cargo --version",
            "cargo build --frozen",
            "sh data/install.sh target/debug/stesura /app",
        ])
        for command in commands:
            self.assertNotIn("--features", command)
            self.assertNotIn("--all-features", command)


if __name__ == "__main__":
    unittest.main()
