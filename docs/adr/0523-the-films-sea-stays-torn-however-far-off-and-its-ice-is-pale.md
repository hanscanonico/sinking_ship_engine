# 0523 — The film's sea stays torn however far off, and its ice is pale

Status: accepted (2026-12-25); revised by 0555

Summary: intro film's sea and ice, sixth round: a simulated sea's froth is torn in the picture's own measure past a few millimetres a pixel (`TATTERS_*` in `clear.wgsl`), its lumps as fine as a water's `froths_least`; what lies in a filmed night sea is lost within half a metre (`FILMED_VEIL`), and a look in its mirror goes on past what is near the lens and round an arm (`past_a_head` in `ocean.wgsl`); a film's key glints as wide as its screen (`pbr.wgsl`); the iceberg is lit from the lens's side by a wide cold key over a low blue fill, her stern from astern, with next to no mist beside her

Changes: revises 0508 (how ice and her dark hull are lit), revises 0505 (the froth of a sea seen from afar), extends 0420 (the sea's mirror)

## Context

Reviewers who were told nothing counted four or five icebergs in the film: black rock with white drips, grey limestone,
slate, foil, navy glass. It is one model. It was lit from behind with next to no fill (0508), so each shot showed
another part of its rim and nothing of its body. The sea her stern falls into was silk with popcorn thrown over it:
seen low, half a metre of it lies in a pixel, and the pattern its foam is cut by averages to an even grey. Round a head
or a hand close to the lens the sea's mirror had a pale square or a blue gap, for its looks ended there.

## Decision

- **Foam is torn at the size of the picture, not of the sea.** Past 1.5 mm a pixel, and whole by 6, its noise is laid
  so many pixels a tear, between two octaves as the distance grows; dark water lies between, as wide as before, and
  each scrap leans to the light. The lumps thrown over it had a floor of 3.5 cm: `froths_least` tells a water its own
  (1.0 to 1.4 cm for the two seas she breaks and goes down in).
- **A look goes on.** One that ends on something well nearer than itself steps on past it; one behind an arm that
  fills its way up goes round by the nearer side. In a film only: a match's sea has seldom a head before it.
- **One does not see into a sea by night.** A wave's own foam showed teal through the wave before it, and a boat's side
  grey through the sea it lay on. In a film nine tenths of what is under the water are lost in half a metre of it.
- **A wide light glints wide.** The key is told as a screen many degrees across and glinted as a point, so her plates
  shone like foil. Its glint is spread by its own width.
- **The ice is the palest thing in its night**, in every shot: a wide cold key on the face it turns to the lens, a low
  blue fill, and only then a rim. Her stern, her lamps out, is lit from astern and a little to the lens's side, so that
  she has her red underbody and her bronze screws and is no black cut-out.
- **Mist beside a dark hull is told low** (0.1 or so): its cards are round, and there they are puffs hung on her.

## Consequences

- What is `filmed` is told to a shader by `air.eye.w`: none of it is drawn in a match.
- The key's width is added to how rough a thing is, so on wet or painted steel a wide key wants more light than a
  narrow one for the same glint.
