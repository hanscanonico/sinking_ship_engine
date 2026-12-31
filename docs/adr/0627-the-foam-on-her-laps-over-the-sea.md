# 0627 — The foam on her laps over the sea

Status: accepted (2026-12-31)

Summary: within a hand or two of her plates the sea gives way, along a ragged edge, to the foam on them that goes on under it (`joins` in `ocean.wgsl`, `JOINS_HER`), where it was cut along a ruled line; to a bare plate it gives way by a rag of 2 cm only; and the water running down her is parted into strands up to 6 mm a pixel, no longer 2.4; in a match only

Changes: revises 0626 (its runs, and the clean line it left) and 0617 (where the sea meets her)

## Context

Round after round, reviewers have named the line where the sea meets her; in this one's words of the build before, "the sea
cuts it off along a clean, hard line, like a card standing behind the water". The foam on her plates (0617) goes on 16 cm
under the sea (0622), but the sea in front of it was drawn whole up to the plate, in another tone and by other light, so the
join was the plate's own edge.

## Decision

1. **The sea is seen through by her plates**: over 14 cm by the mean, 2 to 26 by three sizes of noise that go by with the
   water along her. What is seen is the plate as it was lit, so the foam on it laps down over the water in tongues.
2. **Only to what is whiter than itself.** To a dark plate it gives way by a seventh of that, or a dark gap opened between
   the sea's foam and hers.
3. **Only by her, and only to her plating**: the water's place is held to her lines as well as to the depth behind it, for a
   hand's edge three metres off scratched the sea; nothing deeper than 11 cm, where her foam ends; and nothing that stands
   more than 22 cm off her lines, for a fender's tassels showed through the water at full strength.
4. **No brighter than foam**, for a glint on a rivet was a white speck.
5. **A run of water is strands of 9 mm from farther off**: at a metre and more 0626 left it a grey band.

## Consequences

- Two reviewers, 16 moments of 16 scenes picked by a script, on six ships, eight of the scenes filmed for this by their
  plates: **31 of 32**, realism 5.3 of 10 for 4.6. They saw the branch's name, notes on earlier rounds and titles of
  commits, and said nothing told them which row was newer. The pick lost was the fender's, mended after the review: no scene
  changed by as much as 0.4% of the picture for it.
- Timed alone, 1920x1080, twice each: with a swimmer's eye the sea's pass is 5.62 ms for 5.46 and the GPU's frame 11.32 for
  11.09; at the tug's bow 3.95 for 3.93 and 7.80 for 7.80.
- From frame to frame its pixels jump 2% less to 1% more, by scene.
- No look changed, and the film's eight sea shots equal an earlier build's to the pixel.
- Left, by both: thrown water is "fur or flame", one tone flat on her plates, with no drops leaving it; a run hangs in
  mid-plate with no source and no end; foam near the eye is a soft skin.
