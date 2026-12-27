# 0041 — Her stern rounded in plan, her rudder a blade

Status: accepted (2026-12-06); revised by 0385 (no stern rounded in plan by rule; the Titanic's frame), 0563 (her rudder under her stern, her stem raked)

Summary: Her stern rounded in plan, her rudder a blade

## Context

From astern the Titanic's poop ended in a flat box: her counter (`HullShape::counter`) rose out of the sea under her poop as her data has it, but her data's last section
stands 0.4 m from the one before and still 3.7 m broad, flat across, so her end was a transom
the width of a lorry where a liner's elliptical counter closes round onto her sternpost. Under
it her rudder was a slab 0.12 m thick, square at both edges, and between its fore edge and her
sternpost only the sole piece ran under her screw: the slot over the screw stood open up to
her counter, so from aft and abeam the rudder read as a dark block hanging off her at her
waterline. Her gold line dipped down her counter's side as it overhung: her paint's `v` there
was measured round her girth from the counter's underside, not up from her boot line.

## Decision

1. **Her counter closes in plan** (`HullShape::rounded_in_plan`, after `counter`): where her
   data rounds her stern in but its last section stops short of her centreline — narrower than
   PLAN_ROUND (0.5) of her breadth at her counter's fore end —, her end station is brought onto
   her centreline and ROUND_STEPS (10) stations are put in between it and her data's last, the
   closer the nearer her end (by the square of the step), each her data's last section blended
   toward her end and narrowed to a parabola in plan (her breadth as the root of the way from
   her end): square to her centreline at her sternpost, leaning out into her data's run. Never
   outside her data's shell: her decks and rails stand where they stood. A stern her data keeps
   square (the freighter's, the small Titanic's: their last sections as broad as their run) is
   left square; the steamer's lifted stern was already rounded (ROUND_STEPS on her pods).
2. **Her paint runs round it.** Her shell's paint `u` is her length, but round her stern's
   round it is the length round her sheer in plan from where the round runs out (ROUND_FLAT:
   where her breadth leans out less than 0.25 a metre), so her plating, scuppers and stern name
   are not squeezed into the round's last few centimetres of length (`HullShape::paint_u`).
   Her name and port of registry are lettered round it, centred on her sternpost
   (`HullShape::stern_u`), as far round as the round reaches; the shader reads them along her
   tangent's handedness, so they read left to right from astern across both halves.
3. **Her paint's `v` on her counter is by height.** Between two stations both wholly over her
   boot line her paint's `v` starts as far under her sheer's height over her boot line as the
   line is long (never under 0), so a band (her gold line, her white) and a row of her ports run
   on round her counter at their height. Where her counter comes down into her run, as before.
4. **Her rudder is a blade** (`SternGear::blade`): a NACA four-digit section across its chord
   (RUDDER_THICKNESS at its thickest, a third aft of its round fore edge, thin at its after
   edge), cosine-spaced so its fore edge is round, shaded by the section's slope; its head
   following her counter's underside as the slab's did.
5. **Its stern frame closes over her screw**: an arch from the rudder's fore edge to her
   sternpost (`skeg_aft`), from APERTURE_CLEAR over the top of her screw's sweep up into her
   bottom (INTO), so the aperture is the screw's own and the rudder hangs on her frame, not off
   her past an open slot under her counter. A ship with no screw (the barque) has none.

## Consequences

- The Titanic's shell gains 9 stations at her stern (a few hundred triangles); the rudder's
  blade is 8 sections a side, the arch one slab.
- Her stern's paint `u` runs from about 10 m aft of her length's aft end: anything laid along
  her shell's paint by `u` near her stern goes through `paint_u` (her ports' runs, her scuppers,
  her aft draft marks do).
- Tests: `hull_lines` (her end on her centreline, her breadth rising and leaning out the less
  the further from it; square sterns left square), `stern_frame` (the blade thick a third aft,
  thin at its edges; the arch over the screw on the Titanic and the steamer), `hull_plating`
  (her boot line still `v` 0, her black over it, her bottom under it), `livery` (her stern name
  centred on her sternpost where it closes).
- The looks' baseline changes in shots that see her stern: `titanic-menu`,
  `titanic-outside-sinking`, and the stern of `steamer-late`.
