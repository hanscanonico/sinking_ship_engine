# 0412 — Her rooms in order: each reached, shut and fitted for its use

Status: accepted (2026-12-23); extended by 0451 (two cabins parted, railings by a wall)

Summary: The Titanic's odd arrangements put right in her data and held by checks: nothing is **shut away** behind walls (a twelfth rule of the room check, `shut_away`), every stair leads on at its head and at its foot, a doorway is drawn only where a body goes through and opens on no railing, one with no leaf is hung with a **door curtain** where a body shuts itself in, and her crew's rooms hold their trade (kit `workrooms`, dormitories of **bunks** in rows, bars, stores by size); her boiler rooms' ladders climb in casings or **ladderways** of their own, her forecastle's slope is a **climbing deck**, holds traced in strips are stowed as one, a stair is lit by the rooms at both its ends; a wide join leads the bots out of each piece of a room (`WalkDoors::lanes`)

Changes: revises 0046 (a hold traced in strips is stowed as one, stairs counted by height), 0134 (working rooms, dormitories, bars and stores are furnished; the tools run again till nothing changes), 0148 (`shut_away`, railings across a doorway, curtains, what a trade's room promises) and 0154 (a lamp seen only down a stair's own hole counts for less), supersedes 0286 (the doorway has moved, the newel is gone), extends 0149 and 0258 (a curtain where no leaf has a wall), 0152 (a stair lets the light of its foot and of its head in) and 0295 (a side rail a deck cuts off is a rail)

## Context

The owner asked for weird arrangements to be put right. The room check held 194 findings against her and did not see the
worst: three laid tables sealed in a trunk, frames and even open leaves on blank walls, ladders up from the boiler rooms
among a dining saloon's tables, stairs down to a landing with walls all round. By the rules below, her old layout has
135 findings in 96 rooms, 56 of them rooms without what their names promise and 49 of things shut away; eight of her
stairs ended on a landing with no way on; 59 m² of floor in ten places could be fallen to or seen over a railing and
not walked out of; and of 1,757 framed doorways no body got through 56.

## Decision

- **Nothing is shut away.** The check walks a body over each deck from her doorways (`deck_floor`) and finds each piece,
  ware and bonus that walls leave no way to. Such places are opened, or emptied where they are trunks. Nor is bare
  floor shut off: a test (`shut_off_floor`) finds what no way leads to only inside casings, walled in up to the deck
  over them. Beside her engines the machinery stands off the lanes, and the bulkhead forward is whole.
- **Every stair leads on**, held by a test at either end. The boiler rooms' ladders came up in a dining saloon, a pantry
  and cabins: each now has a steel casing with a doorway, or a ladderway. Hatches to the double bottom stood by the feet
  of four of those ladders and shut off half of each stokehold; they have moved. The after second-class landing on D
  deck lost the closed trunk between its flights, and opens on the dining saloon.
- **A landing's flights begin and end on one side of it.** Those of her forward second-class stair all ran one way, feet
  forward and heads aft, past the lift that fills the well: from C deck one came down before the lift, and went on only
  through the servery. The flights from C to D deck and from E to F are turned, and a wall parts the servery from them.
- **A doorway is drawn only where a body goes through.** Not where a third wall fills the gap, nor for a wall standing
  on the deck above. The check reads railings too: a doorway on B deck gave onto its stair's, and has moved.
- **Her crew's rooms hold their trade.** A word of a room's name picks its pieces (`WORKROOMS`), modelled in a kit of
  their own: a press and type cases for the printer, blocks for the butcher, dynamos, pumps, drying horses. Quarters
  for many have bunks two high in rows, 0.85 m between them, none across the join of two rooms. Gymnasium apparatus
  stands in the gymnasium alone.
- **What slopes and is far broader than long is a deck.** Her forecastle's slope was drawn as thirteen steps, a metre
  deep. It is planked and plated, and what lies under it is indoors.
- **Lit from both ends.** A stair is a box of light open at its foot and its head. A wall is cut where a deck meets it
  partway: a face takes its light from its middle, and the well deck's bulkhead was lit by the sky below that deck.
- **The bots' ways are cut by both sides of a join.** A room parted by a well had one way through a wide join, from
  whichever piece lay at its middle, so the port gallery of the grand staircase led nowhere.
- **Her data is what its tools settle on**: `furnish`, `loosen`, `wares`, `bursts`, again till nothing changes. A bonus
  moved by one pass moves another room's bunk in the next.

## Consequences

- The room check finds nothing wrong in her 2,303 rooms. Of 1,679 framed doorways nine let no body through, all
  cupboards one stands in the doorway of.
- Sixteen matches aboard her on the old layout and on the new (seeds 1 to 16): none fails on either. Bots were stuck in
  one of them before and in two now: one 20 s on a half landing this does not touch, five in her stern as it stood on
  end. The quick soak's digests are the same. Her contacts went from 235 findings to 231, with no snag.
- A stair is solid down to its foot: nobody walks under its high end, however high. So a flight of hers stands in turn to
  port and to starboard of that lift, where the 1912 plans draw two a storey, with a half landing.
- Her new pieces took her to 2,135 instanced batches, a draw call each, against a limit of 2,000. A shape now has a mesh of
  its own where sharing it spares 2,000 triangles, not 1,000 (`SHARE_SAVING`): 1,909, for 260,000 triangles more baked.
- Her walk graph, bonus spots, drawn snapshot and looks are written again; older replays aboard her play out otherwise.
- Not seen by the owner.
