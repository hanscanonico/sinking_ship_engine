# 0505 — The film's thrown water is drops, and its foam gathers where it meets things

Status: accepted (2026-12-25); revised by 0512, 0523, 0553; extended by 0617 (its clots in a match)

Summary: intro film's water indoors: what is thrown is bursts of streaked drops (`Burst` in `intro/torrent.rs`), with a third of the haze they had; clots of it at sea have a picture of their own (`tools/make_spray.py`, `textures/spray/clots.png`) and every smoke or spray card is lit as a ball (`on_ball`); a simulated water froths where a hem, a post or a wall stands in it, ragged and thinned at a corner (`wall_laps`, `lapped` in `clear.wgsl`); its mouths may be a girth and warmed (`girth`, `warms` in `waters.py`); at sea what is thrown is drops too, with froth as fine as it is far (`froths_wide`, `froths_far`), a share of mist told by the shot (`mist`) and foam that sinks as its water comes to rest (`rests`)

Changes: revises 0398 (what is thrown, what is packed), extends 0489 (the staircase's water)

## Context

Reviewers gave the water inside 4.5 of 10, the least of anything. Thrown water was drawn as soft cards: near the lens
and indoors they read as smoke or cotton wool. People, posts and walls stood in a wave as if cut out and laid on it:
nothing happened where they met. At sea the same cards, metres wide and seen from two hundred, lay
along her waterline as a strip of cotton as long as all the way she had come.

## Decision

- **A clot is a dozen drops, a puff of froth seven**, each a streak as long as the shutter saw it fly, dimmed as those
  before it shade it. In a room the haze about them is a third of what it was
  (`ROOM_HAZE`): any more, and a wave down a corridor is fog.
- **At sea there are no clots either.** One is some centimetres of picture at most: its later ages are a round of
  haze, and a few of those side by side are steam. Four to seven times as many drops are thrown instead, froth is a
  tenth of a metre wide where it was half of one, and finer again near the lens; `mist` (0.45 to 0.6) is what is
  left of the haze.
- **Foam sinks where its water has come to rest** (`rests`, m/s): the white is at the hull that beats it up.
- **A room's calm water is stirred** (`stirs`, a slope): long ripples of its own that stand in the room, half waves
  and half noise. Laid on the water as its other ripples are, by two pictures by turns, they would flicker.
- **Her side as she parts is simulated too** (`hinge`): both halves go through it, the stern thirteen metres down in
  four seconds, `came` as they go from then on. Boils along her waterline had been a strip of mist on a mirror.
- **A card is a ball to the light** of a film's key: its normal turns over its width, so a cloud of steam or spray has a
  lit side and a dark one, and no card facing the light square goes black. A match's sun lights it flat as before: her
  coal smoke went tan by day.
- **Water meets what stands in it.** Its screen-space nearness to a hem, a newel or a wall feeds the foam it already
  has: lace first, whole white at the thing itself, bitten at its edge, thinned about a corner so that no straight line
  runs off a post. A match's water keeps its own froth at walls (ADR 0452).
- **The corridor, the stair and the stern are simulated again** with mouths as wide as what feeds them and some seconds
  run before the shot begins.

## Consequences

- A card of cloud is only for steam, smoke, dust and mist over open sea.
- A shot whose people move in a simulated water has to be simulated again, not only packed.
