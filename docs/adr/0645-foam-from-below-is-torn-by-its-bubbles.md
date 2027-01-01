# 0645 — Foam from below is torn by its bubbles

Status: accepted (2027-01-01); revised by 0651 (its edge)

Summary: foam seen from in the sea is torn near the eye by the same bubbles and in the same places as from over it (`froth_at`): `FROTH_NEAR`, `FROTH_SECOND`, `FROTH_SHARES`, `FROTH_THIRD`, `FROTH_CLOSE`, `FROTH_TEARS`, `FROTH_EDGE` and `FOAM_GRAIN_TILE` are told once, in `sea_wash.wgsl`, and read by `ocean.wgsl` and `under_sea.wgsl`; its edge by 0.4 of that (`FOAM_HOLDS`), the rest only within its sheets, or its web falls to crumbs; less the longer a pixel lies on it; its bubbles part the light nearly twice as much (`FOAM_BUBBLED`), and her shadow falls on it, with 0.3 of the sun left in it (`FOAM_STRAYS`)

Changes: revises 0642 (by what the foam from below is torn); revises 0644 (how much its thinnest hides, and the sun in her shadow)

## Context

- Both blind reviewers of ADR 0644 put first that foam from below had no bubbles in it, and was cloud; one of them, that
  an even pale rim ran round each hole, as coasts have on a map.
- ADR 0642 had it lie where the foam from above lies, by its rafts. Near the eye the foam from above is torn by its bubbles
  as well, by nearly the whole of its height. From below that was left out: they moved its edge by a hundredth.

## Decision

1. **It is torn by the numbers and the pictures `froth_at` has**, each read at the same place and turned the same way.
   What was told of them in one shader is now told once for both.
2. **Its edge by 0.4 of that, the rest within the sheets.** By the whole of it, as from above, the thin web by her side
   fell to crusts and crumbs, and both reviewers held that against it. Its holes lie where they do from above, cut less deep.
3. **Less the longer a pixel lies on the water.** Seen along the face, edges this fine were crusts of pixels.
4. **Her shadow falls on it.** The shafts under it asked for it, the foam did not. 0.3 of the sun is left there, for what
   strays in from the lit foam round it: with none of it the foam was dull.

## Consequences

- Blind, two reviewers against the last build merged, 16 unseen pairs each time, the bar of 24 of 32 set beforehand:
  - 21 of 32, realism 4.70 for 4.36, torn as hard as from above: under the bar, and not merged;
  - 32 of 32, realism 5.27 for 4.39, on other footage, as decided here. That is what is merged.
- It costs about 0.04 ms: the pass takes 6.29 and 6.30 ms for 6.26 and 6.24, the eye under the sea, alone at 1920x1080.
- The 25 looks and the film are the same. The film's `parting` comes out two ways from one build, run to run.
- Foam with bubbles has more pixels that stand out: 108 in 10,000 for 90.
- Not mended here: a thin line, pale or dark, runs along each patch and glint. TAA is told nothing of how far off the face
  is from below, and follows what lies behind it.
