#!/usr/bin/env python3
"""Reads a playtest's JSON-lines log (`last_one_dry --drive … --log FILE`) without grepping it.

The log holds two shapes of record (game/client/src/playtest/told.rs): events, `{"t", "event",
"what"}` (feed, banner, body, seats, eyes, slow frame, press, press failed, labels, until,
monkey, chasing, chip, over, results, quit, end), and the state, `{"t", "tick", "fps",
"frame_ms", "ev", "seat", "body", "piece", "feet", …}`, here of kind `state` (`ev`: the
exposure the frame was metered to, EV100). `t` is seconds of match.

With no filter it prints a summary: records per kind, the span, banners, the local seat's body
changes, the results, slow frames and what looks wrong (failed presses, words not seen, lines
that do not parse, numbers not finite, no `end`). A filter or an output option lists records
instead, one line each:

    python tools/log.py                                  # playtest-out/log.jsonl summarised
    python tools/log.py --log crowd.jsonl --kind feed,banner --from 1:30 --to 2:00
    python tools/log.py --seat 3 --grep shoved --limit 0
    python tools/log.py --kind state --fields tick,body,feet --last
    python tools/log.py --kind results --json

Exits 2 on a missing or empty log.
"""

import argparse
import json
import math
import re
import sys
from collections import Counter
from pathlib import Path

DEFAULT_LOG = "playtest-out/log.jsonl"
DEFAULT_LIMIT = 50
ROOT = Path(__file__).resolve().parent.parent

# The state's fields shown when --fields is not given, in this order.
STATE_FIELDS = [
    "tick",
    "fps",
    "frame_ms",
    "seat",
    "body",
    "piece",
    "feet",
    "out",
    "swimming",
    "clock",
]


class LogError(Exception):
    """A log that cannot be read at all."""


def kind_of(record):
    return record.get("event", "state")


def norm_kind(kind):
    """`slow_frame`, `Slow-Frame` and `slow frame` alike."""
    return re.sub(r"[_\-\s]+", " ", kind.strip().lower())


def seconds(text):
    """Seconds from `75`, `75.5`, `1:15.5` or `0:01:15.5` (the game's `--at` form)."""
    parts = text.strip().split(":")
    try:
        values = [float(p) for p in parts]
    except ValueError:
        raise argparse.ArgumentTypeError(f"a time is seconds or MM:SS[.s], not {text!r}") from None
    if len(values) > 3 or any(v < 0 for v in values):
        raise argparse.ArgumentTypeError(f"a time is seconds or MM:SS[.s], not {text!r}")
    total = 0.0
    for v in values:
        total = total * 60 + v
    return total


def clock(t):
    """Seconds as MM:SS.s, as `--replay … --at` takes them."""
    if not isinstance(t, (int, float)) or not math.isfinite(t):
        return "?"
    sign, t = ("-" if t < 0 else ""), round(abs(t), 1)  # rounded first: 59.96 is 01:00.0
    return f"{sign}{int(t // 60):02d}:{t % 60:04.1f}"


def parse_line(text):
    """A record from a line; Rust's `inf` / `NaN` read as floats. None if it is not a record."""
    try:
        record = json.loads(text)
    except ValueError:
        fixed = re.sub(r"(?<![\w\"])(-?)inf(?![\w\"])", r"\1Infinity", text)
        try:
            record = json.loads(fixed)
        except ValueError:
            return None
    return record if isinstance(record, dict) else None


def read(path):
    """(records, problems): each record gets `_line`, its line number; problems are strings."""
    path = Path(path)
    if not path.is_file():
        raise LogError(
            f"no log at {path} (a playtest writes one with --log FILE; default {DEFAULT_LOG})"
        )
    text = path.read_text(encoding="utf-8", errors="replace")
    rows = [(n, line) for n, line in enumerate(text.split("\n"), 1) if line.strip()]
    if not rows:
        raise LogError(f"{path} is empty")
    records, problems = [], []
    for i, (n, line) in enumerate(rows):
        record = parse_line(line)
        if record is None:
            last = i == len(rows) - 1 and not text.endswith("\n")
            why = "cut short (the run still writing, or killed)" if last else "not a JSON record"
            problems.append(f"line {n} {why}: {line[:60]!r}")
            continue
        record["_line"] = n
        records.append(record)
    if not records:
        raise LogError(f"{path} holds no records ({len(problems)} lines that do not parse)")
    return records, problems


def local_seat(records):
    for r in records:
        if kind_of(r) == "state" and isinstance(r.get("seat"), int):
            return r["seat"]
    return None


def about_seat(record, seat, local):
    """Whether a record is about seat N: its state, an event naming `seat N` or `Bot N`, or,
    for the local seat, its body changes and the feed's `you`."""
    kind = kind_of(record)
    if kind == "state":
        return record.get("seat") == seat
    what = str(record.get("what", ""))
    if re.search(rf"\b(seat|bot) {seat}\b", what, re.IGNORECASE):
        return True
    if seat == local:
        return kind == "body" or (kind == "feed" and re.search(r"\byou\b", what, re.IGNORECASE))
    return False


def select(records, kinds=None, seat=None, start=None, end=None, grep=None):
    kinds = {norm_kind(k) for k in kinds} if kinds else None
    local = local_seat(records)
    needle = grep.lower() if grep else None
    out = []
    for r in records:
        t = r.get("t")
        if kinds and norm_kind(kind_of(r)) not in kinds:
            continue
        if start is not None and not (isinstance(t, (int, float)) and t >= start):
            continue
        if end is not None and not (isinstance(t, (int, float)) and t <= end):
            continue
        if seat is not None and not about_seat(r, seat, local):
            continue
        if needle and needle not in text_of(r).lower():
            continue
        out.append(r)
    return out


def text_of(record):
    if "event" in record:
        return f"{record['event']} {record.get('what', '')}"
    return "state " + json.dumps(public(record), ensure_ascii=False)


def public(record):
    return {k: v for k, v in record.items() if not k.startswith("_")}


def show(value):
    if isinstance(value, float):
        return f"{value:g}" if math.isfinite(value) else str(value)
    if isinstance(value, list):
        return "(" + ", ".join(show(v) for v in value) + ")"
    return str(value)


def line_of(record, fields=None):
    """One record as a line: its time, its kind and what matters of it."""
    t = record.get("t")
    when = f"{t:8.2f}s" if isinstance(t, (int, float)) and math.isfinite(t) else f"{'?':>8} "
    kind = kind_of(record)
    if fields:
        parts = [f"{f}={show(record[f])}" for f in fields if f in record]
    elif kind == "state":
        parts = [f"{f}={show(record[f])}" for f in STATE_FIELDS if f in record]
    else:
        parts = [tidy(record.get("what", ""))]
    return f"{when}  {kind:<12} {' '.join(parts)}".rstrip()


def tidy(what):
    """The results' rows, `Row { cells: ["1st", "Bot 7", …], local: false }`, as `1st Bot 7 …`."""

    def row(m):
        cells = re.findall(r'"((?:[^"\\]|\\.)*)"', m.group(1))
        return " ".join(cells) + (" (you)" if m.group(2) == "true" else "")

    return re.sub(r"Row \{ cells: \[(.*?)\], local: (\w+) \}", row, str(what))


def non_finite(record):
    """The names of a record's numbers that are not finite."""
    bad = []
    for key, value in record.items():
        values = value if isinstance(value, list) else [value]
        if any(isinstance(v, float) and not math.isfinite(v) for v in values):
            bad.append(key)
    return bad


def summary(records, problems, path):
    times = [r["t"] for r in records if isinstance(r.get("t"), (int, float))]
    kinds = Counter(kind_of(r) for r in records)
    out = [f"{path}: {len(records)} records"]
    if times:
        lo, hi = min(times), max(times)
        out[0] += f", {lo:.2f} s .. {hi:.2f} s ({clock(lo)} .. {clock(hi)})"
    out.append("kinds: " + ", ".join(f"{k} {n}" for k, n in kinds.most_common()))
    local = local_seat(records)
    if local is not None:
        last = [r for r in records if kind_of(r) == "state"][-1]
        tail = f", {last['seats']} seats, {last.get('out', '?')} out" if "seats" in last else ""
        out.append(
            f"local seat {local}; last state at {last.get('t', 0):.2f} s: {last.get('body', '?')}{tail}"
        )

    def run(kind, cap=8):
        rows = [
            f"{tidy(r.get('what', ''))} {r.get('t', 0):.1f}s" for r in records if kind_of(r) == kind
        ]
        if not rows:
            return None
        more = f" … {len(rows) - cap} more" if len(rows) > cap else ""
        return "; ".join(rows[:cap]) + more

    for kind, label in (("banner", "banners"), ("body", "body"), ("results", "results")):
        text = run(kind, cap=1 if kind == "results" else 8)
        if text:
            out.append(f"{label}: {text}")
    restarts = sum(
        1
        for a, b in zip(records, records[1:])
        if isinstance(a.get("t"), (int, float))
        and isinstance(b.get("t"), (int, float))
        and b["t"] < a["t"]
    )
    if restarts:
        out.append(f"t went back {restarts} times: several matches in one run (from the menu)")
    ends = [r for r in records if kind_of(r) == "end"]
    if ends:
        out.append(f"end: {ends[-1].get('what', '')} at {ends[-1].get('t', 0):.2f} s")
    shots = [r for r in records if kind_of(r) == "shots"]
    if shots:
        out.append(f"shots: {shots[-1].get('what', '')}")
    slow = [r for r in records if kind_of(r) == "slow frame"]
    worst = ""
    timed = [
        (float(m.group()), r)
        for r in slow
        if (m := re.match(r"\d+(\.\d+)?", str(r.get("what", ""))))
    ]
    if timed:
        ms, r = max(timed, key=lambda x: x[0])
        worst = f", worst {ms:.1f} ms at {r.get('t', 0):.2f} s"
    out.append(f"slow frames: {len(slow)}{worst}")
    beside = [r for r in records if kind_of(r) == "beside"]
    if beside:
        who = tidy(beside[0].get("what", ""))[:120]
        out.append(f"beside {who}: its slow frames and frame times are not its own (ADR 0290)")

    wrong = list(problems)
    for r in records:
        kind = kind_of(r)
        if kind in ("press failed", "shot failed"):
            wrong.append(f"{r.get('t', 0):.2f} s {kind}: {r.get('what', '')}")
        elif kind == "until" and "NOT seen" in str(r.get("what", "")):
            wrong.append(f"{r.get('t', 0):.2f} s until: {r.get('what', '')}")
        bad = non_finite(r)
        if bad:
            wrong.append(f"line {r['_line']} not finite: {', '.join(bad)}")
    if not ends:
        wrong.append(
            "no `end` record: the run did not end by itself (killed, crashed, or still on)"
        )
    if wrong:
        out.append(f"problems: {len(wrong)}")
        out.extend("  " + w[:200] for w in wrong[:12])
        if len(wrong) > 12:
            out.append(f"  … {len(wrong) - 12} more")
    else:
        out.append("problems: none")
    return out


def parse_args(argv):
    parser = argparse.ArgumentParser(
        description="Queries a playtest's JSON-lines log: a summary, or the records a filter keeps."
    )
    parser.add_argument("file", nargs="?", help="the log (as --log)")
    parser.add_argument("--log", help=f"the log (default {DEFAULT_LOG})")
    parser.add_argument(
        "--kind", help="kinds kept, comma-separated: state, feed, banner, body, 'slow frame'…"
    )
    parser.add_argument(
        "--seat", type=int, help="records about seat N (its state, `seat N`, `Bot N`)"
    )
    parser.add_argument("--from", dest="start", type=seconds, help="from T: seconds or MM:SS[.s]")
    parser.add_argument("--to", dest="end", type=seconds, help="to T: seconds or MM:SS[.s]")
    parser.add_argument("--grep", help="records holding TEXT (any case)")
    parser.add_argument(
        "--fields", help="the fields shown, comma-separated (t and the kind always)"
    )
    parser.add_argument(
        "--json", action="store_true", help="the records kept as they are in the log"
    )
    parser.add_argument(
        "--limit", type=int, help=f"at most N records (default {DEFAULT_LIMIT}; 0 for all)"
    )
    parser.add_argument("--last", action="store_true", help="the last N kept, not the first")
    parser.add_argument(
        "--list", action="store_true", help="list records though no filter is given"
    )
    return parser.parse_args(argv)


def main(argv=None, out=None, err=None):
    if out is None:
        out = sys.stdout
        if hasattr(out, "reconfigure"):
            out.reconfigure(encoding="utf-8", errors="replace")
    err = err or sys.stderr
    args = parse_args(argv)
    given = args.log or args.file or DEFAULT_LOG
    path = Path(given)
    if not path.is_file() and not path.is_absolute() and (ROOT / path).is_file():
        path = ROOT / path
    try:
        records, problems = read(path)
    except LogError as e:
        print(f"log: {e}", file=err)
        return 2

    listing = (
        args.list
        or args.json
        or args.fields
        or args.limit is not None
        or args.last
        or any(v is not None for v in (args.kind, args.seat, args.start, args.end, args.grep))
    )
    if not listing:
        for line in summary(records, problems, given):
            print(line, file=out)
        return 0

    kinds = [k for k in args.kind.split(",") if k.strip()] if args.kind else None
    if kinds:
        known = {norm_kind(kind_of(r)) for r in records}
        unknown = [k for k in kinds if norm_kind(k) not in known]
        if unknown:
            print(
                f"log: no records of kind {', '.join(unknown)}; this log has: {', '.join(sorted(known))}",
                file=err,
            )
    for p in problems:
        print(f"log: {p}", file=err)
    kept = select(records, kinds, args.seat, args.start, args.end, args.grep)
    limit = DEFAULT_LIMIT if args.limit is None else args.limit
    shown = kept
    if limit > 0 and len(kept) > limit:
        shown = kept[-limit:] if args.last else kept[:limit]
    fields = [f.strip() for f in args.fields.split(",") if f.strip()] if args.fields else None
    for r in shown:
        if args.json:
            print(json.dumps(public(r), ensure_ascii=False), file=out)
        else:
            print(line_of(r, fields), file=out)
    cut = len(kept) - len(shown)
    note = f"{len(kept)} of {len(records)} records kept"
    if cut:
        note += f"; {cut} {'earlier' if args.last else 'later'} not shown (--limit N, 0 for all)"
    print(note, file=err if args.json else out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
