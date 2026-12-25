# 0368 — The film has a lens, a light and a grade of its own

Status: accepted (2026-12-23); revised by 0430, 0536

Summary: intro film, a cinematographer's camera: `Lens` (depth of field by an f-number and a focus pulled between points and people, a shutter's streaks), a fixed EV, a key light, a CDL grade, her lamps' share by the second, 2.39 bars; `--studio` films single shots as the reel is written

Changes: extends 0344

## Context

The intro (ADR 0344) was drawn by the match's own eye: metered, everything sharp, lit by the
starlight and whatever lamps stood by. It showed what happens and gave nothing to look at. The
owner asked for it "as good as an AAA game".

## Decision

1. **A shot says how it is shot** (`looks` in the reel, `intro/looks.rs`), each entry falling back
   on the film's own and then on the game's night: an EV100 instead of the meter, a key light
   (`Lighting::key`, a second sun with its colour, width and shadows), an ASC CDL grade under the
   tonemap, bloom, vignette, grain, the stars' and the mist's strength, how murky her water is.
2. **Its lens is a pass between TAA and the meter** (`lens.rs`, `lens.wgsl`): a circle of
   confusion from the f-number, the focal length the angle gives and the distance focused on, near
   and far gathered apart, discs squeezed as an anamorphic's; a shutter open 1/48 s, two frames of
   motion at most. Focus is a list of pulls to metres, a point, or a seat's eyes, so it follows
   whoever walks. A match has no lens, and pays nothing for it.
3. **Her lamps are ridden by the second** (`mains`): a shot dims, trips and kills them over what
   the match leaves them; her windows, wells and glow on the sea go with them. Her furnaces are
   ridden apart from them (`fires`): the sea puts them out while the lamps still burn.
4. **The Milky Way has a filmed form** (`stars_filmed`), its grain fixed on the sky in powers of
   two and blended: grain sized by the pixel streaked under a zoom. Its dust lies in lanes, its
   faint stars come up nearer the bright, and the sea mirrors them. A match's sky is as it was.
5. **What cuts in is whole on its first frame.** A clip that opens a shot takes `over: 0`.
6. **`--studio FILE`** keeps one game open and films `SHOT FOLDER [S | S..S]` lines as they are
   written to FILE, reading the reel anew for each: a still in seconds, not a run of the film.
7. What a clock's hands, a face or a flash show is lit by the shot's own `lamps`, spots or globes.

## Consequences

- A light set for one frame is wrong for a moving one: judge a shot by its frames in a row.
- An EV is lower for brighter. A shot that crosses her lamps' failure needs one for both.
- The looks (`docs/tools/looks.md`) hold a match's picture, which none of this may change.
