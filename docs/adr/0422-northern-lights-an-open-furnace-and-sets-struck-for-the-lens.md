# 0422 — Northern lights, an open furnace, and sets struck for the lens

Status: accepted (2026-12-24); revised by 0449, 0483, 0508, 0554

Summary: intro film's light and sets, second round: the northern lights the survivors told of, low over the horizon and in the sea's mirror (`Lighting.aurora`, a look's `aurora`), a key with a `tint`; a stokehold of black iron with a furnace open on its coals (`film.py`, `Blaze`, `Finish::Fire`), put out as the water rises (`fires`); her own furniture struck where a shot needs it gone (`cleared`); the lens's blur taken from its neighbours' depths; crystal goblets; her open rails eased to one curve (`RailPaths::eased`)

Changes: revises 0385 (open rails as chords), extends 0368 (the lens and its light), extends 0369

## Context

The light on the sea in the film's last minute had no source. There was no moon that night, and a
picture lit from nowhere reads as a render. The stokehold was a room of her layout with a fire's
colour on its walls. From abeam, her stern's rail was a row of short straight pieces, each with a
post at both ends, for her data steps the poop's side in a foot at a time.

## Decision

1. **The northern lights are the lamp.** Survivors told of them. A glow stands behind the horizon,
   greenish and then violet, with streamers so faint that they are seen only in motion, and it
   drowns most of the Milky Way. It is in the sky and in what the sea mirrors, off in a match. The
   key light of each shot lit by it comes from its bearing, in its colour: `tint`, over a kelvin,
   since no black body is green.
2. **The stokehold is a set** (`stokehold`, `open_furnace`, `furnace_embers` in
   `tools/models/film.py`): boiler fronts, a bunker door, plates under coal dust, in her own iron
   darkened with soot, round one furnace whose door stands open. Its coals, bricks and clinker give
   off their own light; seventy tongues of flame (`Blaze`) are laid over them. `fires` says how much of
   it the water has left, and the coals, tongues and lamp go down with it together.
3. **What is in the way is struck.** `cleared` lists boxes of the shot's own space; what is drawn of
   her with its middle in one is not drawn in that shot. Her layout is not changed for the film.
4. **The lens blurs a pixel as those round it are blurred.** Hairs are cut out by a noise that
   changes each frame, so a hair's depth was there in one frame and not in the next, and a head
   stood in a dotted rim before a soft background.
5. **An open rail is one line.** Each run of open spans is eased over a metre either way, bent in
   pieces no longer than 30 cm, its posts 1.5 m apart along it. What a body meets is unchanged
   (the sim's segments); the line drawn leaves them by a few centimetres. It is so in a match.
6. **The saloon's goblets are cut crystal**, thin at the lip, so candles show in them.

## Consequences

- Any look may ask for `aurora`; a match's night could, and does not.
- `titanic_outside.rs` holds her poop's rail to one line round her stern, no two of its pieces turned
  more than 0.2 rad from each other, a post every metre and a half.
