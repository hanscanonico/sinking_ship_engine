# 0052 — What a replay showed wrong in her rooms

Status: accepted (2026-12-07); revised by 0138

Summary: What a replay showed wrong in her rooms

Changes: revises 0036 (SSR fade, the contact lamp near the eye)

## Context

The owner's last match (Titanic, 8 seats, seed 1755139545, 16:48, "the sea won"), watched
again from the Replays screen at High and paused at the bad moments (`until 03:39; key space;
shot`, with the player's own settings copied beside the replay):

- **From 08:45 to the end, nothing.** The seat went below her waterline (F and G Deck, the
  shaft tunnel) once her generator had drowned. Her lamps there went to her emergency power
  (80 lm, red), then out. Below the sea no daylight reaches those rooms (ADR 0045), so the
  frame was black but for the hands, lit red by the last emergency lamp. The Godot game, and
  Unity's port, lend the eye a faint fill for this (`EyeFill`, SH31). The fill was ported
  (`drawing::eye_fill`, with its tests) but no frame ever lit it.
- **Bright, blocky streaks down her lit passages** (03:39, E Deck, and the C Deck rooms):
  the floor mirrored the lamps and deckhead beams as a sharp, half-size image, cut plank by
  plank. They were there at High and Medium and gone at Low, so they came from the screen's
  reflections (ADR 0036). Her cabin floors' planks are 0.35 to 0.49 rough (`cabin_floor`'s
  ORM, median 0.39), right where SSR began to fade (0.4 to 0.6). One mirror ray stands for a
  lobe that wide, so rays met or missed from one plank to the next and the faded share
  changed texel by texel.
- **Once the fill was lit, a black ragged rim round the fists.** The contact shadows take
  the strongest lamp in reach of the eye. The fill, at the eye, always won, and the march
  toward a light at the eye runs along the view, not across the screen.

## Decision

1. **The fill is lit** (`Play::eye_fill`, `main.rs`), each frame and in a still: the eye is
   put in her space on the piece of her it is over. `ShipPose::lit_at` says what powers its
   cell, and `water_height` says whether it is under water. `EyeFill::show` fades toward that
   share: half of it on her emergency power, all of it on none, 0.35 of that under water. The
   fill is one point light at the eye: `eye_fill::COLOUR`, `lumens_to_candela(lumens())`,
   reach `RANGE`, radius 0.5 m, no shadow, `LAYER_INSIDE`, id `1 << 44`. With no match shown,
   none is lit and the fill starts again from nothing.
2. **SSR keeps to gloss**: `SSR_FADE_FROM` 0.2, `SSR_MAX_ROUGHNESS` 0.35 (were 0.4, 0.6).
   Glass and mirrors (0.03), wet faces (0.12), faience (0.15) and brass (0.22) keep nearly
   all of it. Her cabin floors, varnished wood (0.35) and rougher take the room probe's
   reflection, whose blur matches their lobe.
3. **The contact shadows pass over a lamp within `CONTACT_LAMP_OFF_EYE` (0.5 m) of the eye**
   and take the next strongest in reach. A lamp that near casts every shadow straight back
   behind what casts it, out of sight. Her deckhead lamps hang 0.7 m or more over the eye.

## Consequences

- A room whose lamps have failed reads, cool and near, as auto-exposure meters the fill: by
  day the exposure floor (EV 2) is below what a wall half a metre from 200 lm gives, so a
  small cabin looks lit and only what lies a few metres off stays dark. `eye_fill::LUMENS`
  is the knob if it should read darker. It is the Unity port's tuning, kept.
- Wood floors lose their sharp mirror. A polished floor's lamp reflections are now the
  probe's: softer, and they do not follow what moves.
- The looks' baseline changes where a reflection or the contact lamp did: the interiors
  (`titanic-smoking`, `titanic-engine-room`, `trawler-hold`) and anything brass or varnished.
  None of the 16 shots stands in a room without power, so the fill is in none of them.
