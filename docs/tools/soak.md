# The soak

The soak (CPU, no window): bots-only matches played to their end, every tick checked
(positions finite, seats on their floors, knockouts consistent, matches ending, no panic;
stuck bots, eyes in her solids and bodies thrown, moved 20 cm in a tick by no speed of their
own (ADR 0278), reported softly). Run it after changing the sim or the bots; a finding's repro
line replays with `--ships S --seeds N --seats K`, and `--trace FROM..TO --trace-seats a,b`
follows it tick by tick (each seat's goal and next leg, her cargo, the bonuses aboard). ADR
0020.

A thrown finding says what to sort a whole run by, in `soak-out/report.json`: how far beyond
its speed, its body before and after (`Swimming to Swimming`), the nearest seat (under 1.2 m:
a crush, not her), the water over its feet after and before (`but out of it` where it is not
in the water) with where it was, what a swimmer swims over there after, before and where it
was going (a fall between the last two: a wall it swam over came to hold it), then its place.
A match plays otherwise after any change to the sim, so sort the findings of two runs rather
than follow one seat across them.

A change to the bots is judged over 960 matches (`--ships barque,ferry,steamer,trawler,tug
--seeds 1..192 --seats 8 --no-replay`, ~8 min) by distinct bots stuck and by each match's
`events` in `report.json` (shoves landed, bonuses taken, seats out): fewer matches say little
(ADR 0228). Her shapes are built ahead of each match, as the game builds them (`--cold`: by
their first readers, on their ticks; ADR 0084). Each match is replayed from its log, cold, to
the same digest (`--no-replay` skips it), and the quick set's digests are held to
`game/bots/soak_baseline.txt`: it ends on "soak digests: SAME" or "CHANGED n of m" (exit 1);
`--accept` takes the new ones, for a change to the bots or the sim that should move them, said
so in its commit (ADR 0059).

```sh
cargo run --profile play -p bots --example soak -- --quick      # ~15 s; writes soak-out/report.md, exits 1 on a hard finding or a changed digest
cargo run --profile play -p bots --example soak -- --ships all --seeds 1..10 --seats 8,64   # the full sweep (over an hour; --memory-gb N, default 8)
```
