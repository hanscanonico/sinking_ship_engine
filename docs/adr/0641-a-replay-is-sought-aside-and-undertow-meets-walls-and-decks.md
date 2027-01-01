# 0641 — A replay is sought aside, and Undertow meets walls and decks

Status: accepted (2027-01-01)

Summary: A replay's seek is stepped on a task of its own, never on the window's thread (`MatchStart::poll`, `placing`), the moment before drawn and heard on till it is there (`SinkingShow::ticker_aside`, `follow`); her drawing is told of a moment no tick was stepped to, and of nothing before it (`MatchLoop::skip_to`); a shove from the water (Undertow) reaches over a bulwark but through no wall and no deck (`REACHED_OVER`)

Changes: revises 0199 and 0202 (a seek steps aside, and what is drawn meanwhile), 0109 and 0111 (what Undertow reaches, which seat a bot turns to)

## Context

Found by reading and playing for bugs, with no report to go by.

- ADR 0202 has the clock say "…" while a first jump far ahead steps every tick up to it. It never
  did: the match was made on a task, then stepped on the window's thread, which drew nothing and
  answered nothing till it was done. 4.3 s to the end of a twelve-minute match of eight seats.
- A seek onto a moment kept steps no tick, so her drawing was told of nothing: paused there, no
  iceberg and no torn hull were drawn, and she stood whole and dry.
- The first tick after a seek was told as following tick 0: each room burst and each slide since
  the match's start was thrown again at once (52 effects where 6 were due).
- Undertow's shove asked for a wall between the two bodies at a height both share. A wall standing
  on a deck is over a swimmer's head, and a deck was never asked for: it took a seat in a
  deckhouse, or on the deck over a flooded room.

## Decision

1. **A seek is stepped aside.** `MatchStart::poll` hands a replay ordered at a moment to a second
   task, and gives it once it stands there. Left meanwhile, it is stepped no further (`Left`).
2. **The moment before goes on** till then: she is not dressed anew, and the one sought tells its
   sinking to a half of its own that the window takes up with it (`ticker_aside`, `follow`). The
   plan is the same one, so nothing of her body is made again.
3. **Her drawing is told where a replay stands**, a tick stepped or none, and from there on only.
4. **A shove from the water meets what stands or lies between the two**: a wall at the height of
   the seat it reaches for, and a deck over the swimmer. What is no higher than 0.7 of a body, a
   bulwark, it still reaches over.
5. **A bot turns only to a seat its shove would reach once turned to it**, as ADR 0111 has it: one
   behind a wall or on a deck below kept it still till the cold put it out.

## Consequences

- A jump that stepped for 0.97 s, in a playtest at 20 times, left no slow frame in its log: the
  window drew on. How long a jump takes is unchanged.
- The reference's goldens stand: it has no Undertow in them.
- Held by tests in `match_start.rs`, `powers.rs` and `bot_powers.rs`, each failing without its fix.
