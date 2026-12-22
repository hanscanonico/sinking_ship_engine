# 0320 — Water first shown is wet to its edge

Status: accepted (2026-12-22); extends 0232

Summary: Water first shown is wet to its edge at once (`Pool::steep`), not a column or so further each time it is drawn: a still draws until her pieces are built, as many times as the processor is busy, so `freighter-flooding` came out in a few states (0 or 3,082 pixels off); now one picture on 20 threads or 1, and the looks can be taken beside a soak

Changes: extends 0232

## Context

Water laps three columns ahead of its edge over a floor (ADR 0232), a column or so further
each time the field is shown. In a window that takes a few frames and nobody sees it. A still
(`last_one_dry --shot`) draws her sinking again and again until her pieces are built, and how
many times that is depends on how busy the processor is. So `freighter-flooding`, the look that
holds a wet edge, came out in one of a few states: 3,082 pixels off its baseline in most takes,
none in others. Sessions took it for their own change, retook it, accepted it by mistake once
(ADR 0234) and kept off the looks while a soak ran.

## Decision

A deck's water shown for the first time, or again after a gap, wets its edge as far as it goes at
once (`Pool::steep`: six soaks with no time passing, what an edge running against the sweep's
order needs). Drawn again, it stays as it is.

## Consequences

- The shot taken on 20, 4, 2 and 1 of the processor's threads, a soak of another session running:
  one build without this gave three pictures, the first 3,082 pixels off; with it, the same
  picture each time, to the last bit, and the baseline stands.
- The looks can be taken beside a soak or a build. A look that changes is the change's.
- In a window, water met for the first time has its wet edge on its first frame, not a few later.
