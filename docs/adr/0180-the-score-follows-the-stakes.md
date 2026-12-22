# 0180 — The score follows the stakes

Status: accepted (2026-12-17); revised by 0351

Summary: The score follows the stakes: three layers made in the tune's key and tempo, brought in on the bar by the strike, the seats gone out, the sea at your feet and the brawl round you (`sound::score`); what lasts grows familiar, the last two never do

Changes: adds to 0008

## Context

One tune looped under every match at one level, whatever happened: the last two on a sinking bow
had the music of the countdown.

## Decision

1. **Three layers over the tune** (`sound::score`): `dread`, open fifths bowed low; `pulse`,
   drums; `drive`, low strings in eighths with great drums. The tune, Iridescent Deep, measures 64
   bars at 100 beats a minute in E flat minor; the layers are made by `tools/make_sounds.py` in that
   key and tempo, in whole bars, and start with it, so they never drift apart.
2. **The stakes set the tension**, 0 to 1 (`score::tension`): the strike, seats gone out, the sea at
   the listener's feet, the blows round them of late. Under water or freezing it is at least high,
   and with two seats left it is full. Before the strike only a brawl stirs it.
3. **Layers come and go on the bar**: in over one, out over three, so a lull does not empty them.
4. **What lasts grows familiar**: a third of the last 45 s' tension is let go, so a new turn is
   heard. Full tension never is.

## Consequences

- The menu's tune has no layers. The player's music volume sets them all.
- The strike is read from her schedule, so the score and the alarm hold after a replay's seek.
- Their levels were set by measurement, not by ear: `layers` in `soundkit.json`, read at run time.
- `--example listen` prints the tension and the layers.
- Nothing the match plays changes.
