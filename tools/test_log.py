#!/usr/bin/env python3
"""The playtest log query's own tests: `python tools/test_log.py`."""

import argparse
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import log


def state(t, seat=0, body="Grounded", **more):
    record = {"t": t, "tick": int(t * 30), "fps": 120, "frame_ms": 8.3, "seat": seat, "body": body}
    record.update({"piece": 0, "feet": [1.0, 2.0, 3.0], "seats": 8, "out": 0, "swimming": 0})
    record.update(more)
    return json.dumps(record)


def event(t, kind, what):
    return json.dumps({"t": t, "event": kind, "what": what})


ROW = 'Row { cells: [\\"1st\\", \\"Bot 7\\", \\"07:35.3\\"], local: false }'
MATCH = [
    state(0.0),
    event(0.4, "seats", "Seats left 8 / 8"),
    event(12.0, "feed", "Bot 3 shoved Bot 1 into the sea"),
    event(13.0, "feed", "Bot 10 took Steady"),
    event(25.2, "banner", "Holed"),
    event(30.0, "slow frame", "61.0 ms"),
    event(31.0, "slow frame", "120.5 ms"),
    event(47.5, "body", "Grounded -> Airborne at piece 0 feet (1.0, 2.0, 3.0)"),
    event(49.0, "feed", "Bot 3 shoved you into the sea"),
    event(60.0, "chasing", "seat 3, 2.0 m off"),
    state(75.0, body="Out"),
    event(90.0, "press failed", 'no "Menu" to press; pressable: Resume'),
    '{"t": 95.0, "event": "results", "what": "Overboard | Steamer | ' + ROW + '"}',
    event(96.0, "end", "1000 frames, 2 slow (over 50 ms)"),
]


class Logs(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def write(self, lines, name="log.jsonl", end="\n"):
        path = Path(self.dir.name) / name
        path.write_text("\n".join(lines) + (end if lines else ""), encoding="utf-8")
        return str(path)

    def run_log(self, *argv):
        out, err = io.StringIO(), io.StringIO()
        code = log.main(list(argv), out, err)
        return code, out.getvalue(), err.getvalue()


class Times(unittest.TestCase):
    def test_seconds_and_clock_forms(self):
        self.assertEqual(log.seconds("75"), 75.0)
        self.assertEqual(log.seconds("1:15.5"), 75.5)
        self.assertEqual(log.seconds("01:01.5"), 61.5)
        self.assertEqual(log.seconds("1:00:00"), 3600.0)
        self.assertEqual(log.clock(75.5), "01:15.5")

    def test_clock_carries_into_the_minute(self):
        self.assertEqual(log.clock(59.96), "01:00.0")
        self.assertEqual(log.clock(119.97), "02:00.0")
        self.assertEqual(log.clock(59.94), "00:59.9")
        self.assertEqual(log.clock(-1.0), "-00:01.0")

    def test_bad_times_refused(self):
        for bad in ("x", "1:x", "-3", "1:2:3:4"):
            with self.assertRaises(argparse.ArgumentTypeError, msg=bad):
                log.seconds(bad)


class Reading(Logs):
    def test_missing_and_empty_are_errors(self):
        code, out, err = self.run_log("--log", str(Path(self.dir.name) / "none.jsonl"))
        self.assertEqual((code, out), (2, ""))
        self.assertIn("no log at", err)
        code, _, err = self.run_log("--log", self.write([]))
        self.assertEqual(code, 2)
        self.assertIn("is empty", err)
        code, _, err = self.run_log("--log", self.write(["   ", ""]))
        self.assertEqual(code, 2)

    def test_truncated_last_line_tolerated(self):
        path = self.write(MATCH[:3] + ['{"t": 14.0, "event": "fe'], end="")
        records, problems = log.read(path)
        self.assertEqual(len(records), 3)
        self.assertEqual(len(problems), 1)
        self.assertIn("cut short", problems[0])
        code, out, _ = self.run_log("--log", path)
        self.assertEqual(code, 0)
        self.assertIn("cut short", out)

    def test_bad_line_inside_is_a_problem(self):
        records, problems = log.read(self.write([MATCH[0], "garbage", MATCH[1]]))
        self.assertEqual(len(records), 2)
        self.assertIn("line 2 not a JSON record", problems[0])

    def test_rust_infinities_read_and_reported(self):
        line = state(5.0).replace("[1.0, 2.0, 3.0]", "[inf, -inf, NaN]")
        records, problems = log.read(self.write([line, MATCH[-1]]))
        self.assertEqual(problems, [])
        self.assertEqual(records[0]["feet"][0], float("inf"))
        text = "\n".join(log.summary(records, problems, "x"))
        self.assertIn("line 1 not finite: feet", text)


class Summary(Logs):
    def test_summary_of_a_match(self):
        code, out, _ = self.run_log("--log", self.write(MATCH))
        self.assertEqual(code, 0)
        self.assertIn("14 records, 0.00 s .. 96.00 s (00:00.0 .. 01:36.0)", out)
        self.assertIn("feed 3", out)
        self.assertIn("state 2", out)
        self.assertIn("banners: Holed 25.2s", out)
        self.assertIn("body: Grounded -> Airborne", out)
        self.assertIn("results: Overboard | Steamer | 1st Bot 7 07:35.3", out)
        self.assertIn("slow frames: 2, worst 120.5 ms at 31.00 s", out)
        self.assertIn("press failed", out)
        self.assertNotIn("no `end`", out)

    def test_a_shot_never_written_is_a_problem(self):
        lines = MATCH + [
            event(96.0, "shot", "a.png"),
            event(96.0, "shot failed", "b.png: no frame drawn after it"),
            event(96.0, "shots", "1 of 2 written"),
        ]
        _, out, _ = self.run_log("--log", self.write(lines))
        self.assertIn("shots: 1 of 2 written", out)
        self.assertIn("96.00 s shot failed: b.png: no frame drawn after it", out)

    def test_no_end_and_restarts_noted(self):
        _, out, _ = self.run_log("--log", self.write([state(0.0), state(40.0), state(2.0)]))
        self.assertIn("no `end` record", out)
        self.assertIn("t went back 1 times", out)
        self.assertIn("slow frames: 0", out)

    def test_clean_run(self):
        _, out, _ = self.run_log(
            "--log", self.write([state(0.0), event(4.0, "end", "9 frames, 0 slow")])
        )
        self.assertIn("problems: none", out)


class Filters(Logs):
    def kinds(self, *argv):
        _, out, _ = self.run_log("--log", self.write(MATCH), "--limit", "0", *argv)
        rows = [line.split() for line in out.splitlines()[:-1]]
        return [(row[0], row[1]) for row in rows]

    def test_kind_any_spelling(self):
        self.assertEqual(
            self.kinds("--kind", "banner,slow_frame"),
            [("25.20s", "banner"), ("30.00s", "slow"), ("31.00s", "slow")],
        )
        self.assertEqual(self.kinds("--kind", "Press-Failed"), [("90.00s", "press")])
        self.assertEqual(len(self.kinds("--kind", "state")), 2)

    def test_unknown_kind_says_what_there_is(self):
        _, out, err = self.run_log("--log", self.write(MATCH), "--kind", "bogus")
        self.assertIn("no records of kind bogus", err)
        self.assertIn("0 of 14 records kept", out)

    def test_time_window(self):
        self.assertEqual(
            self.kinds("--from", "0:25", "--to", "31"),
            [("25.20s", "banner"), ("30.00s", "slow"), ("31.00s", "slow")],
        )

    def test_seat(self):
        three = self.kinds("--seat", "3")
        self.assertEqual([t for t, _ in three], ["12.00s", "49.00s", "60.00s"])
        # Bot 10 is not seat 1; the local seat (0) has its state, body and the feed's "you".
        self.assertEqual([t for t, _ in self.kinds("--seat", "1")], ["12.00s"])
        local = [t for t, _ in self.kinds("--seat", "0")]
        self.assertEqual(local, ["0.00s", "47.50s", "49.00s", "75.00s"])

    def test_grep_any_case_and_in_state(self):
        self.assertEqual([t for t, _ in self.kinds("--grep", "SHOVED")], ["12.00s", "49.00s"])
        self.assertEqual([t for t, _ in self.kinds("--grep", '"body": "Out"')], ["75.00s"])

    def test_filters_combine(self):
        self.assertEqual(
            self.kinds("--kind", "feed", "--seat", "3", "--to", "20"), [("12.00s", "feed")]
        )


class Output(Logs):
    def test_state_line_and_fields(self):
        _, out, _ = self.run_log("--log", self.write(MATCH), "--kind", "state", "--limit", "1")
        first = out.splitlines()[0]
        self.assertIn("state", first)
        self.assertIn("tick=0", first)
        self.assertIn("feet=(1, 2, 3)", first)
        _, out, _ = self.run_log(
            "--log", self.write(MATCH), "--kind", "state", "--fields", "body,nope"
        )
        self.assertEqual(out.splitlines()[1].split(), ["75.00s", "state", "body=Out"])

    def test_results_rows_tidied(self):
        _, out, _ = self.run_log("--log", self.write(MATCH), "--kind", "results")
        self.assertIn("Overboard | Steamer | 1st Bot 7 07:35.3", out)
        self.assertNotIn("Row {", out)

    def test_limit_cuts_and_says_so(self):
        _, out, _ = self.run_log("--log", self.write(MATCH), "--list", "--limit", "2")
        lines = out.splitlines()
        self.assertEqual(len(lines), 3)
        self.assertIn("0.00s", lines[0])
        self.assertIn("14 of 14 records kept; 12 later not shown", lines[2])
        _, out, _ = self.run_log("--log", self.write(MATCH), "--limit", "2", "--last")
        lines = out.splitlines()
        self.assertIn("95.00s", lines[0])
        self.assertIn("12 earlier not shown", lines[2])

    def test_default_limit_bounds_output(self):
        many = [event(float(i), "monkey", "key q") for i in range(log.DEFAULT_LIMIT + 7)]
        _, out, _ = self.run_log("--log", self.write(many), "--kind", "monkey")
        self.assertEqual(len(out.splitlines()), log.DEFAULT_LIMIT + 1)
        self.assertIn("7 later not shown", out)

    def test_json_passes_records_through(self):
        _, out, err = self.run_log("--log", self.write(MATCH), "--kind", "banner", "--json")
        self.assertEqual(
            [json.loads(line) for line in out.splitlines()],
            [{"t": 25.2, "event": "banner", "what": "Holed"}],
        )
        self.assertIn("1 of 14 records kept", err)


if __name__ == "__main__":
    unittest.main()
