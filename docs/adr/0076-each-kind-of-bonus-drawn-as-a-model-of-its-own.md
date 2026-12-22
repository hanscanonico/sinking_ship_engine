# 0076 — Each kind of bonus drawn as a model of its own, made here in Blender

Status: accepted (2026-12-10), revised by 0104

Summary: Each kind of bonus drawn as a model of its own (`bonus_ICON` in `assets/models/bonuses.glb`), its painted pieces in its kind's mark; models made here built by `tools/models/NAME.py` into `art/models`

## Context

A bonus aboard was drawn as Unity's `LooseView` drew it: an upright cylinder of its kind's size,
in its kind's mark, lit from within (`BONUS_GLOW`). The five kinds differed only by colour. The
owner asked for a different object for each kind, made in Blender.

Every model in `assets/models` so far was the Unity repo's, re-exported (ADR 0001 item 7,
`assets/SOURCES.md`). The Unity repo builds its `.blend` files from Python (`tools/models/*.py`
there, over `kit.py`), and `tools/export_assets.py` found models only there. Item 7 leaves
Blender to fill gaps; nothing said where a model made here lives.

## Decision

1. **A model made here is built by a script in this repo.** `tools/models/NAME.py` builds
   `art/models/NAME/NAME.blend` (in LFS) inside Blender 4.5, headless or in the live Blender,
   over `tools/models/kit.py`. `kit.py` is the Unity repo's, carried over unchanged but for its
   header. `tools/export_assets.py` exports `art/models/*` with the Unity repo's models,
   the same way (`made_here`), and refuses a name that is in both. The GLB names this repo's
   `.blend` as its `source`.
2. **The bonuses are one model, `bonuses`**, a part to each icon a kind names
   (`data/bonuses/*.json`'s `icon`), named `bonus_ICON`:

   | Kind | Icon | Part | Object |
   |---|---|---|---|
   | Double life | heart | `bonus_heart` | a cork life jacket of 1912, its tapes painted |
   | High jump | jump | `bonus_jump` | a coiled steel spring on a wooden foot, its cap painted |
   | Steady | anchor | `bonus_anchor` | an Admiralty anchor stood on its crown, its palms painted |
   | Strong arms | arm | `bonus_arm` | a ball dumbbell, its grip and two bands painted |
   | Sure footing | foot | `bonus_foot` | a laced leather boot, its laces painted |

   Each stands on its pivot, about 30 cm each way, in the kit's finishes. Its painted pieces
   are the `Glow` finish, which the client replaces with the kind's coat, as the cylinder was
   painted: so the kinds still read by colour, and a mark changed in the data changes the model.
   The model has no wear cell (ADR 0068): it has no second UV set and wears none.
3. **The client draws a kind by its icon's part** (`loose_view::bonus_part`), as large as fits
   in the kind's size unstretched, its box's bottom on the deck under the spot
   (`loose_view::bonus_fit`). The frame carries each bonus's foot; `SinkingGpu` keeps, per kind,
   its pieces and that fit. A kind whose icon has no part, or a match with no kit, is the
   cylinder it was (`cylinder_fit`).
4. **The pieces are drawn in the materials her fittings were**, which the dressing keeps
   (`Dressing::finishes`, `KitGpu::finishes`) and frees with her, as the sinking view already
   uses her paints. The meshes are the sinking view's own, freed with it.

## Consequences

- `every_kind_of_bonus_has_a_model_with_its_colour_on_it` holds every file of `data/bonuses` to a
  part of the kit, with a `Glow` piece, of a bonus's size. A new kind needs its part in
  `tools/models/bonuses.py`, or it falls back to the cylinder and that test fails.
- The models are 13,300 triangles in all; at most `most_aboard` (2) bonuses are aboard at once
  (no longer: ADR 0104 lifts that ceiling).
- Only the painted pieces glow now, not the whole object, so a bonus in a dark room shows less
  of its colour than the cylinder did.
- `assets/SOURCES.md` lists the bonuses under what was made here.
