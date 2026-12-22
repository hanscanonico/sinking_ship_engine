# 0082 — Her decks' floors read once for the bots' floor ways

Status: accepted (2026-12-10)

Summary: Her decks' floors read once for the bots' floor ways: per deck a bitmap of the squares a body plainly stands on (`ai::FloorPlan`), read off her layout and never again, what moves asked at each square; the search's rounding by a cast, its open squares a heap of whole numbers

## Context

A bot that finds no walk to its next point looks for a way round by the floor
(`BotFloorWay::find_on`): an A* over squares of 0.25 m, then of 0.125 m where the first finds
none, settling up to 4,096 and 16,384 squares. It was the bots' largest remaining tick spike:
5 ms of a tick alone on the ferry, 12 ms on the small Titanic, several times that beside other
matches.

Each square is asked once whether a snug body stands there: `Surfaces::under`, then
`any_obstacle` and `any_rail`. Each of those gathers what is near from the spatial index and
tries it shape by shape. Timed inside one of the ferry's largest searches (seed 1, 8 seats:
5,323 squares settled, 5,928 asked), the surface under took 14%, the obstacles and rails 34%,
and the search's own bookkeeping 51%. A good part of the bookkeeping was rounding to a 32-bit
float in software (`SimMath::round_to_single`), which a search does five times per square
weighed and four times per middle.

Nearly every square asked is open deck: one platform under it, nothing of hers within a body's
radius. That is a fact of her layout, which never changes.

Spreading a search over ticks would change the bots' answers, so the search itself stays as it
is: the same squares settled in the same order.

## Decision

1. **A deck's plain squares are read once** (`ai::FloorPlan`). Per platform and per side of
   square, a bitmap over a lattice of the whole ship plane (a square's middle is
   `(n + 0.5) × side`). A square is plain when a body with its feet at its middle, within a
   step of the deck, stands on that deck or on a crate over it, and no deck, stair, blocker,
   railing or door's leaf of hers can hold it there.
2. **A plan is read off her layout alone, and takes the worst of it**:
   - Every square whose middle the platform's area holds, as `under` tells it.
   - Less those within a body's radius of anything of hers whose heights could hold the body
     (another deck's edge, a stair's side, a blocker: a round one by its circle).
   - Less those over anything a body could stand on instead within two steps of the deck's
     height. A blocker's top no higher than the deck stays: `under` gives the deck first.
   - Less those within a radius of the platform's railings and of every doorway's line.
   - All by a margin (`FloorPlan::SLACK`, a micrometre) over what rounding moves the sums by.
3. **A plan is never read again: nothing it reads changes.** What does change only ever holds
   a body less, or is asked at each square:
   - A deck collapsed: asked of `Surfaces::gone` before its plan is. A railing failed, a deck
     or blocker gone beside it: the square was plain with them standing.
   - Her crates: `PropStands::near_into` round the square. None there, as nearly always, and
     neither a lid nor a crate's side is asked further.
   - Her funnels lying down: `FallenFunnels::holds`, at every plain square.
   - Her doors' leaves: within their doorways' lines, which the plan took. A leaf further out
     (shut past 1, as no sinking has one) is seen once per search (`FloorPlans::begin`), and
     then leaves are asked at every square.
4. **A bot keeps its plans** (`ai::FloorPlans`, one per `BotFloorWay`): each read the first
   time a search asks a square of that deck, with the last 8 decks its squares stood on tried
   first. A deck is tiled of several platforms, so a search crosses from one to the next and
   back. Where no plan has the square plain, Surfaces is asked exactly as before, and the
   deck it names joins the 8.
5. **A grid on the lattice needs no rounding** (`FloorPlan::lattice`). A search's grid starts
   at a multiple of its side. While the side is a whole number of 1/1024 m and the grid lies
   within 4,096 m of the origin, every middle as Godot's 32-bit vectors work it is the
   lattice's own to the bit. Any other grid is worked as before and asks no plan.
6. **The search's own work, cheaper**:
   - `apart` rounds by the processor's cast (`f64 as f32`), which is `round_to_single` to the
     bit.
   - The four squares beside a settled square are asked once, and the eight steps read off
     them (`BotFloorWay::WAYS`), instead of each corner step asking its two sides again.
   - The open squares are a heap of whole numbers, a weight's bits over its square's number
     (`Open`), ordered as `walk_graph::OpenSet` orders them.

The answers are the same. A search pops the least (weight, square), which is a total order, so
neither the heap nor the order squares are asked in can move it; asking a square changes
nothing; and a plan says of a square only what Surfaces says.

Held by:

- `tests/floor_plan.rs`: over every square of every deck of every ship in `data/ships`, both
  sides, feet level with the deck and a step over and under, the plans' answer is Surfaces'.
  Again with her wrecked (decks collapsed, railings failed and broken, funnels down, doors
  shut and half shut), with crates stood anywhere, and with leaves out of their doorways.
- `bot_floor_way.rs`'s unit tests: the cast against `round_to_single`, the lattice's middles
  against Godot's, `Open` against `OpenSet`.
- The quick soak's 20 digests and the Titanic's, the small Titanic's and the freighter's
  (seed 1, 8 seats), all unchanged; no golden rewritten.

## Consequences

Measured on a 20-thread machine shared with other builds, the baseline's build and this one's
turn about, a match alone on one thread (`soak --threads 1 --no-replay`).

- Work, over every search of a match (the squares settled are the same):

  | Match (8 seats) | Searches | Settled | Asked of Surfaces, before | Asked, now | Of them of Surfaces |
  |---|---:|---:|---:|---:|---:|
  | ferry, seed 1 | 251 | 50,694 | 65,958 | 64,747 | 9,797 |
  | small Titanic, seed 1 | 486 | 171,189 | 215,036 | 212,222 | 14,538 |

  A square asked of Surfaces is one `under` and up to one `any_obstacle` and one `any_rail`;
  the others are a bit read, the crates' grid and her fallen funnels.
- The searches, each run 15 times over in place and the least kept:

  | Search | Settled | Before | Now |
  |---|---:|---:|---:|
  | ferry seed 1, the 183rd | 5,323 | 2.29 ms | 0.68 ms |
  | ferry seed 1, the 17 of 1,000 squares and more | | 16.8 ms | 5.1 ms |
  | small Titanic seed 1, the 39th (fine, to its cap) | 16,384 | 8.42 ms | 2.32 ms |
  | small Titanic seed 1, the 44 of 1,000 and more | | 75.8 ms | 19.5 ms |

  The first run of each, as a match pays it, is 10–35% over these on either build.
- The ticks they were seen in, the whole tick by the wall clock, least and median of 7 runs:

  | Tick | Before | Now |
  |---|---:|---:|
  | ferry seed 1, tick 720 | 4.8 / 6.0 ms | 1.9 / 2.5 ms |
  | ferry seed 2, tick 1112 | 5.1 / 5.8 ms | 2.2 / 2.8 ms |
  | tug seed 3, tick 2106 | 3.9 / 4.2 ms | 1.8 / 2.0 ms |
  | small Titanic seed 1, tick 360 | 12.5 / 12.7 ms | 4.7 / 4.7 ms |

- A plan is a bit per square: every deck of the Titanic at both sides is 0.5 MB, the small
  Titanic's 0.35 MB, the others under 45 KB. A bot reads only the decks its searches cross.
  Reading one takes under 0.1 ms.
- `Surfaces::under` ends in `or_lid` and `ObstacleContacts::gather` in `moved`: the parts of
  each that ask what moves, which a plain square still asks.
- Not done: squares known to be walled or railed (a plan says only where a body stands, so a
  search along a wall still asks Surfaces of the wall's squares); plans shared between bots
  (they are the same for every bot of a body's size, and cheap enough not to share).
