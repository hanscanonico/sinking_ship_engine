# 0376 — What is loose is drawn turned as far as its box has room

Status: accepted (2026-12-23)

Summary: Loose furniture and wares slid are drawn turning 0.3 rad a metre, as the saloons' chairs, until a corner stands 12 cm out of the box they are in the sim (`loose_view::most_turned`): a barrel or a chair any way, a long table some 9 degrees; her cargo crates and the saloons' tables and chairs lean the way they slide as furniture does; drawn only

Changes: revises 0255 (item: drawn turned at most 0.16 rad), extends 0283

## Context

A loose prop's box never turns (ADR 0255). What is drawn of it turned 0.12 rad a metre slid and
0.16 at most, one bound for all, taken from what a long table may turn before its corners stand
clear of its box. An armchair row run through stayed as good as in line. The crates and the
saloons' own chairs, drawn by `prop_stood`, slid bolt upright: ADR 0283 leaned only the furniture.

## Decision

- **The bound is how far a corner stands out of the box, 12 cm**, not an angle. It is what the
  0.16 rad gave a table 1.7 m long. Something round, or near enough square and small, has none.
- **All turn at the saloon chairs' 0.3 rad a metre.**
- **Crates and the saloons' tables and chairs lean as they slide** (`slide_lean`).

The turn is still read from how far it stands from its place in her data, so a replay, a late
joiner and a seek all see the same.

## Consequences

- A body may be drawn touching a chair 12 cm off where it is held, as at a table before.
- Which way a thing turns goes by its index, not by where it was struck.
- The sim, digests, goldens and replays are unchanged.
