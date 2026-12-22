# 0004 — Interiors: rendering layers and one room probe

Status: accepted (2026-12-05); revised by 0017, 0036, 0045, 0152

Summary: Interiors: rendering layers and one room probe

## Context

A ship's rooms are lit by her lamps and what comes down a hatch, not by the sky: the
Unity version kept the sky out of them with HDRP rendering layers (`MatchView.Inside`)
and an indoor volume, and gave smooth faces in the eye's room something to mirror with one
box-projected reflection probe (`EyeReflection`), as without it a mirror, a pane or brass
showed black. Shoal's ambient is analytic (sky radiance + SH irradiance): no environment
map at all, so indoors (sky × 0.0003) every metal was black.

## Decision

1. **Rendering layers.** `DrawItem`, `SkinnedItem` and `LocalLight` carry `layers` bits
   (`LAYER_OPEN_AIR`, `LAYER_INSIDE`). The sky's ambient reaches `LAYER_INSIDE` at
   `Lighting::inside_sky` (Unity's 0.0003); a light lights only the layers it shares. The
   bits ride in the free fourth column of the instance's normal matrix.
2. **One room probe**, not a probe grid: `Renderer::set_room_probe(RoomProbe)` and
   `refresh_room_probe(items, light)`. The capture runs the frame's own shadow, depth and
   lit passes from the room's eye point into a 128² cube (separate submits, one per face;
   one sun cascade fitted round the room; no SSAO), stores absolute luminance (the frame
   pre-exposes it when it samples), box-downsamples its mips and GGX-prefilters six
   roughness levels. It lights only `LAYER_INSIDE` specular, box-projected onto the room
   with a 0.25 m fade, as Unity's did. The game decides when to refresh (Unity: on entering
   a room, then every 4 s).
3. **The sea's excluder** (HDRP's water exclusion in Unity): `LAYER_NO_SEA` marks her
   inside, open wells included. The depth prepass writes an R8 mask from the nearest
   surface's bit and the ocean discards where it is set, so the sea's surface never cuts
   across her rooms and holds. No stencil: the depth buffer stays Depth32Float for
   reverse-Z. It is a bit of its own, not `LAYER_INSIDE`, because an open well is under the
   sky yet holds the sea off (Unity's `Cover`).
4. Diffuse ambient indoors stays near zero, as in Unity: lamps and their cube shadows carry
   the room.

## Consequences

- Capture costs 2–4 ms on the RTX 5070 Laptop (lamps example), so it is spread over frames
  when the eye enters a room or is done on a loading beat; never every frame.
- The cube is the world mirrored in Z (right-handed capture views); `probe_reflection`
  undoes it on lookup.
- A probe captured below her waterline is not masked: its faces would show the sea's
  surface across the room. Probes are for rooms the eye stands in, above water in play.
- Open decks still mirror only the analytic sky; a sky cube map is a later step if the
  sea's reflections in her paint need it.
