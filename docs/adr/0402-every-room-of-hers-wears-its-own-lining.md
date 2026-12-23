# 0402 — Every room of hers wears its own lining

Status: accepted (2026-12-23); revised by 0404 (where the clock hangs)

Summary: Every room of hers wears its own lining: fifteen sets of panels, linoleum, carpet and plaster drawn here after photographs of the Olympic's rooms (`tools/make_linings.py`), chosen by a room's name and class; a wall's panels are set out whole from corner to corner on its floor (`set_out.rs`), faces are cut where one lining ends (`room_seams.rs`), a face too narrow for a panel takes its plain wood, what hangs keeps to the panels, and a wall's side that another wall holds is not drawn (`wall_ends.rs`)

Changes: revises 0069 (the scanned panelling is gone), 0158 (its tints), 0173 (her Axminster lies in her passages, no longer in every room), 0261 (a barber's shop is panelled, not tiled) and 0263 (the cafés' chequers are drawn, not scanned)

## Context

The owner asked for a Titanic that looks like the real one. Inside, one scanned panelling in two tints stood for
every public room of two classes, one carpet lay in all of them, and every deckhead was steel plate. The pictures
ran on through her by her own metres: a corner cut a panel in two, no rail met the next wall's, and beside every
partition stood a strip of the next room's lining, 825 m² of them.

## Decision

- **Drawn, not scanned.** No scan has these patterns. A relief is a height in metres, its normals and hollows
  worked out from that; a floor is drawn in its colours; the wood's figure is the packed oak's. No photograph is
  in them.
- **By name and class.** Her halls are oak on white linoleum ruled in black, the smoking room mahogany inlaid
  with pearl, the lounge oak over green, the reading room, reception and saloon white under plaster in relief,
  the second class oak on a red linoleum of crosses, the third matchboard. A passage is lined as the best class
  whose cabins it opens onto.
- **Whole bays.** A wall takes the whole number of 0.8 m bays nearest its length and stretches them to fit. A
  floor's or a deckhead's pattern starts from its room's middle.
- **Cut at the room.** A seam lies along each side of a room past which the lining changes or starts afresh.
  23 m² of strips are left, under her sloping decks.
- **A narrow face is plain.** Under 0.45 m it shows its wood or its plaster, no slice of a panel.
- **Pilasters and lamps stand on a stile, mirrors and pictures on a panel.** The first class's halls have oak
  pilasters, and the carved clock hangs on A deck's landings alone, as she had it.
- **A wall's side that another wall holds is not drawn.** Half her walls' ends lay in another's face and fought it
  for the plane, unseen while both wore one picture. Her indoor triangles fell from 816,000 to 594,000 for it,
  seams and all.

## Consequences

- A new lining is a set in `make_linings.py`, a `ShipPaint` and a line of `room_lining.rs`. The sets add 19 MB,
  131 MB on the GPU.
- The rest of the fleet's saloons and mess rooms wear the new panels too, by the same rules.
- `room_seams.rs` (tests) holds the strips to 30 m² and a panel to its corner; `room_lining.rs` names what
  her rooms wear.
- Found on the way: the after staircase's rails on A deck were drawn as her bulwark since 0385, and the capping of
  a wall under a deck showed through its planks.
- Her windows, lamps, furniture and staircase are still one for all classes: the next changes.
