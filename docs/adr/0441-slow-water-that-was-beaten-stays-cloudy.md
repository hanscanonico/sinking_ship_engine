# 0441 — Slow water that was beaten stays cloudy

Status: accepted (2026-12-24)

Summary: The air that clouds fast water (`f.air` in `clear.wgsl`) stays in water well stirred however slow it runs there (`AIR_KEPT`, stir 0.35 to 0.75): a slow pocket beside a torrent had been clear glass, a lens on the wall and rail by the viewer's hand; 29 of 32 blind, over the frames where such water is seen

Changes: extends 0378 (what holds air); revises 0406 (how fast water must run to be cloudy)

## Context

A clear, round lip of water against the wall by the viewer's hand was named by reviewers for days, and
outlived every repair of the water's edge. The clearing round swimmers (ADR 0432) was switched off, and
it stayed. Painted, its water had no air at all, and beside it the water was full of it. It was as
deep and as stirred as the rest: only slow.

Air was a product of depth, stir and speed at the place itself. But it drifts, and takes seconds to
rise out: water that has just left a torrent carries its cloud into the pocket where it turns.

## Decision

Speed or stir now holds the air, whichever is the more. Stir is the memory wanted: it is carried by the
current, and falls to a third in 6 seconds where nothing renews it (`STIR_LASTS`), so a pool left alone clears.

## How it was checked

- Blind against main at f6e4e3c0, 16 pairs each to two reviewers: 16 and 13. Realism 5.9 and 5.8, for
  4.9 and 4.8. The pairs were taken from the frames where slow water is in view, since the rest are all but
  alike. So it says what the change does there, not how much better a whole film is.
- The swimmer in the corridor is seen as before. The tug's still water and the squash court are all but the same.

## Consequences

- The lip by the hand keeps its smooth dome of an outline, clouded: "a little like jelly".
- The hall's yellow floor shows through less, but still beside white water.
