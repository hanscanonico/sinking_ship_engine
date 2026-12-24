# 0498 — A front runs on in tongues

Status: accepted (2026-12-25)

Summary: A flood's fast front runs up to 26 cm further on in some places than in others, in tongues that go on as it runs (`tongue` in `flood_spray.rs`): its laid mesh is pushed along its way by place alone (`FloodMesher::run_on`), so it neither parts nor folds, less and less before a wall, and its spray leaves from the tongues; 31 of 32 blind, where bays cut out of its edge got 2

Changes: extends 0487 (it heaps up behind its edge) and 0477 (its edge throws drops, now from the tongues)

## Context

A front met the floor along a nearly straight line, as its mesh ends at the field's columns. Reviewers called it the
edge of a rug or a rolled carpet, round after round.

## Decision

- What is laid is moved, not cut. A front's columns and the three before it, still dry, are pushed as one: with fewer,
  the front folds over its own foot, and shows black slits.
- The push fades out over the open columns before a wall, as some walls are thinner than a tongue is long.
- A tongue is a function of place, drawn long along the flow, so that it lasts as the front runs through it.

## How it was judged

Three builds against main, on two views used to tune and two not opened (the freighter's hold, a second run in
the corridor):

- **Bays cut out of the edge in the shader**, with the heap standing back in them: 2 of 32, realism 4.5 against 5.9.
  Holes, bare patches and an edge like a stencil's. Both reviewers liked the outline and not the cutting.
- **Pushed in the vertex shader**: seen by me alone; it folded, and ran 34 cm ahead of where foam has a picture.
- **Pushed in the mesher**: 31 of 32 (15 and 16), realism 5.9 against 5.0; 16 of 16 in the two views not opened.

The fade before a wall and the box round what is pushed came after, and change no picture but by its grain.

## Consequences

- It costs the processor 38 us a deck at the median and under 1 ms at worst while a front runs, 10 us otherwise.
- A tongue is as thick as the rest, and may look like dough or like cut paper. No thin sheet runs ahead of it yet.
