# 0245 — Her offices have a desk and its chair

Status: accepted (2026-12-19)

Summary: Her offices, chart room and Marconi room have a writing desk and its chair (`Plan::Office`, for a room `service_fittings::is_office` names), two where the floor is 12 m² or more; no new model (the Titanic: 14 desks and 14 chairs in 12 rooms, one bonus spot moved 0.15 m)

## Context

The Titanic's offices, her chart room and her Marconi room were dressed with a rack of pigeon
holes on a wall (`service_fittings`) and nothing on the floor: no plan of the furnisher's named
them. Seen in game, as her surgeries were (ADR 0243).

## Decision

`Plan::Office`, for a room `service_fittings::is_office` names (an office, the Marconi, silent,
chart and navigating rooms; "officer" is not "office"): a writing desk against a wall with its
chair before it (ADR 0234), and a second, a metre off, where the room's floor is 12 m² or more.
No new model.

## Consequences

- The Titanic is refurnished: 1,163 to 1,191 boxes, 14 desks and 14 chairs in 12 rooms. Her
  enquiry office and her post office take two desks; one cell of the post office and none other
  is left without. One bonus spot moves 0.15 m within the chef's office, off its chair.
- Her room findings stay at 222 (229 across the fleet): each new desk has its chair.
- Her data changes, so `drawn/titanic.txt` is rewritten; the reference's goldens read their own
  fleet and do not move. The other ships are not furnished by name (ADR 0134).
