# 0316 — Her foam is a veil that tears, and lies only where her water is churned

Status: accepted (2026-12-22); extends 0312; revised by 0488 (its lobes meet in round bays); revised by 0542 (foam frays 4 cm off a wall); extended by 0616 (the veil tears the sea's foam)

Summary: Her water's foam has a picture of its own, a veil torn by holes and peppered with bubbles, not the sea's net of threads; it lies only where her water is churned, in rafts and on crests; a running film bends the planks under it and leads its foam with clear water; foam frays at walls; preferred to main 28 times of 32 on three ships

Changes: extends 0312

## Context

With the ripples (ADR 0312) her water near the eye moved as water does, and its foam still did
not look like foam. Its picture was the sea's: the walls between Voronoi cells, bright threads
of one width joined in a net. Up close every reviewer named it first: cobweb, lightning, tree
roots at a runner's feet. It covered her water evenly, whatever the water did there, and a
running film a centimetre deep could not be seen under it, so it lay on a dry floor.

Photographs of foam on running water show something else: a soft white sheet peppered with
bubbles, torn by larger round holes, whole on crests and where water breaks, gone in between.

## Decision

1. **A picture of its own** (`shoal_render::foam_veil`): 512 by 512 texels, tiling, baked at
   start. One channel says how late the veil tears at a texel, ranked, so a share of foam covers
   that share of it; the other how deep in a bubble it lies. Holes and bubbles are strewn with
   widths by a power law, few wide and many small. Read at two sizes, its bubbles smaller still.
   All her water's foam is drawn from it, near and far; the sea, the falls and the milk under
   foam keep the old picture.
2. **Foam only where her water is churned**, in rafts about a metre across with bare water
   between them, more on crests and less in troughs. A mask blended over the two drifts is
   thresholded before the blend and given back the contrast the blend takes, or it beats.
3. **A film holds little of it**: under 9 cm water makes less foam and keeps it a shorter time,
   and a foot beats no more than a share into it, a print and not a mat.
4. **A running film is seen**: it bends the planks under it six times over what its depth would,
   and its front comes on in round lobes, whole to its edge, clear water before its foam.
5. **Foam frays at a wall**, over 16 cm, and no longer whitens all along it.
6. **A ripple is no higher than its water allows**, in the mesh as in the field: a wave through
   the floor stood out of it as shards.

Held to main by blind reviews as ADR 0253 asks, 16 pairs and two new reviewers a round:

| Round | Chosen over main | Realism of ten, new and main | Why |
|---|---|---|---|
| 1 | 9 of 32 | 3.6, 4.3 | the veil over everything read as cowhide |
| 2 | 24 of 32 | 4.3, 3.5 | foam in rafts and on crests; the film under it unseen |
| 3 | 27 of 32 | 4.5, 3.3 | the film seen; two more ships; slabs of foam at walls |
| 4 | **28 of 32** | 5.1, 3.9 | as merged |

Rounds 3 and 4 took in the tug's engine room (12 of 12) and the freighter's hold (0 of 2, then
2 of 2) beside the Titanic's court and corridor.

Tried and taken back: a grey milk in the film, which stepped on at its edge as a disc round
whoever stood in it; and spray where water runs into a wall, one or two columns at a time and a
third of a metre high, which nobody could see.

## Consequences

- No more of the GPU: 21.3 and 21.7 ms busy against main's 21.6 and 22.7 (RTX 5070 laptop, 1920
  by 1080, alone, her water filling the view).
- Foam still swells a little at the drifts' period, by about as much of the view as on main; as
  there is half as much foam, by more than twice the share of it.
- The bend of a film is not physics: at its true depth a plank's line would move about a pixel.
- No reviewer took any of it for footage. What they name now, in both versions: no spray or
  drops where water strikes walls and feet; the steep smooth slope at a corridor's far end;
  rafts that change shape faster than real ones; glints in rows; a stain on the walls whose
  scalloped edge repeats.
