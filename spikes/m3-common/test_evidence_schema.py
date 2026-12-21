"""Tests for evidence_schema.json (spec 5.2.1).

jsonschema is not installed in the isolated interpreter, so a minimal validator for the
keyword subset the schema uses (type, required, enum, const, maxLength, minLength, pattern,
properties, additionalProperties) is part of this test.
"""
import copy
import json
import re
import unittest
from pathlib import Path

SCHEMA = json.loads((Path(__file__).parent / "evidence_schema.json").read_text(encoding="utf-8"))
TYPES = {"object": dict, "string": str, "number": (int, float), "integer": int, "array": list}


def violations(value, schema, where="$"):
    found = []
    expected = schema.get("type")
    if expected and not isinstance(value, TYPES[expected]):
        return [f"{where}: expected {expected}"]
    if "const" in schema and value != schema["const"]:
        found.append(f"{where}: not {schema['const']!r}")
    if "enum" in schema and value not in schema["enum"]:
        found.append(f"{where}: {value!r} not in enum")
    if isinstance(value, str):
        if len(value) > schema.get("maxLength", len(value)):
            found.append(f"{where}: longer than {schema['maxLength']}")
        if len(value) < schema.get("minLength", 0):
            found.append(f"{where}: shorter than {schema['minLength']}")
        if "pattern" in schema and not re.search(schema["pattern"], value):
            found.append(f"{where}: does not match pattern")
    if isinstance(value, dict):
        found += [f"{where}.{k}: required" for k in schema.get("required", []) if k not in value]
        props = schema.get("properties", {})
        for key, sub in value.items():
            if key in props:
                found += violations(sub, props[key], f"{where}.{key}")
            elif schema.get("additionalProperties") is False:
                found.append(f"{where}.{key}: unknown property")
    return found


def valid_record():
    return {
        "schema": "stesura.m3.evidence/1", "experiment": "a", "criterion": "A-SCROLL",
        "result": "pass", "kind": "automated",
        "environment": {"gtk": "4.20", "adw": "1.8", "rustc": "1.90.0", "backend": "x11-xvfb",
                        "renderer": "cairo", "profile": "release", "commit": "abc1234",
                        "runner": "ubuntu-latest"},
        "metrics": {"frames": 120}, "detail": "scrolled 120 frames",
    }


class EvidenceSchemaTests(unittest.TestCase):
    def check(self, mutate):
        record = valid_record()
        mutate(record)
        return violations(record, SCHEMA)

    def test_should_accept_pass_automated_record_with_all_environment_fields(self):
        self.assertEqual(violations(valid_record(), SCHEMA), [])

    def test_should_accept_fail_result(self):
        self.assertEqual(self.check(lambda r: r.update(result="fail")), [])

    def test_should_reject_not_tested_result(self):
        self.assertNotEqual(self.check(lambda r: r.update(result="not tested")), [])

    def test_should_reject_not_tested_result_with_manual_kind(self):
        self.assertNotEqual(self.check(lambda r: r.update(result="not tested", kind="manual")), [])

    def test_should_reject_manual_kind(self):
        self.assertNotEqual(self.check(lambda r: r.update(kind="manual")), [])

    def test_should_reject_detail_over_200_characters(self):
        self.assertNotEqual(self.check(lambda r: r.update(detail="x" * 201)), [])

    def test_should_accept_detail_of_exactly_200_characters(self):
        self.assertEqual(self.check(lambda r: r.update(detail="x" * 200)), [])

    def test_should_reject_detail_with_path_outside_repository(self):
        self.assertNotEqual(self.check(lambda r: r.update(detail="read /home/someone/file")), [])

    def test_should_reject_unknown_backend(self):
        self.assertNotEqual(self.check(lambda r: r["environment"].update(backend="mir")), [])

    def test_should_accept_each_known_backend(self):
        for backend in ("x11-xvfb", "flatpak-sandbox", "wayland"):
            with self.subTest(backend=backend):
                self.assertEqual(self.check(lambda r: r["environment"].update(backend=backend)), [])

    def test_should_reject_unknown_experiment(self):
        self.assertNotEqual(self.check(lambda r: r.update(experiment="d")), [])

    def test_should_reject_wrong_schema_tag(self):
        self.assertNotEqual(self.check(lambda r: r.update(schema="stesura.m3.evidence/2")), [])

    def test_should_reject_criterion_not_matching_id_shape(self):
        self.assertNotEqual(self.check(lambda r: r.update(criterion="scroll")), [])

    def test_should_reject_unknown_profile(self):
        self.assertNotEqual(self.check(lambda r: r["environment"].update(profile="fast")), [])

    def test_should_reject_missing_required_environment_field(self):
        for field in ("rustc", "backend", "profile", "commit", "runner"):
            with self.subTest(field=field):
                self.assertNotEqual(self.check(lambda r: r["environment"].pop(field)), [])

    def test_should_accept_record_without_optional_environment_fields(self):
        def drop(r):
            for f in ("gtk", "adw", "typst", "checker", "renderer"):
                r["environment"].pop(f, None)
        self.assertEqual(self.check(drop), [])

    def test_should_reject_missing_top_level_field(self):
        for field in ("schema", "experiment", "criterion", "result", "kind", "environment",
                      "metrics", "detail"):
            with self.subTest(field=field):
                self.assertNotEqual(self.check(lambda r: r.pop(field)), [])

    def test_should_reject_unknown_top_level_field(self):
        self.assertNotEqual(self.check(lambda r: r.update(extra=1)), [])

    def test_should_reject_non_object_metrics(self):
        self.assertNotEqual(self.check(lambda r: r.update(metrics=[1])), [])


if __name__ == "__main__":
    unittest.main()
