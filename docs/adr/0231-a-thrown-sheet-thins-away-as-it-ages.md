# 0231 — A thrown sheet thins away as it ages

Status: accepted (2026-12-18); superseded in part by 0247

Summary: A thrown sheet thins away as it ages: the splash's sheet (ADR 0179 item 1) was made opaque and a third white by the share of its life gone, so its last torn pieces stood round a landing as grey shards; it stays a clear film with white threads and thins away between 0.25 and 0.65 of its life (`THROWN_THINS`); drawn white, or removed for a fuller white spray, it lost (the spray read as smoke in a blind review)

Changes: revises 0179 item 1 (how a thrown sheet ages)

## Context

A reviewer shown 16 stills of her water without knowing the game named, as the worst thing left
in it, the splash round a body dropped into shallow water: "a crown of grey faceted spikes,
reading as broken glass". It is the sheet of ADR 0179 item 1 (`drawing::crown`,
`thrown_face`): filmed without it, the spikes are gone.

Two ways out of it lost. Drawn white instead of clear, in half of one frame, its pieces read
as broken plaster. Removed, with the splash's white spray made its body (110 to 240 puffs of
12 to 32 cm), it lost a blind review of six frames to the sheet, "clearly": the puffs read as
"dust or smoke", and the sheet, for all its spikes, as "the right idea for shin-deep water".
The same reviewer said what was wrong with the sheet: "flat, matte grey, hard-edged", and
"still standing frozen after the streaks have gone".

Both are what age did to it in the shader. With the share of its life gone, its clear film
was made opaque and a third white, and it was kept till a tenth of its life was left: so what
stood for most of a splash was not a film of water but its last torn pieces, solid and grey.

## Decision

A thrown sheet stays a clear film with white threads at its tears, whatever its age, and thins
away between 0.25 and 0.65 of its life (`THROWN_THINS`). Its mesh, its tearing and what flies
off it are as they were.

## Consequences

- A splash is its sheet going up, then drops, rags and the foam it leaves: the ring of grey
  pieces round the legs is faint a sixth of a second after a landing and gone a little later,
  where it stood solid for as long again.
- Seen in main's frames beside these, and in halves of one frame; not held to a blind review.
- The sheet's shape is unchanged: while it shows, its tears still cut it along its strands into
  pointed pieces. Removing it is `playtest-out/round27_no_sheet.patch`'s lost attempt.
