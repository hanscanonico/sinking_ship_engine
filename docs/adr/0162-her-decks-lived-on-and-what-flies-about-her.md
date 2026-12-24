# 0162 — Her decks lived on, and what flies about her

Status: accepted (2026-12-16); revised by 0280 (her wares are loose props), 0385 (`wares_on`), 0420

Summary: Her decks lived on, and what flies about her: a trade a ship (`ships.json`) says what lies by her walls and rails (`deck_life`: barrels, nets, luggage, steamer chairs, fenders, drawn only), what she flies (`flags`: ensign, house flag, signals, bunting, washing, woven each frame), her funnels' smoke (`plumes`) and gulls that take off from who comes near (`gulls`); planks each their own tone (`MaterialDesc::planking`); a funnel never taken for a ventilator

## Context

Seen from outside or from her decks, every ship was clean and still: no flag, no smoke from a
funnel with her fires lit, no bird, bare rails and house walls, and one tiled picture of planks
the same all over her. The owner asked for better-looking, livelier boats.

The tug's and the trawler's funnels were also taken for ventilators (a slim, low cylinder), so a
cowl as wide as the funnel was drawn over it and the two fought for the same pixels.

## Decision

1. **A trade a ship** (`ships.json`, `Trade`): harbour, fishing, excursion, sail, cargo or
   liner. It says what lies about her and what she flies; a ship of no trade stays bare.
2. **Things about her decks** (`deck_life`, the `DeckLife` family; models by
   `tools/models/deck_life.py`): barrels, sacks, fish boxes, creels, nets, luggage, steamer
   chairs, hanks of rope against her houses and along her rails, rope fenders down a working
   boat's sides, ensign staffs, a signal mast and a searchlight on a wheelhouse. Each is set
   clear of doors, leaves, benches, starts, ladders, stairs, moorings and loose things, with
   60 cm of deck before it. They are drawn only (ADR 0003): no body is held off one, so they
   keep to walls and rails, where a body seldom goes.
3. **Cloth as a function of time** (`flags`): her ensign, house flag, signals, bunting on the
   excursion boats and a washing line on the trawler and the barque, woven on the CPU each
   frame into one mesh. A cloth is walked out from its held edge, so it keeps its length. Their
   pictures are painted at load on one sheet (`flag_pictures`), no file behind them.
4. **Smoke** (`plumes`): each puff a function of the clock alone. It thins out when her
   generators stop, and once her funnel is down. The Titanic's aftermost funnel makes none.
5. **Gulls** (`gulls`): some wheel off her sides and over her highest by day; others sit on her
   rails, take off when a seat comes within 4 m, and come back when it is calm.
6. All that blows about her blows one way (`sprites::wind`). What flies is always in the draw
   list, out of sight under the sea when there is none, so the motion's lists match (ADR 0037).
7. **Planks apart** (`MaterialDesc::planking`, the engine's): over the tiled picture each plank
   has its own tone and lean, butts staggered and caulked, silvered in broad ways; it fades to
   its mean as a pixel takes in more than a plank.
8. A funnel is never a ventilator (`sail_rig::is_vent`).

## Consequences

- 0.3 ms a frame on the Titanic and 0.15 ms on the steamer (1920 by 1080, medians of 7.7 and
  6.2 ms).
- A body can walk through a barrel. One that should stop it belongs in her data, as a blocker
  or a prop.
- A cloth strung between two pieces of her, or to a funnel that falls, is gone at once; the
  line it hung on follows the rigging's rule.
- Lifebuoys are never among these: a real one can be thrown.
