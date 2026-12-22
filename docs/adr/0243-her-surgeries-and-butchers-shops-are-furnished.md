# 0243 — Her surgeries and butcher's shops are furnished

Status: accepted (2026-12-19)

Summary: Her surgeries and butcher's shops are furnished, with no new model: a surgery gets a berth for a couch, the surgeon's desk and chair, a basin and a linen press (`Plan::Surgery`), a butcher's shop a pantry's counters, and the room check lets a berth and a basin stand in a surgery (the Titanic: 15 boxes more, one bonus spot moved 0.12 m)

## Context

The Titanic's surgeries and butcher's shops were service rooms no plan of the furnisher's named:
two shelves on tiled walls and a bare floor. Seen in game, as her barber's shops were (ADR 0241).

## Decision

No new model: the pieces her other rooms already use.

- `Plan::Surgery`, for a room named a surgery: a berth for a couch, the surgeon's desk and its
  chair, a wash basin and one linen press, each where it fits.
- A butcher's shop is planned as a pantry is: up to three counters along its walls.
- The room check lets a berth and a basin stand in a surgery (they belonged in sleeping rooms,
  hospitals and washrooms only).

## Consequences

- The Titanic is refurnished: 1,148 to 1,163 boxes. Her surgery on C deck holds all five pieces;
  her third-class surgery, 2 m wide, a couch, a basin and a press; her forecastle's, two
  slivers under a metre deep, one basin. Her two butcher's shops hold three counters each. One
  bonus spot moves 0.12 m within the third-class surgery, off its couch (ADR 0234).
- Her room findings stay at 222 (229 across the fleet).
- Her data changes, so `drawn/titanic.txt` is rewritten; the reference's goldens read their own
  fleet and do not move. The other ships have no such room.
