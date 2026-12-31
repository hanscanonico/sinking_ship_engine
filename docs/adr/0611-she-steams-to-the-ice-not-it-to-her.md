# 0611 — She steams to the ice, not it to her

Status: accepted (2026-12-30); revised by 0613 (her wake in a match); extended by 0615 (the eye in the sea reads it); revised by 0618 (TAA follows the stream)

Summary: a match's sea goes by her as the iceberg in it does, so that she is seen to steam up to the ice and not the ice to come at her: the berg lies still in the water (`Iceberg::stream` gives `OceanSettings.gone` and `going`), waves, foam, wreckage, smoke and flags go with it, and she leaves the film's wake (`wake.rs`, one home for both); she cruises at 0.7 of the root of her length in m/s, 4.5 at least (`CRUISE_*`), has her engines astern for the last 8 s, and comes to rest after the scrape; the sim's bodies in the sea still stay beside her

Changes: revises 0031 (how the berg comes to her), extends 0420 (a sea that goes by a hull held still, till now the film's alone), extends 0369 (her wake)

## Context

The owner: "at the start of the game it seems the iceberg is moving and not the boat". It was. A
match holds her at the world's middle, as her layout, the bots and her lamps want, and the berg
was drawn past her over a sea that lay still along her side. It was fast, too: it came 1.4 of her lengths
(150 m at least) in whatever time was left till the strike, slowing all the way. On the Titanic struck
13 s in, that is 29 m/s on average, 56 knots, and more at first.

The film has had the answer since ADR 0420: a hull held still, and the whole sea going by.

## Decision

1. **The ice lies still in the water, and tells how the water goes.** `Iceberg::stream` reads the
   berg's own path: how far it has gone since the match began is how far the sea has, and its speed is the
   sea's. The two cannot come apart, and both are pure functions of the tick, so a replay sought, a
   pause and an online seat see the same sea. In a film the shots tell the sea, as before.
2. **Her speed is a ship's.** 0.7 √length m/s, 4.5 at least: 11.5 on the Titanic (22 knots), 4.5
   on the tug. She holds it, goes astern for the last 8 s, and meets the ice at the speed the gash is
   run along; a gash longer than she would cover in its 7 s is still run along faster. How far off the
   berg is at first follows from that, not the other way about: 40 m from the tug at the
   shortest, some 450 m from the Titanic at the longest.
3. **She turns to clear it.** The berg comes nearly along her (4° off her bow line) and bears off to
   22° only within half her length, where her side needs it; the same way out, from 15°. Straight at
   22° all the way, the water would have crossed her decks' line like a tide. Over every ship
   and six places along her the ice cuts into her nowhere it did not before (0.1 m at the Titanic's stern).
4. **What is on the sea goes with it**: the swell people and the free eye are borne by
   (`OceanSettings::waves` and `height_at` know `gone` themselves now), wreckage afloat (`Swell::going`),
   a splash's foam, her smoke and flags.
5. **She leaves a wake** as strong as her share of her own full way (`way`), the film's own patches of foam.
   With all a match lays round a gash they are 50: the sea takes 64 now, not 32, and a pixel outside a
   patch costs it no noise.

## Consequences

- The sim knows nothing of it. Whoever goes overboard in the first half minute stays beside her as before,
  the sea running past them. Leaving them astern would be a rule of play, and is the owner's to ask for.
- With the sea filling the picture the GPU is busy 5.04 ms a frame where it was 4.71 (the steamer from
  off her quarter, an RTX 5070 laptop, alone; the sea's pass 2.04 from 1.82), till she has all but
  stopped: a wake under a fiftieth of her full way is not laid.
- Until her plan comes, on the match's first tick, the sea lies still.
- The menu's ship lies still.
