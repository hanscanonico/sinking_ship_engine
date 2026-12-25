# 0508 — The film's rooms and its night are lit by what is in them

Status: accepted (2026-12-25); revised by 0523, 0524, 0525, 0554

Summary: intro film's light, third round: some of her lamps may fail while the rest burn (`Looks::failing`, a share of light by seconds for a stretch along her, `her_lights::Failing`), one by one before the wave in the corridor; a room has no lamp of the film's that is not one of hers or its fire's; ice, and she herself from the break on, are lit from behind with next to no fill, under one sky; a filmed sea mirrors what stands at the picture's top on past it (`past_the_top` in `ocean.wgsl`) and gives back a fifth of a lamp's light (`FILMED_LAMPED`)

Changes: extends 0499 (what lights a shot), revises 0422 (the aurora, the keys), extends 0420 (the filmed sea)

## Context

The effects reviewer gave the sky and the light 6.5 of 10 and named each place where the light had no cause: a lilac
stokehold (lamps of 9000 K in a room of coal fires), a corridor as bright at the wave as before it, an iceberg that
changed its skin from shot to shot, a hull grey all over under a black sky. The northern lights stood in every shot of
the end like a painted cloth. In the last shot the sea about the boat was green where the lantern lit it, and broken by
hard-edged pale islands.

## Decision

- **Her lamps fail a stretch at a time.** The farthest goes, then the next, then the one over the lens, as the wave
  comes past each. All of them dimming together (`mains`) said nothing of where it was.
- **Nothing lights a room but what is in it**: electric lamps of 3000 to 3600 K, the fires, and daylight nowhere.
  When a fire drowns its room is left to steam and one lamp.
- **Black things are lit from behind.** Ice at night, and a ship whose lamps are out, are a dark body with a rim of
  sky on it. The key stands where the sky is brightest, the fill is some hundredths of what it was. From the side of
  the lens the same light turned both to grey plaster.
- **One iceberg**: one skin, one key and one distance in each of its shots, black until her lamps reach it.
- **The last night has one sky**: the aurora stands in one place over it at half its old strength, and her mains stay
  out from the break on, whatever the match says.
- **A ray off the sea that leaves the picture by its top meets what stood there, going on up.** It used to meet the
  sky, and a boat whose upper half was out of the picture had its side mirrored as far as the picture went, then an
  edge.
- **A lamp's light on open sea by night is a glitter and little else.** Its body gave back what a lagoon's would.

## Consequences

- `failing` is a film's alone: a match hands `HerLights::frame` an empty list.
- The sound reads the same keys (`film_reel.dips`): each lamp's end is heard where it is seen.
