# 0264 — A body's contacts are held to what a player feels

Status: accepted (2026-12-19)

Summary: A body's contacts are held to what a player feels: a probe (`bots` example `contacts`) walks seats from a grid over her floors into whatever holds them and counts the walks that snag, buzz, hop or end sunk in her; furniture that gives way strikes by its own speed, not a walker's (a bench pushed onto a wall threw its pusher back); a railing holds a body of any piece of its deck (`rail_near`; a round post at its end was tried and shut the trawler's side decks); a cornered body that made no headway rests (`corner_rest`); both rules off for the reference's goldens

Changes: builds on 0110, 0255

## Context

Nothing measured how a body meets her. The soak holds bots to ending their matches (ADR 0020),
the goldens hold the rules to the reference's numbers; neither says what a player feels with a
stick held against a wall: sliding along it, stopping dead, shaking, or thrown back.

So a probe was written (`game/bots/examples/contacts.rs`). On a ship level and dry it stands a
seat at every point of a 1.5 m grid over her rooms and open decks, lets it settle, and walks it
2 s each of 16 ways, 32 seats to a match, set far enough apart never to meet. Each walk's last
half second is judged against what holds the seat there (her blockers, props and railings,
asked as a body 3 cm wider, and a tick's walk ahead):

| Kind | What a player feels | Measured as |
|---|---|---|
| `snag` | stopped where a wall owes a slide | under 35% of the pace the walls leave it, where they leave 30% or more of its wish; a corner or a slot narrower than a body owes nothing |
| `buzz` | shaking on the spot | over 2 cm walked, under half of it kept |
| `hop` | bounced off a level floor | airborne twice or more |
| `sunk_in` | drawn inside her for a tick | over 1 cm into her at a tick's end |

Run on main it found three things wrong in the sim, and one left for later.

- **A bench struck whoever pushed it onto a wall.** Her benches are boxed as a light seat board
  before a heavy back (ADR 0255). Pushed until her side held them, the board, pinned between
  the walker and the back, came off the back at a few centimetres a second; `Hazards::collide`
  judged a blow by the closing speed, which counted the body's own walk: over
  `crate_impact_speed`, so the walker was stopped three ticks, thrown back at 6 m/s and
  staggered, by furniture it was pushing. About 500 of the Titanic's 157,648 walks.
- **A railing held only who stood on its own piece of deck.** A railing is a half-plane within
  its span, asked of the platform a body stands on. From another piece of the same deck a body
  walked in until its middle crossed the line, then was thrown back a radius, every few ticks
  (the after grand staircase's A deck: 0.39 m back and forth).
- **A body in a corner shook.** Pressed into a jamb's end beside a partition, onto a chair
  against a wall, between a railing and a blocker, it was moved by each in turn: 1 to 4 cm a
  tick, for as long as the stick was held. Under fine steps (ADR 0110: any seat falling fast
  puts every seat on them) 2,589 of the Titanic's walks ended so.

## Decision

- **The probe is kept**: `cargo run --release -p bots --example contacts -- [SHIP...]`, about
  40 s for the fleet, `contacts-out/report.md` with each finding's `--trace` line (the walk
  tick by tick: place, speed, what it presses on, the props it moves, and what stands within
  1.2 m of where it ended). `--fine` steps every seat finely; `--reference` plays without the
  two rules below. It ends on "contacts: CLEAN" or "contacts: N findings" (exit 1). The fleet
  is not clean (`sunk_in`, below), so CI does not run it: its counts are compared before and
  after a change to how a body meets her.
- **What gives way strikes by its own speed.** For a kind that gives way (ADR 0255) a blow is
  judged by the prop's speed toward the body, not the closing speed: a body walking into
  furniture is held by it; a table sliding into a body still strikes it.
- **A railing holds a body of any piece of its deck** (`BrawlRules.rail_near`). A walking body
  meets every standing railing at its height, within its span, from the side it is on,
  whichever platform owns it (`rail_contacts::others`). The bots' reckoning and their ways
  through read the same.
- **A cornered body rests** (`BrawlRules.corner_rest`, 0.03 m). At a tick's end a grounded body
  that moved less than that, made no headway along the speed it began the tick with, and was
  held with no way along what held it (every slide along one is into another, or it met one
  square on: `Movement::cornered`) is put back where the tick began, its speed in her plane
  dropped.
- Both rules are ours: off in `reference_rules()`, so the reference's goldens are untouched.

## Consequences

Walks with a finding, the reference's contacts (`--reference`, the bench fix in both) against
ours, on some 197,000 walks:

| | snag | buzz | hop | sunk_in |
|---|---:|---:|---:|---:|
| reference | 4 | 830 | 2 | 5,932 |
| ours | 4 | 120 | 2 | 5,925 |
| reference, `--fine` | 7 | 2,725 | 2 | 459 |
| ours, `--fine` | 6 | 129 | 2 | 459 |

The corner rest alone leaves 197 buzzes (208 fine); the railings take the rest.

- The bots' matches move: every soak digest and the bots' own goldens are retaken. Over 960
  matches (ADR 0228), against the same build with the two rules off: 67 bots stuck for 62,
  734,819 shoves landed for 726,771, 91,076 bonuses taken for 90,589, 7,289 seats out for
  7,293. A bot in a wheelhouse's corner that used to be shaken free now and then rests there.
- The Titanic's walk graph loses one of 5,227 portals, across a railing of another platform.
- **Not taken: a post at a railing's end.** A railing ends on nothing: past its end a body
  walks with half of itself through its line, and one that then turns into its span is met a
  radius deep and stopped dead. A round post there (tried: the buzzes fell to 73) closes ways
  her layouts count on: the trawler's side decks, half a metre wide beside her stairwells'
  railings, were shut, and bots stuck over 960 matches went from 62 to 127. The ends stay open
  until her narrow ways are widened in her data.
- The data's hash is retaken (a rule added): a replay recorded before this plays only from a
  build of its commit.
- Left, and what `sunk_in` counts: a body walking off a deck's edge, a roof or a stair's side
  turns airborne a hair past it and is put out of the ledge it left, up to a radius in one
  tick (most of the Titanic's are on the raised roofs over her lounge and smoking room). Under
  fine steps it is put out within the tick, so never drawn inside. Also left: a body climbing
  a stair along its edge under the handrail of the flight's own balustrade steps 4 cm in and
  out (the crawl-under test reads the deck below the stair as its floor); and a body grazing a
  wall's end nearly square on takes half a second to round it.
