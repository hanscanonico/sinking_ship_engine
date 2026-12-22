# 0193 — An interface size

Status: accepted (2026-12-18)

Summary: An interface size: Settings → Graphics lists 100 to 150 % for the menus and the HUD alike (`ui_look::sized`), never so large the screen is under 1280 by 720 of the interface's pixels

## Context

The interface is drawn to the window's height (1080 lines its reference, never under three
quarters): the same share of any screen. Read from a sofa, or by eyes that want larger words,
that share is small, and nothing let a player change it. Sound captions (ADR 0187) made it
matter more: they are words to be read in a brawl.

## Decision

1. **Settings → Graphics → Interface size**: 100, 115, 130 or 150 per cent of what the window
   gives, for the menus and the HUD alike (`ui_look::sized`). It is a list, not a slider: a
   slider that resizes itself under the pointer cannot be dragged.
2. **Never so large the menus lose their room**: the scale stops where the screen would be
   under 1280 by 720 of the interface's own pixels. A window of 1080 lines takes the whole
   150 %, one of 900 lines 125 %, one of 720 lines none.
3. It is kept as `interfaceSize` in the settings; a value not offered reads as 100.

## Consequences

- The main menu's title takes the room its plate leaves above it: drawn smaller where that is
  short, and left out under half its size, as with the custom match unfolded at the largest.
- The world's picture is untouched: the looks' shots are taken at 100 %.
