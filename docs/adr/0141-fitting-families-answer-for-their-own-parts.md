# 0141 — Fitting families answer for their own parts

Status: accepted (2026-12-13)

Summary: Fitting families answer for their own parts: `ship_fittings::Family` states what it `takes` from her body (a `BodyPart`, the `has(kit)` that holds it back, the blockers its models stand in), its `casting` parts and its `wires`, her doors a `Family` too; `KitSays` is a fold over the table, `fittings::casts` and `is_wire` read sets gathered from it; a pure refactor

Changes: revises 0027 (the families `KitSays` and `body::says` read are the table's), 0025 (the wires are the rigging family's, not `fittings::WIRES`)

## Context

A fitting family's facts were kept in four places:

- `ship_fittings::FAMILIES`: its name, its `dress`, whether it keeps clear of her doors' leaves.
- `kit_says::KitSays`: which families' `has(kit)` let her body leave a part to the kit (nine
  families by hand, with five signatures of `drawn`), and which blockers each leaves out.
- `fittings::CASTING` (55 part names, any family's) and `fittings::WIRES`.
- ADR 0027's consequence: a family taken out of the kit had to be taken out of `body::says`
  too, and a client test failing was the first to say so.

Adding, removing or reworking a family meant editing each, with nothing to hold them to the
same families.

## Decision

1. **`ship_fittings::Family` states what is read of the family**, beside `dress` and
   `keeps_clear_of_leaves`:
   - `takes: Option<kit_says::Takes>`: the `BodyPart` it takes from her body (`Stairs`,
     `Boats`, `Vents`, `Furniture`, `Gear`, `Decks`, `Machinery`), the `has(kit)` that holds
     the part back where its models are missing (None for a family that only adds to what is
     left out: the cabins' upper berths and the baths' pools under `Furniture`), and its
     `drawn(&Blockers)`, the blocker indices its models stand in. `Blockers` gives every
     `drawn` the same inputs: the layout, her survey and her indoors (worked out on first
     asking, as before only where a family needs it).
   - `casting`: its parts big enough to cast a shadow, each a const of its own module.
   - `wires`: its parts drawn as wires (ADR 0025): the rigging's rope and wire.
   The table is built by const builders (`with_casting`, `with_wires`, `taking`, `helping`,
   `leaving_out`). Her doors are a `Family` too (`ship_fittings::DOORS`, dressed first as
   before) so their leaves state their own casting; `ship_fittings::every()` is the doors then
   `FAMILIES`.
2. **`KitSays::of` is a fold over the families**: her body leaves a part to the kit when every
   family taking it with a `has` has its models, and at least one does. `furnished` gathers
   the `drawn` of every family whose part is left to the kit; `KitSays::leaves(part)` reads
   the struct by part. `KitSays`' fields, the body's arguments (ADR 0027), are unchanged.
3. **`fittings::casts` and `is_wire` read sets gathered once** from the families
   (`LazyLock<HashSet>`): a placement asks once as it is set down, as cheap as the list was.
4. **`body::says` keeps its form** (`KitSays` of a kit with every part); being a fold over the
   table, it follows a family added or taken out with no edit of its own.
5. **Tests**: each casting part and wire is stated by one family alone; the gathered casting
   set and wires are the 55 names and two the lists held; every `BodyPart` has a family that
   holds it back; `KitSays` of a kit short of one part is what the hand list said (checked once
   against the hand list for every part any `has` asks, every fleet ship's `furnished` with
   it, then kept as known values).

## Consequences

- Drawing only, and no change to what is drawn: the drawn goldens, the body test and the looks
  are the same.
- A family is added, removed or given a part in one place, its table entry and its module's
  consts. A part two families place (`stair_riser`, `wood_leaf`, `stores_crate`) is stated
  by the family that first owned it, so that the casting set holds it once.
- A partial kit is read exactly as before: a family with `has: None` never holds its part back.

Revises ADR 0027 (the families `KitSays` and `body::says` read are the table's, not a list of
their own) and ADR 0025 (the wires are the rigging family's `wires`, not `fittings::WIRES`).
