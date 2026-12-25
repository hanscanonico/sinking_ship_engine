# 0502 — The film's wet hair hangs in hanks, and its clothes lie as worn

Status: accepted (2026-12-25); revised by 0527, 0548

Summary: intro film's people: soaked hair parts, clings to brow and cheek and hangs in hanks off the neck and over the collar (`clinging`, `off_her_neck`, `OVER_BROW` in `film_hair.py`), and what lies on the neck goes with its skin (`LIES`); hair takes the sky's gloss strand by strand (`HAIR_ENV_TONES`); a painted fold's far side keeps a share of the light (`FOLDS_LOSE`); a muffler lies inside a coat's collar, a dress coat has its bow, open shirt and waistcoat, skin under cloth is sunk away, a lifebelt's strap holds down her collar (`held_off`, `HER_COLLAR`); a film's lamps bounce a share of their light (`Looks::bounce`); nostrils and mouths are thin skin

Changes: revises 0480 (collars, linen and straps), revises 0481 (`shade_folds`), extends 0447 (locks), extends 0368 (`bounce`)

## Context

Hair and clothing had 4.5 and 5.5 of 10. Wet hair was the dry shape with a shine on it, and grey: every strand gave
back the whole sky. Painted folds went black on their far side in a grazing light. A muffler lay over a turned-up
collar, a dress shirt had no bow, and arms and breasts came through cloth where a pose bent it.

## Decision

- **Wet hair is let down again as the sea leaves it**: from a parting, in hanks that lie to the brow and the cheek,
  slide off the shoulder before or behind it, and dry in a slow wave. Those that lie on her neck are weighted as its
  skin is: by their height alone they went into it as she turned her head, and came out in a dark patch at the collar.
- **A strand's tone says how much sky it gives back**, so a wet head is dark with bright lines on it.
- **A fold's far side loses only a share of the light**, the more the squarer the lamp stands to the cloth.
- **What is worn together is cut together**: muffler, bow, front, waistcoat, straps and linings, and skin that is
  never seen is moved in under them.
- **A share of each lamp comes back from all about it** (`bounce`, 0.07 in the film), as in a room with walls.

## Consequences

- A match's people wear the same cloth, hair and skin, so its looks change a little: the baseline is taken again.
- Dressing starts from the committed `.blend`s: a figure dressed twice over opens at its seams.
