# 0242 — Cargo is stowed under a low deckhead

Status: accepted (2026-12-19)

## Context

Her working spaces are stowed along their walls (`HoldDressing`, ADR 0046): a hold's cargo in
slots 1.5 m long, each asked clear to 1.85 m, the height of three crates, with 0.1 m left under
the deckhead. The fills already keep under a lower one: a stack of crates counts the levels the
headroom allows, a tarpaulin is cut to it, sacks and coils lie low.

The Titanic's orlop is 1.94 m from floor to deckhead, 0.01 m short of what a slot was asked
clear to, so every slot of her holds there was refused: her first- and second-class baggage
rooms and her cargo and motor car holds stood empty, bare boards and frames. Seen in game.

## Decision

A row of slots says the least height its fill still stows (`Slots::least`). Under a deckhead too
low for the slot's full height, the slot is asked clear only as high as the deckhead allows
(headroom less the 0.1 m, less 0.01 m so the sum is surely under it), down to that least. Cargo,
the bosun's stores and the mail stow down to 0.9 m, a tarpaulin's least; every other stowage
keeps its one height.

## Consequences

- The Titanic's holds on her orlop are stowed: 613 to 858 pieces of `HoldDressing`, crates two
  high where three do not fit. No other ship has a hold so low; they are drawn as before.
- The pieces are drawn only (ADR 0046): the sim, the bots and her data do not change.
- A test holds that her baggage rooms are stowed and that no crate there reaches its deckhead
  (`a_hold_under_a_low_deckhead_is_stowed_as_high_as_it_allows`).
