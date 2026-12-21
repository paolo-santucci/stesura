"""Tests for verdict_lint.py (spec 5.2.2, 5.2.3, plan TASK-01)."""
import contextlib
import io
import tempfile
import unittest
from pathlib import Path

import verdict_lint

IDS = {
    "a": ["A-BUILD", "A-SCROLL", "A-RESIZE", "A-ZOOM", "A-BOUNDARY", "A-EMPTY-TRAILING",
          "A-LARGE", "A-LARGE-LATENCY", "A-TITLES", "A-IME-AUTO", "A-IME-MANUAL",
          "A-ORCA-ATSPI", "A-ORCA-MANUAL", "A-CANON"],
    "b": ["B-OFFLINE", "B-EXPORT", "B-FONTS", "B-PINNED", "B-FAILURE", "B-SPELL-FLAG",
          "B-SPELL-CORRECT", "B-DICT-SOURCE", "B-RECORD", "B-PERMISSIONS"],
    "c": ["C-PREEDIT", "C-SURROUNDING", "C-ATEXT", "C-MANUAL"],
}
MANUAL = {"A-IME-MANUAL", "A-ORCA-MANUAL", "C-MANUAL"}
MANUAL_EVIDENCE = "performer: P. Tester; date: 2026-12-21; session: GNOME 50, Wayland, ibus-anthy, Orca 50"
HEADER_FIELDS = ["Date", "Experiment", "Parent criteria", "Commit", "GTK / Libadwaita",
                 "Other versions", "Backend and renderer", "Build profile", "Time box",
                 "Stop rule", "Stop rule hit", "Outcome"]


def make_verdict(exp, outcome="PASS", overrides=None, drop_header=None, extra_rows=(),
                 skip_ids=(), consequences="none"):
    """Build a VERDICT.md text; overrides maps criterion ID to a dict of cell values."""
    overrides = overrides or {}
    header = {"Date": "2026-12-21", "Experiment": exp, "Parent criteria": "MC-01",
              "Commit": "abc1234", "GTK / Libadwaita": "4.20 / 1.8",
              "Other versions": "rustc 1.90", "Backend and renderer": "x11-xvfb, cairo",
              "Build profile": "release", "Time box": "2 attempts",
              "Stop rule": "stop after 2 failed attempts", "Stop rule hit": "no",
              "Outcome": outcome}
    lines = ["# Verdict", "", "| Field | Value |", "|---|---|"]
    lines += [f"| {k} | {v} |" for k, v in header.items() if k != drop_header]
    lines += ["", "| Criterion | FR | Kind | Result | Evidence | Notes |", "|---|---|---|---|---|---|"]
    for cid in IDS[exp]:
        if cid in skip_ids:
            continue
        manual = cid in MANUAL
        row = {"Kind": "manual" if manual else "automated", "Result": "pass",
               "Evidence": MANUAL_EVIDENCE if manual else "local: cargo test", "Notes": "-"}
        row.update(overrides.get(cid, {}))
        lines.append(f"| {cid} | FR-00 | {row['Kind']} | {row['Result']} | {row['Evidence']} | {row['Notes']} |")
    lines += list(extra_rows)
    lines += ["", "## Decision", "MC-01: pass because all criteria pass", "",
              "## Consequences", consequences, "",
              "## History (not evidence)", "2026-12-07 earlier result", ""]
    return "\n".join(lines)


class LintTestCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.dir = Path(self.tmp.name)

    def lint(self, text, exp="a", final=False):
        path = self.dir / "VERDICT.md"
        path.write_text(text, encoding="utf-8")
        argv = [str(path), "--experiment", exp] + (["--final"] if final else [])
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = verdict_lint.main(argv)
        return code, out.getvalue() + err.getvalue()


class ValidVerdictTests(LintTestCase):
    def test_should_exit_0_for_complete_valid_verdict_of_each_experiment(self):
        for exp in "abc":
            with self.subTest(exp=exp):
                code, out = self.lint(make_verdict(exp), exp)
                self.assertEqual((code, out), (0, ""))

    def test_should_exit_0_for_stop_rule_hit_with_reason(self):
        text = make_verdict("a").replace("| Stop rule hit | no |", "| Stop rule hit | yes: budget spent |")
        self.assertEqual(self.lint(text)[0], 0)


class HeaderTests(LintTestCase):
    def test_should_name_each_missing_header_field(self):
        for field in HEADER_FIELDS:
            with self.subTest(field=field):
                code, out = self.lint(make_verdict("a", drop_header=field))
                self.assertEqual(code, 1)
                self.assertIn(field, out)

    def test_should_reject_stop_rule_hit_yes_without_reason(self):
        text = make_verdict("a").replace("| Stop rule hit | no |", "| Stop rule hit | yes |")
        code, out = self.lint(text)
        self.assertEqual(code, 1)
        self.assertIn("Stop rule hit", out)

    def test_should_reject_experiment_not_matching_cli_argument(self):
        code, out = self.lint(make_verdict("b"), exp="a")
        self.assertEqual(code, 1)
        self.assertIn("Experiment", out)

    def test_should_reject_unknown_outcome(self):
        code, out = self.lint(make_verdict("a", outcome="MAYBE"))
        self.assertEqual(code, 1)
        self.assertIn("Outcome", out)


class CriteriaTableTests(LintTestCase):
    def test_should_reject_duplicated_criterion_id_naming_the_row(self):
        dup = "| A-BUILD | FR-01 | automated | pass | local: x | - |"
        code, out = self.lint(make_verdict("a", extra_rows=[dup]))
        self.assertEqual(code, 1)
        self.assertIn("A-BUILD", out)

    def test_should_reject_missing_criterion_id_naming_it(self):
        code, out = self.lint(make_verdict("a", skip_ids=("A-ZOOM",)))
        self.assertEqual(code, 1)
        self.assertIn("A-ZOOM", out)

    def test_should_reject_criterion_of_another_experiment(self):
        stray = "| B-EXPORT | FR-14 | automated | pass | local: x | - |"
        code, out = self.lint(make_verdict("a", extra_rows=[stray]))
        self.assertEqual(code, 1)
        self.assertIn("B-EXPORT", out)

    def test_should_reject_kind_not_tested_with_result_pass(self):
        o = {"A-BUILD": {"Kind": "not tested", "Result": "pass"}}
        code, out = self.lint(make_verdict("a", overrides=o))
        self.assertEqual(code, 1)
        self.assertIn("A-BUILD", out)

    def test_should_reject_result_not_tested_with_kind_automated(self):
        o = {"A-BUILD": {"Result": "not tested"}}
        code, out = self.lint(make_verdict("a", overrides=o))
        self.assertEqual(code, 1)
        self.assertIn("A-BUILD", out)

    def test_should_reject_result_maybe(self):
        o = {"A-SCROLL": {"Result": "maybe"}}
        code, out = self.lint(make_verdict("a", overrides=o))
        self.assertEqual(code, 1)
        self.assertIn("A-SCROLL", out)

    def test_should_reject_kind_outside_vocabulary(self):
        o = {"A-SCROLL": {"Kind": "guessed"}}
        code, out = self.lint(make_verdict("a", overrides=o))
        self.assertEqual(code, 1)
        self.assertIn("A-SCROLL", out)

    def test_should_reject_result_without_any_evidence(self):
        o = {"A-SCROLL": {"Evidence": ""}}
        code, out = self.lint(make_verdict("a", overrides=o))
        self.assertEqual(code, 1)
        self.assertIn("A-SCROLL", out)


class EvidenceCellTests(LintTestCase):
    def test_should_reject_2026_12_07_citation_in_evidence(self):
        o = {"A-SCROLL": {"Evidence": "see RESULTS.md 2026-12-07"}}
        code, out = self.lint(make_verdict("a", overrides=o))
        self.assertEqual(code, 1)
        self.assertIn("A-SCROLL", out)

    def test_should_accept_2026_12_07_in_history_section(self):
        self.assertEqual(self.lint(make_verdict("a"))[0], 0)

    def test_should_reject_manual_row_without_performer(self):
        ev = "date: 2026-12-21; session: GNOME 50, Wayland, ibus, Orca 50"
        o = {"A-IME-MANUAL": {"Evidence": ev}}
        code, out = self.lint(make_verdict("a", overrides=o))
        self.assertEqual(code, 1)
        self.assertIn("A-IME-MANUAL", out)
        self.assertIn("performer", out)

    def test_should_reject_manual_row_without_date(self):
        ev = "performer: P. Tester; session: GNOME 50"
        o = {"C-MANUAL": {"Evidence": ev}}
        code, out = self.lint(make_verdict("c", overrides=o), exp="c")
        self.assertEqual(code, 1)
        self.assertIn("date", out)

    def test_should_reject_manual_row_without_session(self):
        ev = "performer: P. Tester; date: 2026-12-21"
        o = {"C-MANUAL": {"Evidence": ev}}
        code, out = self.lint(make_verdict("c", overrides=o), exp="c")
        self.assertEqual(code, 1)
        self.assertIn("session", out)


class FinalOutcomeTests(LintTestCase):
    def test_should_reject_pending_outcome_with_final(self):
        code, out = self.lint(make_verdict("a", outcome="PENDING"), final=True)
        self.assertEqual(code, 1)
        self.assertIn("PENDING", out)

    def test_should_accept_pending_outcome_without_final(self):
        self.assertEqual(self.lint(make_verdict("a", outcome="PENDING"))[0], 0)

    def test_should_accept_pass_when_every_must_criterion_passes(self):
        self.assertEqual(self.lint(make_verdict("a"), final=True)[0], 0)

    def test_should_reject_pass_with_b_export_not_tested(self):
        o = {"B-EXPORT": {"Kind": "not tested", "Result": "not tested", "Evidence": "-"}}
        code, out = self.lint(make_verdict("b", overrides=o), exp="b", final=True)
        self.assertEqual(code, 1)
        self.assertIn("B-EXPORT", out)

    def test_should_reject_pass_with_must_criterion_failing(self):
        o = {"A-SCROLL": {"Result": "fail"}}
        code, out = self.lint(make_verdict("a", overrides=o), final=True)
        self.assertEqual(code, 1)
        self.assertIn("A-SCROLL", out)

    def test_should_accept_pass_with_orca_manual_not_tested_and_path_and_reason(self):
        o = {"A-ORCA-MANUAL": {"Kind": "not tested", "Result": "not tested", "Evidence": "-",
                               "Notes": "path: Orca on GNOME 50 Wayland; reason: no desktop session"}}
        self.assertEqual(self.lint(make_verdict("a", overrides=o), final=True)[0], 0)

    def test_should_reject_pass_with_orca_manual_not_tested_without_notes(self):
        o = {"A-ORCA-MANUAL": {"Kind": "not tested", "Result": "not tested", "Evidence": "-"}}
        code, out = self.lint(make_verdict("a", overrides=o), final=True)
        self.assertEqual(code, 1)
        self.assertIn("A-ORCA-MANUAL", out)

    def test_should_accept_pass_with_should_criterion_not_tested(self):
        o = {"A-CANON": {"Kind": "not tested", "Result": "not tested", "Evidence": "-"}}
        self.assertEqual(self.lint(make_verdict("a", overrides=o), final=True)[0], 0)

    def test_should_accept_fail_outcome_when_a_must_criterion_fails(self):
        o = {"A-SCROLL": {"Result": "fail"}}
        self.assertEqual(self.lint(make_verdict("a", outcome="FAIL", overrides=o), final=True)[0], 0)

    def test_should_reject_fail_outcome_when_no_must_criterion_fails(self):
        code, out = self.lint(make_verdict("a", outcome="FAIL"), final=True)
        self.assertEqual(code, 1)
        self.assertIn("FAIL", out)

    def test_should_reject_alternative_for_experiments_other_than_c(self):
        code, out = self.lint(make_verdict("a", outcome="ALTERNATIVE"), final=True)
        self.assertEqual(code, 1)
        self.assertIn("ALTERNATIVE", out)

    def test_should_reject_alternative_without_linked_adr(self):
        code, out = self.lint(make_verdict("c", outcome="ALTERNATIVE"), exp="c", final=True)
        self.assertEqual(code, 1)
        self.assertIn("ADR", out)

    def test_should_reject_alternative_when_adr_status_is_proposed(self):
        (self.dir / "ADR-15-x.md").write_text("# ADR\n\nStatus: Proposed\n", encoding="utf-8")
        text = make_verdict("c", outcome="ALTERNATIVE", consequences="See [ADR-15](ADR-15-x.md)")
        code, out = self.lint(text, exp="c", final=True)
        self.assertEqual(code, 1)
        self.assertIn("ADR", out)

    def test_should_accept_alternative_when_adr_status_is_approved(self):
        (self.dir / "ADR-15-x.md").write_text("# ADR\n\nStatus: Approved by the owner, 2026-12-22\n",
                                              encoding="utf-8")
        text = make_verdict("c", outcome="ALTERNATIVE", consequences="See [ADR-15](ADR-15-x.md)")
        self.assertEqual(self.lint(text, exp="c", final=True)[0], 0)

    def test_should_reject_alternative_when_linked_adr_file_is_missing(self):
        text = make_verdict("c", outcome="ALTERNATIVE", consequences="See [ADR-15](ADR-15-x.md)")
        code, out = self.lint(text, exp="c", final=True)
        self.assertEqual(code, 1)
        self.assertIn("ADR-15-x.md", out)


class TemplateTests(LintTestCase):
    def test_should_instantiate_template_that_lints_clean_as_pending(self):
        for exp in "abc":
            with self.subTest(exp=exp):
                code, out = self.lint(verdict_lint.instantiate_template(exp), exp)
                self.assertEqual((code, out), (0, ""))

    def test_should_start_every_criterion_as_not_tested(self):
        text = verdict_lint.instantiate_template("a")
        rows = [l for l in text.splitlines() if l.startswith("| A-")]
        self.assertEqual(len(rows), len(IDS["a"]))
        self.assertTrue(all("| not tested | not tested |" in r for r in rows))

    def test_should_fail_final_for_instantiated_template(self):
        code, out = self.lint(verdict_lint.instantiate_template("b"), "b", final=True)
        self.assertEqual(code, 1)
        self.assertIn("PENDING", out)

    def test_should_ship_template_file_with_pending_outcome(self):
        template = (Path(verdict_lint.__file__).parent / "VERDICT.template.md").read_text(encoding="utf-8")
        self.assertIn("| Outcome | PENDING |", template)


class CliTests(LintTestCase):
    def test_should_exit_64_for_unreadable_file(self):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = verdict_lint.main([str(self.dir / "nope.md"), "--experiment", "a"])
        self.assertEqual(code, 64)


if __name__ == "__main__":
    unittest.main()
