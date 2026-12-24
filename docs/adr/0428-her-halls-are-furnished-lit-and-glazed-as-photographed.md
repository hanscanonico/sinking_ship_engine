# 0428 — Her halls are furnished, lit and glazed as they were photographed

Status: accepted (2026-12-24)

Summary: The Titanic's **halls** (her lounge, reading, smoking and reception rooms, restaurant, cafés, entrances, second and third class's too) each have seats, tables, lamps and windows of their own, after photographs of the Olympic's: a kit `salons`, a table of thirteen halls (`furnishing::HALLS`) that stands hearths, pianos, palms and tea parties by shares of the whole hall, hall lamps (`hall_suites`), **casements** hung before her lights (`casements`: curtained, arched, leaded, stained), a tapestry facing the foot of the grand staircase, the lounge's bookcase, the restaurant's own covers and rose-shaded lamps; a house's own windows are set room by room, none cut by a partition, and a port's deadlight hooks clear of the port over it

Changes: revises 0043 and 0240 (a house's own windows are set room by room, not along the whole house), 0134 and 0198 (her halls are furnished from a table by name), 0173 (the restaurant's tables have covers of their own), extends 0404 (milk glass lit from behind: her leaded windows too)

## Context

Her rooms had their linings (ADR 0402) but the fleet's furniture: one armchair, one settee, one square table and one
chandelier did for lounge, smoking room and third class alike, brass ports looked out of panelled walls, and no room
had a hearth or a piano. The photographs of the Olympic's rooms, which hers were the twins of, show each with its own.
Windows were also cut in half: a house's own were spaced along its whole side, so four stood across a partition.

## Decision

- **A hall is furnished by its name.** `hall_suites` gives each what its armchairs, settees and tables are drawn as, in
  the same boxes: flowered tub chairs in the lounge, leather wing and club chairs about claw-footed card tables in the
  smoking rooms, open-armed chairs in the reading room, cane about round tables in the receptions, a cane settee in the
  second class's entrances. Third class keeps the fleet's plain ones.
- **What a hall holds once stands at its place in the whole hall**: `HALLS` names a hearth, a piano, a palm or a tea
  party and where, as shares of its length and breadth, over all the rooms its name is traced in. It takes the nearest
  place that keeps off windows, doors, lanes and her own pieces. A palm keeps its leaves off walls, not its pot alone.
- **A hearth's box is its mantel to the shelf**; its overmantel, a mirror or a seascape, is drawn over the box, and what
  hangs on walls keeps off it.
- **A casement hangs before each light of a hall.** The light behind it is hers still, where her builders drew it, and is
  what breaks. Dining saloon and reception have leaded glass over the ports, lit from behind after dark, as they were.
  The smoking room's stained glass is a barque and a lighthouse by turns down the whole side.
- **A house's own windows are set room by room**: evenly along each room's stretch of the side, 0.6 m at least from a
  partition to a window's middle, none in a darkroom. Those her builders drew stay where they drew them.
- **One tapestry, one bookcase.** The tapestry hangs on the casing one faces coming down to dinner; the bookcase stands
  on the lounge's, between its palms. Pilasters keep off a mirror, where they stood across three.
- **The restaurant's tables are its own**: seven more of them, four for two by its walls; its china, crystal and white
  roses about a lamp whose rose silk is lit as her ports are (`Finish::RoseSilk`).
- **Fittings set in bays are of few sizes** (`wall_dresser::stepped`): each size is a draw call for each of its
  finishes.

## Consequences

- Five hearths, six pianos and 23 palms stand aboard her, and 122 laid tables. Her smoking room's door to the bar
  moved beside its hearth, and ten windows of her houses moved off corners by up to 0.5 m.
- The room check still finds nothing in her 2,303 rooms; her contacts are 230 for 231. A soak of six
  matches aboard her, sixteen seats, had nothing fail and nobody stuck.
- Two slots half a metre wide beside stairs, on A deck in the second class's entrance and on G deck, are cased in: a
  bot stood wedged in the first for twenty seconds. Others that wide are the ways to a door or a stair's foot.
- She is drawn in 1,934 instanced batches, against a limit of 2,000.
- The ferry's lounge, a hall by the same rules, has curtained casements too.
- Her walk graph, drawn snapshots and looks are written again; older replays aboard her play out otherwise.
- White points of light show between deck slabs of unlike width on the third class's deckhead, as before: left for a
  change of their own.
- Not seen by the owner.
