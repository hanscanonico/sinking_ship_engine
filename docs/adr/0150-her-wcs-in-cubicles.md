# 0150 — Her WCs in cubicles

Status: accepted (2026-12-15); revised by 0151 (a lone WC facing a doorway)

Summary: Her WCs in cubicles: each WC stands between two partitions 6 cm thick and 1.8 m high (`wc_partition` boxes in her data, the furnisher's own, drawn and solid as her walls), standing out 1.2, 1.0 or 0.9 m from the wall, cubicles flush in a row; where none fits a WC stands alone 0.7 m off any other, with 0.5 m clear before it in a shallow lavatory; the Titanic refurnished; `closets_side_by_side` 36 → 0, her WCs 150 → 132

Changes: revises 0134 (WCs in cubicles)

## Context

The room checker (ADR 0148) found 36 of the Titanic's lavatories with WCs side by side, 0.4 m
apart and nothing between them. The furnisher (ADR 0134) stood up to four WCs in a row along a
wall, each 0.4 m off the last. Her lavatories were fitted with cubicles, a partition between
each WC and its neighbour.

## Decision

1. **Each WC stands in a cubicle of its own** (`Fitter::closets`). A partition 6 cm thick (as
   thick as most of her walls) and 1.8 m high stands either side of it, 0.15 m off its sides.
   The partitions stand out from the wall 1.2 m, or 1.0 or 0.9 m where the deeper does not fit,
   always past the WC's front (0.7 m). A cubicle keeps a body's lane before it, and cubicles in
   a row stand flush against each other.
2. **The partitions are boxes in her data**, named `wc_partition` (`furnishing::PARTITION`).
   They are the furnisher's own (`is_furnished`), so a refurnish takes them away with the rest.
   They are not furniture: drawn as the plain thin box that her own walls are, solid to bodies,
   and read by the checker as the partition between two WCs.
3. **Where no cubicle fits**, a WC stands alone, 0.7 m at least off any other WC (over the
   checker's 0.6 m `CUBICLE`). In a lavatory too shallow for a body's lane before it, it keeps
   only 0.5 m clear before it, as a berth cut short does (ADR 0149).
4. The Titanic is refurnished.

## Consequences

- `closets_side_by_side` goes from 36 to 0. Fleet findings: 564 → 528.
- Her WCs go from 150 to 132, in 91 cubicles and 41 standing alone. A cubicle is 0.92 m wide
  where a WC took 0.9 m of wall before, and it needs more floor before the wall.
- 13 lavatories still have no WC, as before. They are 1.2 to 1.4 m across, and their doorways'
  lanes and leaves cover what floor they have.
- `each_piece_stands_on_a_floor_clear_of_every_other_box` lets a partition stand taller than
  furniture.
