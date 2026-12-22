# 0338 — A side stove in throws its water at a body on dry planks

Status: accepted (2026-12-22); extends 0311

Summary: A side stove in throws its water at a body on dry planks (`Currents::jet_on`): falling as it flies, by the share of the body it meets, taken as a wader takes a current, a brace toward it holding most; 1.1 m in half a second 2 m before the freighter's

Changes: extends 0311

## Context

A burst throws who stands before it as it goes (ADR 0311), once. The water then comes out of the
hole as a thick body for as long as the sea stands over it (ADR 0322), and a body could stand in it
untouched: a current moves only a swimmer, or a wader by the depth about its feet, and the planks
before a hole are dry for some seconds yet.

## Decision

`Currents::jet_on` gives the water a side stove in throws at a body: at its own speed out of the
hole, falling as it flies, by the share of the body, or of the water, that meets the other. None
is felt beside it, past where it lands, or outside the space it opens into.

A body on its feet takes the same share of it as a wader does of a current (`current_wade_share`),
or its wading push if that is more. A brace toward it takes off what it takes off a burst
(`brace_reduction`). It soaks. No new number is laid.

## Consequences

- In the freighter's hold a second after its side goes, 6.3 m of sea on it, a body is carried in
  half a second: 1 m before the hole 1.5 m, 2 m before it 1.1 m, braced there 0.4 m.
- No golden and no digest of the soak moves: no bot in them stands before one (ADR 0337).
- None for a body on her walls, on a ship on end; nor for a loose ware, which goes by the water
  about it as before.
