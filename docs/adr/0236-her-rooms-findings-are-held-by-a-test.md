# 0236 — Her rooms' findings are held by a test

Status: accepted (2026-12-19); revised by 0237

Summary: Her rooms' findings are held by a test: the fleet is not clean, so CI cannot hold it to "rooms: CLEAN"; `tests/room_check.rs` holds each ship's findings by rule to the counts written there (`STILL_WRONG`: 287 across the fleet, 280 on the Titanic), any rule not written to none; a room put right lowers its count, one made worse fails

Changes: revises 0148 (held in CI by count)

## Context

The room check (ADR 0148) ends on "rooms: CLEAN" or a count, and the fleet is not clean: 287
findings, 280 of them on the Titanic. So CI does not run it, and nothing but a session
remembering to run `examples/rooms` stands between a change to her data, the furnisher or a
family that dresses rooms and a room made worse. Five changes in a week brought the Titanic
from 993 findings to 280 (ADR 0149 to 0151, 0234, 0235); each could have been undone unseen.

Five of the eleven rules are already kept by the whole fleet (`no_way_in`, `cut_off`,
`pieces_overlap`, `out_of_place`, `closets_side_by_side`), and two ships by every rule.

## Decision

`game/drawing/tests/room_check.rs` holds each ship's findings, rule by rule, to the counts
written there (`STILL_WRONG`), and any ship and rule not written to none. The counts are held
exactly, not as a ceiling: a change that puts a room right lowers its count in the same commit,
so the table says what is left.

## Consequences

- A room made worse, on any ship, fails `cargo test -p drawing` with the ship, the rule and the
  line that lists its rooms.
- The check runs over the fleet in the test (under 2 s optimised).
- The table is the list of what is left: the Titanic's 157 doorways with no leaf, 56 tables
  with no seats, 39 rooms missing what their names promise, 14 desks with no chair, 8 doorways
  blocked, 6 pieces facing a wall; a galley with no range on the barque, ferry, freighter,
  trawler and tug, the barque's cadets' mess with no table, the ferry's crew quarters with no
  door.
