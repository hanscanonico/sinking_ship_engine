# 0237 — A mess table brings its own benches

Status: accepted (2026-12-19); amended the same day (item 3)

Summary: A mess table brings its own benches: the `mess_table` model carries a bench down each side, so the room check no longer asks it for seats (56 false findings in the Titanic's third-class saloon) and the furnisher lays it alone, not between two more benches (her crew messes: 22 tables for 15 with 30 benches); amended: a loose table is a dining room's table

Changes: revises 0134 (a mess laid as tables), 0148 (the seat rule)

## Context

The `mess_table` model carries a plank bench down each side, under its top and inside its box.
Two things did not know it:

- The room check (ADR 0148) asked every mess table for a seat beside it, and found none at the
  56 tables of the Titanic's third-class dining saloon: a fifth of all it found on her, each one
  a table drawn with its two benches.
- The furnisher (ADR 0134) laid a mess as a bench, a table and a bench, three boxes. So each of
  her crew messes' tables stood with four benches, the outer two shutting off the inner two.

Both showed in one still of each room. A first answer, loose chairs set at the third-class
tables, was written and thrown away on seeing them stand beside benches.

## Decision

1. **The room check does not ask a mess table for seats.** A plain table and a card table are
   still asked.
2. **The furnisher lays a mess table alone**, 0.9 m deep as her third-class tables are, against
   its wall, an aisle from the next.
3. **A loose table is a dining room's table** (amended): the check read only her boxes and her
   fittings, so it found her first-class and second-class dining saloons, laid with 82 loose
   tables between them (ADR 0173), to have none. A loose prop standing in a room now counts as
   the part of its kind.

## Consequences

- The Titanic's findings go from 280 to 224, the fleet's from 287 to 231; `STILL_WRONG` (ADR
  0236) loses its line for tables. With item 3 they are 222 and 229.
- Her crew messes hold 22 tables where they held 15 with 30 benches: 1,161 furnished boxes
  become 1,138. The three benches left are her third-class entrances'.
- Her data changes, so a replay recorded on her older data no longer plays on this one.
