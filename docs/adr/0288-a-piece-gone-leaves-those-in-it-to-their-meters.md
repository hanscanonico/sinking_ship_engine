# 0288 — A piece gone leaves those in it to their meters while another floats

Status: accepted (2026-12-20)

Summary: A piece gone leaves those in it to their meters while another piece of her floats: nobody is out with a piece that goes before all of her (`outlast_a_piece`, off for the reference's goldens); under the sea in it a seat on its feet chills as a swimmer does; once all of her is gone those in her are out with her as before

## Context

When she parts, each piece goes on its own: a piece is gone once nothing of it stands above
the sea. Whoever was still inside a piece on the tick it went was out with her (Godot's rule,
`MatchVerdict::gone_with`), whatever they had left.

The owner went out so on the Titanic (replay `2026-12-20_14-03-55_titanic_35229987`). They had
swum into a B deck corridor at the end she was going down by, in air trapped 11 m under the
sea. Her hull hinged for 15 s, parted at 03:52.9, and the piece forward of the cut was already
all under the sea: it went on the tick it parted, and they were out with cold 7.87 of 8 and
breath 6 of 6. The rest of her floated on for four and a half minutes. The feed said "You went
down with her" of a ship still in sight, with full meters: the owner could not tell why.

## Decision

`BrawlRules::outlast_a_piece` (ours on; off for the reference's goldens):

- A piece gone while another piece of her still floats puts nobody out. Whoever is in it stays
  in it, and only their cold and breath put them out, as anywhere in the water.
- Under the sea in a piece gone, air is no shelter: a seat on its feet there chills as a
  swimmer does (the pocket's rate with its head in trapped air), where on a dry floor it would
  warm.
- Once all of her is gone, those still in any piece of her are out with her, as before. A
  sinking in one piece is the same as before.

## Consequences

- Out of a piece gone, the cause is the cold or drowning: the feed and the results say which.
- The rules' hash moves (`survival.rs`). The quick soak's digests stay: none of its matches has
  a seat in a piece as it goes (before ADR 0284 merged, two steamer matches did and moved).
- 960 matches (five ships, 192 seeds, 8 seats): every match ends, 0 panics, 0 hard findings.
- The owner's replays recorded before this are refused as made on other data.
- Not seen by the owner.
