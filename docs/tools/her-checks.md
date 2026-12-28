# Her checks: water inside, contacts, rooms, wares, bursts

All on the CPU, none in CI: the fleet is not clean on contacts and rooms, so compare counts
before and after a change.

## Her water inside (ADR 0159)

`cargo run --profile play -p last_one_dry --example flood_map -- [SHIP [X Y Z [FROM TO EVERY]]]`
runs the drawn field round an eye at X Y Z, says how far each deck's water lies from the sim's,
and draws it from above into `flood-out/`.

## Her contacts as a player feels them (~1 min for the fleet; ADR 0264, 0296)

On her level and dry, her sinking put off, seats stood on a 1.5 m grid over her floors, her
rooms under the waterline too, and walked 2 s each of 16 ways into whatever holds them; a walk
is a finding when it snags (stopped where a wall owes a slide; under a low deck, by the crawl's
speed), buzzes (walks and gets nowhere), hops off a level floor, ends a tick sunk 10 cm in her,
or is thrown (moved 20 cm in a tick by no speed of its own). Run it before and after changing
how a body meets her (movement, surfaces, railings, props) or her layout, and compare the
counts: the fleet is not clean (`sunk_in` under a deck's edge over a stair or past a rim, for a
tick or two as the body is put out: each says how many ticks on end, ADR 0374),
so CI does not run it. It ends on "contacts: CLEAN" or "contacts: N findings" (exit 1).

```sh
cargo run --profile play -p bots --example contacts                 # the fleet; contacts-out/report.md, each finding with its --trace line
cargo run --profile play -p bots --example contacts -- titanic --room saloon --fine   # one ship, some rooms; --fine as when a seat falls fast (ADR 0110), --reference without our rules
cargo run --profile play -p bots --example contacts -- titanic --trace 26.2188 0.0 -2.9375 0   # one walk tick by tick: what it presses on, what stands near its end
```

## Her rooms checked for sense (~2 s for the fleet; ADR 0148)

Each room as the game draws it, held to named rules: a way in that leads out, a door or a
curtain hung in a cabin, bathroom, lavatory or dormitory, doorways left passable, pieces apart
and their fronts clear, each piece in a room of its use, WCs not side by side, a seat at every
desk and table, what the room's name promises (a lavatory's WC, a cabin's berth, a printer's
press), and nothing shut away behind walls (ADR 0412). A doorway a railing crosses is not
passable. Run it after changing her
data, the furnisher or a family that dresses rooms. It ends on "rooms: CLEAN" or "rooms: N
findings in M rooms" (exit 1); the fleet is not clean yet, so CI does not run it, but a test
holds each ship's findings by rule to the counts written in `game/drawing/tests/room_check.rs`
(`STILL_WRONG`, ADR 0236): a room put right lowers its count there, one made worse fails.

```sh
cargo run --profile play -p drawing --example rooms                  # the fleet; rooms-out/report.md and findings.json
cargo run --profile play -p drawing --example rooms -- titanic --rule no_door,missing --room lavatory --limit 50
cargo run --profile play -p drawing --example rooms -- titanic --show --room "#1793"   # what a room holds, as the rules read it (--rules lists them)
```

After a change to the Titanic's walls, doorways, stairs or rooms, lay again what stands in them, in this
order, and once more until `data/ships/titanic.json` no longer changes (twice, mostly): a bonus or a
ware that moves in one pass moves another room's bunk in the next, and tests hold her data to
what each tool lays.

```sh
cargo run --profile play -p drawing --example furnish
cargo run --profile play -p drawing --example loosen -- titanic --write
cargo run --profile play -p drawing --example wares -- titanic --write
cargo run --profile play -p drawing --example bursts -- titanic --write
```

## Her wares (ADR 0280)

The barrels, sacks, luggage and deck chairs about her decks are loose props of her data, laid
by `cargo run --profile play -p drawing --example wares -- --write`. Run it after changing her
layout or `deck_life`: a test holds her data to what it lays.

## Her stowed goods (ADR 0486)

The crates, sacks and coal along her holds' walls are solids of her data (`stows`), laid by
`cargo run --profile play -p drawing --example stows -- --write` (`--show` lists them). Run it
after changing `hold_dressing`, her rooms, her doors or what stands in a hold: a test holds her
data to what is drawn.

## Her bursts (ADR 0311)

Where her rooms can burst under pressure is laid in her data by a tool, never by hand: run it
after changing her layout, her openings or her rooms (a test holds her data to what it lays),
then count what bursts over many sinkings, for each ship changed (its seconds are the match's).

```sh
cargo run --profile play -p drawing --example bursts -- trawler --write          # without --write it only lists them
cargo run --profile play -p bots --example pressures -- --ship trawler --seeds 1..24
cargo run --profile play -p bots --example pressures -- --ship trawler --cells on   # the most head each cell sees, out and in: what a side must hold
cargo run --profile play -p bots --example strains -- --ships freighter,tug --seeds 1..24   # the bots before a burst as it strains, and those thrown (ADR 0337)
```

A ship that bursts otherwise sinks in another time: measure her median by `bots` example
`sink_variety` (`--seeds 1..400`) and set `sinks_typically` in `data/sinking/`.
