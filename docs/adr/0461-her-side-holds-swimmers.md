# 0461 — Her side holds swimmers

Status: accepted (2026-12-24); extended by 0545 (a climb rises over the rail)

Summary: Her side as drawn, her sections' outline, is solid to a swimmer beside her (`HerSide`, `Surfaces::her_side`): one over no floor of hers is held a body's radius off it, eased out at 0.1 m a tick if in it, and let in over an open deck awash; a climb reaches over what her side stands out past a deck's edge, and the eye is held off her side as off her walls; ours only, the reference's rules keep theirs

Changes: nothing revised

## Context

Nothing of an upright ship held a swimmer but the walls of her rooms. They stand 0.2 to 3 m inside
her side as drawn, and along some stretches there are none: from the water one swam through her
plating and looked about inside it. The soak did not say so, for bots seldom press at her side but
on the trawler and the tug (58 of 183 and 40 of 144 swimmers got into it over 24 matches each).
Rolled onto a face, her side was already solid (`Faces`).

## Decision

- **Her side** is the outline of her sections, at four heights from a swimmer's step to its head,
  the deepest of them holding it. Not above her sheer.
- **Only a swimmer over no floor of hers**: over one it is in her, or on a deck awash.
- **An open deck lets it in**: where a deck just past her side lies between its feet and what the
  water bears it over, with no wall between, her bulwark holds none off it.
- **In her side** (it fell in close by her) it comes out by `Movement::PART_STEP` a tick.
- **A climb** is looked for up to 1.2 m farther in where her side holds the swimmer: she stands
  out past her deck's edge by 0.3 m on most, 0.6 m on the ferry.
- **Open** stay a door in her end onto the sea (the ferry's) and the ends she parted at
  (`ShipLayout::torn`).
- **The eye** leans past a body's radius when she lists: `eye_hold` counts her side as a wall.

## Consequences

- Digests, the bots' golden match and a seed of `seen_once` move.
- A swimmer cannot come in by the iceberg's gash, nor could it by most of her side: the rooms'
  walls behind it are whole.
- Walkers and bodies in the air do not ask for her side: her decks' edges and rails are inside it.
- The `her_side` example counts swimmers in her side, before and after a change to either.
