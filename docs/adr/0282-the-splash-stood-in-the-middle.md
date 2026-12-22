# 0282 — The splash stood in the middle

Status: accepted (2026-12-20)

Summary: The splash stood in the middle: its wordmark, tagline and loader drawn as one block, at most half the window wide and half high, a little over its middle

Changes: revises 0091 (the corner), 0147 (the loader's place)

## Context

ADR 0091 drew the window's first picture as the menu's top left corner, cut to the wordmark,
so the menu would take over from it in place; ADR 0147 put the loader under it. On a wide
window that left the wordmark small in one corner over an empty field, which the owner read
as a picture of the wrong size.

## Decision

The splash's wordmark, tagline and loader are drawn as one block, scaled to take at most half
the window's width and half its height (whichever binds first), and stood in the window's
middle, a little over it (`RISE`, 42% of the room left above). The loader's bar moves with
the block and keeps the wordmark's rules' width.

## Consequences

- The splash reads as a title card at any window size or shape, portrait included.
- The menu no longer takes over in place: its wordmark appears in its corner at its own size
  once the renderer is made.
