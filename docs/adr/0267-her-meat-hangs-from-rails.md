# 0267 — Her meat hangs from rails

Status: accepted (2026-12-20)

Summary: Her meat hangs from rails: her beef, mutton, meat, poultry and bacon stores (`Says::Meat`, `Stowage::Meat`) take a rail under the deckhead and carcasses in muslin on its hooks where a cargo's stack would stand, both models made here; drawn only

Changes: extends 0266

## Context

Her cold rooms are boarded white and piped with brine (ADR 0266), and what they held was
still a hold's cargo: her mutton store was stowed with mail sacks and coils of rope. Meat was
carried hung: carcasses in muslin on hooks, from rails under the deckhead.

## Decision

- `Says::Meat` names the holds that hang it: her beef, mutton, meat, poultry and bacon stores.
  `hold_dressing::stowage` gives them `Stowage::Meat`.
- A slot of such a hold, where a cargo's stack would stand, takes a `meat_rail` 0.2 m under
  the deckhead and a `hung_carcass` every half metre along it, each turned a little on its
  hook, here and there one gone. One slot in four is cased, as cargo is; so is any under a
  deckhead lower than 2 m.
- Both models are made here (`tools/models/furnishings.py`, headless Blender, nothing
  generated). A side of beef hangs a quarter longer than a carcass of mutton, a ham or a bird
  three tenths shorter (`hung_scale`).
- `HoldDressing` draws a part only where the kit holds it.

## Consequences

- On the Titanic eight stores hang meat: some 20 rails and 55 carcasses. No other ship has one.
- Drawn only: her data, the sim and the bots are as they were. As a hold's stacks are, the
  hung meat is walked through.
- Her fish store keeps its pounds and ice, her ice, milk, egg and fruit stores their cargo.
