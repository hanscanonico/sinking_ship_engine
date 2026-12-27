# 0564 — Her windows show her decks, and her rooms' light keeps to its room

Status: accepted (2026-12-27), revised by 0576

Summary: a window's pane seen from its room shows her decks, rigging and people past it: the open air drawn again from the eye through the panes, one more picture of the mirrors' (`Mirror::through`); nothing hangs where a door's leaf lies or swings, nor a curtain across a doorway (`door_leaf::Leaf`); no line of sun under a thin deck (`SUN_UNDER_DECK`); a room ends under a floor over most of it, its open well a box of its own, and takes in a recess past its end (`room_daylight`); the sky's light loses its blue on her lining (`BOUNCE_HUE`) and her rooms' haze is their own light's; a short stair is lit as the room it stands in

Changes: revises 0034 (what a pane shows, its waves and how it keeps the day), 0045 (a room's box, its light's hue), 0189 (its pictures are windows' too)

## Context

A round of play-testing found seven faults in her rooms: windows showing a bare sea beside an open door showing her deck;
a curtain across a doorway; doors through bunks and pans; a dotted line of light along dark end walls; a long strip of
sun in the freighter's pilothouse; navy shadows in rooms lit by warm lamps; a glowing ladder in the trawler's passages.

## Decision

- **A pane shows what lies past it.** Panes stay quads on a wall not cut (ADR 0034). The game gives the renderer the
  panes of the eye's room beside its mirrors, a plane at a time (`mirrors.rs`; ports along a curving hull within 0.2 m
  and 11° are one plane). For panes the picture is drawn by the eye itself, not its image. It starts 0.5 m past the glass, so
  the wall, the pane's own outer face and a door hooked open against it are not in it, and ends 150 m out. `window.wgsl`
  reads it 8 m along the ray, bent by the old glass, as the eye stands now, so a picture some frames old stays in place.
  With no picture, or from under the sea, it shows the sky and sea as before.
- **It shares the mirrors' four planes and one picture a frame.** What is inside her throws no shadow in it.
- **The old glass bends less** (`PANE_WAVE` 0.006 to 0.002): tuned on a plain sea, it bent rails like hot air. Over
  its knee it keeps 0.4 of the day's stops, not 0.3, or light and shade past it were one.
- **A mirror's sky was upside down.** With the near plane laid on a glass, the depth the sky took its direction from lies
  behind the eye. It is turned about when it does, for mirrors too.
- **A door's leaf** is one value: where it lies open and all it passes over from its doorway. What hangs on a wall keeps
  off both, moving along before it is left out. 32 of the Titanic's small cabins have no place for a berth clear of
  the swing: there it hangs clear of the leaf as it lies. Curtains keep to their window's own stretch of wall.
- **No sun under a thin deck.** Past 22 m the shadows' biases and filter reach further than the 0.1 m a deck is drawn
  thick. A face inside her looks for the sun two texels lower down its own plane.
- **A room ends under a floor laid over most of it.** The steamer's stokehold reached past the galleries over it, with no
  way in for light, so the trace of sky it was left turned navy once the film takes off her lamps' warmth (ADR 0175).
  A well open through that floor is a box of its own. A recess past a room's end (the ferry's bow) is lit as the room.
- **A room's light is its own colour.** The sky's light off her lining loses its blue. The haze in a room is in the
  room's light, not the sky's.
- **A stair's room** is asked under its head where a metre over its middle is out in the open.

The strip in the pilothouse is the sun: near the horizon off her port bow, with her bow up 21° to 34°, it shines up through
the open port doorway onto the deckhead. Rays traced from the door's frame fall on the strip's edges in both poses.
Nothing was changed for it.

## Measured

A window's picture, on High (RTX 5070 Laptop), in runs not held alone on the GPU, so the times are rough:

| | batches seen | batches of shadow | GPU |
|---|---|---|---|
| Steamer's saloon, two panes and a door ahead | 102 | 113 (270 with her insides) | 0.73 ms of a 9.0 ms frame (8.25 without) |
| Titanic's wheelhouse, six panes | 422 | 355 (1,000 with her insides) | about 1.1 ms, reckoned: 1.7 ms with her insides |

Timed again on 2026-12-27 with the GPU to itself (High, `--alone`, `SHOAL_PROFILE=gpu`, 1600 by 900), the panes' picture put on and off
every 240 frames of one run, medians of the GPU's time outside the main pass (which is the same with it and without):
0.2 ms in the saloon, 0.4 and 0.65 ms in two views of the wheelhouse, of frames of 9 to 11 ms. The table's times were too high.

It is drawn only with a pane of the eye's own room in sight. It adds nothing to a ship's own batches, which the Titanic
has 1,991 of 2,000 of: 1,988 before, and three more curtains' and berths' sizes. Curtains cut to whatever room a wall
left made 2,009, a mesh a width, so they have two widths: clear of the window's frame, or just over it.

## Left

- On Low, with reflections off, no picture is drawn: panes show the sky and sea.
- Only the eye's own room's panes have pictures: one seen through a doorway, in the next room, shows the sea.
- Rain, spray and other see-through things are not in the picture, as in a mirror's.
- A person within 0.5 m of the pane, outside, is cut.
- Her halls' leaded, stained and milk glass is as before.
