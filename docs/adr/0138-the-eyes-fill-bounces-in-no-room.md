# 0138 — The eye's fill bounces in no room, and lights what is near it evenly

Status: accepted (2026-12-13)

Summary: The eye's fill bounces in no room, and lights what is near it evenly: `LocalLight::bounces` says whether a light adds its flux to the bounce of the room it stands in; the eye's fill does not, so the box the eye crosses into no longer takes its whole bounce for a frame (her rooms blinked as the eye moved); its source radius 0.5 → 1.5 m (`eye_fill::RADIUS`), so a jamb passing the eye in her dark no longer flares

Changes: revises 0045 (what bounces in a room) and 0052 (the fill lights no room's lining)

## Context

The owner's replay of a Titanic match (2026-12-13, 17:47) blinked as they walked: a room's
light jumped for a frame and came back, again and again, nearly always as the room named on the
HUD changed. At 00:35.4, in her servery on D deck under her red emergency lamps, the whole room
turned white and brighter for one frame while the stairwell beside it kept every pixel.

Turning off the screen's bounce, its reflections, TAA, contact shadows, local exposure and the
fog's volume left the flash; turning off her local lights, or the day in her rooms (ADR 0045),
took it away. The lamps near the eye, their shadows and the rooms handed to the renderer were
the same before, during and after the flash.

The eye's fill (ADR 0052: a faint light at the eye where her power has failed or is on her
emergency lamps) is a `LAYER_INSIDE` point light, so `rooms::work_out` added its flux to the
bounce of the room box it stands in, like a lamp's. It stands at the eye: the box it lights is
the eye's, and when the eye crosses into the next box, even inside one room split in two, the
whole bounce leaves one box for the other. At 00:35.4 a seat pushed back out of a wall put the
eye 15 cm into the servery's box for one frame.

Where her power is out the fill is nearly all the light there is, and its direct light blinked
too. Its globe was a bulb's, 0.5 m, so what passed the eye fell off as the inverse square from
half a metre out: a jamb 0.4 m off took nine times the light of a doorway 1.2 m off. Walking her
dark D deck passage at 03:25, the wall at the frame's right went 67, 135, 99 in three frames as a
door frame slid by; without the fill, the passage is 3 to 16.

## Decision

1. **`LocalLight::bounces`**: whether a light adds its flux to the bounce of the room it stands
   in. Every light does but one carried with the eye.
2. **The eye's fill does not bounce** (`her_lights::HerLights::eye_fill`). It still lights what
   lies within its 6.5 m directly, as ADR 0052 meant: a point light at the eye, the near reading
   and the far staying dark.
3. **The fill lights the 1.5 m round the eye evenly** (`eye_fill::RADIUS`, its source radius,
   was 0.5): what passes nearer than that takes no more light than what stands 1.5 m off, so a
   jamb or a wall brushed by no longer flares; past it, it falls off as before.

## Consequences

- On the replay's recorded frames (a block of the frame jumping away and back within one
  frame), the servery's flash at 00:35.4, 42.6% of the frame, is gone, and no frame of that
  second is marked. Counts over the whole match were not kept: a recorded frame snapped its
  exposure then, so a recorded run blinked where play does not (ADR 0143).
- A room without power is a little darker than it was off its walls' bounce, and what stands
  within 1.5 m of the eye is lit as at 1.5 m: the passage's near walls peak at 91 and 89, not
  171 and 161, the door frame's 67, 135, 99 is 46, 73, 65, the far walls as they were. None of
  the looks' 16 shots stands in a room without power.
- `a_rooms_lamps_light_its_lining_and_none_other` (Shoal) and
  `the_eyes_fill_lights_round_the_eye_and_no_room_besides` (the game) hold it.
