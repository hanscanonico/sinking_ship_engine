# 0238 — Parted, the eye is aboard its own piece, and the tear takes her furniture

Status: accepted (2026-12-19); revised by 0468 (a railing over the tear)

Summary: Parted, the eye is aboard its own piece, and the tear takes her furniture: her far fittings, lights, mirrors and what swings are given the matrix of the piece the eye is on (`Placed::aboard`), not her whole ship's, which follows one piece alone once she parts (the bow's stairs, doors and furniture went undrawn round an eye on it); a loose prop over the tear between two pieces is lost at once, where no piece stepped it and it hung in the air; `replay_check --dump-at` tells her pieces, each seat's height over the sea and the props near a seat

## Context

The owner played a Titanic match to its end on her bow (seed 797062865, 16 seats, 11:07) and
filed three faults: stairs not drawn "at some points", tables and chairs that could not be
shoved out of her after she broke, and a match that stopped while their seat was not out.

Her replay, checked tick by tick and filmed, showed:

1. **Her rooms' contents went undrawn round the eye.** Indoor fittings further than 60 m from
   the eye are left undrawn (`FarCull`), doors and hanging lamps too, and her room lights, lamp
   shading, the eye's fill and her mirrors all ask where the eye is in her. Each put the eye
   into her space through her whole ship's matrix. Once she parts, that matrix follows one
   piece alone: here the stern, on end at 89°, while the eye walked the bow, level. The eye was
   placed a ship's length from where it stood, so from about 06:15 the bow's stairs, doors,
   furniture and lamps were culled as far off, and the seat climbed from D to C deck through
   air. Her walls and decks, drawn by piece, stayed.
2. **A crate over the tear is stepped by no piece.** Each piece's `Hazards` steps the loose
   props over its own walked stretch, which stops `tear` (0.5 m) short of a cut end. A table
   shoved past the bow's torn end came into the metre between the two stretches, went
   `Airborne` as its floor ended, and hung there with its speed kept and never applied: four
   of them by 05:08. The reference does the same.
3. **The end was the one decided.** The seat won at 10:47, when the last other seat went into
   the sea, and played the epilogue (ADR 0107) dry in an air pocket of the bow, 36 m under the
   sea by its HUD. At 11:07.3 the bow's top went under, her last piece was gone, and the seat
   went down with her. Nothing is changed here.

## Decision

1. **The eye is aboard the piece it is on** (`Placed::aboard`, `SinkingShow::matrix_about`):
   of her standing pieces, the one whose stretch along her lies nearest the eye in that
   piece's own space. `Dressing::frame` gives that matrix, not her whole ship's, to her far
   fittings, her lights (`Now::ship`), her mirrors and what swings aboard (`Rolling::ship`).
   While she is whole it is her whole ship's matrix, bit for bit.
2. **A loose prop over the tear between two pieces is lost** (`Hazards::stirring_into`): the
   first standing piece tells it lost, once, the tick it is found there. It reads the snapshot
   alone, so a match resumed from one (`MatchSim::from_snapshot`) goes on the same.
3. `replay_check --dump-at` says more: her standing pieces and each one's pose and the tick
   it is gone, each seat's height over the sea, and with `--seat` her loose props within 10 m
   of it. These found both faults.

## Consequences

- Filmed at 06:53 to 07:16 of the replay, the bow's stairs, doors, settees and chandeliers
  are drawn again, and her rooms are lit by their own lamps.
- A table shoved off a torn end is gone at the lip, with `PropLost`: it does not fall to the
  sea in view. Falling on would need the piece it left remembered outside the snapshot.
- Fittings on a piece the eye is not on are culled by the eye's place in its own piece's
  space: wrong for them, but they are another piece's rooms, seen at most through a torn end.
- The reference's goldens and the bots' own are untouched; the quick soak's digests are held.
- Not done: whether a seat should ride an air pocket 36 m down, and whether the epilogue
  should end otherwise than with her last piece. Both are the owner's to decide.
