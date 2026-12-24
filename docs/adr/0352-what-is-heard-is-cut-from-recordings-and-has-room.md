# 0352 — What is heard is cut from recordings, and has room to be loud

Status: accepted (2026-12-22); revises 0178; revised by 0361, 0370

Summary: What is heard is cut from recordings, and has room to be loud: steps, blows, water, engine, groans and the ice cut and layered from 115 CC0 recordings (`tools/make_foley.py`), many takes of what is heard often, beds for her hull and for ears under water, levels set part by part so the mix is at its limiter 1 to 2 % of the time, not 8 to 13; `listen`'s `only=`

Changes: revises 0178

## Context

Her engine, pours, steam, fires and bursts were shaped noise, and scored lowest of all the kit by a
model of listeners' judgements. A step had four or five takes, a shove five; the ice was a metal plate
played at 0.4 of its pitch, and dropped furniture a slowed step. The mix stood at its limiter in 8 to
13 % of a match's tenths of a second, so nothing in it could be louder than the rest.

## Decision

1. **`tools/make_foley.py` cuts and layers the effects from recordings**, all CC0, from FSD50K: 115 of
   them by 75 authors, each named in `assets/audio/SOURCES.md`. A sound is one good clean recording with a little
   behind it: stacks of five or six measured worse than what they replaced, and were dropped.
2. **What is heard often has many takes**: 8 steps on wood and on metal, 8 shoves, 6 swings, 6 splashes,
   10 creaks, 6 groans. The ice, a crack, a thud, a scrape, a stroke and a grab have sounds of their own.
3. **Two beds more**: her hull at rest, deep in her (`beds/hull`), and the water round the ears under it
   (`beds/under`).
4. **The levels are set by what matters**, each part measured alone over three matches: the ice, a
   burst and a groan over the horn and the blows; music and voices under those; steps, engine and beds
   beneath. The kit's old numbers, the Unity game's, no longer hold.
5. `--example listen` takes `only=NAME,…`, one part of the mix alone, and prints the score's moments.

What still comes from `tools/make_sounds.py`: the heart, glass, gulls, her dynamos and her straining
plates, whose scores were good. The old sea, wind and rush beds, the grunts and two wet landings were
kept for the same reason.

## Consequences

- Judged as heard, a run of steps or a string of blows in a small room, before and after:

  | | quality | | quality |
  | --- | --- | --- | --- |
  | pour | 4.8 → 7.1 | steps on wood | 7.3 → 7.7 |
  | engine | 4.4 → 6.3 | steps in water | 7.1 → 7.9 |
  | furnace | 4.8 → 6.3 | creaks | 6.6 → 7.5 |
  | steam | 4.6 → 6.0 | collapse | 6.5 → 7.3 |
  | seams | 5.2 → 6.5 | swings | 7.2 → 7.9 |
  | flood | 6.1 → 7.3 | shoves | 7.3 → 7.6 |

  Three fell. Wet landings went from 8.5 to 8.0, so the two old takes were put back beside two new. Bursts
  went from 7.6 to 7.3 and are now taken by a second model (CLAP) for a door bursting open and water, not a
  waterfall. Vaults went from 8.0 to 7.7: the old ones were a clink of metal, these a hand, a sleeve and a boot.
- A whole match goes from 6.0 to 6.9 on the Titanic and 6.3 to 6.5 on the trawler, and is at the limiter
  1 to 2 % of the time. It is 2 dB quieter on the whole.
- **No one has heard any of it.** The owner's ears are owed.
- Women still have the men's grunts, raised (ADR 0178): no CC0 set of a woman's was found.
- Nothing the match plays changes.
