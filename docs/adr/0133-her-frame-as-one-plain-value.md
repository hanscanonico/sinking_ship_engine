# 0133 — Her frame as one plain value, applied to the renderer in one place

Status: accepted (2026-12-13)

Summary: Her frame as one plain value: `Dressing::frame` makes, from one placing (`her_frame::Placed`, made once by `Play::her_frame`), her items, her lights (`Lit`), the dry boxes and her hull afloat as a `HerFrame`, which `her_frame::apply` writes to the renderer in one order for the window and the shot alike (a still lighting the eye's fill after her sinking's lights, as before); `Dressing`'s fields its own, its per-frame chain gone; tested on the CPU; a pure refactor in a shot

Changes: revises 0060 (item 1: what `Dressing` offers)

## Context

`Dressing` (ADR 0060 item 1: what one ship draws) was shallow. Its eleven fields were public,
and a frame of her was a chain of its methods (`drawn`, `light`, `swing`, `dry_boxes`,
`hull_afloat`) that `Play::scene` and `Play::hold_the_sea` called in one order and the dev
`--shot` in another, safe only because the renderer's setters are sticky. Her placing
(`MatchView::placed`) was made again by each caller: in the scene, in `hold_the_sea` and in
keeping the free eye over the sea. `Play` reached into her railings and paints to break her
railings and into her lights to tick them; the shot reached into her fittings, swinging and
lights to log their counts. Nothing tested her frame on the CPU. ADR 0126 made her lights one
plain value (`Lit`) and said this change would consume it.

## Decision

1. **`Dressing::frame(&Placed, &Asked, items) -> HerFrame`** makes her whole frame from one
   placing: her items in the order they were drawn (her body while drawn whole, her fittings,
   her railings, her lights' items, her hinged things), her lights (`her_lights::Lit`), the
   sea's dry boxes cut from her hull and her hull afloat (none once she has parted). `HerFrame`
   is a plain value (`client/src/her_frame.rs`), as the sinking view's `Frame` is.
2. **`Placed`** (moved to `her_frame`) is her placing for a frame: her ship matrix, her
   sinking's window half (`SinkingShow`, no renderer), the shown ticks (`Between`) and whether
   her body is drawn whole. `Play::her_frame` makes it once and builds her frame from it, the
   seats' figures after her items; the window and the shot both go through it.
3. **`Asked`** is the rest a frame asks: the eye, the sun, her mains, night, her panes lit,
   the frame's pool and its `Moment`: the window's, `dt` after its last, or a still's, the
   eye's fill faded in whole and lit after her sinking's lights (ADR 0126: as before).
4. **One adapter, one order: `her_frame::apply(r, &frame, beside, &mut lighting)`** writes her
   glows, her long glow and the day's rooms (`her_lights::apply`), the dry boxes, the hull
   afloat, then every local light, hers with `beside` (her sinking's) in the order the moment
   gives (`HerFrame::lights`). `Play` and the shot call it once a frame, after her sinking's
   frame; neither calls a renderer setter of hers itself. `Play::scene` and
   `Play::hold_the_sea` are gone.
5. **`Dressing` keeps its fields to itself** (eleven public fields to none). Besides `frame`
   it offers `tick` (her power at each tick shown), `break_railings` (the window's, before her
   frame), `dry_boxes` (for the eye kept over the sea, which moves the eye before her frame is
   made) and, in a dev build, `log_counts`; `drawn`, `light`, `swing` and `hull_afloat` went,
   and `free` is its own.
6. **Tested on the CPU** through `Dressing::frame` (`her_frame::tests`): her body drawn whole
   only while her sinking draws none of it, the frame's lights those `her_lights` gives, no
   hull afloat once she has parted, the window's frame and a still's alike, and where each
   lights the eye's fill.

## Consequences

- A pure refactor in a shot: the same items in the same order, the same lights and ids, the
  same materials, the same floats in the same order; the looks' baseline is to show no change.
- In the window, two things happen at another point of the frame. Her glows and the day's
  rooms are written after her sinking's frame rather than before it: the renderer reads
  neither until it draws, and her sinking's frame reads neither, so no pixel moves. Her
  sinking's plan is taken in before her placing (`SinkingView::take_plan`, split off its
  frame, which still takes it where nothing did, as in a shot): her dry boxes and hull afloat,
  cut from that one placing, see the plan from the first frame a match is shown, as they did
  when they were placed after her sinking's frame. So do her items, lights and swinging things
  on that frame, which waited a frame for it: in a replay opened past her parting her fittings
  stand on her pieces from its first frame, not her whole ship's, and what swings aboard feels
  her pieces' motion a frame sooner.
- Keeping the free eye over the sea still places her once before her frame (the eye it moves
  is the one her frame is made for): two placings a window frame, from three; one a shot.
- `SinkingView`'s `matrix_along`, `piece_along`, `piece_count` and `track` went: `Placed`
  reads her sinking's window half, which has them. A test opens a parted freighter: her
  first frame's dry boxes are cut from her pieces, and her hull afloat has her track.
- Revises 0060 (item 1: what `Dressing` offers, and the shot's own order for her).
