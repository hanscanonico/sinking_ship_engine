# 0456 — Wet hands keep their colour

Status: accepted (2026-12-24)

Summary: The eye's own arms are no longer tinted dark while they swim in the open sea (`UNDER_SEA` is gone): the sea drawn over them colours what is under it; wet skin darkens by 0.12 of the way to its square, cloth by 0.6 as before (`SKIN_DARKENS`)

Changes: extends 0160 (a wet body is seen: clothes darker and shining)

## Context

Filmed swimming at the tug's casing, a seat's own hands went from pink to flat brown in one frame,
and its red plaid sleeves to grey, held out in the sun over the water.

- A stroke in the open sea is drawn larger, so that its hands reach under the sea's face. While it
  was, both arms wore a second set of materials, their colours multiplied by 0.25 to 0.32: the sea
  was once not seen into from that side, and the tint stood for it. It took the whole arm, over the
  water too. The sea is now drawn over what is in it.
- What is wet has its colour taken toward its square, as water fills a surface's pores. Skin has
  next to none, yet a body's went 0.6 of the way, as its clothes do.

## Decision

- **No tint and no second set of materials.** What is under the sea is coloured by the sea.
- **Wet skin goes 0.12 of the way to its square** (`SKIN_DARKENS`), and shines as before. Faces too.

## Consequences

- The same moment filmed again: the hands keep their colour in the air and pale under the water, and
  the sleeves keep their red. Wholly under water they are lighter than they were.
- Hair is wet as it was: only skin has a share of its own.
