# 0123 — Her plain rooms dressed, and furniture by name

Status: accepted (2026-12-13)

Summary: Her plain rooms dressed, and furniture by name: `RoomDressing` hangs notices, pictures, coats, mirrors and high shelves on the walls of the rooms no other family dresses (messes, washrooms, stores, crew's and officers' cabins), on a ship whose looks say `room_dressing` (the Titanic); a box named for a kind of furniture is that kind, five new kinds only ever named (`water_closet`, `bathtub`, `wash_basin`, `linen_shelves`, `bake_oven`, made here in `tools/models/furnishings.py`); `'s cabin` names a cabin

Changes: revises 0065 (`room_dressing`)

## Context

The owner found rooms of the Titanic empty. Most rooms are dressed by a family chosen by their
kind: staterooms by `CabinFittings`, public rooms by `PublicFittings`, galleys, gymnasiums and
offices by `ServiceFittings`. Some kinds have no family to dress them. On the Titanic that leaves
her messes, bars and sitting rooms (`Saloon`), most of her service rooms (pantries, lavatories,
linen and drying rooms, shops, stores), her plain bathrooms, and her crew's and officers'
cabins with bare walls. Her officers' "…cabin" rooms took their kind from their shape, because
no word in `room_kinds::WORDS` named them: a `Cabin` today, but only by their size.

Her furniture is drawn from her data's boxes (`room_furniture`), each kind read from the box's
shape. A shape cannot tell a WC from a basin or a bath from a bench. The fleet's models had no
washroom, linen press or bakery oven.

The owner chose to furnish her empty rooms in two changes. This one covers what is drawn only:
the new models, flat pieces on the bare walls, and the officers' cabins named as cabins. The
second change adds solid furniture to her data (another ADR).

## Decision

1. **Her plain rooms' walls dressed, by a family of their own: `RoomDressing`.** It dresses only
   the rooms no other family dresses (`room_dressing::dressed`):

   | Room | Dressed as | Pieces |
   |---|---|---|
   | `Saloon`: a mess, a bar, a sitting room | `Mess` | a notice board, two pictures, a coat |
   | `Bath` but the Turkish and the swimming baths; a `Service` room named for washing (`Says::Washing`: lavatory, w.c., wash place) | `Washroom` | a mirror (the public rooms' at half scale), a coat |
   | any other `Service` room | `Store` | two shelves over a head (`wall_shelf`) |

   A galley, a gymnasium or an office is left to `ServiceFittings`, whatever else its name says.
   | `Cabin` but a stateroom | `Cabin` | a picture, a coat |

   Each part goes on the longest wall that has room for it, one of that part to a wall, so a
   mess's notices and its coat may share a wall, 0.3 m apart at least. The first spot tried
   is the wall's middle, then spots further out. A spot is used only where nothing stands before
   it (`WallDresser::wall_part`), where the deckhead clears it, and where no other piece of this
   family is within 0.3 m. The pieces are flat or high, so they are drawn only, like every wall
   fitting (ADR 0046).
2. **A ship's looks say whether her plain rooms are dressed.** `game/drawing/data/ships.json`
   gains `room_dressing` (ADR 0065), set only for the Titanic (and so for any `titanic_…`
   variant, as ADR 0065 reads a name). Another ship can be given it later. With it off, nothing
   is set down. A kit without the `wall_shelf` still dresses the rest.
3. **A box her data names for a kind of furniture is that kind** (`FurnitureKind::named`), whatever
   its shape. Every kind has a name (`table`, `berth`, `mess_table`, …), and five new kinds are
   only ever named: `water_closet`, `bathtub`, `wash_basin`, `linen_shelves` and `bake_oven`.
   These stand against a wall and face out of the side nearest their back. Where two sides are
   about as near, they take the way that makes them as deep as their model was made. A box with
   any other name is still no furniture, as before. A blocker's name is read by the drawing only
   (`ShipBlocker::name`), so this changes no rule.
4. **The new models are made here** (ADR 0076). `tools/models/furnishings.py` builds
   `art/models/furnishings/furnishings.blend` with the five floor pieces, each made to its box
   (`furniture_fittings::*_BOX`, held by `model_sizes`), and the `wall_shelf`. No asset library
   or generator is behind them. Like the bonuses, they have no cell in the wear atlas (ADR 0068).
   A kit without these parts leaves their boxes undrawn, and still draws the rest of her
   furniture.
5. **Someone's cabin is a cabin.** `'s cabin` and `s' cabin` join `room_kinds::WORDS` as
   `Cabin`, as `'s room` already is: her officers', her pilot's and her stewards' cabins, by
   their name now and not their size, so a change to their size cannot unmake them. A bare
   "cabin" stays unnamed: the steamer's "aft port cabin" and "cabin corridor" keep the kinds
   their shape gives them. "cabins" stays `Berths`.

## Consequences

- On the Titanic, `RoomDressing` sets down 855 pieces. The cabin words change no room's kind
  on any ship today. The other ships' drawn snapshots and all
  16 looks shots are unchanged: no fixed shot looks into a room this family dresses.
- No box of anyone's data is named for furniture yet, so the new kinds are not drawn on any
  ship until the next change gives her boxes those names.
- `a_wall_or_her_gear_is_never_furniture` now lets a piece's box be named, so long as its name
  is its own kind's.
- The models are 7,072 triangles in all.
