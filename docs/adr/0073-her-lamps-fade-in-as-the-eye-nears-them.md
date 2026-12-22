# 0073 — Her lamps fade in as the eye nears them, and light further

Status: accepted (2026-12-10); revised by 0154

Summary: Her lamps fade in as the eye nears them (`ship_lamps::faded`), and light further: 96 lamps within 40 m, those behind the eye counted further in a line

## Context

A lamp gives light only near the eye (`ShipLamps::shade`): the 48 nearest within 24 m, as the
eye ranks them (along her deck, the height between decks counted four times, one more than
4 m behind the eye three times as far). Its globe glows whatever the distance, but its light on
her walls and floors was all or nothing: a lamp came on at full the frame it ranked 48th and went
out the frame it ranked 49th. The owner, after a match on the Titanic (replay
`2026-12-10_14-52-01_titanic`), saw the lights come on as they walked towards them. On a free eye
flown down her centreline at 0.5 m a step, the picture's mean brightness dropped from 93 to 87
in one step and from 96 to 87 in another, as lamps dropped out. On the ferry's car deck the far
bulkhead's lamps glowed but lit nothing: they were more than 24 m off. Lamps behind the eye made
it worse: crossing 4 m behind it, a lamp's rank tripled at once, so turning one's head or
walking past a lamp put lamps out ahead too, at the cut.

The same replay showed walls blinking frame to frame. That was not this: a room's box reached up
through the deck over it, so a lamp was as deep in two rooms' boxes and its light went to one or
the other by the rounding of that frame's matrices. ADR 0072 (PR #46) mends it.

## Decision

1. **A lamp fades in short of where lamps stop being lit.** The cut is REACH, or the rank of
   the first lamp past MOST_LAMPS where that is nearer. A lamp ranked `far` gives
   `(cut - far) / max(FADE, FADE_SHARE × cut)` of its light, clamped to 0..1 (`faded`): over
   4 m at least, a quarter of the way to the cut where that is more. The cut is the rank of one
   lamp, so it moves as smoothly as the eye: no lamp comes on or goes out at once.
   `ShipLamps::share` gives each lamp's share, and the game multiplies its candela by it, so the
   rooms' bounce (`rooms.rs`, from the lights' flux) fades with it.
2. **Behind the eye a lamp counts further in a line, not at once** (`behind`): once to LEEWAY
   (4 m) behind, BEHIND (3) times BEHIND_RAMP (8 m) further back, in a line between.
3. **Lamps light further: REACH 24 → 40 m, MOST_LAMPS 48 → 96.** A lamp lights only 6 m round
   it, and the clusters (`clusters.wgsl`) give a pixel only the lamps that reach it, so twice
   as many cost little. On the replay's E deck passage the frame's median stayed 8.4 ms
   (p99 11.4 → 12.1 ms).
4. **Shadows go to lamps that are lit.** The nearest `shadowed_now` within SHADOW_REACH are
   picked from the lamps with a share, not from every powered lamp in reach. A lamp ranked past
   MOST_LAMPS no longer takes a slot it lights nothing with.

## Consequences

- `her_lamps_fade_in_and_out_as_the_eye_walks_by` walks the eye 30 m along the Titanic a tenth
  of a metre at a time. No lamp's share may change by more than 0.06 in a step looking every
  way, or 0.15 looking ahead. Unfaded, it jumps by 1. On the free eye's flight, the drops above
  are gone.
- The looks moved where far lamps now light: the ferry's car deck (its far bulkhead, 1.2%), and
  a few pixels of the engine room and the smoking room.
- `furnace_fires::REACH` is `ship_lamps::REACH`, so fires reach 40 m too.
- A lamp past SHADOW_REACH still has no shadow, so its light leaks through her walls up to 6 m
  from it. More of them are lit now; the leaks are still more than 14 m from the eye.
