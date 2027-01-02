# 0657 — The sea has waves of every length, and breakers that age

Status: accepted (2027-01-02); revised by 0664 (the chop of 1 to 6 m, how folded a crest breaks)

Summary: a match's sea draws waves of 6 to 16 m, of which the 160 largest left out nearly all under 11 m (`CHOP_WAVES`: 240 more, drawn by a lot weighted by their steepness), which the CPU sums too; gusts come down to cat's paws of 8 to 25 m; a crest breaks on its front, torn into bars across the wind, and the simulation's foam is raised by the same rule (`CAP_FRONT`), so what breaks is what leaves foam; that foam ages for 7 s, from dense to lace to a veil, over water paled by the air beaten into it

Changes: revises 0033 (which waves are shared, and how many), 0613 (the gusts, what breaks and what it leaves), 0632 (how far off the near ripples go on)

## Context

Reviewers of the last rounds had named the same faults: a rounded swell with hair on it, breakers that were an oval of
cotton or of worms laid on the wave's back, and foam with no life.

- **The sea had no waves of 6 to 11 m.** The first cascade keeps its 160 largest waves, so that the CPU can sum them, and by
  height the swell wins every place. Of the slope the wind gives waves of 6.2 to 11 m, none was drawn; of 11 to 32 m, all.
- **What broke and what left foam were two rules.** The shader drew white where the face folds now; the simulation foamed by
  another threshold, so foam lay where nothing had broken, and much that broke left none.
- **A crest was white wherever it folds**, front and back alike: an oval.
- **The lace had one cover until it went**, so a patch of it was worms from its first second to its last.

## Decision

1. **240 more waves are drawn by lot**, each as likely as it is steep (Efraimidis and Spirakis). By rule the steepest
   would all lie at the cascade's short end; by lot every length has its share. What is dropped still lends its height to
   its nearest.
   Drawn of each length now: 0.98, 0.91, 0.99 and 1.10 of what the wind gives (16 to 32, 11 to 16, 8 to 11, 6.2 to 8 m).
2. **Gusts are patches of 8 to 25 m too**, and the waves of a metre or so feel them by 0.6 of what the ripples do. They go
   from 0.6 to 1.15: up to 1.6 the ruffled patches were pale flecks, and down to 0.4 the slicks toward the sun were
   white blobs.
3. **A front breaks sooner than a back**, by the slope it falls down the wind with, and is torn into bars across the wind.
4. **One rule breaks and foams**: the simulation takes the same `CAP_FRONT`, and `shader_numbers` holds the two alike.
5. **Foam ages.** Its trace fades over 7 s where it did over 3.5. Young it is dense; then lace, in streaks down the wind;
   then its strands soften, a film closes between them and half of it is seen through. The pale water under it is wider
   than the foam and outlives it.
6. **The near ripples go on to 6 cm a pixel** in a match. It shows no gain that I could see or measure; it is as reviewed.
7. **The intro film keeps its sea** (`chop_waves: 0`, `FILMED_GUSTS`, `FILMED_FOLDS`): its shots were framed on it.

## Consequences

- Four blind reviews against the build of ADR 0656, two reviewers each, 16 new pairs a review, the bar of 24 of 32 set
  beforehand. Each that missed it named what the next mended:

  | Review | What was new in it | Picks | Realism |
  |---|---|---|---|
  | 92 | the waves, gusts from 0.4 to 1.6 | 19 of 32 | 5.33 for 5.19 |
  | 93 | one rule for what breaks and foams, the air under it, gusts to 1.3 | 20 of 32 | 5.33 for 5.30 |
  | 94 | foam that ages, gusts from 0.6 to 1.15 | 22 of 32 | 5.52 for 5.19 |
  | 95 | its last lace thinner and softer: this | **25 of 32** | 5.61 for 5.17 |

  It is a narrow win. In 95 both picked it in 12 of 16 scenes and main in 3: foam by her side at dusk that came out as a grey
  dome, orange lace near the eye, and a swimmer's sun path.
- A first layout of 94 was thrown away before anyone judged it: the slicks gathered the sun into blobs (item 2).
- **The same waves had been tried before and had shown no gain** (`attempt/sea-chop`). They pay since TAA keeps short waves
  (ADR 0655).
- **The cost**: the sea's pass from a deck 3.10 to 3.14 ms for 2.92 to 2.95, the whole GPU 6.28 to 6.30 for 6.08 to 6.11, at
  1920x1080, `--alone`, both orders. What floats sums 400 waves where it summed 160: no difference on the CPU that averages
  over 20 readings show, on the Titanic.
- The CPU's face is 5.0 cm rms off the drawn one, as the finer cascades are left out (4.7 in ADR 0033). The match's own water
  is not touched.
- White covers 0.8% of the sea by day, where it covered 0.24%.
- It flickers a little less: 0.287 of the contrast for 0.291, less in 27 of 36 scenes.
- Eight looks change, each opened beside the old.
- The film's rocket shot differs by 2 levels at most in 141 pixels. It comes with `ocean.wgsl`: with main's in this build
  there is none. Every new term is nought in a film, so I take it for rounding in sums that the compiler now orders
  otherwise.
- **What both reviewers of 95 still name**, worst first: ripples combed one way, like hair; foam that is flat, with no thick
  front; dull, opaque water at dusk; rounded crests that throw nothing; glints of one size in a patch that ends abruptly.
