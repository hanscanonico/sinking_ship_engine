# 0311 — Rooms burst under pressure

Status: accepted (2026-12-21)

Summary: Rooms burst under pressure: a side stove in by the sea or a flooded tank, a deck torn up by squeezed air, one a room; it strains first (spurting seams, groans, a chip), then throws who and what stands before it; never the cause of a sinking; laid by the `bursts` example, counted by `pressures`

Changes: adds to 0146

## Context

The owner asked for a pressure that acts on how water flows: "basically some room can explode and
water goes inside of it". Until now water reached a room only through what was already open or
what gave way as a door, a pane, a hatch or a bulkhead's panel does. Her sides, once past the
strike, held whatever the sea did, and air squeezed in a room only leaked. A dry room deep under
the sea was the safest place aboard till a door let go.

## Decision

1. **Pressure** is what a room's water and squeezed air push with against what stands outside it,
   in metres of sea. With `pressure` on (`data/physics/sea.json`), trapped air presses on
   everything shut, wet or not. Before, only water did.
2. A **burst** is an opening of its own kind (15) laid in her data, shut till the pressure on it
   passes its `collapse_head`, then open for good, one way only:
   - *in*: a side is stove in from the sea or from a flooded tank, and the water comes in;
   - *out*: squeezed air tears the deck over it, and the water under it follows the air up.
3. **One burst a room.** The first relieves the room, so its others hold.
4. A room **strains** before it bursts: from 75% of its head (`strain_share`), at least 3 s and at
   most 12 s of match (`burst_warning`, `LONGEST_STRAIN`). Its seams weep at 90% of the head.
   Players are told by the seams' spurts, the plates' groans, a caption, and a chip, "PRESSURE —
   STAND CLEAR", shown only where the burst would throw them.
5. The burst throws every body and loose prop before it in the space it opens into, harder the
   nearer and the deeper (`burst_reach`, `burst_speed`, `burst_full_head`, `burst_stagger`). A
   wall between stops it, and a brace facing it keeps its feet.
6. **A burst never sinks a ship that would float without it.** A side's head is what stands on it
   once the sea is a metre over her main deck there: by then she is going. A burst hurries a
   sinking and changes which rooms fill. It does not decide one.
7. The bursts are laid by a tool, never by hand (`cargo run --profile play -p drawing --example
   bursts -- [SHIP...] --write`): on the sides and decks of rooms people walk, clear of openings,
   doors, stairs and furniture, a twelfth of her length apart. Run again it writes the same.
   `cargo run --profile play -p bots --example pressures -- --ship NAME --seeds 1..24` counts
   them over many sinkings.

## Consequences

- Bursts a match, over 24 seeds of each (8 of the Titanic): trawler 2.9, tug 1.3, steamer 2.2,
  barque 1.8, ferry 1.3, freighter 2.7, Titanic 8.4. Most come 60 to 90% through her sinking.
- She goes down faster. The median sinking without pressure (100 seeds; 64 of the Titanic) and
  with it (400; 200): trawler 545 to 463 s, tug 679 to 563, steamer 1421 to 1292, barque 550 to
  504, ferry 3467 to 2654, freighter 514 to 442, Titanic 2109 to 2034. `sinks_typically` is set to
  the second.
- Every match of every ship plays otherwise, so our goldens, the survival hash and the soak's
  digests are retaken. With main's data under this code the quick soak's 20 digests are the same:
  what is not laid changes nothing, and the reference's goldens hold.
- A door between rooms can now go by air alone, with no water at it: splinters, no spray.
- A burst relieved must not count as an opening still being widened: its gap once turned infinite
  within a step and the bake never ended. The bake's tests hold it.
- Not done: bots neither read the strain nor leave the room.
