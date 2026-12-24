# 0385 — The Titanic looks from outside as she sailed

Status: accepted (2026-12-23); revised by 0422, 0434 (her davits, her forestays' feet)

Summary: The Titanic's outside held to *The Shipbuilder*'s plates and the photographs of 1912: her white down to a sheered line over a gilt one (`white_line`), each port and window where her builders drew it (`titanic_lights.json`), bulwarks, screens and rails along her side's curve (`bulwark`, `screens`, `rail_paths`), funnels, masts and rigging raked (`spars`, `titanic_rig`), her own counter, rudder and three screws (`stern_frame`), her name in cut letters (`cut_letters`), her anchors hove up; no stairs down her front, but a ladderway a side from A deck to B in the shade of the promenade

Changes: revises 0025 (her rigging), 0038 (her livery), 0041 (no stern is rounded in plan by rule), 0065 (her looks' fields) and 0162 (where her wares lie)

## Context

She was drawn by the rules every ship here is drawn by, and nobody would take her beside a photograph
for the Titanic: black up to B deck, ports in even rows, open rails where she had steel bulwarks, upright
round funnels, a tug's stern, a name painted large, two long stairs down her front that never were. Her decks'
plans had been traced for the Godot game (`docs/titanic-1912.md` there); her outside had not.

Held to, the drawn before the estimated: Plate III, her elevation (one pixel is 2.6 cm of her); Plates IV to
VIII, her decks, where the solid line is her side at the deck above and the dashed one her side at the deck's
own floor; photographs of April 1912, and of her sister in dock for what is under water; the British inquiry's
report for her ways up; her builders' own notebook for her middle screw.

## Decision

**What is hers alone is fields of her looks** (`ships.json`), each read by a module of its own; a ship without
the field is drawn as she was.

- **Paint.** Her white comes down to the white line, lowest amidships, with 12 cm of gilt under it, cut into her
  shell's plates and not painted by height.
- **Ports and windows** stand where Plate III has them. The openings the sea comes in by are still her data's:
  a traced row takes the place of the row it falls on, and the rest are drawn only.
- **Sides.** A plated deck has a bulwark under a teak cap, pillars from it to the deck over, sweeps where it
  steps up. Where it stands on her shell it leans with it and wears her side's paint. Rails, bulwarks
  and screens follow one curve, though the rules' deck steps in by half metres.
- **Seen through.** Her screens' and bridge's windows are holes, their panes a finish of the kit that is
  seen through (`Clear`): the glass ADR 0028 made room for.
- **Aloft.** Funnels are oval and raked, black for their top 28 hundredths; what is made fast to one goes with
  it when it falls. Shrouds, stays, the aerial and a derrick stowed up the foremast stand as on the plate.
- **Hull.** Her after lines are read again off the plans' two outlines, her counter and stem off the
  profile, with a flat plate across her very end. A ship with a `stern_frame` is drawn as her sections are,
  not faired again: rows are cut where two sections share a knuckle, and a station stands wherever the gilt
  crosses her stem or counter. The rule that rounded a stern in plan on a parabola went: only she had it.
- **Screws.** Three, and all of three blades. The books give the middle one four, as her sister's; her
  builders' notebook, found in 2007, says three. Its size, 17 feet across, is from memory and not from a source.
- **Her front.** Photographed whole, with one ladder to the well a little starboard of her middle. The report has
  ladders between A deck and B each side, so those go down inside, through A deck, and the well has one ladder
  each side of her middle. The two long stairs went.
- **The sim's ship too**, not only her picture: well decks out to her sides, C and D decks ended at their last
  walls, after rooms narrowed to her side, the four stores under her counter gone, the bridge walled and roofed
  with a cab on each wing, A deck's front where the plate has it.

New models are the kit `titanic` (windows, cabs, telegraph, bell, crow's nest, hawse, letters) and two screws in
`propeller`, made here as ADR 0328 has it.

## Consequences

- `titanic_outside.rs` holds her to it: screws clear of her frame, names read the right way round from
  outboard, a window a hole, rails that run on, nothing through her counter.
- Found on the way and put right: five of her bonus spots in walls, four leaks too quick for their rooms, a port
  left out of her far picture as its rows were full.
- Rooms after the stern stores have new numbers. Her walk graph, drawn snapshot, soak digests and looks are written again.
- Any ship may take these fields. None other has a plate to be read from, so none does.
- Not reached: A deck's house has windows smaller than hers, with no handrail; the raised roofs, the dome and the
  davits are the fleet's; draft marks are painted, not cut.
