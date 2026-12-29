"""Check that no optional Cargo feature enables another one (FR-20, EC-38)."""
import pathlib
import tempfile
import tomllib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
CORE = "stesura-core"
CORE_MANIFEST = f"crates/{CORE}/Cargo.toml"


def optional_dependencies(manifest):
    """Names of the optional dependencies, including target-specific ones."""
    tables = [manifest, *manifest.get("target", {}).values()]
    return {
        name
        for table in tables
        for kind in ("dependencies", "build-dependencies")
        for name, spec in table.get(kind, {}).items()
        if isinstance(spec, dict) and spec.get("optional")
    }


def optional_features(manifest):
    """Map each optional feature to its entries.

    Cargo gives an optional dependency a feature of the same name unless some
    feature refers to it as `dep:name`; such implicit features count too.
    """
    features = dict(manifest.get("features", {}))
    features.pop("default", None)
    explicit = {
        entry.removeprefix("dep:")
        for entries in features.values()
        for entry in entries
        if entry.startswith("dep:")
    }
    for name in optional_dependencies(manifest) - explicit:
        features.setdefault(name, [])
    return features


def target_of(entry):
    """The feature or dependency named by `x`, `dep:x`, `x/y` or `x?/y`."""
    return entry.removeprefix("dep:").split("/")[0].removesuffix("?")


def default_violations(manifest, path):
    if manifest.get("features", {}).get("default"):
        return [f"{path}: default must be empty"]
    return []


def core_violations(manifest):
    """A core feature may enable neither another feature nor its dependency."""
    features = optional_features(manifest)
    found = []
    for name, entries in features.items():
        for entry in entries:
            target = target_of(entry)
            # The other features that are, or own, what this entry refers to.
            others = [
                other
                for other, owned in features.items()
                if other != name
                and (target == other or f"dep:{target}" in owned)
            ]
            # Two features may each pull in the same dependency directly.
            if f"dep:{target}" in entries and target not in features:
                continue
            found += [
                f"{CORE_MANIFEST}: feature '{name}' enables '{other}' "
                f"through '{entry}'"
                for other in others
            ]
    return found


def application_violations(manifest):
    """An application feature may only forward to its core counterpart, and pull in
    dependencies directly: these are libraries of the system, not other features."""
    optional = optional_dependencies(manifest)
    return [
        f"Cargo.toml: feature '{name}' may only enable '{CORE}/{name}', "
        f"not '{entry}' (feature '{entry.split('/')[-1]}')"
        for name, entries in optional_features(manifest).items()
        for entry in entries
        if entry != f"{CORE}/{name}"
        and not (entry.startswith("dep:") and target_of(entry) in optional)
    ]


def violations(root):
    """Return one message for each feature-graph rule broken under `root`."""
    application = tomllib.loads((root / "Cargo.toml").read_text())
    core = tomllib.loads((root / CORE_MANIFEST).read_text())
    return [
        *default_violations(application, "Cargo.toml"),
        *default_violations(core, CORE_MANIFEST),
        *application_violations(application),
        *core_violations(core),
    ]


def manifest(features, dependencies=""):
    return f"[dependencies]\n{dependencies}\n[features]\n{features}\n"


class FeatureGraphTests(unittest.TestCase):
    def check(self, application="", core=""):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root / CORE_MANIFEST).parent.mkdir(parents=True)
            (root / "Cargo.toml").write_text(application or manifest(""))
            (root / CORE_MANIFEST).write_text(core or manifest(""))
            return violations(root)

    def assert_names(self, found, *names):
        self.assertEqual(len(found), 1, found)
        for name in names:
            self.assertIn(f"'{name}'", found[0])

    def test_repository_manifests_pass(self):
        self.assertEqual(violations(ROOT), [])

    def test_forwarding_to_the_core_counterpart_passes(self):
        found = self.check(
            application=manifest('default = []\na = ["stesura-core/a"]'),
            core=manifest("default = []\na = []"),
        )
        self.assertEqual(found, [])

    def test_two_features_sharing_a_dependency_pass(self):
        core = manifest(
            'a = ["dep:x", "x/std"]\nb = ["dep:x"]',
            'x = { version = "1", optional = true }',
        )
        self.assertEqual(self.check(core=core), [])

    def test_feature_enabling_another_feature_fails(self):
        found = self.check(core=manifest('a = ["b"]\nb = []'))
        self.assert_names(found, "a", "b")

    def test_feature_enabling_an_implicit_dependency_feature_fails(self):
        for entry in ("b", "b/std"):
            with self.subTest(entry=entry):
                core = manifest(
                    f'a = ["{entry}"]',
                    'b = { version = "1", optional = true }',
                )
                self.assert_names(self.check(core=core), "a", "b")

    def test_enabling_the_dependency_of_another_feature_fails(self):
        for entry in ("x/std", "x?/std"):
            with self.subTest(entry=entry):
                core = manifest(
                    f'a = ["{entry}"]\nb = ["dep:x"]',
                    'x = { version = "1", optional = true }',
                )
                self.assert_names(self.check(core=core), "a", "b")

    def test_application_forwarding_another_feature_fails(self):
        found = self.check(
            application=manifest('a = ["stesura-core/a", "stesura-core/other"]')
        )
        self.assert_names(found, "a", "other")

    def test_application_feature_with_its_own_dependency_passes(self):
        application = manifest(
            'a = ["stesura-core/a", "dep:x"]',
            'x = { version = "1", optional = true }',
        )
        core = manifest("a = []")
        self.assertEqual(self.check(application=application, core=core), [])

    def test_application_feature_enabling_a_feature_of_a_dependency_fails(self):
        for entry in ("x/std", "x?/std"):
            with self.subTest(entry=entry):
                application = manifest(
                    f'a = ["{entry}"]\nb = ["dep:x"]',
                    'x = { version = "1", optional = true }',
                )
                self.assertEqual(len(self.check(application=application)), 1)

    def test_application_feature_enabling_another_feature_fails(self):
        found = self.check(application=manifest('a = ["b"]\nb = []'))
        self.assert_names(found, "a", "b")

    def test_non_empty_default_fails(self):
        for side in ("application", "core"):
            with self.subTest(side=side):
                found = self.check(
                    **{side: manifest('default = ["fixture"]\nfixture = []')}
                )
                self.assertEqual(len(found), 1, found)
                self.assertIn("default", found[0])


if __name__ == "__main__":
    unittest.main()
