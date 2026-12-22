# 0337 — Bots do not heed a room under strain

Status: accepted (2026-12-22); extends 0311

Summary: Bots do not heed a room under strain: 30 thrown in 171 bursts, 27 of them in the freighter's last dry room, swimming or scrambling already; walking clear and bracing tried, as many thrown, taken back; `strains` counts it; the chip now shows on a ship on end

Changes: extends 0311

## Context

ADR 0311 left bots that neither read a strain nor leave the room. Whether that costs them anything
was not known.

## Decision

They go on not heeding it. `cargo run --profile play -p bots --example strains` counts who stands
before a burst as it begins to strain, and who is thrown. Over 24 matches each of six ships (6
bots; 171 bursts), 31 stood before one as it strained and 30 were thrown. 27 of those 30 were in
the freighter's forecastle house, in 8 matches.

That house is her last dry room, steep by then and with the water coming in: 9 of the 27 were
swimming, and 15 on their feet scrambling or out of breath. They were sent off at 1.9 to 5.1 m/s.

Tried on the freighter's 24 matches, on the sim as it stood before #360: a bot walked out of a
burst's reach 1.5 s after it was told, waited short of it, and braced toward it over the last 40%
of the strain where the room was too short to leave. 31 were thrown, as many as without. It was
taken back.

## Consequences

- The chip "PRESSURE — STAND CLEAR" now shows to a body on her walls too, on a ship on end. It
  turned a seat's place out of a frame that place is not kept in, so it never showed there: to
  7 of those 27.
- Asked again if bots come to stay in her rooms: run `strains` first.
