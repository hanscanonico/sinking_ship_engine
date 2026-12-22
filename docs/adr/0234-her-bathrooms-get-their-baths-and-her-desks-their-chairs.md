# 0234 — Her bathrooms get their baths and her desks their chairs

Status: accepted (2026-12-19); revised by 0241

Summary: Her bathrooms get their baths and her desks their chairs: a bath is cut short to fit (down to a 1.2 m hip bath, 0.5 m before it), a room's own bonus spot moves out of a piece's way to the nearest open floor reached from a doorway (written back into her data), a thick full-height solid's face is a wall to stand a piece against, and a `chair` (the saloons' `dining_chair` stood fast) stands before each writing desk that has room; the Titanic refurnished, 937 → 1,128 boxes, 155 bonus spots moved; bathrooms with no bath 81 → 8, `desk_without_chair` 48 → 14, her findings 403 → 288

Changes: revises 0134 (a room's own bonus moves; a solid's face is a wall; a bath cut short)

## Context

The room check (ADR 0148) still found 403 things wrong in the Titanic's rooms. Two of them a
player sees in the first room they walk into: 81 of her bathrooms held a basin and no bath,
and none of her 48 writing desks had a seat at it. Tracing why a bath found no place in a
bathroom it plainly fits gave four causes, none of them the room's size:

1. A whole bath is 1.7 m; most of her private bathrooms are 1.5 to 1.6 m along their longest
   free wall.
2. A bath across from the doorway closed the doorway's own lane, which ADR 0151 already lets a
   lone WC keep to 0.5 m.
3. The room's bonus spot lies at its middle, and no piece may stand within a body of one (ADR
   0134): in a room 1.6 m wide that leaves no wall a bath can stand against.
4. A wall was only a box up to 0.3 m thick. A room walled by her trunks, casings and other
   thick solids had no wall to stand a piece against.

## Decision

1. **A bath is cut short to fit**, as a berth is (ADR 0149): where no whole bath finds a place
   the furnisher tries shorter ones down to a hip bath of 1.2 m (`SHORT_BATH`), with 0.5 m
   clear before it and its doorway held reachable at its threshold. It keeps the longest bath
   that still leaves the basin a place, else the longest alone.
2. **A room's own bonus spot moves out of a piece's way.** A piece may stand where the room's
   bonus was, if the spot has somewhere else in the room to go: the nearest open floor a body
   from every piece, reached from a doorway (`Fitter::settled`). The furnisher writes the
   moved spots back into her data (`spotted_text`). A neighbouring room's bonus and every
   spawn stay where they are, and no piece stands within a body of them.
3. **A thick solid's face is a wall**: the face of a full-height box lying on the room's side
   line takes pieces as a thin wall does (`solid_faces`).
4. **A desk has a chair**: a new kind, `chair` (0.45 m square, the saloons' `dining_chair`
   stood fast), stands before each writing desk and faces it. A desk goes first where a chair
   also fits, clear of doors, leaves, stairs, spots and the first 0.5 m before another piece;
   else where it went before, without one.
5. A piece's front is held clear over the same 0.5 m strip the checker reads (`Spot::checked`),
   and a furnished box's written top never rounds above furniture height (`top_written`).

## Consequences

- The Titanic's furnished boxes go from 937 to 1,128: baths 66 → 139, berths 61 → 96, WCs
  156 → 176, counters 54 → 65, chairs 0 → 27; writing desks 48 → 41, 14 of them
  still with no room for a chair. 155 of her 1,603 bonus spots moved within their rooms.
- Room findings on the Titanic 403 → 288: `missing` 128 → 47 (bathrooms with no bath 81 → 8),
  `desk_without_chair` 48 → 14. `no_door` (157), `table_without_seats` (56),
  `doorway_blocked` (8) and `faces_a_wall` (6) are as they were.
- A chair is a solid box like every furnished piece: a body walks round it.
- The furnisher still writes the same data twice running (`her_data_is_what_the_furnisher_writes`).
- 64 bots' matches on her (seeds 1 to 64, 8 seats) before and after: no hard finding either
  way, 25 and 26 distinct bots stuck (none at a new piece or a moved spot), shoves landed
  136 and 135 a minute. Bonuses taken fall from 11.4 to 9.6 a minute with as many knocked
  loose fewer (10.6 to 8.9): fewer tussles over one bonus, not fewer bonuses reached.
- The looks: her data moves one digit of the HUD's height in `titanic-outside-sinking` and
  `titanic-night`. Three more shots (`titanic-near-seat`, `titanic-crowd`, `steamer-late`) had
  gone stale on main, the same on main's data with this build; all five are accepted here.
  `freighter-flooding` was accepted with them by mistake: it was not stale, its wet edge
  comes out differently while the machine is busy (the shots were taken beside a soak). ADR
  0235's change puts its baseline back.
- `drawn/titanic.txt` is rewritten for the new pieces; the reference's goldens read their own
  fleet (ADR 0117) and do not move.
