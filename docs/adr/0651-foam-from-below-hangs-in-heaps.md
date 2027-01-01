# 0651 — Foam from below hangs in heaps

Status: accepted (2027-01-01); revised by 0652 (a heap's outline, where it is struck)

Summary: near an eye in the open sea the foam over it hangs up to 2.5 cm under the face (`FOAM_HANGS` in `under_sea.wgsl`): the look climbs through its heaps in five steps and three halvings (`hangs_at`), what it strikes first hides what is behind, the sides turned to the eye are lit by the water and the bellies darker (`FOAM_SIDES`, `FOAM_BELLY`), and its rim is single bubbles instead of a line (`RIM_WIDE`); farther off, by `FROTH_NEAR`, it lies flat as before

Changes: revises 0644 (how the foam from below is lit, near the eye); revises 0645 (its edge)

## Context

- Both reviewers of ADR 0647 and of ADR 0650 put foam from below among the worst faults left: a flat cut-out with a hard,
  pale rim, like a coast on a map.
- It had one depth, the face's own, and the light let through it was greatest where it is thinnest, at that rim.

## Decision

1. **It hangs, and the look is marched through it.** A heap is as deep as its rafts are thick, with a little of its bubbles
   (`HEAPS_BUBBLED`). Two of its three pictures shape it: the finest adds cost and nothing seen.
2. **The march goes through level water**, by the look alone. By the lean of each ripple it stalled, and the heaps were
   upright columns.
3. **A heap's side is found by its own slope**, a little nearer the eye. Told from the step that struck it, whole patches
   came out flat and pale.
4. **The bubbles go on down a side.** Read at one place all the way down, they were feathers.
5. **Its rim is single bubbles, fewer and fewer.**

## Consequences

- Blind review 80, two reviewers, against the build of ADR 0650, on moments picked by difference alone, the bar of 24 of 32
  set beforehand: 32 of 32, realism 5.33 for 4.58. Six ships, by day and at dusk.
- It is steadier than what it replaces: in those films the upper half of the picture changes 2.9% less from frame to frame.
- Hung 7 cm, with a haze of bubbles round each patch, it was columns under a grey blanket. With steps alone its sides were
  terraces, and eight steps and four halvings drew the same picture for three times the cost.
- Cost, at 1920x1080 with the GPU to itself, in both orders: the pass for an eye in the sea goes from 6.69 to 6.83 ms.
  A swimmer's eye over the water costs the same: 11.76 ms a frame before, 11.79 after.
- Still named by both: a hard, dark-lined cut where a heap ends before another; lumps like fur or cloud close up, with no
  single bubbles in them; one middling grey where real foam glows at its thin edges; a woven dither over it; streaks by her
  side.
