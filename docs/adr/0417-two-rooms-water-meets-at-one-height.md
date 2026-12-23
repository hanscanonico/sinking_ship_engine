# 0417 — Two rooms' water meets at one height

Status: accepted (2026-12-23)

Summary: Through an open passage the drawn water of two rooms shares its corners: every awake deck's face is read first (`FloodMesher::read`), and a corner at a room's edge is the mean of the columns on both sides (`beyond`), its foam, depth and flow with it; a wave crossing had opened a dark slit between two rooms, each meshed alone; where a sill stands over both waters they stay apart

Changes: extends 0159 (how its face is meshed), 0416 (the slit it left)

## Context

Water passes between two decks by their links, but each deck's face was laid by itself, its last
corners the mean of its own columns only. With a wave crossing the line between two lengths of the
Titanic's F deck corridor, one edge stood over the other and the gap showed the dark room behind.

## Decision

- **Read, then lay.** `read` works out every awake deck's face, flow and foam once a frame; `add`, called
  once for each look of water, lays from that and reads nothing again.
- **A corner at the edge takes in the columns past an open link**, on both sides alike, so both rooms
  lay it at the same height with the same lean. Both decks' edges already lie on the wall they share.
- **Only where the water is one**: a passage shut, dry on one side or with its sill over both waters
  leaves the edges as they were.

## Consequences

- Filmed from 23.4 m in the corridor the slit is gone: the wave shows its green face there. The other
  films change by 1 % of their pixels at most, the tug's not at all. No blind review: it mends a gap.
- A corner at a door's jamb may see three columns from one side and two from the other, and differ a
  little; none was seen.
- Its cost was not timed.
