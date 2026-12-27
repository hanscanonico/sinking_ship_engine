#!/usr/bin/env python3
"""The merge guard hook, GitHub's answers made up: `python tools/test_merge_guard.py`."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "hooks"))
import claude_merge_guard as guard


def check(name, conclusion="SUCCESS", started="2026-12-27T04:00:00Z"):
    return {
        "name": name,
        "conclusion": conclusion,
        "status": "COMPLETED" if conclusion else "IN_PROGRESS",
        "startedAt": started,
        "workflowName": "ci",
    }


def pull(checks=None, files=(), body=""):
    checks = [check("lint"), check("deny")] if checks is None else checks
    files = [{"path": p} for p in files]
    return {"number": 541, "statusCheckRollup": checks, "files": files, "body": body}


def shell(command, answer=None, tool="Bash"):
    event = {"tool_name": tool, "tool_input": {"command": command}}
    return guard.refusal(event, lambda number: answer)


GREEN = pull()
RED = pull([check("lint"), check("test (ubuntu-latest, engine)", "FAILURE")])
RUNNING = pull([check("lint"), check("deny", "")])


class Merges(unittest.TestCase):
    def test_a_merge_waits_for_every_check(self):
        merge = "cd x && gh pr merge 541 --merge 2>&1 | tail -1; git fetch -q origin"
        self.assertIsNone(shell(merge, GREEN))
        for answer in (RED, RUNNING, pull([]), pull([check("lint", "CANCELLED")]), None):
            self.assertIsNotNone(shell(merge, answer), answer)

    def test_the_merges_that_went_early_are_refused(self):
        for command, answer in (
            ("gh pr checks 541 | awk '{print $2}' | sort | uniq -c; gh pr merge 541 --merge", RED),
            ("git push -q; sleep 8; gh pr merge 227 --merge --auto 2>&1 | tail -2", RUNNING),
            ("gh pr merge 280 --merge 2>&1 | tail -3 || true", RUNNING),
            ("gh pr checks 170 2>&1 | grep -c pass; gh pr merge 170 --merge", RUNNING),
        ):
            self.assertIsNotNone(shell(command, answer), command)

    def test_a_command_that_waits_for_the_checks_itself_passes(self):
        for command in (
            "gh pr checks 541 --watch && gh pr merge 541 --merge",
            "gh pr checks 541 --watch > ci.txt 2>&1 && sleep 2 && gh pr merge 541 --merge",
            "sleep 60; if gh pr checks 541 > /dev/null 2>&1; then gh pr merge 541 --merge; fi",
        ):
            self.assertIsNone(shell(command, RUNNING), command)
        for command in (
            "gh pr checks 541 --watch; gh pr merge 541 --merge",
            "gh pr checks 541 --watch | tail -1 && gh pr merge 541 --merge",
            "gh pr checks 541 || gh pr merge 541 --merge",
            "gh pr checks 540 --watch && gh pr merge 541 --merge",
            "if ! gh pr checks 541; then gh pr merge 541 --merge; fi",
        ):
            self.assertIsNotNone(shell(command, RUNNING), command)

    def test_a_check_run_again_counts_by_its_last_run(self):
        again = [check("lint", "FAILURE"), check("lint", started="2026-12-27T05:00:00Z")]
        self.assertIsNone(shell("gh pr merge 541 --merge", pull(again)))
        self.assertIsNotNone(
            shell("gh pr merge 541", pull([again[1], check("lint", "FAILURE", "2026-12-28")]))
        )

    def test_only_a_merge_of_this_repository_is_asked_about(self):
        for command in (
            "echo 'gh pr merge 541'",
            "gh pr merge 5 -R other/repo",
            "git commit -F - <<'EOF'\nthen gh pr merge 541\nEOF",
            "gh pr view 541 --json state",
            "MERGE_OK=1 gh pr merge 541 --admin",
        ):
            self.assertIsNone(shell(command, RED), command)

    def test_the_number_is_found_among_the_flags(self):
        asked = []
        for command in (
            "gh pr merge --merge --subject 'A thing' 541",
            "gh pr merge 541 --match-head-commit abc --merge",
            "# it's green\ngh pr merge 541 --merge",
        ):
            event = {"tool_name": "PowerShell", "tool_input": {"command": command}}
            guard.refusal(event, lambda number: asked.append(number) or GREEN)
        self.assertEqual(asked, ["541", "541", "541"])
        for command in ('n=541; gh pr merge "$n" --merge', "gh pr merge --merge > out.txt"):
            self.assertIn("write the number", shell(command, GREEN))


class Owed(unittest.TestCase):
    def test_every_path_judged_is_there(self):
        root = Path(__file__).resolve().parent.parent
        for name, paths, _, page in guard.OWED:
            for path in (*paths, page):
                self.assertTrue((root / path).exists(), f"{name}: {path} is gone")

    def test_a_check_ci_does_not_run_is_told_of(self):
        merge = "gh pr merge 541 --merge"
        props = ["game/sim/src/prop_state.rs", "GLOSSARY.md"]
        self.assertIn("contacts", shell(merge, pull(files=props, body="A chair falls over.")))
        self.assertIsNone(shell(merge, pull(files=props, body="Contact probe: 476. Looks SAME.")))
        said = "contacts: not run, a comment only. looks: not run, the same."
        self.assertIsNone(shell(merge, pull(files=props, body=said)))
        self.assertIsNone(shell(merge, pull(files=["tools/lint.py", "game/sim/tests/a.rs"])))

    def test_waiting_for_the_checks_does_not_excuse_it(self):
        waits = "gh pr checks 541 --watch && gh pr merge 541 --merge"
        self.assertIn("looks", shell(waits, pull(files=["game/drawing/src/rig_line.rs"])))


class Resets(unittest.TestCase):
    def test_a_squash_goes_onto_the_merge_base(self):
        for command in (
            "git fetch -q && git reset --soft origin/main && git commit -m x",
            "git -C ../a reset --mixed origin/main",
            "git reset origin/main",
        ):
            self.assertIsNotNone(shell(command), command)
        for command in (
            "git reset --soft $(git merge-base HEAD origin/main)",
            'B=$(git merge-base HEAD origin/main); git reset --soft "$B"',
            "git reset --hard origin/main",
            "git reset origin/main -- CLAUDE.md",
            "git commit -m 'no more git reset --soft origin/main'",
        ):
            self.assertIsNone(shell(command), command)


if __name__ == "__main__":
    unittest.main()
