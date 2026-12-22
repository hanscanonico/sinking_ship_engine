# 0227 — A low bulkhead top is drawn as a sill

Status: accepted (2026-12-18); revised by 0233

Summary: A low bulkhead top is drawn as a sill: where a bulkhead tops out 4 to 20 cm over a floor it crosses (the Titanic's G on E deck, 14.6 cm; her tops follow her sheer, her floors are flat) the kit's steel sill is stretched along it wherever the floor runs on both sides and nothing stands on the line (`drawing::sill_fittings`), so the water the sim holds there is held by something seen; higher tops (F, E, D: 42 to 106 cm) stay undrawn, and lowering them in her data fails her floatability tests

## Context

Reviewers of her water inside kept naming a "slab" or "mound" of water standing across a
corridor with nothing holding it. On the Titanic it is at x 19.2 on E deck: bulkhead G tops
out 14.6 cm over the deck's floor, the sim rightly holds water behind it (its `OverWall`
opening starts there), and her drawing had nothing on that line, since her alleyway and the
spaces beside it run straight across it.

Her bulkheads' tops follow her sheer and her floors are flat, so further forward the same
tops stand 42, 70 and 106 cm over E deck (bulkheads F, E, D). Lowering the tops to the floor
in her data was tried and taken back: it fails the tests that hold her to her history (her
first four compartments flooded she floats, any two adjacent she floats with half a metre to
spare) and her floods' goldens.

## Decision

A bulkhead top standing 4 to 20 cm over a floor it crosses is drawn as the sill it is: the
steel door sill of her kit (`steel_sill`), stretched along the bulkhead and as high as its top,
wherever the floor runs on both sides and nothing stands on the line (a wall, a piece of
furniture). `drawing::sill_fittings` finds them from her structure's `OverWall` openings and
her platforms, and is a family of `ship_fittings::FAMILIES`.

Under 4 cm there is no step to show. Over 20 cm nothing is drawn: a body walks her flat floor
there, and would walk through a plate to its knees.

## Consequences

- The Titanic gets 21 stretches of sill: bulkhead G's across E deck (14.6 cm) and strips of 5
  to 6 cm at four more bulkheads. No other ship has a top in that range.
- A body's feet pass through a sill as they cross it; the sim has no step there.
- Bulkheads F, E and D still hold water behind nothing seen, up to a metre of it. The honest
  repair is her E deck raised forward with her sheer, in her data, with her rooms and stairs.
- Not held to a blind review: the far water in the corridor stills now stands behind a dark
  step, and nothing else in them moved.
