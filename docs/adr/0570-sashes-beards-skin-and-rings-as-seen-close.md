# 0570 — Sashes, beards, skin and a held ring as seen close

Status: accepted (2026-12-27)

Summary: a bonus's sash keeps to the clothes' own outline, 4.5 mm off them, pleated and woven, under all that an arm lifts and over a skirt's belt, with no cloth coming through it but where a run or a fall folds the coat, and hardly glows; a beard lies along the jaw, thin by the ear and at its edges, its tips lagging behind a thrown-back head; flesh as thick as a finger lets next to no light through; the lifebuoy a seat holds keeps its place before its eye as she lists or the eye ducks, and another's at the eye is not drawn

Changes: revises 0510 (the sash's outline, thickness, place and light), 0496 (where one's own ring is), 0039 (light through skin), 0163 (beards)

## Context

A look at every person close up, in a match and in portraits, found four faults:

- a sash was a flat band 1 cm thick and 5.5 cm deep on the clothes' convex outline: it read as a plank stuck on the
  front and the back. Its highest place was at the armpits, where the sleeves cut it off. Its glow of 5 nits was
  a white lamp at night;
- a full beard was as wide and nearly as thick before the ear as at the jaw, ended there in an edge, and stuck out from
  the chin as a stiff lump with the head thrown back;
- by night, with a lamp behind them, hands were red all over: 2 cm of flesh let 5% of a lamp's red through, more than all
  the light on the skin's near side;
- a seat's eye stands over its feet by the horizon, but its ring stood over them by the deck. At a list of 26 degrees the
  eye is 0.7 m to the low side, and looked at the ring from within it.

## Decision

- **The sash follows the outermost cloth at each turn**, not the convex outline. It is drawn straight only over what is
  hollow within 25 degrees to either side (a lapel, the spine) and where a sleeve was left out. It is 4.2 cm deep, 4.5 mm
  off the cloth (1 cm on a figure thinned with distance, whose cloth is coarser), with pleats and hems that wander,
  no two alike, and a twill weave. The highest lies at 0.42 of the spine (0.66), and the lowest
  at 0.17 (0.08), over a skirt's belt. It keeps the cloth's weights, a share of the arm's too: without them a raised arm
  lifted the coat over it.
- **No cloth comes through it** but in a run or a fall (Consequences). At 0.54, where it was first put, the highest lay on cloth that an arm bears a part of:
  with the arms ahead or over the head that cloth folded out through it, by up to 3 cm. At 0.46 it still did in a swimmer's
  stroke, at 0.42 it does not. A sharp fold also stood through it, by up to 3 mm, between two of its 72 corners: the outline is let
  out wherever a face's corner, or the middle of its side, stands past it, there alone. The outline is taken about the middle of the
  clothes, not of the spine, which is 3 cm from a woman's back, where its corners crowded into a notch.
- **It glows at 0.025 nits** (5): seen on a dark deck, nothing by day.
- **A beard narrows and thins toward the ear**, its hairs laid down along the skin rather than out from it, sparser by
  degrees to its edges. Its tips take up to a tenth of the neck's weight at the chin, so they lag as the head goes back.
- **Light through skin** falls off as flesh's does, by the powers 2.5, 5 and 7.5 of its thinness (1, 3, 5): half as much
  through an ear, a tenth through a finger and hardly any through a palm.
- **One's own ring is placed from the eye** (`loose_view::Own`), upright by the horizon: 0.48 m under it, less where the
  eye ducks near her floor, and 0.32 m ahead. Its hands follow, as they are told where it is drawn.
- **Another's ring** within 0.3 m of the eye, or held by a body the eye is inside (which is not drawn), is not drawn.

`portraits` now takes people reeling, shoving, bracing, falling, hanging and swimming, and with sashes on
(`only=sash_reel_side,jaw_reel`).

## Consequences

- A sash has 1,152 triangles, not 560; making a trunk still takes 5 ms.
- Eleven kinds at once are 1 cm deep each: the room between the highest and the lowest is 0.25 of the spine (0.37).
- `no_cloth_comes_through_a_sash` counts the faces of cloth and sash that cross, over eight seats, eight poses at
  eight moments each, with four and with eleven kinds: 331,316 before, 6,433 after. There are none at rest, in a shove, a reel, a brace or
  a hang, 8 in all in a swim. The rest are in a run and a fall, where a back bent far over folds the coat in on itself at the
  belly, and on the sash with it.
- As she lists, one's own ring may stand past the wall or rail its seat is against, as the eye itself leans over it.
- A beard's hairs do not swing: they lag with the head's turn alone.
- Looks with faces, hands or sashes in them change.
