"""Rules of .github/already-tested.sh, on synthetic repositories and a stand-in for gh."""
import os
import pathlib
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
SCRIPT = ROOT / ".github/already-tested.sh"
# Answers the two questions of the script from files, and fails when there is none.
GH = """#!/bin/sh
echo "$@" >> "$ANSWERS/asked"
case "$2" in
  */workflows/application.yml/runs\\?*) cat "$ANSWERS/runs" ;;
  */runs/71/jobs\\?*) cat "$ANSWERS/unsuccessful" ;;
  *) exit 1 ;;
esac
"""


class AlreadyTestedTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = pathlib.Path(tmp.name)
        self.repo, self.answers, tools = root / "repo", root / "answers", root / "tools"
        for folder in (self.repo, self.answers, tools):
            folder.mkdir()
        (tools / "gh").write_text(GH)
        (tools / "gh").chmod(0o755)
        self.env = {
            **os.environ,
            "PATH": f"{tools}:{os.environ['PATH']}",
            "ANSWERS": str(self.answers),
            "GITHUB_REPOSITORY": "owner/name",
            "GIT_CONFIG_GLOBAL": "/dev/null",
            **{f"GIT_{who}_{what}": "synthetic" for who in ("AUTHOR", "COMMITTER") for what in ("NAME", "EMAIL")},
        }
        self.git("init", "-q", "-b", "main")
        self.commit("first")
        self.git("switch", "-q", "-c", "change")
        self.commit("change")
        self.git("switch", "-q", "main")
        # The pull request run 71 succeeded and none of its jobs was skipped.
        self.answer("runs", "71\n")
        self.answer("unsuccessful", "")

    def git(self, *args):
        done = subprocess.run(
            ["git", *args], cwd=self.repo, env=self.env, check=True, capture_output=True, text=True
        )
        return done.stdout.strip()

    def commit(self, name):
        (self.repo / name).write_text(name)
        self.git("add", name)
        self.git("commit", "-q", "-m", name)

    def merge(self, *options):
        self.git("merge", "-q", "--no-ff", "--no-edit", *options, "change")

    def answer(self, question, text):
        (self.answers / question).write_text(text)

    def already_tested(self):
        done = subprocess.run(["sh", str(SCRIPT)], cwd=self.repo, env=self.env, capture_output=True, text=True)
        return done.returncode == 0

    def test_merge_of_the_files_that_passed_is_already_tested(self):
        self.merge()
        self.assertTrue(self.already_tested())
        asked = (self.answers / "asked").read_text()
        self.assertIn(f"head_sha={self.git('rev-parse', 'change')}&event=pull_request&status=success", asked)

    def test_commit_that_is_not_a_merge_is_tested(self):
        self.commit("direct")
        self.assertFalse(self.already_tested())

    def test_merge_of_a_branch_behind_main_is_tested(self):
        self.commit("meanwhile")
        self.merge()
        self.assertFalse(self.already_tested())

    def test_merge_that_drops_what_main_had_is_tested(self):
        """The files equal those of the pull request, but its run never saw them without main's."""
        self.commit("meanwhile")
        self.git("switch", "-q", "change")
        change = self.git("rev-parse", "change^{tree}")
        self.git("switch", "-q", "main")
        merge = self.git("commit-tree", change, "-p", "main", "-p", "change", "-m", "merge")
        self.git("reset", "-q", "--hard", merge)
        self.assertFalse(self.already_tested())

    def test_merge_with_an_edit_of_its_own_is_tested(self):
        self.merge("--no-commit")
        self.commit("edited while merging")
        self.assertFalse(self.already_tested())

    def test_pull_request_without_a_successful_run_is_tested(self):
        self.merge()
        self.answer("runs", "")
        self.assertFalse(self.already_tested())

    def test_pull_request_that_skipped_a_job_is_tested(self):
        self.merge()
        self.answer("unsuccessful", "release\n")
        self.assertFalse(self.already_tested())

    def test_unreachable_github_means_tested_again(self):
        self.merge()
        for question in ("unsuccessful", "runs"):
            with self.subTest(question=question):
                (self.answers / question).unlink()
                self.assertFalse(self.already_tested())


if __name__ == "__main__":
    unittest.main()
