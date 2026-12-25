# 0407 — The film's iceberg is broken from blocks, and its lights glow

Status: accepted (2026-12-23); revised by 0433, 0555

Summary: intro film's iceberg heaped from a hundred split blocks (seracs, `tools/models/film_berg.py`) and skinned with a made picture of broken ice (`tools/break_ice.py`, `textures/broken_ice`); an ice's `tangent.w` tells its crease by size and its bitangent's way by sign; a light seen glows (`SpriteLook::Glow`, `intro/glare.rs`), the distress rocket's hundred stars slow, droop and gutter; cloth dyed near black keeps little sheen; the parting filmed from the boat as it goes down, her last plunge against the light on the sea

Changes: revises 0039 (the sheen of near-black cloth), revises 0049 (what an ice's tangent carries), revises 0173 (her silver is polished), extends 0369 (the berg, the rocket, the arcs)

## Context

The film was taken as finished on its measurements and then looked at beside what a AAA game shows,
shot by shot. Four things gave it away. The iceberg, the shot the film turns on, was one smooth body
worn by noise: a pudding, then, worn harder, a sponge. The distress rocket was a hard white ball and
a ring of dots. Every navy greatcoat stood pale as felt. And the farewell was seen from straight
above, where nobody could tell the boat from the ship.

## Decision

1. **The berg is heaped, not worn.** `film_berg.py` splits five horns along slanted planes into
   about a hundred blocks, sets each a little apart, turned and sunk, joins them, scoops their faces
   as ice breaks (conchoidal, the scoops meeting in ridges) and only then melts the whole a little.
   It is taken down to 150,000 triangles: the drawing's own creases come from the mesh.
2. **It wears a picture of broken ice**, made once by `tools/break_ice.py` from the same scoops at
   the size of a hand, tiled over 6 m: paint, slopes, and in the ORM's green how glazed. The film
   lays it on its own berg only; the match's bergs are drawn as before. What breaks off it is four
   shards cut by the same hand (`ice_shard_a` to `d`), in the match's growlers' place: each bursts
   where it lands into powder low over the deck and chips that skip, bluer than ice is, or by a
   lamp they would look like sparks.
3. **An ice's `tangent.w` tells two things**: how near a crease, by its size (2 ± 1), and which way
   its bitangent goes, by its sign, as glTF has it. Without the sign half of a mirrored berg would be
   lit from the wrong side as soon as it wore slopes.
4. **What shines glows.** A `Glow` card adds its light and is lit by none; `glare` lays four of them,
   narrow to wide, so a flash falls off as in a lens and has no edge. The rocket's flash and stars
   and the arcs where she tears are drawn so. The stars leave at 9 to 62 m/s, are slowed by the air
   to where they only sink, and gutter out one by one, each trailing where it has just been.
5. **Cloth dyed near black keeps an eighth of its sheen face on**, and half edge on: fibres that
   take the dye send back no white. It is the same in a match (felt hats, ties, uniforms).
6. **The parting rides in the boat.** The eye sits in the lifeboat and goes down with it, so he and
   the rail rise out of the frame and she is left reaching at her side. Their hands touch for the
   first second and a half: what is lost is seen before it is lost.
7. **Her end is seen whole.** The wide shot of the break opens on all of her, her drowned foremast
   and the funnel she has lost afloat beside it, closes in, and ends as she cracks: the splash was a
   hedge from 260 m, and the shots after it show it from near. The man at her stern is seen from the
   side with the sea under him (a look straight down a deck stood on end reads as a floor), and she
   goes down against the light on the sea, with just enough on her to tell her screws.
8. **Foam seen from far is torn finer than its cells.** Packed (`tools/film_water/pack.py`), a sea
   that `frays` has ridges of 0.75 and 1.7 m raised out of its foam by a noise that goes along with
   the water and is another noise after a second and a half: at 160 m the solver's 35 cm cells had
   left round clouds of cotton. What only swells (`stands`) is left to the game's own sea.
9. **Her decks are broken in bites**, boards left long beside boards gone, clean wood showing past
   their ends, her beams a web and a flange, painted as her deckheads are.
10. **Her table silver is polished** (`Finish::Silver`): half matt, as ADR 0173 left it for the
   probes' dimness, it read as grey plastic a metre from the lens.

## Consequences

- The berg takes 40 s to make and 19 MB to ship; its picture takes 90 s to make, by hand, once.
- The film's rocket is about 1,200 cards at its fullest, in the one draw of ADR 0401.
- Black hats and ties look darker in a match, and a laid table brighter.
