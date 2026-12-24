# 0468 — Her torn ends hang ragged in a match

Status: accepted (2026-12-24)

Summary: where she parts, each piece's cut end is torn in its drawing (`torn_end::Cut`): boards broken off her decks, plate bent out of her sides and walls, stubs of her beams, grown from every edge of her built body that lies on the cut, in its paint, wherever she parts; her railings and bulwarks are cut there and go each with its piece; drawing only, and left out of the film, which has its own

Changes: extends 0399 (the film's torn ends), revises 0238 (a railing span over the tear went whole with one piece)

## Context

She parts in 126 of 200 Titanic matches (`sink_variety`, which now says where: 124 at
`boiler_rooms_1_2`, 2 at `aft_joint`), and her halves ended in straight cuts, a model sawn
through. The film hides the same cuts behind two models of torn plate and planks, 95,000
triangles and 6.6 MB each, made for one break at one pose.

## Decision

- The film's way of tearing, not its models: `Cut::tear` looks through a piece's built body for the
  edges that end at the cut, or at her decks' tear half a metre short of it, or a long one of a
  screen or a slab up to 1.1 m short, leaves those a face carries on past, joins what lies end to
  end, and hangs leaves, beams or boards from each. It fits any ship at any joint, with no model
  to keep in step with her layout.
- Nothing torn rises over the deck it hangs from: the rules have no deck there. Boards reach
  under 1 m, so none looks a way across.
- Boards broken off a room's floor are lit as the room is: by daylight they glared at a seat in it.
  A room's torn plate and beams are bare steel by daylight, or from the sea her lower decks were
  one black hole.
- A railing or bulwark span near a cut is cut where the rules end it (`MeshBuilder::cut_off`), each
  part torn and moved with its own piece. It went whole with the piece its middle was on.
- A still (`--shot`) now draws her railings broken as the window does; it drew them all standing.

## Consequences

- An end of the Titanic is made in about 20 ms on the thread that builds her pieces, none of it on
  the window's: some 52,000 triangles, a third of them in her rooms, over the 366,000 and 377,000
  of her two pieces' bodies, with levels of detail as the rest has. Its share of a frame's time is
  not measured: other sessions held the GPU.
- Her fittings by the cut (chairs, lamps, panelling) are still whole or gone, not torn.
