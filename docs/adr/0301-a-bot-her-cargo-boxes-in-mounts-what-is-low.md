# 0301 — A bot her cargo boxes in mounts what is low

Status: accepted (2026-12-21)

Summary: A bot walking nowhere for 3 s with a prop against it jumps at a thing low enough to land on (ADR 0300), and a bot on a hatch's or crate's top steps down heedless of its edge: the steamer's alley beside her hatch held 22 of her 52 stuck bots, now 3

## Context

On the steamer, the two crates on her hatch slide off it as she heels, into the alley a
metre wide between the hatch and her bridge stair. A bot in that alley is then boxed in:
a crate before it, a crate or a wall behind, the hatch on one side and the stair's side
on the other. 22 of the 52 distinct steamer bots stuck in 384 matches stood there, for
minutes. Four more stood on the hatch itself, thrown there, and never stepped down: a
hatch's edge is a drop of 0.8 m to a bot, and it kept off it.

Since ADR 0300 a seat that jumps at the hatch or at a crate lands on it. Bots never jumped.

## Decision

Where the rules let a jump mount (`mount_control` over `air_control`):

- A bot that has walked 3 s within a body's radius of one place, with a prop standing
  within 0.15 m of it, jumps at a thing low enough to land on: a floor a body's width on,
  over a step up and 5 cm under a jump's height, the way it goes or the nearest of a
  quarter and a half turn to either side. Its stick holds that way for 24 ticks.
- A bot standing on a blocker's or a prop's top steers heedless of drops: it steps down
  where its way goes.

Tried first and left out:

- Jumping whenever stuck some thinks, cargo or not: on the steamer, more bots stuck (52
  to 60, and 68 with a longer wait) and 5% fewer bonuses taken.
- Any prop within 1.2 m: her wares stand all over her decks, so bots jumped at furniture
  in a crowd. Stuck rose on the other ships (103 to 112 in all).
- The count of thinks stuck never ran: a boxed bot jiggles 4 cm a think, which is "moved".

## Consequences

- 1,920 matches against the same main: distinct bots stuck 103 to 98 (the steamer 52 to
  45, the trawler 22 to 19, the tug 12, the barque 13 to 14, the ferry 4 to 8), shoves
  landed +0.3%, bonuses taken +1.3%, seats out the same. Every match differs once a bot
  jumps, so the other ships' counts move by chance. In the steamer's 384 matches the
  alley holds 3 bots where it held 22, and no bot is left on a top where 4 were.
- The seen-once test's match kept a bot on the half she turns because it stood stuck on
  her hatch: that test now plays under no mount, as it plays under no scramble.
- The bots' own goldens and 19 of the 20 soak digests move; two looks (a seat turned).
