# 0221 — Panelling from deck to deckhead stands

Status: accepted (2026-12-18)

## Context

ADR 0217 stood the oak panels of her halls. The other rooms lined in panelling from the deck to
the deckhead (her smoking room, her restaurant, and every ship's wheelhouse) kept the
panelling's own set, whose panels lie: rows of wide boards up the wall. That paint is a cabin's
dado too, where lying panels are right, so it could not simply be turned.

## Decision

A paint of its own, `ShipPaint::Mahogany`: the standing set (`panelling_tall`) in the
panelling's mahogany tint. A room's lining takes it where it took the panelling for a whole
wall: a smoking room, a restaurant, a wheelhouse. The panelling stays what a dado is made of.

It reflects, deadens and gives way at a reveal (ADR 0216) as the panelling does.

## Consequences

- 27 paints. The drawn snapshots of the six ships with a room lined so are rewritten: their
  rooms' linings, a line each.
- The paint has no material in the Unity port: the client's test that holds each look to the
  port's lists it with our own.
