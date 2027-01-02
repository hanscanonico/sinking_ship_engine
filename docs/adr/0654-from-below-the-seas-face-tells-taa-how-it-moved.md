# 0654 — From below the sea's face tells TAA how it moved

Status: accepted (2027-01-02); revised by 0655 (what TAA follows on the sea from above)

Summary: with the eye in the open sea the pass that draws its face writes how far each place of it moved since the frame before, in the picture, over the scene's motion (`face_moved` in `under_sea.wgsl`): by its waves, whose displacement of the frame before is kept (`OceanSim::was_view`), by the stream, and by her wash, which goes with her; TAA followed the camera and the stream alone there, and foam from below was combed and smeared; what hangs in that water is flakes of every size in swarms, tinted by it, few and soft near the eye (`snow`), and its murk drifts in thicker and thinner (`murk`)

Changes: revises 0647 (what TAA follows with the eye in the sea); revises 0615 (what hangs in the water); extends 0037 (the sea's face from below writes its own motion)

## Context

- Blind reviewers have called foam from below "combed", "sliced" or "interlaced" on and off since ADR 0642. It was taken
  for how the foam's picture is read where the face lies along the look.
- The first frame after the camera cuts has none of it: the foam there is whole, and it combs over the next three. TAA
  makes it. ADR 0647 told it how deep the face lies, so that it followed the camera and the stream, but not the waves. Where
  one lifts the face by a centimetre in a frame, that is rows of the picture to a look along it.
- The motes were as many everywhere, white, sharp and all of one size.

## Decision

1. **The waves of the frame before are kept**, one copy of their displacement a frame, and the face's water is looked up
   in both. Foam lies on that water, so its motion is the foam's.
2. **Her wash is taken from the stirred window alone** (`wakes_at`). Her bow's own wave, which costs five noises, is hardly
   anything there beside it.
3. **The pass writes that motion itself**, as a second target, where its alpha is 1. TAA reads it as any item's. The depth
   below 0 in the picture's alpha is gone.
4. **Flakes, not motes**: eleven depths of them, a size each in metres, blurred near the eye as a lens does, drawn out by
   how fast they go by, lit by the day and by the sun where she lets it by.

## Consequences

- Blind review 85, of flakes alone, against the build of ADR 0653: **lost, 18 of 32**, realism 5.41 for 5.48. They won where
  few and faint, and lost where thick and cream ("falling snow") or with ghosts after them. They are fewer, dimmer and
  tinted by the water since. That was seen in 3 of 36 scenes, too little to be judged alone. The first are kept on the
  branch `attempt/snow-too-bright`.
- Blind review 86, of this, two reviewers, on new moments picked by difference alone, the bar of 24 of 32 set beforehand:
  **32 of 32**, realism 5.52 for 4.72. By day and at dusk, on six ships.
- The lines across the foam, as the second difference from row to row in the scene they were found in: 6.02 before, 4.69
  after.
- From frame to frame the picture changes 17% more, as the foam moves with its waves and no longer lags. With each block
  of 12 pixels moved to where it fits best, what is left is 2.92 levels for 2.87, and the contrast 4% more: it moves more
  and does not flicker more.
- Tried and lost: a shorter memory for the face, as the sea from above has (`TAA_SEA_KEEP`), which combed less and
  flickered more; and the foam read by how the drawn face lies, which cost 0.95 ms and was not to be seen.
- Also lost since ADR 0653: the window's edge with smooth ripples (review 84, 8 of 32: one size of ripple, a small tank;
  `attempt/window-smooth-ripples`).
- Cost, at 1920x1080 with the GPU to itself, four runs of each in both orders: the pass for an eye in the sea goes from
  7.40 to 7.92 ms, nearly all of it the flakes. A swimmer's eye over the water costs the same: 11.78 ms a frame before,
  11.77 after, the copy of the waves in it.
- The intro film is the same in every pixel of the eight shots there is a kept film of.
- The sea from above still follows the camera and the stream alone, with the shorter memory for it. The waves of the
  frame before are there for it now.
- Still named by both: foam from below is a flat, pale decal with no bubbles hanging under it; the sky through the face is
  flat cut-outs with dark or coloured outlines; the face beside the window is smudged; the bubbles along her side are
  brushed on; the water and its shafts are too even.
