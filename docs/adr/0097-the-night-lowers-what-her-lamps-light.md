# 0097 — The night lowers what her lamps light

Status: accepted (2026-12-11)

Summary: The night lowers what her lamps light: a local exposure of its own with no lift, a bright region lowered as the day's is (`dusk::NIGHT_LOCAL_EXPOSURE`), so a lit room reads through its door from the dark deck and a face under a lamp keeps its colour, the dark as it was

Changes: revises 0096 (the night had none)

## Context

ADR 0095 has the night's meter hold its highlights, by a stop and a half at most: more, and
the seats in the dark beside a lit wall are lost. That leaves what is lit and small in the
frame, or lit and near, still burnt: a lamp-lit wheelhouse seen through its door from the
dark deck is a pale sheet, its deckhead from inside is cream where it is timber, a face
under a lamp loses its colour. ADR 0096 gave the day an exposure by region and left the
night without, to keep its dark (ADR 0042).

The dark is kept by not lifting. Lowering what is lit takes nothing from it.

## Decision

The night has a local exposure of its own (`dusk::NIGHT_LOCAL_EXPOSURE`): no lift at all,
and a bright region lowered as the day's is, by half its stops past two over middle grey,
three at most.

## Consequences

- The trawler and the steamer at night, the same bot matches off and on: the wheelhouse's
  planking reads through its door from the deck, its deckhead and walls keep their timber
  from inside, faces and fists under a lamp keep their colour; the sea, the sky and the
  seats in the dark are as they were. From outside her hull and her lamps' haze are a
  little less pale.
- Lit panes are still white: they stand too far over for three stops to bring them in.
  Left.
- The fleet's 17 shots are the same within the tolerance (`titanic-night` included).
