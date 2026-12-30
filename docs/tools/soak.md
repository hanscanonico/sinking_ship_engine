# The soak

The soak (CPU, no window): bots-only matches played to their end, every tick checked
(positions finite, seats on their floors, knockouts consistent, matches ending, no panic;
stuck bots, eyes in her solids and bodies thrown, moved 20 cm in a tick by no speed of their
own (ADR 0278), reported softly). Run it after changing the sim or the bots; a finding's repro
line replays with `--ships S --seeds N --seats K`, and `--trace FROM..TO --trace-seats a,b`
follows it tick by tick (each seat's goal and next leg, her cargo, the bonuses aboard). ADR
0020.

A seat is thrown by what a tick moves it beyond its own way, the way its speed gives: that
way cut short by a wall, or turned along one, is not thrown however fast the seat went (a
shoved seat stopped by a wall; ADR 0324).
It is measured across the floor the seat stands by, on her side too, and a climb is allowed its
stride at a walk (ADR 0366: counts from before it are not comparable).

A seat is lifted by a tick that moves it up or down by over a step (0.35 m) beyond its speed, a
climb and what a stair gives it left out (ADR 0375): counted by its sort under "Seats lifted" in
`report.md`. All are swimmers set on what they swim over, about one a match; what is drawn
eases after them, so the count is of what the sim does, not of what is seen.

A seat is shaken that presses one way and is turned back along it six times in two seconds, by
5 cm or more each time (ADR 0409): on its feet or swimming, in its own frame, so floating up while
she lies on her side is none. Count distinct seats, and by body: on its feet it is mostly a crowd
shouldering, and on the ferry a seat that slides back down a steep wet deck.

A thrown finding says what to sort a whole run by, in `soak-out/report.json`: how far beyond
its speed, its body before and after (`Swimming to Swimming`), the nearest seat (under 1.2 m:
a crush, not her), how fast it goes and went, the water over its feet after and before (`but out of it` where it is not
in the water) with where it was, what a swimmer swims over there after, before and where it
was going (a fall between the last two: a wall it swam over came to hold it), then its place.
A match plays otherwise after any change to the sim, so sort the findings of two runs rather
than follow one seat across them.

The report keeps a match's first twelve findings of a kind, so count the thrown by each
match's `thrown` in `report.json` (every one, by its sort: `alone` or `by a seat`, then
`swimming`, `on its feet`, `off its feet`, `into or out of a swim`), summed in `report.md`
under "Seats thrown, every one by its sort"; the kept findings say where and why.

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

A match starts beside others only while the machine has memory to give it and leave ten times as
much, 5 GB at most (ADR 0346): a soak of the Titanic, 0.3 to 0.9 GB a match, plays fewer at once
beside the sessions' games. What it finds does not depend on how many play at once.

`--tier hard` soaks another tier than the match's own, normal; its digests are held to nothing.
A bot `hung` by its hands 6 s over a dry floor is a soft finding, as `stuck` is, which counts only
bots on their feet. `stuck` is under 0.5 m in 20 s; `paces`, under 1.5 m in 40 s, is the one that goes
to and fro between two decisions, and looks busy (ADR 0601): read both, and which share of the time
it asked to walk (over 85% is a fault, under it often a fight on a full perch). In the water it is `treads` (4 s of strokes that get nowhere) and `bobs` (into
it four times in 20 s with nobody shoving, off a deck a body can stand on; the detail tells the ticks
it stood, the metres it walked and the depth, each time); ADR 0598.
Read `panic` too: a tier's data changed under a running soak panics its matches.
Soak hard too after a change to the bots: a think of 2 ticks sticks where one of 4 does not, so
a thousand hard matches are needed to see one (ADR 0598, 0601).

To see why a bot is held, `--trace FROM..TO --trace-seats N` ends on a map of the floor round it, 0.1 m
a square: `@` the bot, `.` a body stands, `:` only a leaner one, `r` a railing holds it, `#` none.

## Rivals: is a change to the bots any better?

`rivals` puts two profiles in one match (CPU, no window), half her seats each, and plays every
seed again with the sides swapped (ADR 0356). It says each side's share of wins with its error,
places, knockouts credited, shoves thrown and landed, who was sent into the sea, how often a
stick turned back on itself (dithering) and the seconds spent in a stand-off. 150 matches tell
60% from 50%; anything nearer needs more. Read `places ahead` first, with its own error: every seat
is in it, where a win is one seat's, so it tells the same change in fewer matches (ADR 0600). A value
picked out of several is confirmed on seeds none of them was tried on. Two sides alike come out at 50.0% ±0.0: seen where a
knob was meant to differ, the knob does nothing.

```sh
cargo run --profile play -p bots --example rivals -- --seeds 1..15 --set back_read=0   # hard, one knob changed, against hard
cargo run --profile play -p bots --example rivals -- --mine hard --theirs hard@DIR     # against the tiers of another data folder (its fields must be ours)
cargo run --profile play -p bots --example rivals -- --lone 1 --mine normal            # one normal seat among hard bots
```

## Below: who fetches the bonuses lying below from the start?

`below` plays the first two minutes of bots-only matches (CPU, no window) and says, for each ship, how
many of the bonuses below from the start (ADR 0610) are fetched, when the first tenth, half and nine
tenths of them are, how many the water takes, how many bots went below and how many of those were out
by then; last, which tempers fetched them and of which kinds. `--bare 1` plays the same matches with
none below: read what changed, as some bots go below and die there anyway. `--rooms 1` counts them by
spot (none from a spot in thirty: the bots cannot get there, or think so). `--spots 1` plays nothing
and says how far each marked spot is on foot from her spawns and how long its floor stays dry: run it
after marking one. Some 40 s for 40 seeds of the six smaller ships.

```sh
cargo run --profile play -p bots --example below -- --seeds 1..40 [--tier hard] [--rooms 1]
cargo run --profile play -p bots --example below -- --ships titanic --seats 16 --seeds 1..6
cargo run --profile play -p bots --example below -- --ships tug --spots 1
```

## Tempers: do the bots of a match play differently?

`tempers` plays bots-only matches (CPU, no window) and says, for the seats of each temper (ADR
0596): wins, places, knockouts, shoves, bonuses taken and knocked loose, metres walked, how many
others stand within 4 m and how often none is within 8 m, the share of its time each intent has;
then how full the fullest place is, minute by minute, and who fell in unshoved most, with the ship
and seed to trace. Then how they go out: by the cold, drowned or with her, by a shove or of
themselves, and where; what a bot was doing as it fell in or was sent in; and how far the nearest way
out was as each swim began, with the share of those swims that were its last. Fifty matches take
half a minute; a temper sits in four of five, so its wins are ±6% there. `--plain 1` plays the same
matches with every temper left out.

```sh
cargo run --profile play -p bots --example tempers -- --ships barque,ferry,steamer,trawler,tug --seeds 1..10
cargo run --profile play -p bots --example tempers -- --tier hard --seeds 1..10
```
