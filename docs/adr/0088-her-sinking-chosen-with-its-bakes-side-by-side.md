# 0088 — Her sinking chosen with its bakes side by side

Status: accepted (2026-12-11); revised by 0146 (a choice holds its wounds; a bake too fast is drawn again)

Summary: Her sinking chosen with its bakes side by side: the game hosts the must-sink rule's bakes on up to four threads (`bots::bake`), the choice the same to the byte, so the Titanic's match is made 1.1 s sooner; and baked ahead of Play while the menu or the results show (`Effect::BakeAhead`), the match sharing it

## Context

A match's sinking is chosen by the must-sink rule (`sim::sinking::must_sink`): a hit is
drawn and her whole sinking baked from it; where it leaves her afloat another is drawn and
baked, then the fallback's rungs, then the sure hit. The rule was ported to hand its bakes
out (`Choosing::next`, `baked`) so that a host may run several at once and get the choice
it gives in turn, to the bit: Unity's `SideBySideBakes`, held here by
`game/sim/tests/bake/side_by_side_bakes.rs`. The sim starts no thread, and the game had no
such host: the match's task asked for her schedule and the rule baked in turn.

Once her fittings' levels were off the window's thread (ADR 0085), that was what a big
ship's start waited for: the Titanic's sim made in 2.8 s, 2.4 s of it the bakes.

| bakes in turn (alone, release) | bakes | each | in all |
|---|---|---|---|
| Titanic, seed 1701 | 5 | 0.15, 0.56, 0.50 s afloat …, 0.87 s taken | 2.2 s |
| Titanic, seed 1 | 2 | 0.23 s afloat, 1.32 s taken | 1.55 s |
| Titanic, seed 7 | 4 | 0.13, 0.15, 0.17 s afloat, 0.88 s taken | 1.33 s |
| small Titanic, seed 1 | 2 | 0.11 s afloat, 0.72 s taken | 0.83 s |
| ferry, seed 1 | 4 | 0.02 to 0.05 s | 0.14 s |

## Decision

**The game hosts the rule's bakes side by side** (`bots::bake::sinking_beside`): up to
`width` bakes at once, each on a thread of its own, handed back as they end; a bake past
the one chosen stops at its next slice of 8 steps. The match's task calls it before it
makes her sim (`match_loop::choose_sinking`), a replay's too, with a width of half the
hardware threads, four at most: the other half is the frame's (ADR 0086), and the bots'
pool is idle until her match begins.

The host is in `bots`, beside the pool that spreads her seats: the sim stays without
threads (`game/sim/clippy.toml`). Where a thread cannot be had, the rule finishes in turn
on the bakes handed out, as it always could.

Not chosen: baking from the moment her config is made, before the window's renderer is
(3.5 s at the game's start): it would only serve a match started from the command line,
since the menu makes her config as Play is pressed.

## Consequences

- The choice is the same, to the byte, at any width (`game/bots/tests/bake.rs`, the
  sim's own tests): replays, the soak's digests and the goldens do not move. The soak and
  the tools still bake in turn; their matches are already side by side.
- The Titanic's match is made 1.1 s sooner (with ADR 0085's fittings): "match made" at
  6.55 to 6.81 s since the game's start over four seeds, against 7.74 s; her sinking
  chosen in 1.27 to 1.74 s where the sim took 2.8 s. The small Titanic's: 0.81 s.
- What is left is the taken bake itself, some 2,600 to 2,850 steps of the Titanic's
  flooding at 0.3 to 0.45 ms a step, and her figures dressed on the window's thread (0.6 s),
  now the last thing her start waits for.
- A seed whose first hits sink her gains least: the bakes begun beside the taken one are
  for nothing, on cores her fittings are gathered on meanwhile. The Titanic at seed 1 (two
  bakes, 1.55 s in turn with the machine to themselves) is chosen in 1.74 s in the game;
  what in turn costs there at that seed was not measured.
- The log says how it went: "her sinking chosen in 1266 ms: 4 bakes, up to 4 at once".

## Since (the same day): baked ahead of Play

The menu knows the match Play will make before it is pressed: its choices, and the seed
typed or the next one its drawer gives (`Flow::next_seed`, read without drawing). So the
sinking is baked while the player still looks at the menu, as Unity's lobby did with the
same parts of the sim (`MatchChoices`' kept ships, `MatchConfig::share_sinking`).

- **The flow** asks for it (`Effect::BakeAhead`) once the menu's choices have stood 0.6 s
  (`AHEAD_SETTLES`), and behind the results for Play again's match. Play's match takes
  the rule baked ahead where they sink alike on the same seed (`share_sinking`): its
  seats, tier, bonuses and Watch may differ. Nothing is asked again for choices that
  sink as the one ahead does.
- **One fleet** (`Flow::fleet`): every match the flow makes is made over the ships it has
  read already, which sharing asks (the very same layout), and a ship's file is read once
  where each Play and each ship shown read it again.
- **The window** bakes it on a thread (`match_loop::BakeAhead`); a new one, a replay or a
  match of another sinking stops it at its bakes' next slice
  (`bots::bake::sinking_beside_until`).
- **One host at a time** (`bots::bake`): the match's task waits for the bake ahead to end
  and finds the rule chosen. Two hosts of one rule would each bake its hits.
- **A replay watched from the results** takes the sinking of the match just played, the
  same way: it is not baked again. One chosen from the list still bakes its own.

From Play pressed to "match made", the Titanic from the menu (her ship drawn behind it):
0.8 s where her bake had ended (`her sinking chosen in 0 ms: 5 bakes, up to 4 baked
ahead`); pressed 0.7 s after she was picked, 2.0 s, 1.1 s of it the rest of the bake.
Before this ADR her sim alone took 2.8 s after the press.

The cost is a bake in the menu for each set of choices stood on: up to four threads for
1.3 s on the Titanic, 50 ms on the steamer; given up as the choices change.
