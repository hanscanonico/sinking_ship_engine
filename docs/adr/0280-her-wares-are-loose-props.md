# 0280 — Her wares are loose props, and what she backs holds a body

Status: accepted (2026-12-20)

Summary: Her wares are loose props, and what she backs holds a body: barrels, sacks, fish boxes, luggage, deck chairs, mop and creels laid into her data as props by `drawing`'s `wares` example and drawn where the match has them; a body's width of deck left before each and half of one past its ends (fewer laid); furniture or a ware her wall, stair's side or railing backs holds a body as she does (`backed_reach`), not given way to and put back each tick; the probe 615 findings against 621 (buzzes 70 to 53), 145 bots stuck in 1,920 matches against 149, the trawler's 33 against 17

Changes: revises 0162 (drawn only), 0255 (furniture pushed onto a wall)

## Context

ADR 0162 laid her trade about her decks: barrels, sacks, fish boxes, luggage, deck chairs,
by her houses' walls and by her rails. They were drawn only, and it said so: "A body can
walk through a barrel. One that should stop it belongs in her data, as a blocker or a prop."
A player walked through every one of them, on the decks where most of a match is played.

Making them props showed two things the furniture of ADR 0255 already had, unseen:

- A prop that gives way, pushed onto a wall, is put back by the wall each tick and the body
  let in after it: the body shivers 2 cm a tick for as long as it walks. The probe (ADR
  0264) counts it as a buzz. With the wares solid and nothing else changed its buzzes went
  from 70 to 142.
- The bots take a loose box for floor. A ware that narrows a way to under a body's width,
  or stands in the corner a way turns, holds them: laid nearly as ADR 0162 laid them
  (0.9 m of deck before each), 184 to 203 distinct bots stuck in 1,920 matches against 149.

## Decision

- **A ware is a loose prop of her data** (`deck_life::WARES`: barrel, fish boxes, luggage,
  folded chairs, steamer chair, mop and bucket, coal sacks, creels), its kind its part's
  name (`data/props/NAME.json`: solid, a lid, gives way, floats, harmless), a box that
  never turns, a barrel round; its weight by its kind (6 to 100 kg), its grip and friction
  her furniture's. `cargo run --release -p drawing --example wares -- --write` lays them
  into `data/ships/NAME.json` after her own props, in place of those it held; a test holds
  her data to what is laid. Her loose furniture's props still come last.
- **It is drawn where the match has it**: `deck_life::dress` gives each ware her data
  holds as a loose piece of its prop (`Fittings::add_loose`), so the client moves it as it
  moves her furniture (`LooseFurniture`). The heap of net, the hanks, fenders, staffs, mast
  and searchlight stay drawn only: a body walks over a net.
- **A body's width is left** (`PASSAGE` 0.9 m before a ware, from 0.6; `BESIDE` 0.45 m of
  bare deck past either end; no other ware or prop within either): no ware narrows a way
  under a body, none stands in a corner a body turns. Fewer are laid for it: the barque 17
  (25 were drawn), the ferry 21 (38), the freighter 50 (56), the steamer 4 (7), the Titanic
  176 (217), the trawler 8 and her net (22), the tug 7 (13).
- **What she backs holds a body as she does** (`BrawlRules::backed_reach`, 0.02 m, off for
  the reference's goldens): furniture or a ware a body pushes, that her blocker, her
  stair's side or her railing would meet within that reach square on to the push (within
  45°), does not give way; the body is held by it as by her wall, so the rest of ADR 0264
  applies to it too. Any other way it gives as before. Asked of her shapes as the push is
  made, from nothing kept: a replay sought to a keyframe plays the same.

## Consequences

- The probe, 195,872 walks over the fleet: 615 findings (11 snags, 53 buzzes, 412 sunk in,
  139 thrown) against 621 before (11, 70, 406, 134). The Titanic's buzzes went from 66 to 48:
  her furniture is held by the same rule.
- The bots over 1,920 matches (barque, ferry, steamer, trawler, tug; seeds 1 to 384): 145
  distinct bots stuck against 149, eyes in her solids 133 against 153, shoves landed up
  0.9%, bonuses taken up 1.7%, seats out the same, bodies thrown up 1.5% (first 960). Not
  even: the trawler's stick 33 times against 17, the other four 112 against 132.
- On the GPU, the tug: a seat walked along her forecastle rail pushes the barrel there to
  the stair's head, and it is drawn there.
- The soak's digests, the bots' own goldens, the data's numbers and hashes move; nine looks
  are retaken (wares no longer laid, seats elsewhere).
- Known limits. A ware pushed onto a stair or to its head lies there: the deck's edge
  holds a prop where it lets a body on the stair under (a body jumps onto it; a bot does
  not). The bots still take a ware for floor. A ware backed by another prop, not by her,
  gives and is put back as before. Three tests on the steamer leave her props out: two are
  about her bridge's edge, and a box rests flush or pinned where a stepped one shivers
  (ADR 0255), so "at rest changes nothing" is said of round props only.
- Not seen by the owner: by the probe, the soak, tests and one staged push.
