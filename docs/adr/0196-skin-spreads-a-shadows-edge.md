# 0196 — Skin spreads a shadow's edge

Status: accepted (2026-12-18)

Summary: Skin spreads a shadow's edge: on skin alone the sun's shadow is at least 2 cm wide, in its cascade's filter and in its contact shadow averaged on the screen, so a brim's shadow fades across a cheek

## Context

Close up (ADR 0163's portraits), a shadow cast across a face ended in a hard line: a hat brim's
across a cheek, a nose's on the lip. Skin was already given Penner's penumbra (ADR 0039: a
shadow's share `s` lets `s^(0.78, 0.93, 1)` through, so its edge reddens), but that only tints
an edge as wide as the shadow gives it, and the sun's is as narrow as one texel of its cascade
near the caster (ADR 0037). On top of it the contact shadow (ADR 0036), traced on the screen
and a pixel sharp, was taken as it came.

Light scattered under skin carries about a centimetre past a shadow's edge, which is why a
shadow on a face is never as hard as the same one on the cloth beside it.

## Decision

On skin, and only there, a shadow of the sun is no narrower than 2 cm:

- its filter in the cascade (`sun_shadow_soft`) is at least that wide, however near the caster;
- its contact shadow is averaged over the same width on the screen (`contact_spread`: 8 taps
  on a turned disc, at most 24 pixels out, a tap on another depth left out).

`SKIN_SHADOW_SOFT` in `shading_models.wgsl` is the width. Penner's tint then has an edge to
redden. Cloth, hair and everything else keep the shadows they had.

## Consequences

- A brim's shadow fades across a cheek; a nose's on the far cheek stays a line where the nose
  itself hides the cheek, as it should.
- 1.2 cm, the first value tried, could not be told from none at a portrait's distance; 10 cm
  washed the face's own shadows out.
- Eight texel loads more on skin's pixels, a few per cent of a frame at most with a face close.
- A face in the 19 fixed shots is a few pixels: the baseline moves by those.
