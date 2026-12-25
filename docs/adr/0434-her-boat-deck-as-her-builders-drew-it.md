# 0434 — Her boat deck is as her builders drew it

Status: accepted (2026-12-24); revised by 0455

Summary: The Titanic's boat deck, bridge, roofs and forecastle held to *The Shipbuilder*'s Plate III and the photographs: Welin's **quadrant davits** with their falls (`quadrant_davits`), houses white from deck to roof with teak windows and a **storm rail** along their walls (`white_houses`), her halls' tall windows seen from her decks, arched or square (`house_arch`, `house_tall`), rails and ladders on her roofs (`roof rail`, `roof ladder`), fan hoods, compass platform, collapsible boats, lift house and engine skylight over them, a white bridge with its boards and binnacle, the anchor crane and spare anchor before it (kit `boatdeck`, `anchors`); no window looks at bare plate, and every ship's door lamp hangs in its cage

Changes: revises 0385 (her davits were the fleet's; where her forestays' feet stand), 0043 and 0038 (her houses' teak skirting and capping, their brass windows), 0042 (a door's lamp was its glass alone)

## Context

Her outside was put right down to her side (ADR 0385), but a player starts and mostly fights on the boat deck, and
there she was any ship: round-bar davits, houses edged in teak with small brass windows spaced alike before every
room, roofs with nothing on them, a bare forecastle. Her lounge, gymnasium and staircases had tall windows within
(ADR 0428) and portholes without. Ten of the gymnasium's windows and five of the staircase's showed the sky through
a wall fifteen centimetres from the second funnel's casing. The lamps over her doors were white balls.

## Decision

- **Her boats hang by quadrant davits**, a pair to a boat, its arms upright over the keel and its falls drawn rope by
  rope from the upper block to the lower and from there to the post. Boats 11 to 14 lie further apart, for the pairs
  to stand between them. `quadrant_davits` in `ships.json` says whose they are; the others keep round bar.
- **Her houses are white from deck to roof** (`white_houses`), their windows teak: a small one with its flap propped
  over it, and along the promenades a storm rail between doors, in whole bays, that a bench may stand under.
- **A hall's window is one window.** What `casements` hangs within is seen as tall from the deck: arched for the
  gymnasium, the reading room and the staircases, square under a transom for the lounge and the smoking room. The
  gymnasium's six are where the plate has them, and its door moved 19 cm to fold back clear of the first. One that
  has no room under its roof's edge, or stands behind an open door, stays small.
- **No window faces plate.** Those fifteen are gone from her data, and a house's own (`house_trim::windows`) leaves
  out a place with a wall or casing right before it. Two boxes sunk in that casing are gone too: one stood out of the
  gymnasium's wall, the other shut in the slot beside a stair where a bot stood for twenty seconds.
- **A roof's rails and ladders are boxes of her data's, by name**, drawn as rails: a railing runs along a deck, and a
  roof is no deck a bot plans over. Three ladders lead up through the gaps in them.
- **What stands on her roofs is a box and a model of its size** (`model_sizes`): eight hoods over the fans of the first
  two funnels, each looking away from its funnel; the standard compass between the second and the third; Engelhardt
  boats A and B either side of the first; the lift house; the engine room's skylight.
- **Her bridge is white**, with a dark board under each window and a binnacle before the wheel; a liner's wheelhouse is
  lined white too, a small ship's stays walnut.
- **Her forecastle has its crane**, the jib laid aft over the deck, and the spare anchor in its well, a kerb a body
  steps over.
- **A door's lamp is the caged fitting its place was measured for**, on every ship; the game draws the glass in it, lit
  as the cell behind.

## Consequences

- Fifteen more parts, all but one of a single size: she is drawn in 1,982 instanced batches, against a limit of
  2,000. The next to dress her must win some back first.
- The room check finds nothing in her 2,303 rooms; her contacts are 226 for 230. Six matches of 16 seats aboard her end
  with none failed, and that slot's played again with nobody stuck.
- A high jump lands on the raised casings' roofs only by the ladders' gaps; a swimmer still climbs out onto them.
- Left as they were: A deck's windows to port, spaced by rule; the breakwater, straight where hers was a V; her draft
  marks.
- Every ship's drawn snapshot changes by her door lamps, the Titanic's looks and walk graph by all of it; older replays
  aboard her play out otherwise.
- Not seen by the owner.
