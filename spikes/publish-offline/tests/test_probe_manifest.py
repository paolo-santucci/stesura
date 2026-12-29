"""Contract checks for the PublishProbe Flatpak manifest (FR-16, FR-22, NFR-02, NFR-03).

The probe manifest is compared with the production manifest and the
development Containerfile; no Flatpak installation is needed. Each mutation
test copies the real manifest, breaks exactly one rule and expects that rule
to be reported.
"""
import copy
import json
import pathlib
import re
import tempfile
import unittest

PROBE_DIR = pathlib.Path(__file__).resolve().parents[1]
REPO_ROOT = PROBE_DIR.parents[1]
PROBE_ID = "io.github.paolo_santucci.Stesura.PublishProbe"
PROBE_MANIFEST = PROBE_DIR / "flatpak" / f"{PROBE_ID}.json"
PRODUCTION_MANIFEST = REPO_ROOT / "flatpak" / "io.github.paolo_santucci.Stesura.json"
CONTAINERFILE = REPO_ROOT / "container" / "Containerfile"
FIXTURES = PROBE_DIR / "fixtures"
TYPST_URL_TEMPLATE = (
    "https://github.com/typst/typst/releases/download/v{version}/"
    "typst-x86_64-unknown-linux-musl.tar.xz"
)


def containerfile_typst_pin(text):
    """Return (url, sha256) of the Typst release the Containerfile pins."""
    version = re.search(r"^ARG TYPST_VERSION=(\S+)$", text, re.M).group(1)
    sha256 = re.search(r"^ARG TYPST_SHA256=([0-9a-f]{64})$", text, re.M).group(1)
    return TYPST_URL_TEMPLATE.format(version=version), sha256


def archive_sources(manifest):
    return [
        source
        for module in manifest["modules"]
        for source in module.get("sources", [])
        if source.get("type") == "archive"
    ]


def find_violations(probe, production, containerfile_text, fixtures_dir):
    """List every contract rule the probe manifest breaks."""
    violations = []
    if probe["id"] != PROBE_ID:
        violations.append("app id")
    for key in ("runtime", "runtime-version", "sdk", "sdk-extensions"):
        if probe.get(key) != production.get(key):
            violations.append(f"{key} differs from production")
    # The network came with the painted covers; the probe proves publishing without it.
    if set(probe["finish-args"]) != set(production["finish-args"]) - {"--share=network"}:
        violations.append("finish-args differ from production")
    if "--share=network" in probe["finish-args"]:
        violations.append("--share=network present")

    for module in probe["modules"]:
        for source in module.get("sources", []):
            if "url" in source and "sha256" not in source:
                violations.append(f"source without sha256 in {module['name']}")

    url, sha256 = containerfile_typst_pin(containerfile_text)
    typst_sources = [s for s in archive_sources(probe) if "typst" in s["url"]]
    if not any(s["url"] == url for s in typst_sources):
        violations.append("Typst URL differs from Containerfile")
    if not any(s.get("sha256") == sha256 for s in typst_sources):
        violations.append("Typst sha256 differs from Containerfile")
    if not all(s.get("only-arches") == ["x86_64"] for s in typst_sources):
        violations.append("Typst source not restricted to x86_64")

    if probe["build-options"]["env"].get("CARGO_NET_OFFLINE") != "true":
        violations.append("CARGO_NET_OFFLINE is not true")
    commands = [c for m in probe["modules"] for c in m.get("build-commands", [])]
    if not any("cargo build" in c and "--frozen" in c and "--release" in c for c in commands):
        violations.append("cargo build --frozen --release missing")

    for fixture in sorted(pathlib.Path(fixtures_dir).glob("*")):
        if fixture.is_file() and "@preview" in fixture.read_text(errors="replace"):
            violations.append(f"fixture {fixture.name} uses @preview")
    return violations


class ProbeManifestTests(unittest.TestCase):
    def setUp(self):
        self.probe = json.loads(PROBE_MANIFEST.read_text())
        self.production = json.loads(PRODUCTION_MANIFEST.read_text())
        self.containerfile = CONTAINERFILE.read_text()

    def violations(self, probe=None, containerfile=None, fixtures=FIXTURES):
        return find_violations(
            probe if probe is not None else self.probe,
            self.production,
            containerfile if containerfile is not None else self.containerfile,
            fixtures,
        )

    def mutated(self):
        return copy.deepcopy(self.probe)

    def test_real_files_pass(self):
        self.assertEqual(self.violations(), [])

    def test_typst_module_installs_to_app_bin(self):
        module = next(m for m in self.probe["modules"] if m["name"] == "typst")
        self.assertIn("install -Dm755 typst /app/bin/typst", module["build-commands"])

    def test_probe_module_installs_fixtures(self):
        commands = [c for m in self.probe["modules"] for c in m.get("build-commands", [])]
        self.assertTrue(any("/app/share/stesura-publish-probe/" in c for c in commands))

    def test_extra_finish_arg_fails(self):
        probe = self.mutated()
        probe["finish-args"].append("--device=dri")
        self.assertIn("finish-args differ from production", self.violations(probe))

    def test_missing_finish_arg_fails(self):
        probe = self.mutated()
        probe["finish-args"].remove("--share=ipc")
        self.assertIn("finish-args differ from production", self.violations(probe))

    def test_network_share_fails(self):
        probe = self.mutated()
        probe["finish-args"].append("--share=network")
        self.assertIn("--share=network present", self.violations(probe))

    def test_runtime_version_fails(self):
        probe = self.mutated()
        probe["runtime-version"] = "49"
        self.assertIn("runtime-version differs from production", self.violations(probe))

    def test_source_without_sha256_fails(self):
        probe = self.mutated()
        for source in archive_sources(probe):
            del source["sha256"]
        self.assertIn("source without sha256 in typst", self.violations(probe))

    def test_typst_sha256_mismatch_fails(self):
        probe = self.mutated()
        for source in archive_sources(probe):
            source["sha256"] = "0" * 64
        self.assertIn("Typst sha256 differs from Containerfile", self.violations(probe))

    def test_typst_url_mismatch_fails(self):
        probe = self.mutated()
        for source in archive_sources(probe):
            source["url"] = source["url"].replace("v0.13.1", "v0.13.0")
        self.assertIn("Typst URL differs from Containerfile", self.violations(probe))

    def test_containerfile_pin_change_fails(self):
        changed = self.containerfile.replace("ARG TYPST_VERSION=0.13.1", "ARG TYPST_VERSION=0.14.0")
        self.assertIn("Typst URL differs from Containerfile", self.violations(containerfile=changed))

    def test_cargo_offline_not_true_fails(self):
        probe = self.mutated()
        probe["build-options"]["env"]["CARGO_NET_OFFLINE"] = "false"
        self.assertIn("CARGO_NET_OFFLINE is not true", self.violations(probe))

    def test_missing_frozen_fails(self):
        probe = self.mutated()
        for module in probe["modules"]:
            module["build-commands"] = [
                c.replace("--frozen", "") for c in module.get("build-commands", [])
            ]
        self.assertIn("cargo build --frozen --release missing", self.violations(probe))

    def test_fixture_with_preview_import_fails(self):
        with tempfile.TemporaryDirectory() as directory:
            fixture = pathlib.Path(directory) / "chapter.typ"
            fixture.write_text('#import "@preview/cetz:0.2.0": canvas\n')
            self.assertIn("fixture chapter.typ uses @preview", self.violations(fixtures=directory))


if __name__ == "__main__":
    unittest.main()
