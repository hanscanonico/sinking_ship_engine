# 0356 — Hard bots fight in earnest from the time she goes, and read a throw

Status: accepted (2026-12-22); revised by 0596 (its tempers), 0600 (its charges, and the edges it keeps off); revises 0056 (when a bot spars), 0081 (what breaks its patience) and 0106 (a bot hanging off her)

Summary: Hard bots fight in earnest from 13% of her decks under, not 45%, and read a throw (`BotThrows`): whom a shove would put over an edge or a vaulted railing, straight, aside or charged, and where they could be thrown themselves; stand-offs broken off, grudges, tempers, steadier hands; `rivals` plays two profiles in one match, the soak takes `--tier`; 71% of wins against the hard bots before

Changes: revises 0056 (when a bot spars), 0081 (its patience outlasts a step aside), 0106 (a bot with no way up from a hold drops)

## Context

The owner asked for bots like an AAA game's, in hard mode above all. What made a tier hard was
its reflexes: a view 4 ticks old instead of 7, a steadier aim, a quicker turn. Measured and
watched, hard bots:

- **held back nearly all match.** Nine shoves in ten were sparring (ADR 0056): till 45% of her
  decks are under, none that could send a seat at an edge. A seat was credited 0.5 knockouts.
- **did not know a throw.** Every railing counted as safe, though a shove takes a body over one
  it stands within 1.3 m of, and a full charge from 4.3 m; nor did any bot see that it stood
  where it could be thrown itself.
- **stared each other down.** Two bots braced nose to nose till their stamina ran out: 49 s a
  seat in a match of hard bots, plain to see from a player's eyes.
- **stood wedged.** A wriggle out of a pinch lasted two thinks, 4 ticks for a hard bot: 120
  distinct hard bots stuck over 960 matches. The soak had only ever played the normal tier.
- **hung on.** A bot caught by a hold it could not pull up from stayed till its arms ran dry,
  15 s, over a floor it could have dropped to: in 7 of 150 matches on the tug.
- **all played alike.**

## Decision

1. **In earnest from 13% under** (`spar_until` 0.13 for hard, where `refuge_from` is). Easy and
   normal keep 0.45. She still has her quiet opening; none at all halved the matches.
2. **`BotThrows` reads what a shove would do** by the sim's own numbers: the stagger's friction,
   then the ground's, and whether the body meets a railing at `vault_speed`. A test holds it to
   64 shoves the sim throws. From it a bot
   - picks its target and lines up by throws, over railings too (`throw_read`);
   - shoves straight, or looks 34° off to send the body aside (past the autoaim's cone, inside
     the shove's), or charges where only a charge would do and nobody threatens it;
   - steps off the line of a seat that could throw it (`back_read`, `back_reach_m`), and bends
     its way inboard with others about (`inboard_weight`, `inboard_from_m`).
3. **It shoves at where a body will be** (`shove_lead`), its sparring check made from there too:
   made from the old place, sparring bots put seats over the side by mistake.
4. **A full charge is answered with a shove** (`charge_answer`): a brace does not hold one. A
   bot fast enough to tackle does not shove.
5. **A stand-off is broken off.** Braced `brace_most_s` at a seat that throws nothing, a bot
   backs out of reach still facing it for `brace_rest_s`, and while sparring lets it be.
6. **Grudges and feuds** (`grudge_weight`, `grudge_s`): it leans to the seat that shoved it
   lately. The seat that sent it into the sea it spars with no more.
7. **Tempers** (`BotTemper`, `temper_spread`): bruiser, stalker, survivor and scavenger, dealt
   round the seats from the match's seed, each leaning a few knobs. They change no strength.
8. **Steadier hands, every tier.** A step aside is seen through for 8 ticks, a stick turns back
   at most every 7, and a wriggle is held 8 ticks and longer each time, whatever the think.
9. **No way up from a hold, it drops** (revises 0106): hand over hand both ways along it,
   sloping or not, and after 2.5 s it lets go if a dry floor is under it. Over the sea it holds.
   Standing on a walk narrower than its margin, it is pushed off neither side.
10. **It looks at who is near** (`watch_near_m`) when it has nobody in mind.

Easy keeps every read at 0, with tempers and a longer brace; normal has them at about a third.

Two profiles are held to one another by `rivals` (`docs/tools/soak.md`): half her seats each,
every seed again with sides swapped. The soak plays any tier with `--tier`.

Tried and left out: holding a shove at a body just off its feet, which keeps them for a second
(wins 46%); a brace dropped with no step back (39%); hunting off the perch (even).

## Consequences

| | Before | Now |
|---|---|---|
| Hard against today's hard, 150 matches on seeds not tuned on | 29% of wins | 71% ± 4 |
| The same as merged, 80 matches on seeds newer still | 21% | 79% ± 4 |
| Distinct hard bots stuck over 960 matches | 120 | 34 |
| Knockouts credited a seat, there | 0.17 | 1.27 |
| Against today's hard given 1 alone, 150 matches | 33% | 67% ± 4 |
| Normal against today's normal, 100 matches | 40% | 60% ± 5 |
| One normal seat among seven hard: wins, time dry, 150 matches | 8.7%, 327 s | 4.0%, 244 s |
| Seconds in a stand-off a seat, all hard | 49 | 14 |

- One normal seat among hard bots still places 4.8 on average, as before: they do not gang up.
- A match of hard bots ends sooner: a seat is dry 290 s on average, against 391.
- Bots cost 0.1 ms more a tick for eight on the steamer, in turn (0.63 to 0.74 ms).
- The bots' goldens, the soak's digests and the looks with bots in them move.
- What a bot knows is unchanged: its view, as late as before, and nothing of what is to come.
