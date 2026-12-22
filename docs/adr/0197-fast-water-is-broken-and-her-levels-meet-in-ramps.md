# 0197 — Fast water is broken, and her levels meet in ramps

Status: accepted (2026-12-18); revised by 0229

Summary: Fast water is broken, and her levels meet in ramps: a step between two rooms' water drawn as a ramp over a metre and more and a front leant down to dry floor (`FloodMesher::ramps`, drawing only), fast water flatter in its swell, finer in its ripples and streaked along its way (`streaks`), a face breaking white by its steeper side (`froth`), a landing's drops fine with a burst of white puffs; a rebuilt crown and whiter stairs tried and taken back

Changes: revises 0159's drawn face, 0179's drops, 0185's churn

## Context

Three reviewers were shown ADR 0185's stills, one each for a splash, for falling water and for
the flood's face. In a flooded corridor the water "ended as a solid": a slab with a wall for an
edge, mirroring her walls like chrome. A landing's drops read as rings, soap bubbles in the air.

A paint of the field by speed, foam and lean showed what that slab was. It was not a wave: it was
the water of one room standing 35 cm over the next one's, a step one column long between them,
and everything below it running at over 1.1 m/s, drawn with still water's broad slow ripples.

## Decision

1. **A step between two rooms' water is drawn as a ramp** (`FloodMesher::ramps`). The faces drawn
   are evened three times with those beside them that are one water with them, so 35 cm falls
   over a metre and more, not over one column. A dry floor the water can run onto counts as its
   own floor, so a front leans down to it. No face moves by more than 0.65 of its depth: thin
   water stays thin. Only what is drawn changes; the pool and what it tells the sim do not.
2. **Fast water is broken small** (0.5 to 1.6 m/s). Its broad swell is 0.4 flatter and its fine
   ripples 1.2 steeper; streaks run along its way (`streaks`), laid in two set frames, along x and
   along z, so that none shears where the flow turns; it mirrors nothing sharply (`FAST_LOST`),
   and a face standing steep still less (`FIELD_LEANS_LOST`). The pool calls fast water choppy at
   once (`runs`), not after it has run a while. What is seen through it is bent 0.6 less
   (`FAST_STEADY`): the finer ripples tore a swimmer's outline in two.
3. **A face breaks white by its steeper side** (`froth`): a front has water behind it and none
   before, and a mean of the two sides halved it. A dry floor below counts; both the face and the
   depth must stand steep (`BREAKS_AT` 0.18), so neither a film down a sloping floor nor a pool
   lying level on one breaks. Deep water still spills, at 0.6 (`SPILLS_DEEP`).
4. **A landing throws fine water.** Its drops are 11 mm at most (larger ones drew as rings), and
   a burst of small white puffs hangs a moment over it (`WetBodies::spray`). The foam it beats
   lasts longer (`CHURN_DIES`).

## Consequences

- Blind, against ADR 0185's stills in the same 17 places, one reviewer found this better: clearly
  in the flooded corridor (finer ripples, highlights broken to glitter, fronts lower), slightly in
  four more, the same in eight. A second, shown nine of them, liked the same glitter and drops.
- Tried and taken back on those two comparisons: a crown rebuilt low with round fingers and a
  white foot (torn plastic beside the old spikes, twice), stairs' falls white from the lip over
  foamed treads (white paint beside the old streams), and fronts evened four times with the dry
  floor counted double (a flat slab with a ruled edge).
- The state kept, blind against ADR 0185's in nine stills: better in five (the corridor's ripples
  and glitter, its front, the rings round a landing), the same in four, worse in none; the
  swimmer under it was smeared and doubled, which `FAST_STEADY` then eased and no one has judged.
- The two reviewers disagreed on a running front: lower and less lumpy to one, a bore with more
  body before to the other. The ramps are kept as the first saw them.
- The drawn face may lie up to 0.65 of its depth off the pool's beside a step or a front.
- Fast field water costs up to 8 more taps of noise a pixel; the ramps three passes over each
  awake deck's columns a frame.
- A flow across both axes gets both sets of streaks at half strength each.
- Not answered, and the verdict against a shipped game is still no: a front still ends as an
  edge over dry floor, foam is flat on the water, falls and splashes have no lit volume, a
  stair's falls start under a dry nosing, and nothing marks where still water meets a leg, a
  wall or the hull.
