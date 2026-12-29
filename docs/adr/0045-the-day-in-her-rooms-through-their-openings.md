# 0045 — The day in her rooms through their openings

Status: accepted (2026-12-07); amended 2026-12-07; revised by 0072, 0138, 0152, 0153, 0200 (a box out to her shell), 0564 (a floor partway up); extended by 0533 (told low wall from deckhead, for water), 0606 (looked for among its cluster's rooms)

Summary: The day in her rooms through their openings

Changes: drops the pane spots 0034 kept; revises 0004 items 1 and 4 (room radiosity)

## Context

Her rooms got no light from the day but through her glazed panes: `daylight.rs` stood a soft
spot at each of the 24 panes nearest the eye (ADR 0034's `WindowDaylight` glue). A face inside
her (`LAYER_INSIDE`) took the sky's SH irradiance times `Lighting::inside_sky` (0.0003, ADR
0004), the room probe's irradiance where a probe is set (ADR 0036; the client sets none), the
screen's bounce at High (on screen, within 4 m, none on a still's first frame), and her lamps.
So an open doorway, a stairwell to the sky or a companionway let nothing in, and a room had no
ambient light of its own: from the tug's towing deck (`tug-deck`) her open casing door was a
black void round one lamp's dot in broad day; the trawler's fish hold (`trawler-hold`) was lit
by its lamps like a cave, the upper half of its planking black. The Unity HDRP version had this
from Adaptive Probe Volumes and baked GI, and a reflection probe per room. The indoors' exposure
limits (`dusk::INDOORS_EXPOSURE`) are unused: the meter is the frame's own (ADR 0002).

## Decision

A room's light is worked out every frame from her layout and pose, HDRP's probe volumes a room
at a time: each room a box with an irradiance of its own (an L0 radiosity, leaning toward the
deckhead) and its openings as rectangles of light read per pixel, all linear in the sky's SH so
the day, her pose and her lamps change it the next frame with nothing baked.

1. **The engine** (`shoal_render::rooms`, `shaders/rooms.wgsl` appended to `pbr_source`, frame
   binding **33**, a 16.4 KB uniform). `Renderer::set_rooms(&[RoomLight], &[Aperture])`, kept
   until replaced, at most `MAX_ROOMS` 32 and `MAX_APERTURES` 128. A `RoomLight` is a box in the
   world (`place`, `half`) and its lining's mean `albedo`; an `Aperture` a rectangle (`corner`,
   `along`, `up`) letting light into one room, `through` of it, from `Beyond::Open` (the open
   air) or `Beyond::Room(k)`. On the CPU, each frame (`rooms::work_out`):
   - an opening onto the open air shines `through × sh_irradiance(out) / π`: the sky's
     irradiance on a face looking out through it over π (the frame's `air_sh`: the sky, its
     clouds, the sea's light under the horizon), so a doorway shows the horizon's light, a hatch
     the zenith's, and a tilted one as she heels;
   - each room's own light coming in, Φ: the sky through its openings (`A × through ×
     sh_irradiance(out)`), the sun through those facing it (`sun_color × A × through ×
     max(out·l, 0) × SUN_IN × (1 − SUN_CLOUD_DIM × cloud_cover)`), and the frame's
     `LAYER_INSIDE` lights inside its box (+`LAMP_MARGIN`), a point's flux 4πI and a spot's over
     its cone: her lamps as her mains have them (ADR 0042), so a room goes dark as they fail;
   - its lining's radiosity as an integrating sphere's, `M = ρ Φ / (S (1 − ρ))` (S its box's
     area, ρ at most `ALBEDO_MOST`), then one step carried on through each doorway between two
     rooms (an opening onto a room shines `through × M_room / π`, its flux `A × through × M`
     into the next).

   As the sky's coefficients are on the GPU only, every radiance is handed to the shader as nine
   weights over them and a colour of its own (the sun's and the lamps'); the lit pass takes the
   dot product. A face inside her (`pbr.wgsl`, `clear.wgsl`'s water and glass) looks for the box
   it lies deepest in from `ROOM_PUSH` off its face (so a wall is in the room it faces), within
   `ROOM_MARGIN` past it, its weight rising over `ROOM_FADE`; there it takes
   - **diffuse**: the radiosity times `1 − BOUNCE_LEAN n·up` (the floor takes the light, the
     deckhead sees the floor) plus, for each of the room's openings, its radiance times the
     rectangle's vector irradiance dotted with the normal (Lambert's polygon formula, each edge
     by Hill and Heitz's fit of θ/sin θ: the light's falloff and cosine come from where the face
     stands, so the floor by a doorway is lit nearly as the deck outside and the far wall
     dimly), along GTAO's bent normal, in place of `sky × inside_sky`, mixed in by the weight;
     the screen's bounce and GTAO lie over it as over the sky's (ADR 0036), the room probe over
     both where one is set;
   - **a rough specular**: the same along the reflection over π, as `env`, in place of the dimmed
     sky; the screen's reflections lie over it as before.

   An opening is open on the room's side only (from the box's middle's side of its plane), and is
   placed on the wall's far face, so a doorway's reveal is lit by it.
2. **Her rooms and openings** (`drawing::room_daylight`, built once with her fittings): each
   room of her layout in a cell that is not an open well, its box `eye_reflection::box_of`, its
   albedo its lining's paints (`room_lining`) by their areas (`room_daylight::albedo`, a table);
   and its openings from what is drawn: her **doorways** (`door_fittings::doorways`, either face's
   room, or the open air where no room is and the cell is none or an open well; a watertight
   door's shut as `doors_shut` slides it), her **panes** that show the day (the glass, `through`
   `window_daylight::THROUGH`, shut under the sea or its room's water as before), and her
   structure's **openings in a deck** (hatch, stairwell, skylight vent of `VENT_LEAST` or more,
   an open top between two cells) where no deck or cover is drawn over them (the fish hold's
   hatch is under its tarpaulin, so it lets nothing in); one built shut opens when the pose has
   it given way. An opening onto the open air lets nothing in once its middle is under the sea.
   Each frame `show(pose, eye)` gives the `MOST` 32 rooms nearest the eye within `REACH` 30 m and
   the largest `MOST_OPENINGS` 12 of each open at that pose; the client (`daylight.rs`) sets
   them on the piece of her each room is on. A shot with no match shown sets none.
3. **The pane spots are gone**: a pane is one opening among the rest, and its light is the sky's
   through it, not `window_daylight::nits`'s overcast constant. Up to 24 fewer local lights a
   frame.

Tuning constants (the lead tunes on the GPU): in `rooms.rs` `SUN_IN` 0.6, `SUN_CLOUD_DIM` 0.6,
`ALBEDO_MOST` 0.85, `LAMP_MARGIN` 0.3 m; in `rooms.wgsl` `ROOM_MARGIN` 0.3 m, `ROOM_FADE` 0.2 m,
`ROOM_PUSH` 0.1 m, `BOUNCE_LEAN` 0.3, `ROOM_DAYLIGHT` 1, `ROOM_BOUNCE` 1; in `room_daylight.rs`
`MOST` 32, `REACH` 30 m, `MOST_OPENINGS` 12, `SIDE` 0.4 m, `SIDE_HEIGHT` 1 m, `VENT_LEAST`
0.3 m, `COVER_NEAR` 0.1 m, and the paints' albedos.

## Consequences

- Cost: on the CPU, a frame's rooms and openings (a few hundred box tests and the lamps sorted
  into rooms) and one 16 KB uniform write at most. On the GPU, only fragments inside her: the
  room search (up to 32 boxes, three dot products each, stopping once inside one by more than
  its margin) and per opening of the room (12 at most, typically 2 to 6) four normalisations, four
  edge fits and a 9-term SH dot: roughly 0.5 to 1 k ALU a pixel, estimated 0.1 to 0.2 ms at
  1080p with a room filling the screen on the target laptop GPU, none in the open air (a branch
  on the layer bit). Less the 24 pane spots in the light clusters.
- Every look into her changes: rooms with an opening onto the day are lit through it (by
  day), every room by its lamps' bounce (its upper walls and deckhead no longer black); doorways
  seen from her deck show a dim lit room. The open air is unchanged: no outside face reads the
  rooms, and a shot with no match (`titanic-menu`) sets none.
- The rooms are boxes: an L-shaped room or one whose box takes in a wall is lit through it;
  light through an opening is not shadowed inside the room (a pillar casts none of it), and an
  opening is taken whole even where part of it is under a face's horizon (Lambert's formula on
  a rectangle clipped by no plane). The sun's patch through a doorway is the cascades' as before;
  only its bounce is new, and it is not shadowed outside (`SUN_IN` stands in).
- Only one step of light goes from room to room: a cabin two doors from the deck gets only its
  lamps. Rooms past the 32 nearest keep the old near-black ambient (they are far, and their
  fittings far-culled).
- Openings the hit makes (gashes, torn faces) are not in her layout's structure and let no day
  in; a flooded room's water lies under its light as a floor would.
- Deterministic: a function of her layout, the pose, the eye, the frame's light and lamps.
- Tested on the CPU: the uniform's layout and size, an opening's radiance against the sky's
  irradiance looking out, the integrating sphere's radiosity, the sun only through openings facing
  it, lamps lighting their own room, a doorway carrying a lit room's light to the next, shut and
  stray openings left out, grouping and caps, a turned room's frame, determinism; the lining's
  albedo; naga validates `rooms.wgsl` with `pbr`, `pbr skinned` and `clear`; FXC compiles it
  on WARP.

## Amendment (2026-12-07, seen on the GPU)

- `ROOM_BOUNCE` is 0.5: a room's box takes no account of the machinery and furniture in it, and
  an integrating sphere's ρ/(1−ρ) over-lights a cluttered room (the Titanic's engine room went
  flat and sepia at 1).
- A doorway opening onto a room lit only through itself, seen from a sunlit deck (`tug-deck`),
  still reads black: its walls are some seven stops under the sunlit bulkhead beside it, under
  the tonemap's floor at the open air's exposure. From its threshold the room reads lit, green
  walls and the sun's patch. That is the light as it is, not a fault; a local exposure (not
  done) would be what lifts it.
- A doorway open through several decks (the Titanic's rooms 900/907 and 953, 8.7 m) is clipped
  to the height the rooms it joins share.
