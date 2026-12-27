# 0566 — What was written twice has one home

Status: accepted (2026-12-27)

Summary: What was written twice has one home: `shoal_render::bind` says a bind group's layout and entries a line each (`bind::FRAGMENT.texture(4, D2)`, `bind::view(0, v)`, `bind::group`); one `CueKind` and `Ground` (`drawing::sound_cue`), which `game/sound` plays as they are, no longer matched by name; `swinging::Rack` swings what hangs aboard, her lamps and her hinged things alike (`Hangs`); `Fittings::sorting` and `inside_room`; `bodywork::half_threads` beside `threads`; a pure refactor

## Context

A search of the workspace for repeated blocks found few, but some of them large:

- Every pass of the renderer spelt out its bindings as wgpu's structs: 55 layout entries and 130
  group entries of 4 to 11 lines, and in ten files closures of the same four names to shorten them.
- `CueKind` was two enums of 34 and 35 names, in `drawing` and `sound`, and a cue passed from one
  to the other by its name as a string. A kind in one and not the other compiled, and was silent.
- Her lamps and her hinged things ran the same frame (her motion felt, those near the eye stepped,
  the others hung still 48 a frame) in two files.
- Ten files of her fittings sorted her rooms, and nine found whether a room is indoors, by the
  same lines.

## Decision

1. **`shoal_render::bind`.** Who sees a binding is a constant (`VERTEX`, `FRAGMENT`, `BOTH`,
   `COMPUTE`) and what it is, a method: `uniform`, `stepped` (from an offset the pass gives),
   `storage`, `written`, `texture`, `texels` (no sampler), `depth`, `image`, `sampler`,
   `comparison`. A group's entries are `whole`, `part`, `view` and `sampler`. No pass writes a
   `BindGroupLayoutEntry` or a `BindGroupEntry` of its own but `ripples`, which numbers a list.
2. **One `CueKind`**, `drawing::sound_cue`'s, for `sound` depends on `drawing` already. `Hurt`,
   which the mix makes of a blow, is in it. `readings::cue_of` cannot fail.
3. **`swinging::Rack<T: Hangs>`** holds the frame; a hinge and a lamp say how each steps, settles
   and stands.

## Consequences

- About 1,300 lines fewer; the sim is not touched, and the looks are the same to the pixel.
- A new binding is one line in the layout and one in the group.
