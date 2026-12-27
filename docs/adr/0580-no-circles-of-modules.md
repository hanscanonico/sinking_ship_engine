# 0580 — No modules that need each other in a circle

Status: accepted (2026-12-27)

Summary: a crate's modules never need each other in a circle, held by `tools/module_circles.py` in lint; what two of them share stands in a module below both; the sim alone keeps the circles its C# has, and may have no more

## Context

The compiler lets the modules of one crate name each other as they like. In `game/drawing` 111 of them stood in circles, 91 in one: to
read where a mast stands was to read the ship's faces, her fittings, her furniture and her flood. In the client 41 did, in the renderer
25, and a few each in `net`, `sound`, `shoal_asset` and `shoal_ui`. Hardly any of it was meant. A constant, a size or a small question
("is this box a wall?") stood where it was first needed, and the next to need it reached for it there.

## Decision

- A module needs only what stands below it. What two need of each other goes to the one that owns the idea, or to a module of its own
  under both: `her_walls`, `on_top`, `sorting`, `rig_line`, `furniture_boxes` in `drawing`; `seen`, `wish`, `match_order`, `bones`,
  `clothes`, `photometry` in the client; `screen_pass`, `compute`, `air` in the renderer; `baked` and `memory` in the asset and UI crates.
- Where a move would not do, the need itself was turned round:
  - whether a part casts a shadow or is a wire is asked of the families (`ship_fittings::casts`, `is_wire`), no longer kept on every
    placement, which had the placements know every family;
  - a shot of the film brings how its match is made and stepped (`match_order::Staged`): the match loop no longer knows of the film;
  - `Play`'s own methods for the film, a playtest and a bug report stand under `play`; the film, the developer's part and the report no
    longer know of `Play`.
- The files of a folder are held to the same: in the client's `intro` ten stood in a circle, and a pair or two in `people`, `menus` and
  `sinking`. Where a thing of the film is told (at sea, on her, in a boat) is `intro/spaces`, how it wavers `intro/motion`; what is known
  of a seat's body from frame to frame is `people/kept`. A folder and its own files may need each other.
- `tools/module_circles.py`, in `tools/lint.py` as `circles`, fails on a circle, and says which links would open it. Tests may name what they like.
- The sim is translated file for file from C# whose classes name each other (`docs/porting.md`). Of its 56 modules still in circles, 52
  stand in them in the C# as well; the other four (`her_side`, `lift_cars`, `room_burst`, `ship_lift`) are ours and need what is in the
  largest. The circles that only our own code closed are open. The check holds the sim to 56, and that number only goes down. Within its folders 6 files of `ai` and 13 of `sinking`
  stand in circles, which the C# has too; one link there, the stepper holding its `FloodWatch`, stands in for a C# subclass.

## Consequences

- A module can be read, and tested, with what is below it alone.
- A new small question about her has a place to stand; put where it is first needed, the check fails as soon as another needs it back.
- Some fields and functions that were a module's own are now `pub(crate)`, the film's most of all: `play` reads the film's state, which
  before reached into `Play`'s.
- `Fittings::digest` no longer holds whether a part casts a shadow: the part's name, which it holds, decides it.
