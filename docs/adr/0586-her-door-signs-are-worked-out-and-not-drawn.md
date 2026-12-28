# 0586 — Her door signs are worked out and not drawn

Status: accepted (2026-12-28)

Summary: the corridors' door signs and the vehicle decks' notices (`corridor_fittings::signs`, `vehicle_fittings::notice`) stay in the code and undrawn: the client's `Kit::letters` gives no font, so `dress` stops before them; both references draw them, so they are a feature owed and no dead code; drawing them is a change to her looks that the owner asks for, with the letters' picture to bake and the Titanic's batches to hold under 2,000

## Context

A search for code that no build runs found the signs: the words, the places and the letters' quads are worked out and tested, and the
game draws none. Over 500 of them would stand on the Titanic. Two ways out were weighed: draw them, or delete them.

## Decision

- They stay. The references draw them, their rules are ported and their tests hold, and they cost a match nothing.
- They are not drawn as part of a clean-up. A plate over every door changes how each ship with corridors looks, which is the owner's
  to want.

## Consequences

- To draw them: bake Playfair Display's letters (`assets/fonts`) into one picture with their `SignFont`, give it by `Kit::letters`,
  draw the letters' quads in that picture's finish, and take the looks anew.
- The Titanic stood near the 2,000 instanced batches a test allows her (`fitted.rs`): the plates are one part and the letters are to
  go in the baked mesh, not a batch a sign.
