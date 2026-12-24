# 0411 — Churned water is no foil at a low look

Status: accepted (2026-12-23); revised by 0446 (`AIR_DIMS`)

Summary: Seen along its face, fast water cloudy with air mirrors the room 0.65 less and blurred (`AIR_DIMS`, `AIR_LOST`, `AIR_LOW` in `clear.wgsl`), where cream walls and dark panels lay on it as hard ribbons, "crumpled foil"; looked down on it keeps its lamp's glints; 25 of 32 blind, in the Titanic's corridor; it may look out of focus in the middle distance and leaves the corridor's far end darker

Changes: extends 0394 (what cloudy water's mirror believes), 0410 (what it mirrors looked down on)

## Context

Reviewers of ADR 0410 put the middle distance second or third of what gives the water away: bright and
dark ribbons "like crumpled foil", "liquid metal". There the look is low, so the water mirrors nearly
all it can, of a room that is cream above and near black below, with a crisp border at every wave.

## Decision

Torn water has slopes smaller than are drawn, and at a low look they hide one another. So by how much
air is in it (whole at 0.35) and how low the look is (none at a cosine of 0.5, whole at 0.2) its mirror
is dimmed by 0.65 and its unseen slopes grow by 0.05, which blurs what is left.

At every angle, dimmed by half, it lost the lamp's glints near the eye: not reviewed.

## How it was judged

Blind against main's water, two new reviewers: **25 of 32** (14 and 11), 5.8 of ten for realism to 5.2.
Of the corridor's three films it won 11 of 12, 9 of 10 and 5 of 10.

## Consequences

- The squash court's and the tug's films are the same, and so is the swimmer in the four frames of the
  corridor's `wade` film that were compared.
- Both reviewers named the same two faults of it: the middle distance may look smeared, out of focus
  beside sharp foam (`gb` 23), and the corridor's far end goes to a dark band where main's was paler.
  Both asked for something between: small, broken, short-lived glints, with no closed loops.
- Left to do besides, as they named it: foam is a flat print that slides whole, the humps are moulded,
  and water meets her walls in a clean line with little run-up or spray.
