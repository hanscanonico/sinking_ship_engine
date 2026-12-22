# 0098 — The results and the out plate in the menus' look

Status: accepted (2026-12-11)

Summary: The results and the out plate in the menus' look: the gold-rimmed plate, the serif title, her fate in italic on sand, the menus' buttons with the row's first in boot red; their tables stay in the HUD's sans

## Context

The game has two looks from the Unity port's two style sheets: the menus' (a dark plate
rimmed in gold, Playfair Display, brown buttons with the main one in boot red) and the HUD's
(Inter, white, on dim navy). The results and the plate shown to a seat that is out took the
HUD's sheet: a navy plate with no rim, sans words, steel-blue buttons. A match is paused on
the menus' plate and ends, a moment later, on the other: two games' worth of buttons, with
nothing telling which of a row is the one to press.

## Decision

1. **Both plates are the menus'**: the menus' fill and gold rim, the title in the serif's
   bold, her fate's line ("Tug · down by the head · 72% of her sinking played", "The match
   goes on") in its italic on sand as the menu's tagline is, the seed and the keys' hint in
   the menus' small words.
2. **Their buttons are the menus'**, the first of the row (Play again, Watch) in boot red:
   the one the hint's first key stands for (R or Start, Esc). One that cannot be pressed
   now is the menus' greyed button.
3. **The tables stay in the HUD's sans**: times and counts in columns read better in it, and
   the local seat's row keeps its yellow. Their words are the menus' paper, not white.

## Consequences

- `ui_look`'s steel-blue `results_button` is gone; `results.rs` takes its styles from the
  menus' (`button`, `button_main`, `button_off`).
- The plates' sizes follow their words, so they are a little wider than they were.
- The layout, the presses, the guard and the keys are as they were: the playtests press the
  same words, and `scripts/playtests/flow.txt` runs unchanged.
- No fixed shot shows either plate: checked by a tug match played to both.
