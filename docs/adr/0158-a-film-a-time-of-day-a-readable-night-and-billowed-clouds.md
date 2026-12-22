# 0158 — A film a time of day, a readable night and billowed clouds

Status: accepted (2026-12-16); revised by 0175 (warmth taken off before the film, the clouds' light)

Summary: A film a time of day, a readable night and billowed clouds: a grade for afternoon, dusk and night; the day's eye EV 0 to 13.6; the night sky six times the true airglow and blue, less fog glow, panes of 3 nits, lamps of 3400 K; rough faces mirror no light over 3 (the blots beside her lamps); the eye's fill wraps; the clouds' faces worn by a wrapping 64³ billow picture; less light through skin, panelling less red

Changes: revises 0036 (a cap on rough reflections), 0039 (light through skin), 0042 (the night's sky, panes and lamps), 0078 (the clouds' faces)

## Context

Filmed across a match, by day her white paint read beige and a room with its lamps out was
nearly black, for the eye opened no further than EV 2. By night away from a lamp the deck and
the player's own hands were black on black under a brown sky, her lit windows clipped to
white, and bright bluish blots lay on the paint beside her lamps. Her panelling was drawn
almost pure orange, fists had a red rim, and the clouds were slabs with smeared sides.

## Decision

1. **Each time of day is printed on a film** (`dusk::film`, into `Renderer::grade`): AgX
   alone is a flat negative, so the day gets contrast and some colour back, the dusk
   contrast, the night a little warmth.
2. **The day's eye runs from EV 0 to 13.6** (`DAY_EXPOSURE`; it was 2 to 16), the same for
   the dusk.
3. **The night sky gives six times the true airglow**, blue, hardly reddened at the horizon.
   It is not the sky of 15 April 1912: a brawl has to be seen. The fog takes 0.12 of her
   glow (0.4), so the sky round her is not brown.
4. **Her lamps burn at 3400 K** (2900), for an eye that has half grown used to them; her lit
   panes give 3 nits (35) through a warmer lining, under the film's white.
5. **A rough face mirrors no light over 3** (`SSR_BRIGHTEST`), as the bounce already had a
   cap: a lamp's gloss on paint is in its direct light. The history is scaled to its limit,
   no longer clipped channel by channel, which turned warm glass white. Those were the blots.
6. **A wide source wraps** (`lights.wgsl`, one of a metre or more with no shadow, which is
   the eye's own fill): a sleeve's edge is no longer cut out in black.
7. **The clouds' faces are worn by billows**: a wrapping 64³ picture of inverted Worley
   noise, built at start (`cloud_billow.rs`), read twice a step where three 2D noises stood.
   The cover is the same layer, so their shadows and the mirrors still agree.
8. Skin lets 0.4 of the light through its thin parts (1.0), and her panellings' tints are
   less red.

## Consequences

- The Titanic run by a bot at 1600×900, one run each: 8.8 ms a frame by day and 7.2 ms by
  night in the median (9.25 and 7.75 before), 12.7 and 10.7 ms at the 99th percentile. The
  lens is now 2° narrower (ADR 0157), which draws a little less; the clouds' own cost was not
  timed apart.
- The whole of `looks/baseline` is taken again.
