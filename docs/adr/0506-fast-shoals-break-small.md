# 0506 — Fast shoals break small

Status: accepted (2026-12-25); extended by 0522 (tight near the eye)

Summary: Fast water from 5 to 45 cm deep, most at 18 to 20, has fine ripples up to nearly four times as steep and a lamp's sheen on it tighter (`SHOAL_FINER`, `SHOAL_SHEEN`, `shoaling` in `clear.wgsl`), so the room's mirror behind a flood's front lies in small broken ripples and not in pale smears; neither in deep water nor within 1.5 m of the eye, where each ripple is a fleck by itself; 25 of 32 blind, before the fade by the eye

Changes: extends 0403 (deep fast water breaks its glints) and 0435 (a rapid's lamps are a sheen)

## Context

Behind a front the bare water lay in soft pale blotches with dark lines like worms, beside foam that is sharp. Drawn
without the screen's mirror they stayed; without the lamps' shine they were fainter; so they are the room's blurred
mirror and the lamps' wide sheen, shaped by waves that are smooth at a hand's breadth. ADR 0403 kept its fine ripples
off shallow water, where they lay in a comb's lines, but they are of noise since ADR 0410, and lie in none.

## Decision

- The steeper ripples come in from 5 to 18 cm and go out from 20 to 45, where ADR 0403's take over as they were.
- They fade out from 2.8 m to 1.5 from the eye.

## How it was judged

Blind against main, two new reviewers a round:

1. **As steep at every depth from 5 cm on:** 23 of 32, no pass. All 16 of the judgements behind a front, and 2 of 8 in
   the two deepest views, for "confetti".
2. **In shoals alone:** 25 of 32 (13 and 12), realism 5.8 against 5.2, on pairs with fewer deep moments; 16 of 20 in
   the four views not opened, all 12 of them in the corridor, and 3 of 6 in a court. Both reviewers named grains by the hand.

The fade by the eye came after, for those grains, and was seen by me alone: they are fainter there, not gone, and the
corridor kept what it had won.

## Consequences

- On the GPU nothing was measured: water took 6.5 and 6.1 ms before, 7.1 and 5.3 after, over a wave with no front.
- The ripples are a little regular in one place, as a zebra's stripes, by one reviewer's word.
- Bare water behind a front is a little darker.
