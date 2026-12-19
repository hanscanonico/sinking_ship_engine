# 0237 — A mess table brings its own benches

Status: accepted (2026-12-19)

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

## Consequences

- The Titanic's findings go from 280 to 224, the fleet's from 287 to 231; `STILL_WRONG` (ADR
  0236) loses its line for tables.
- Her crew messes hold 22 tables where they held 15 with 30 benches: 1,161 furnished boxes
  become 1,138. The three benches left are her third-class entrances'.
- Her data changes, so a replay recorded on her older data no longer plays on this one.
