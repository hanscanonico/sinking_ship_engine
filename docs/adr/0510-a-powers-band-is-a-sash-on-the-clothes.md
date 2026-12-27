# 0510 — A power's band is a sash on the clothes

Status: accepted (2026-12-25); revised by 0566

Summary: The band a seat wears for each kind of bonus it holds is a sash drawn taut round the clothes it wears and skinned as they are (`sashes::Trunk`), so it bends, leans and turns with the body and goes under the arms; it was a rigid hoop that stood off the chest and cut through the arms

Changes: amends 0112 (the bands' shape; their order, heights, depths and colours stay)

## Context

Filmed through a bot's eyes on the ferry, a man holding a bonus had a flat hoop floating round his
chest: one ellipse for all seven figures, hung square to the line from hips to neck. It stood
centimetres off a slim chest, sank into a stout one, cut through the upper arms, and stayed stiff
as the body under it leaned, reeled or crouched. Whoever holds a bonus wears one all match long.

## Decision

- **Cut from the clothes themselves.** In the bind pose, each part a seat wears is cut by a level
  plane every centimetre up the trunk, sleeves left out (`SLEEVE`), and each level's convex outline
  is the line a taut sash takes over them. It bridges a hollow back or an open jacket.
- **Skinned as the cloth under it**: each corner takes the weights where the outline touches, blended
  between, and the sash is drawn on the figure's own joints. Nothing is placed each frame.
- **Made ahead.** A trunk takes about 5 ms, once for a figure and its clothes; one is made a frame
  before any is needed, and a sash for each height and depth as it is first worn.
- Rejected: painting the band in the figure's shader, which would follow every fold and lapel
  underneath, and look like dye, and add a cost to every pixel of everyone's clothes.

## Consequences

- A sash stands 1 cm off the clothes; a jacket's lapel can still show over its upper hem.
- `seat_charge` keeps the rows and colours; its hoop, and the hips, neck and heading it was hung
  by, are gone.
