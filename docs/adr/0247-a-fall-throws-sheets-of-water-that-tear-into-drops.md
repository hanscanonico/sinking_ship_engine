# 0247 — A fall throws sheets of water that tear into drops

Status: accepted (2026-12-19)

Summary: A fall throws sheets of water that tear into drops: three to six sheets of water in flight, no two alike, thrown mostly the way the body went (`crown::Sheet`), each corner carrying its water so a sheet thins as it stretches; torn under 1.1 mm, in the shader with its grain and on the CPU by its corners (`crown::TEARS`, `Crown::torn`), drops born there (`WetBodies::shed`); a clear film with beaded cords at its holes, bending what is behind as a prism (`thrown_face`), given up to drops by 0.34 s in the air; the rags kept; preferred in a blind review 7 pairs of 8, none against

Changes: supersedes 0231's thinning by age; revises 0179 item 1 (one sheet, the same all round) and 0170 (what a fall throws)

## Context

The owner, of the splash round a body fallen into her flooded rooms: "flat white slashes", "no
body of water", "tufts of grass". It was one sheet, the same all round (ADR 0179 item 1), a
film with no thickness that thinned away by its age (ADR 0231), under 5 to 12 rags and some
hundreds of drops thrown at the strike. Whiter, removed, or drawn from a flipbook, it had lost
each blind review it was put to; the last reviewer asked for "irregular refracting sheets" that
tear (issue #264).

Sprites cannot bend what is behind them: `sprites.wgsl` has no copy of the scene, the water
pass (`clear.wgsl`) has. So the sheets are a mesh in the water pass.

## Decision

1. **Three to six sheets** (`drawing::crown`, `Sheet`), each with its own width, rise, way out,
   lean, moment and water, wide enough to stand before one another, thrown mostly the way the
   body went (`Crown::velocity`), no two falls alike. Each is water in flight: a corner of its
   grid is a parcel that left the surface at its own moment and falls as a thrown thing does.
2. **Each corner carries its water**: the litres of its patch over the patch's area now, so a
   sheet thins as it stretches, with a cord under its rim and less at its two sides. The mesh
   says it to the shader: tangent w the metres of water, uv how it thickens across and down
   per metre of the sheet at rest, uv1 a grain that rides the water.
3. **It tears where it is thin**, under one thickness on both sides (`crown::TEARS`, 1.1 mm,
   `Flow::Thrown { tears }`), not by one rule: the shader opens a hole where the water with
   its grain is under it, so from 5 mm of a corner's water down to 0.4, and `Crown::torn` gives
   the corners whose own water crossed it in the air, each with its place, speed and litres.
   `WetBodies::shed` makes a drop of three in five of them, sized for the eye: what the drops
   carry is not held to what the sheets lose. The rim itself has no water, so the shader tears
   it ragged.
4. **It is given up by its time in the air**, all of it between 0.2 and 0.34 s (`GIVEN`): an
   age again, as ADR 0231's was, and not its stretch. Left to its stretch alone, its last film
   stood round the legs as wire, and lost its review for it.
5. **The sheet's material** (`thrown_face`): clear film, drawn from either side; a hole's edge
   drawn up into a half-round cord, beaded, no fatter than the film can feed; its two faces
   rippling together; the cord mirroring the room and gathering its light, the film faintly.
   It is white where it is still thick, at its foot: nothing tells the shader where water is
   churned. What is behind is bent as by a prism, toward where the water thickens, and added
   over what is already drawn as the difference it makes in the scene's copy, so other water
   behind a sheet stays.
6. **The rags stay**, 5 to 12 at the strike as before: without them the splash lost for want
   of water flying. The drops at the strike are as many as before, a few larger; the mist is a
   fifth of what it was.

## Consequences

- Five blind reviews of eight pairs of frames of the issue's film against main's, sides
  shuffled, each by a reviewer who had seen none of it. Clear sheets with a lit contour and no
  rags: 0 of 8. With the rags back: 1, 5 against, 2 ties ("the contour line is the effect").
  Ragged, with beaded cords: 5, 2 against, 1 tie, the two lost for film left standing as wire.
  Given up by its time in the air: 7, none against, 1 tie, "but only narrowly". The build
  merged, after its code's review: 7, 1 against.
- In the three latest pairs of those it wins by what main leaves standing, grey wedges round
  the legs: its own sheets are gone by then. The pair it lost, a fifth of a second in, is for
  fragments of rim left hanging as "scribbles".
- What the last two reviewers still held against it: at its neatest, two frames in, an even
  collar like a glass bowl, too whole for a body's splash; closed, rounded lobes; it stands on
  the water and does not rise out of it; it is sharp beside drops that streak; it takes
  neither the wood's colour nor the lamps' warmth, and its drops are dashes of one kind.
- Sixteen bodies falling at once cost 7.5 ms a frame over 28.5 ms, where main's cost 11.5 ms:
  fewer mist puffs pay for the sheets.
- The looks: SAME, all 19 shots. None holds a splash, so the baseline says nothing of it: it
  says that the rest of her water is drawn as it was.
- Not done from the issue: drops made shorter and less alike, their sizes apart (item 6); the
  rags replaced (item 7); a body of water at the base (item 8); the spray reaching the walls
  (item 9). A sheet behind another is not bent through it (item 10): they are laid from the
  farthest to the nearest and each adds only its own bend.
- Tests hold that a fall throws three to six sheets and no two alike, that a moving body throws
  its water ahead, that the sheets hold the water thrown to a twentieth, lose it only and end
  with none, that a sheet thins as it stretches, that it tears in the air and gives up its
  water with its speed, that its drops are born up where it tears, and that the shader reads
  the grain at the scale the mesh writes it.
- The issue's film is not repeatable to the pixel: two films of one build differ by up to a
  thousand pixels in some frames, and now and then by a frame. It is held to by eye and by
  review, not by a count of pixels.
