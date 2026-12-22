# 0328 — Her models are made here, again

Status: accepted (2026-12-22)

Summary: Her models are made here, again: a reworked one's script is carried over from the Unity repo into `tools/models/NAME.py` and its `.blend` into `art/models`, which `export_assets.py` takes over the Unity repo's; part, pivot and box as they were; the kit runs a timber's grain along it and turns an open surface by its maker (`faced`), and a stretched part keeps its modelled layout (`fittings::stretched`); `tools/model_sheet.py` pictures a file's parts, `tools/model_faces.py` finds one seen through; a shape of 2,500 triangles or more has its own mesh, so its levels, which now cross a mesh's seams at a cost, six at most; all 27 files, the icebergs among them

Changes: extends 0076, amends 0051

## Context

Of her 27 model files 23 were still the Unity port's, exported from its `.blend` files, which this
repo reads and never changes. They were made lean for that engine: doors of flat boxes, rivets of a
few faces, wheels of eight sides. Here a mesh gets its coarser levels by itself (ADR 0051), so a
model near the eye may hold what it should. The owner asked for all of them to be made better.

A look at each beside the game also found two faults that no model could mend:

- A part drawn out to its place was laid out anew by the way each face looks, so the grain of a
  door's casing or a stair's tread ran across the timber, and its relief was lit from the wrong side.
- Blender was left to guess which side of an open surface is its outside. For a dish or a sunk panel
  it guesses wrong, and the game does not draw a face's back.

## Decision

- **A model reworked is made here.** Its script is carried over into `tools/models/NAME.py`, made
  again there over `tools/models/kit.py`, and writes `art/models/NAME/NAME.blend`;
  `tools/export_assets.py` takes that file over the Unity repo's of the same name. The Unity repo's
  is no longer read for it, and nothing is written there. Nothing is generated.
- **What a model stands for stays as it was**: its part's name, its pivot, its box and its finishes'
  meaning, for bodies meet her data's boxes, not the models. `game/drawing/tests/model_sizes.rs`
  holds the sizes the game states; nothing else in her data or the sim is changed.
- **The kit knows what it makes.** A timber's grain runs along it, each from its own place in the
  picture; a normal is weighed by its faces' areas, so an eased edge is round and a flat stays flat;
  an open surface is turned by its maker (`faced`), not by a guess.
- **A stretched part keeps its layout** (`fittings::stretched`): the modelled one, scaled to metres
  along each of its ways, its relief lit as an unstretched part's.
- `tools/model_sheet.py` pictures a file's parts in their own materials, named and measured;
  `tools/model_faces.py` casts rays at them and fails on a part seen through.
- **A shape with 2,500 triangles or more has a mesh of its own** (`LEVELS_FROM`), however few of it
  there are: what is baked into her chunks has no coarser levels. What swings keeps to the old rule,
  so her leaves still share. An evenly scaled part shares its shape as a stretched one does; only one
  with a picture is still baked, its paint laid whole at any size.
- **A mesh's levels cross its seams, at a cost** (`lod.rs`, revising ADR 0051). The camera's chain
  could not thin a corner where the paint, the wear's picture or a hard edge parts, and every small
  face of these models has such a seam: a rope coil had no level at all, the lifeboat's canvas one,
  33 cm astray. The simplifier now may cross them, a normal turned counting as distance
  (`NORMAL_COST`), and a mesh has up to six levels, not four, its coarsest a thirty-second of it.
  Each level is made of the last, not of the whole mesh, their errors combined as quadric means:
  from the whole mesh each time the Titanic's took 12.7 s to make, now 2.4.

## Consequences

- All 27 files are made here now: 22 kits and the icebergs carried over, and the four that were made
  here already (ADR 0076, 0123, 0162, 0173): furnishings, deck_life, saloon and bonuses. Only the
  people and the textures are still exported from the Unity repo.
- The icebergs were the Godot game's rounded forms. Each is now blocks split along planes, fused and
  worn, so it has a silhouette of its own; its spur's blade stands where it did, and it is still
  carved finer at load (ADR 0031), whose tests hold it.
- Parts near the eye hold three to ten times the faces they did; those set down in thousands (a
  door's casing, a stair's tread and rail) stay under a hundred or so.
- The Titanic's placements hold some 73 million triangles at their finest, from 20 million; what is
  drawn of them is their levels. At 1920x1080 on the owner's GPU, the same build with the old models
  and with these (medians of two runs each, ms): boat deck 10.3 and 11.7, from outside 9.3 and 9.4,
  galley 16.2 and 16.1, reading room 16.2 and 16.9, a stateroom 16.9 and 15.8. With the levels as
  they were the galley took 22 and the boat deck 16, with frames of 60.
- `NORMAL_COST` is by eye: at 0.03 polished copper and china went patchy at 7 m; at 0.25 one pixel in
  a thousand of the galley differs from the whole meshes by more than 24 of 255; at 0.5 it draws 40%
  more for no difference seen.
- Her levels take two to three times as long to make as the old models' did, a second or so of the
  Titanic's loading.
