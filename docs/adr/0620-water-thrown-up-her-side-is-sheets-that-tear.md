# 0620 — Water thrown up her side is sheets that tear

Status: accepted (2026-12-31); revised by 0630 (the sun on it at dusk)

Summary: what the sea throws up her bow and side in a match is sheets of water (`SpriteLook::Burst`, `textures/spray/sheets.png`, drawn by `tools/make_spray_sheets.py`) that rise with their foot in the crest, tear into threads, shed drops and fall; the clots of 0617 are a fainter mist behind them; both fade close to the eye; a card thrown by the sea takes her shadow through its depth, and a small drop is round, not a bar

Changes: revises 0617 (what is thrown was clots and drops)

## Context

Every review of the open sea named the thrown water: "soft puffs of smoke, never sheets, strings and drops". Enlarged,
it had three faults, not one:

- The clots' picture was drawn for the film, from afar: 128 pixels a throw, all of it loose drops. 60 to 100 of them stood
  over each other at every metre of her bow, so whatever a picture held was averaged to cotton.
- Her shadow fell on their flat cards in zigzag bands.
- Drops were little grey bars: small, their picture's mips keep no round, and `froth_color` had not the guard of
  `water_color`.

## Decision

1. **A picture of a sheet tearing**, 256 pixels a throw, four throws at sixteen ages. 700,000 points of water drift down
   the slope of an uneven field, which gathers them in threads; where the film between is too thin to hold it opens; the
   threads shed drops of very uneven size. Nothing in it is painted.
2. **The grain is the sheet's rim** (`sheet` in `side_spray.rs`). Its foot stays in the water by her while the rim climbs;
   past the top the whole falls. It leans no more than 0.7 of its height, and is 0.62 to 1.3 of its height wide.
3. **Fewer cards**: 8 sheets a second for each metre struck at 1 m/s, and 26 clots at a third of their strength, for 60.
4. **A low sheet leaves already torn.** Whole, a slap of 0.3 m was a crown of ice.
5. **Near the eye** (1 to 2.6 of its own width) sheets and mist fade out, and the drops stay.
6. **Shadow through its depth**: six taps along the way it is seen, nearer the card's middle than the pixel is.
7. **None of it in a film**, whose clots, froth and shadows are as they were.

## Consequences

- Judged against the build before, two reviewers, 16 moments on two ships by day, dusk and night, picked beforehand as
  those where the two builds differ by 0.4% of the picture or more: 27 of 32, then 24 of 32 by two others on the same
  moments shuffled anew; realism 5.5 of 10 for 4.8, then 5.4 for 5.0. The bar was 24.
- Those reviews were less blind than meant: sub-agents are given the branch's changed files and the memory's index, which
  said thrown water came next. One of the four said they could tell which look was new, and one that they could guess.
  Commit under a neutral name, and keep the index silent on what is being tried, before asking for a review.
- Two versions before it did not pass or were not enough: 19 of 32 over moments where half the pairs held no thrown water,
  and 25 of 32 with a wall of mist at a swimmer's eye and whole crowns at her side.
- Lost with all four reviewers: the swimmer's view aft (`vt/swimdown`), where mist is dark on her plates.
- Timed at the tug's bow at full way, 1920x1080, alone: her sprites 0.013 ms for 0.011, the GPU's frame 7.46 for 7.46. The
  picture takes 22 MB on the card, and 4.4 MB of the package.
- The film: each of eight sea shots is one of two runs of older builds, to within 22 pixels (over 8 of 255).
- Left: the splash leaves no mark where it falls, its threads are straight, and her bow wave is a smooth hump under it.
