# 0268 — A pilothouse is a helm by its name

Status: accepted (2026-12-20)

Summary: A pilothouse is a helm by its name: "pilothouse" names a helm as "wheelhouse" does, so the freighter's, too wide to be one by shape, is panelled and holds her wheel; drawn only

## Context

A room named "wheelhouse" is a helm: panelled in teak, a wheel before its forward windows, a
telegraph and a binnacle beside it. A room with no such name is one by its shape, the small
room on her top deck. The freighter's is named "pilothouse" and is 6 by 9 m, too wide for the
shape: it was a saloon by its area, white boards and nothing in it.

## Decision

"pilothouse" names a helm as "wheelhouse" does (`room_kinds::WORDS`), and a ship that names
one has no helm by shape besides (`Says::Wheelhouse`).

## Consequences

- The freighter's pilothouse is panelled and holds her wheel, telegraph and binnacle; its lamp
  is a helm's. No other ship names a pilothouse.
- Drawn only: her data, the sim and the bots are as they were. Looks: all 19 the same.
- The room is still wide and bare behind the wheel: a chart table is her data's to give.
