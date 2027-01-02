# 0659 — She is mirrored in streaks, not in islands

Status: accepted (2027-01-02)

Summary: in a match the seven looks that stand in for the ripples too fine for the sea's mirror reach as far as those ripples lean (`SPREAD_STEP` in `ocean.wgsl`), a mirrored ray that just misses her is spread too, from where it meets her lines (`beside_her`), and she is believed by the share of the looks that land, a look that lands nowhere weighing as the dark; at dusk her lit side lay on the sea in flat orange islands with coastlines, like oil

Changes: revises 0633 (how far its looks reach, what becomes of a ray that misses, how the share is believed) and 0635 (how much of her worked-out side stands in)

## Context

All four reports of reviews 98 and 99 named it among the worst that is left: "hard-edged brown blotches like mud or oil",
"flat brown patches with hard, map-like edges". Painted by what each ray found, on the ferry at dusk, the picture of her
was believed wholly or not at all:

- **A ray that missed her took no looks.** One that met her by a hand's breadth took seven. The edge between was a cut.
- **The looks reached too short.** They ended at 0.9 of the lean that the ripples left out have on average.
- **The share that landed was hardened**: under 0.4 nothing, over 0.8 all of it.
- Her worked-out side, which was to soften that edge, is dark paint (`HULL_PAINT`), and she is cream in full sun.

## Decision

1. **A ray that misses is spread as well**, about the place where it meets her lines. Some of the ripples in that pixel
   still send theirs to her.
2. **The looks reach 1.5 times the average lean**, by steps of half of it.
3. **She is believed by the share that lands**, eased from none to all. `SPREAD_LANDS` is gone.
4. **A look that lands nowhere weighs as the dark** in their mean. Without it one look of seven at a lamp came back as
   bright as the lamp, and the night sea was strewn with sparks.
5. **Her worked-out side stands in for the looks the picture did not answer**, and no longer for those it did.
6. **The intro film is drawn as before**: it takes none of these looks.

## Consequences

- **Blind review 100**, two reviewers, 14 new pairs on six ships at dusk, by day and at night, a seed nothing was tuned on:
  **21 of 28**, realism 5.61 for 5.11. That is the bar itself, three in four, and not over it. The bar was told as 24 of
  32; only 14 moments differed enough to be judged, and it was set at 21 of 28 before any verdict.
  - The ferry at dusk gained most, 5.5 for 4.0 and 5.25 for 3.75. Five of the seven picks lost are of three pairs that
    both reviewers called near ties.
- **What it still lacks**, by both: her mirror is a patch with a readable edge yet, and along the freighter it ends in a
  faint upright seam where her outline ends. Main has a weaker one there.
- **It costs 0.14 to 0.15 ms** where the sea beside her fills the picture: at the tug's bow the whole GPU takes 6.43 and
  6.45 ms for 6.28 and 6.31, at 1920x1080, `--alone`, both orders. By a swimmer's eye the two orders disagree (12.51 for
  12.07, then 11.46 for 11.75), so nothing is claimed there.
- From frame to frame the lower half of the picture jumps as much as before, or up to 9% less where she is mirrored most.
- Five looks change, all by her mirror alone: `titanic-menu`, `titanic-outside-sinking`, `titanic-crowd`, `titanic-night`
  (2 pixels) and `steamer-late`, where orange scraps are gone.
- What is mirrored and is not her, such as a berg or a raft, still ends in a cut where a ray misses it: the sea has no lines
  of it to look about.
- 0633 warned of flecks from over the Titanic and of rings by the steamer, which loose belief had made. Both were filmed
  again, by day, from high and from low: none.
- **Two rounds on the water at her side were lost before this** and are not merged:
  - Review 98, its comb of teeth traded for low lumps of froth: 8 of 24, 4.94 for 5.29. The sea then met her in a clean
    cut, which was worse (`attempt/hem-of-lumps`).
  - Review 99, a lip of froth and torn bursts: 17 of 32, 5.55 for 5.56. By day 12 of 16, at dusk 5 of 16: thin froth in a
    low sun was flames (`attempt/bursts-on-her-side`). Froth painted on a flat plate has no depth, however it is torn.
