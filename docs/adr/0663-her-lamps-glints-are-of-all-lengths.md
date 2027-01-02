# 0663 — Her lamps' glints are of all lengths

Status: accepted (2027-01-02)

Summary: on the night sea her lamps' glints are shaped by the longer ripples some way from the eye, in some patches more than in others, so short flecks and long joined streaks lie side by side; each has a soft skirt round its bright heart, hardly any shines through bubbles, and the twelve lamps nearest the mirrored ray are summed, not four (`lamps_glint` in `ocean.wgsl`)

Changes: revises 0662 (what shapes a lamp's glint, how many are summed)

## Context

Both reviewers of 0662 put the same fault first: "hard-edged, similar-sized flakes at nearly one brightness, like crumpled
foil". All four picks it lost were by the ferry, where flakes lay among torn foam "like confetti".

Each glint took its shape from the finest ripples alone, which are of one size everywhere. And only where foam covered a
point was its glint taken away, so each hole in the foam kept its own.

## Decision

1. **The longer ripples shape it, farther off.** From a pixel of 8 mm on, and wholly from 50 mm, up to 0.55 of the finest
   ripples is left out of the slope a lamp is mirrored by, in patches a few metres wide. By the eye they all stay: without
   them the near water looked out of focus.
2. **A soft skirt**: 0.35 of each glint is spread twice as wide.
3. **Water full of bubbles throws 0.15 of it**, by the same measure that makes that water pale.
4. **Twelve lamps are summed, not four.** The Titanic has about thirty. With four, 3% of her light on the sea was missing at
   70 m and 8% at 360 m, against all of them summed; with twelve, 0.7% and 2.3%. The other ships have so few that nothing
   moves.

## Consequences

- **Blind review 106**, items 1 to 3 with four lamps: two reviewers, 16 new pairs at night, six ships and the Titanic, a seed
  nothing was tuned on, the bar of 24 of 32 set beforehand: **32 of 32**, realism 5.75 for 5.14. Both called the gaps small.
- **Blind review 107**, of what is merged, for item 4 changed the Titanic after that: eight new pairs of her alone, the bar
  of 12 of 16 set beforehand: **16 of 16**, 5.72 for 4.97.
- The six other ships were measured, four lamps against twelve, in three views each: at most 51 pixels of 1.44 million differ
  by more than 24 levels.
- It costs 0.14 to 0.18 ms of the GPU beside the Titanic, 11.43 and 11.49 for 11.29 and 11.31, and 0.08 at the tug's bow.
- The lamplit sea changes less from frame to frame: 15% by the Titanic, and 6% over 14 clips of four ships with four lamps.
- The afternoon is the same in every pixel, and dusk to within 2 levels of 255, as its dither is. So is the film, in `looms`
  and `parting`.
- One look changes, `titanic-night`.
- **What both still name**: the water meets her in a clean line, with no wet band; the light stops at a straight upright edge
  at her stern, and is one flat peach tone where it is brightest; some near patches look smeared beside sharp glints; foam
  lies flat.
