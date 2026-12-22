# 0182 — What is seen is heard: glass, her lights failing, her fires, her steam

Status: accepted (2026-12-17)

Summary: What is seen is heard: a pane giving way as glass, her lights failing as her dynamos run down, her furnaces' roar and their quenching, her steam blowing off once her engine stops; a bonus hums only within earshot; 96 voices

Changes: adds to 0178

## Context

Things drawn made no sound of their own. A porthole burst with a bulkhead's crack, her lights went
out in silence, her furnaces glowed mute, and her funnels smoked over engines that stopped
without a word.

## Decision

1. **Glass**: an opening giving way that is a pane (`broken_glass::breaks`) is heard as glass.
2. **Her lights failing** are her dynamos running down (`PowerLost`, `LightsOut`), and running up
   where they come back, heard in the head: the lights round the listener are what change.
3. **Her fires** (`sound::kept`): the furnace heard loudest of the three nearest that burn, as well
   as it burns; water reaching a grate is steam thrown off, once (`Quench`).
4. **Her steam**: once her engine stops, her boilers blow off from the funnel heard loudest, within
   2.5 s and for 50 s, dying away. A funnel fallen is silent.
5. **A bonus hums only within earshot.** Each one aboard held a looped voice however far off, so
   a freighter with dozens lying about filled every voice for a minute with silence. Her sinking
   now holds 24 to 40 voices, not all of them.
6. The mixer takes **96 voices**, not 64: her thickest seconds still pass 64.

## Consequences

- The kit has 89 sounds, these eight made by `tools/make_sounds.py`.
- A freighter's sinking breaks 113 panes: each is glass where it was a crack.
- Her gulls are still silent: a gull made by a script would not pass for one.
- Their levels were set by measurement, not by ear.
- Nothing the match plays changes.
