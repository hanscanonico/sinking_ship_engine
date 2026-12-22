# 0248 — A room's plain cells are furnished beside her own pieces, a pantry by its size

Status: accepted (2026-12-19)

Summary: A room's plain cells are furnished though another cell holds her own boxes (it was the whole room or nothing: the Titanic's first-class pantry, 320 m², stood bare beside her two hot presses), and a pantry takes a counter to each 12 m², three to twelve (the Titanic: 29 boxes more)

Changes: revises 0134 (cell by cell), 0198 (a pantry by its size)

## Context

The furnisher took a room whole or not at all: where any cell of it held a box of her own, it
left every cell bare (ADR 0134). The Titanic's first-class pantry is twelve cells and 320 m²;
two cells hold her own hot presses, so the other ten, 170 m² of tiled floor, held nothing.
Found by listing each room that draws nothing but its doors and frames. And a pantry took
three counters whatever its size.

## Decision

- **Cell by cell.** A cell holding her own boxes, or a crawl space, is left as it is; the
  room's other cells are furnished to its plan. The pieces are still fitted clear of every
  box, her own in the next cell included.
- **A pantry by its size.** A counter to each 12 m² of the floor it furnishes, three at least
  and twelve at most (it was three).

## Consequences

- The Titanic is refurnished: 1,206 to 1,235 boxes. Her first-class pantry takes twelve
  counters round her presses; her second-class pantry and her workshop three more each, her
  lounge pantry two; her third-class general room two mess tables, her third-class smoking room
  one, her third-class open space five benches, and one first-class stateroom a berth. No
  bonus spot moves.
- Her room findings stay at 222 (229 across the fleet).
- Her data changes, so `drawn/titanic.txt` is rewritten; the reference's goldens read their own
  fleet and do not move. The other ships are not furnished by name (ADR 0134).
