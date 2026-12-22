# 0306 — A bot lets a crowded bonus be

Status: accepted (2026-12-21)

Summary: A bot does not choose a bonus two other bodies stand nearer to within 2 m (a third body jams a cabin), and lets one it gave up be twice as long each time; distinct bots stuck 91 to 31 over 1,920 matches, shoves landed -42% (the shoving inside those crowds)

## Context

Of the 91 distinct bots stuck in 1,920 matches, 42 were on the steamer, most in two of her
deckhouse cabins: 1.45 m by 3.3 m inside, a door 1.1 m wide. A bonus knocked loose in one
drew every bot in range. Five bodies of 0.8 m fill such a cabin: none could move, the one
in the door held the rest in, and they shoved one another, the bonus taken and knocked
loose again, for minutes. The soak told it as bots that moved under 0.4 m in 20 s while
asked to walk; a player would see a cabin packed with bodies to the end of the match.

Each bot was right alone: a way led to the bonus and it was worth the walk. No bot asked
who was there already.

## Decision

- **A crowd.** A bot does not choose a bonus that two other bodies stand nearer to than
  itself, within 2 m of it and on its level. The two nearest still go for it: a duel is
  the game. A third stays out, and one of three already there leaves.
- **Given up again, let be twice as long.** A bot that gives a bonus up (ADR 0113) lets
  it be 15 s the first time, then 30, 60, to seven doublings. It went back to one it
  could not reach every 21 s for as long as it lay there.

Tried and left out: a bot pressing for any bonus in reach, not only its own. Without the
crowd rule it took a fifth more bonuses and the steamer's cabins filled more often
(distinct bots stuck there 42 to 62).

## Consequences

- 1,920 matches against the same main: distinct bots stuck 91 to 31 (steamer 42 to 15,
  barque 14 to 3, trawler 19 to 4, tug 12 to 6).
- Shoves landed fall 42% (1,738,130 to 1,014,641) and slams 42%: what is gone is the
  shoving inside those crowds. What decides a match holds: seats entering the water
  -5%, kicks +9%, falls -16%; a match lasts 496 s as before.
- Bonuses taken -20%: one bonus was taken 2.9 times as it was knocked loose and taken
  again, now 2.3 times.
- One new test: one other by a bonus is a duel, two nearer are a crowd, the nearest of
  three still goes.
- The bots' own goldens and the soak's digests move.
- Not seen in the game: bots keeping out of a crowded cabin.
