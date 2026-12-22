# 0192 — A mirror is drawn through its glass, and shows the room lit

Status: accepted (2026-12-18); revises 0189

Summary: A mirror is drawn through its glass, and shows the room lit: each pane a window in the picture, nothing drawn or shaded between them, and what is under 8 pixels across left out; in a space where a mirror hangs its lamps behind the eye rank as those ahead; glass seen in a mirror shows that mirror's last picture, not a blank; a slider's knob is turned brass

## Context

ADR 0189 gave her flat mirrors a picture of the room, and left three things said in its own
consequences or seen since:

- **Its cost.** Facing a mirror wall of the à la carte restaurant the frame rate fell by a third.
  The picture was cut to the box round all of a wall's glass, and a wall's mirrors hang metres
  apart: most of the box was panelling, and the room was drawn behind it all the same.
- **The far wall stood dark in the glass.** A lamp more than 4 m behind the eye counts up to
  three times as far when her lamps are ranked (ADR 0073), since the eye does not see it. An eye
  facing a mirror does: the restaurant's far wall, lit when looked at, was navy in its reflection,
  four of the room's eight electroliers out.
- **A mirror seen in a mirror was a blank panel**, white or grey: glass with no picture of its own
  (it hangs behind the eye) fell back to the room's flat light, with no screen echo in a picture.

The settings' sliders had a flat gold disc for a knob, the plainest thing on a screen of ruled
brass.

## Decision

1. **A picture is drawn through its panes.** Each glass on the plane is a window in the picture
   (`mirror::Behind::sides`, `rects`; at most `WINDOWS` = 8, else the whole picture): an item
   is drawn only if it shows through one (`cull::Frustum::through`), and the picture's depth
   starts shut, the nearest, but for the windows (`MirrorGpu::open`), so no pixel is shaded
   between them.
2. **What is under 8 of the screen's pixels across in the picture is left out of it**
   (`mirror::LEAST_SHOWN`, `lod::Choosing::least_pixels`): the far tables' glasses and forks, not
   their cloths or chairs. A wire is always drawn.
3. **In a space where a mirror hangs, its lamps behind the eye rank as those ahead**
   (`ShipLamps::mirrored`, from `client::mirrors::Mirrors::hang_about`): eased in over 1.5 s as the
   eye comes in, as a room seen is. Lamps of other rooms behind the eye count as they did.
4. **Glass with no picture of its own, seen in a mirror, shows that mirror's last picture** where
   its mirrored ray stands 5 m on (`mirror.wgsl`, `MIRROR_TAP`; 2.5 m if that is outside what was
   drawn): the room, roughly, not a blank. The uniform says which slot's picture a pass draws
   (`MirrorGpu::drawing`).
5. **A slider's knob is turned brass** (`SliderStyle::knob_turned`): a dark edge and its shadow,
   the light on its upper half, a dimple.

## Consequences

- Measured on the à la carte restaurant, turn about on a machine other sessions were using (three
  rounds each of the same script, within two frames a second of each other): facing a mirror wall
  2 m off, 93 frames a second where the pictures of ADR 0189 gave 75 and no mirrors 137; looking
  down the room, 59 where they gave 56 and no mirrors 68. A mirror still costs a third of the
  frame rate where it shows her heaviest room to an eye looking at a wall.
- The picture's triangles are those of the room it shows (1.9 million there before, 1.5 after):
  her tables are many small pieces with no coarser level. A cut to the casters of its sun shadow
  was tried and spared 2 % of them: left out.
- A second bounce is still not drawn: glass in a mirror shows a tap of one picture, right in its
  colours and wrong in its lines.
- A room with a mirror spends its lamp budget all round the eye, not ahead of it: in the
  restaurant all eight of its lamps are lit from any spot in it.
- The steamer's deck crates, said to be bare in an earlier survey, were shot close up: planked,
  battened and banded. Nothing was changed there.
