# 0177 — The menus' plates, and the fleet's cards

Status: accepted (2026-12-17)

Summary: The menus' plates, and the fleet's cards: lacquer and brass plates, enamel buttons, sunk fields from one lit tool, tinted by the styles' own colours; a painted card for every ship in place of her name

Changes: goes on from 0174 (the HUD), 0173 (the painter)

## Context

With the HUD drawn (ADR 0174), the menus were what was left of the flat stylesheet: boxes of one
colour with a hairline round them, and the fleet as seven words. It is the first screen a player
sees, over a sea and a ship that had long outgrown it.

## Decision

1. **A plate is lacquer in a brass moulding** (`UiLook::plaque`), its shadow in the same picture;
   buttons, tiles and boxes to tick are enamel in a rim, and fields are sunk into their plate.
   `tools/menu_art.py` draws them all as heights lit from high on the left, so one lamp lights every
   screen. No generator, no third party's work.
2. **`shoal_ui` takes a skin for a box** (`Skin`: a face and a rim, both grey). The style's own
   colours tint them, so hover, focus, red for the main button and grey for one held are said where
   they were. Without a skin, or with a picture missing, the flat box is drawn.
3. **The fleet is shown, not named.** Each ship has a card, the game's own still of her painted by
   the painter of her saloons' pictures (ADR 0173), her name at its foot; the one picked has a
   bright rim and a red foot. The label "Ship" over them is gone: the cards say it.
4. **Play, Watch and Play online stand in one row**, on a plate 100 px wider, which pays for the
   cards' height: with everything unfolded at 720p the plate still clears the tagline.

## Consequences

- The keys, the pad and scripts press what they pressed: a card is the tile it was.
- A new ship needs a row in `menu_art.py`'s `CARDS` and in `ui_art.rs`'s; a test holds the fleet to
  it, and a ship without a card has a plain tile.
- The room's match plate is the main menu's width; the results, the pause, the settings, the
  credits and the replays' list are drawn with the same plate.
