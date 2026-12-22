# 0027 — Her body leaves to the kit what the kit draws

Status: accepted (2026-12-06); revised by 0141

Summary: Her body leaves to the kit what the kit draws

## Context

Her body (`ShipDrawing::body` through `Bodywork`) draws her blockers as boxes, and can leave
some out: her stairs (`stairs`), her boats, her vents, and the boxes given as `furnished`.
Unity read which off the kit (`DrawingWork.Says`, `Furnished`): what the models draw, the body
leaves out.

The client passed `stairs = true`, `boats = false`, `vents = false` and only her furniture's
boxes, while the kit dressed all of those families too. So everything was drawn twice:

- Her flights' side rails (`stair_fittings::is_side_rail`), the stepped boxes the sim holds a
  body on a stair with (on the steamer 0.1 m thick, 0.7–0.9 m long, their tops about 1.2 m
  over the stair, down to the deck under it at its foot), stood as solid boxes. Most stand on
  no deck, so they were painted as walls, the house's white: tall
  white slabs down both sides of every open stair, and a ziggurat of white steps over her decks
  seen from outboard (the steamer's well deck, her boat deck's flights down to the main deck).
- Her block-out stairs (treads and sheet stringers) stood through the models' stairs.
- Her boats, vents, gear, open decks' fittings and machinery stood inside their own boxes.

The stringers were never the slabs: the model's is 0.25 m deep, plumb.

## Decision

- `drawing::kit_says::KitSays` ports `Says` and `Furnished`: read off a kit, it gives the
  body's `stairs`, `boats`, `vents` and the boxes furnished (furniture with the cabins' upper
  berths and the baths' pools, gear, open decks' fittings, machinery and lower spaces' boxes).
- The client draws her body (`body::build`) and her sinking's pieces (`sinking::bodies`) by
  `body::says()`, `KitSays` of a kit with every part. Her body is worked out before the kit is
  read and off the window thread, so it does not wait for it; a client test holds the game's
  kit to saying the same.
- Where her body draws her stairs itself (no kit), each side rail is drawn as the rail it
  stands for (`stair_fittings::SideRail`): a handrail along the stair's pitch at the blocker's
  height over it, a mid rail and a stanchion from the stringer, in her railings' paint.

## Consequences

- Drawing only: the blockers stay blockers in the sim, and nothing she collides with changes.
- Her stairs are the kit's: treads, a 0.25 m stringer, stanchions and two rails each side.
- The looks baseline changes wherever a stair, a boat, a vent or deck gear is in a shot.
- A family taken out of the kit must be taken out of `body::says` too, or her body leaves a hole
  where it stood; the client test fails first.
