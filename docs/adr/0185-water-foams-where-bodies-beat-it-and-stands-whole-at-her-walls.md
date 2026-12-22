# 0185 — Water foams where bodies beat it, and stands whole at her walls

Status: accepted (2026-12-18); revised by 0197

Summary: Water foams where bodies beat it, and stands whole at her walls: a landing, a stroke or a body pushing through whitens the water about it (`water_churn`), a swimmer's at its chest and hands; her water no longer fades out before a wall, and meets it at a line

Changes: revises 0179 (its rings beat foam, its splash, its spray, the ray hid by the arms) and 0172 (its line at walls)

## Context

A reviewer shown ADR 0179's water still found that bodies did not disturb it: a swimmer lay in
glass, and after a landing the face was a mirror again at once. Where it met a wall it seemed to
stop short of it, at a pale bevel. From under, a patch of wall still hung in the murk.

## Decision

1. **A hard touch beats up foam** (`water_churn`). The rings of ADR 0179 that come of a landing, a
   stroke, a hand or a hard stride whiten the water about them for a second or two, in the field's
   own foam; a drip, or a body that only stands, beats none. A body pushing through water over its
   shins beats it too, so a wader and a swimmer trail a wake; a swimmer's rings are made at its
   chest and hands (`SWIMS_AHEAD`), not at its feet a metre behind, and one swimming just under
   the face still stirs it (`STIRS_UNDER`). Still, running and field water foam the same way.
2. **Foam beaten hardest is white right through**, with lace only round that (`FOAM_CORE`).
3. **At a wall it stands whole, with a line and not a band.** The thinning that lets a front fade
   onto a floor also faded the field's water out before every wall: it now applies only over what
   lies flat (`lies`). The line drawn where it meets an upright (`TOUCH`) is 2.5 cm wide and
   brightest at the wall, never under a pixel and a half, and fainter where that is all it is
   (`TOUCH_FAR`), so it is still there down a corridor.
4. **Mist rolls out** over the water it rose from, more of it and fainter; drops are drawn nearly
   round; a splash's film is thinner, its cords the brighter.
5. **A ray hid by the swimmer's arms mostly went on into the murk** (`HIDDEN_KEPT`): what the
   upright over them shows is believed a quarter.

## Consequences

- The churn walks the 24 rings once more at each pixel of her water.
- Foam beaten by a body is drawn, not simulated: it carries nothing and is not in the sim.
- Tried and taken back, each on a blind comparison with ADR 0179's stills: a front on a floor
  leant out round and lit (it showed her columns as a faceted pale band), foam on any steep face
  of the field (the same facets), and falls in lumps (frosted paint beside the strands).
- Not answered: a flood's front and the humps between her levels still stand smooth as gel, falls
  and splashes have no lit body, and neither sea nor hull marks the other.
