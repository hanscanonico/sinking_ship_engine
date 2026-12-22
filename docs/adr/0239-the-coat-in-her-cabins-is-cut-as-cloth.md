# 0239 — The coat in her cabins is cut as cloth

Status: accepted (2026-12-19)

Summary: The coat in her cabins is cut as cloth: `greatcoat`, made here in the furnishings kit by its Blender script (a sheet of cloth in folds, sleeves hung at its sides, lapels, collar, two rows of buttons, pocket flaps; 0.11 m out of its wall), in place of the `cabins` kit's flat `coat`

Changes: revises 0123 (the furnishings kit holds a cabin's coat)

## Context

A greatcoat hangs on a hook in each of her cabins, washrooms and messes (`CabinFittings`,
`RoomDressing`), at arm's length in rooms two metres across. The part came with the `cabins`
kit from the Unity port: a flat prism for its body, a round bar for each sleeve, a pentagon for
its collar, four buttons. Close up it read as a cut-out.

It may stand no more than 0.12 m out of its wall, so a body is never held off the wall by it.

## Decision

The coat is made here, as `greatcoat` in the furnishings kit (`tools/models/furnishings.py`,
ADR 0123), built by its script in headless Blender: no model is generated, no credit spent.

- Its body is a sheet of cloth from hem to collar, its skirt falling in folds that deepen to a
  wavy hem, its left front lapped over its right.
- Its sleeves hang at its sides, flattened, rounded to the shoulder, creased at the elbow, a
  cuff with three buttons.
- Lapels and a collar round the hook, two rows of four brass buttons, a flap over each pocket.
- 0.54 m across, 0.98 to 1.79 m high, 0.11 m out of the wall; 3,902 triangles.

`cabin_fittings::COAT` names it, and its half-width as made is 0.27 m.

## Consequences

- Every room that hung the `cabins` kit's `coat` hangs this one; that part stays in its kit,
  drawn by nothing.
- The furnishings kit was optional to a cabin's dressing and is now needed for it
  (`cabin_fittings::has`).
- The coat has no cell in the wear atlas (ADR 0068): the furnishings kit bakes none.
- The drawn snapshots of the steamer and the Titanic change by the part's name and width.
