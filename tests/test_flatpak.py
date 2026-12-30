"""Manifest contract checks independent of a Flatpak installation."""
import json
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
APP_ID = "io.github.paolo_santucci.Stesura"
# The optional modules of a shipped build, each off until the author turns it on
# (FR-20). The test-only fixture is never one of them.
SHIPPED_FEATURES = "alignment-fonts,cards,chapter-notes,covers,focus-mode,footnotes,goals,litrpg,more-exports,page-views,pen-names,poetry,read-aloud,screenplay,vim-keys"
RELEASE_BUILD = f"cargo build --frozen --release --features {SHIPPED_FEATURES}"
RELEASE_INSTALL = "sh data/install.sh target/release/stesura /app"
PINNED_BUILD_COMMANDS = [
    "rustc --version",
    "cargo --version",
    RELEASE_BUILD,
    RELEASE_INSTALL,
]


def build_command_violations(commands):
    """Contract breaches of the shipped build commands; empty when they hold."""
    found = []
    build = next((c for c in commands if c.startswith("cargo build")), "")
    if "--release" not in build.split():
        found.append("build command lacks --release")
    if "--frozen" not in build.split():
        found.append("build command lacks --frozen")
    if build.partition(" --features ")[2] != SHIPPED_FEATURES:
        found.append("build command does not enable the shipped features only")
    install = next((c for c in commands if "data/install.sh" in c), "")
    if "target/release/stesura" not in install.split():
        found.append("install does not take target/release/stesura")
    return found


class FlatpakTests(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads(
            (ROOT / "flatpak" / f"{APP_ID}.json").read_text()
        )

    def module(self, name):
        return next(module for module in self.manifest["modules"] if module["name"] == name)

    def test_the_site_and_the_beta_are_one_deployment(self):
        """A Pages deployment replaces everything, so one job builds the site beside the beta."""
        workflows = ROOT / ".github" / "workflows"
        publishing = (workflows / "flatpak.yml").read_text()
        on_push = publishing.partition("  push:\n")[2].partition("permissions:")[0]
        self.assertIn("'website/**'", on_push)
        job = publishing.partition("  publish-beta:\n")[2]
        steps = ["website/build.sh site", " site/beta ", "actions/deploy-pages@"]
        places = [job.find(step) for step in steps]
        self.assertNotIn(-1, places)
        self.assertEqual(places, sorted(places))
        others = [path.name for path in workflows.glob("*.yml") if "deploy-pages" in path.read_text()]
        self.assertEqual(others, ["flatpak.yml"])

    def test_typst_is_the_pinned_release_of_the_container(self):
        """Offline PDF export (FR-29): the compiler is in the bundle, checked and with its licence."""
        containerfile = (ROOT / "container" / "Containerfile").read_text()
        version, checksum = (
            re.search(rf"(?m)^ARG {name}=(\S+)$", containerfile).group(1)
            for name in ("TYPST_VERSION", "TYPST_SHA256")
        )
        module = self.module("typst")
        [source] = module["sources"]
        self.assertIn(f"/typst/typst/releases/download/v{version}/typst-x86_64-", source["url"])
        self.assertEqual(source["sha256"], checksum)
        self.assertEqual(module["only-arches"], ["x86_64"])
        self.assertIn("install -Dm755 typst /app/bin/typst", module["build-commands"])
        self.assertIn(
            "install -Dm644 -t /app/share/licenses/typst LICENSE NOTICE", module["build-commands"]
        )

    def test_identity_and_minimal_permissions(self):
        """The network is for painted covers only (PKG-05; owner decision Q14-3)."""
        self.assertEqual(self.manifest["id"], APP_ID)
        self.assertEqual(self.manifest["command"], "stesura")
        self.assertEqual(set(self.manifest["finish-args"]), {
            "--socket=wayland", "--socket=fallback-x11", "--share=ipc",
            "--share=network",
            "--filesystem=xdg-documents/Stesura:create",
            # The socket of the speech service of the computer (LNG-07).
            "--filesystem=xdg-run/speech-dispatcher:ro",
        })

    def test_runtime_version(self):
        self.assertEqual(self.manifest["runtime-version"], "50")

    def test_offline_locked_build(self):
        self.assertEqual(self.manifest["build-options"]["env"]["CARGO_NET_OFFLINE"], "true")
        module = self.module("stesura")
        self.assertIn(RELEASE_BUILD, module["build-commands"])
        self.assertIn(RELEASE_INSTALL, module["build-commands"])
        self.assertTrue(any(s.get("dest") == "vendor" for s in module["sources"]))
        self.assertTrue(any(s.get("dest-filename") == "config.toml" for s in module["sources"]))

    def test_translations_ship_inside_the_application(self):
        self.assertIs(self.manifest.get("separate-locales"), False)

    def test_permissions_are_pinned(self):
        self.assertEqual(self.manifest["finish-args"], [
            "--socket=wayland", "--socket=fallback-x11", "--share=ipc",
            "--share=network",
            "--filesystem=xdg-documents/Stesura:create",
            # The socket of the speech service of the computer (LNG-07).
            "--filesystem=xdg-run/speech-dispatcher:ro",
        ])

    def test_build_commands_are_pinned(self):
        commands = self.module("stesura")["build-commands"]
        self.assertEqual(commands, PINNED_BUILD_COMMANDS)
        self.assertEqual(build_command_violations(commands), [])

    def mutated(self, old, new):
        commands = [new if command == old else command for command in PINNED_BUILD_COMMANDS]
        return build_command_violations(commands)

    def test_debug_build_is_rejected_naming_release(self):
        found = self.mutated(RELEASE_BUILD, "cargo build --frozen")
        self.assertIn("build command lacks --release", found)

    def test_build_without_frozen_is_rejected(self):
        found = self.mutated(RELEASE_BUILD, "cargo build --release")
        self.assertIn("build command lacks --frozen", found)

    def test_build_with_another_feature_is_rejected(self):
        found = self.mutated(RELEASE_BUILD, RELEASE_BUILD + " --features fixture")
        self.assertIn("build command does not enable the shipped features only", found)

    def test_build_without_the_shipped_features_is_rejected(self):
        found = self.mutated(RELEASE_BUILD, "cargo build --frozen --release")
        self.assertIn("build command does not enable the shipped features only", found)

    def test_build_with_all_features_is_rejected(self):
        found = self.mutated(RELEASE_BUILD, RELEASE_BUILD + " --all-features")
        self.assertIn("build command does not enable the shipped features only", found)

    def test_install_from_the_debug_directory_is_rejected(self):
        found = self.mutated(RELEASE_INSTALL, "sh data/install.sh target/debug/stesura /app")
        self.assertIn("install does not take target/release/stesura", found)


if __name__ == "__main__":
    unittest.main()
