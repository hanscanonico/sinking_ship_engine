# 0020 — The soak: bots-only matches played to their end and checked

Status: accepted (2026-12-06); revised by 0059, 0060, 0080, 0084, 0131 and 0140 (the per-tick checks are `bots::watch`'s)

Summary: The soak: bots-only matches played to their end and checked

## Context

The goldens hold the sim to the reference on the matches they record. Nothing played the rest:
every ship of the fleet, many seeds, Crowd mode, to the end, watching for what must never
happen. A change that broke one ship's late game, or a crowd's, showed only when someone played
it.

## Decision

1. **`game/bots/examples/soak.rs`** plays bots-only matches (`bots::config`, every seat a bot,
   the game's match) across ships, seeds and seat counts, one match per thread, each match's
   seats asked in turn. A match's result is a function of its ship, seed and seats alone
   (ADR 0005), so a finding reproduces from its repro line whatever `--threads` was.
2. **What it checks every tick**, once the countdown is over:
   - hard: a position or velocity not finite; a seat over a kilometre from her hull; a seat
     Grounded half a second on end off its surface (half a metre from its height, or over
     nothing a step under its feet); a seat Grounded over a metre outside her decks' outline;
     knockouts (seats left never go up, an out seat never comes back, its tick and place are
     sane, the match ends as its goal says and its winner was not out); a match not over by
     her sinking's end and 300 s; a panic (caught per match, with its message, place and tick).
   - soft (reported, not failing): **stuck**, a seat Grounded whose bot asked to walk over half
     of 20 s and moved under half a metre, on a floor it grips (a floor steeper than its grip
     angle may pin it against her side, as Movement means it to).
   - tick times: median, p99 and worst per match, each worst tick split into the sim, the
     bots' frames and the bots' reading of the snapshot, with its slowest seat and its events.
   - memory: the soak's own global allocator counts each thread's live bytes, and a match lives
     and dies on its thread, so its memory once loaded, at its most and at its end is in the
     report. More than 4 MB still held once the match is dropped is a hard **leak**.
4. **A memory budget** (`--memory-gb`, 8 by default): a worker takes the heaviest match not
   yet taken whose rough size (`memory_mb`, by ship and seats) fits beside those playing, so a
   sweep never plays ten liner crowds at once.
3. **`report.md` and `report.json`** in `--out` (`soak-out/`, ignored by git). Exit code 1 on
   any panic or hard violation. `--trace FROM..TO --trace-seats a,b` prints each seat's state,
   intent and input per tick, to follow a finding.

## What the first sweep found

All 8 ships of the fleet (the test-only `flat_deck` is not one), seeds 1–10, 8 seats and 64
(Crowd mode where her decks have room: barque, ferry, freighter, small_titanic, titanic):

- **No panic, no non-finite value, no seat leaving the world or her decks, no knockout
  inconsistency.** Every match ends before its cap once the cap is her sinking's end (the
  Titanic's is 1,329 s; a 900 s cap had called seven 8-seat Titanics unended).
- **Every bot built her pieces' walk graphs for itself on the tick it saw her part** — 100 to
  200 ms a bot on a Titanic, so 1 s in turn at 8 seats and 7 s at 64, the same tick for all of
  them (they read one delayed snapshot). ADR 0005 gave each bot its own floors; ADR 0010 built
  her decks' graph once and copied it, but not a piece's, nor a frame she turns onto. Fixed:
  `BotFloors::graph` copies (`WalkGraph::built_like`) a prototype kept in the match's
  `ShapeStock` under `walk-like/<piece>/<up>/<shut>`, built once behind a `OnceLock` by the
  first bot to need it (the others wait for it rather than build it too), over a `Surfaces` of
  its own never honoured. A frame with a watertight door's leaf sliding is not kept (as `Faces`
  keeps no such frame) and is built by each bot as before. Digests are unchanged
  (`tests/bot_floors_shared.rs`, the shape-stock and whole-match goldens); the 64-seat spike
  fell from 7.2 s to 1.3 s in turn: one bot's build, then a copy (~12 ms) each.
- **Stuck bots**, soft: most were bodies on a deck heeled or trimmed past their grip (a trawler
  at 40° of heel, a Titanic's stern at 43° of trim), held against her side or the cut by the
  slope; the detector now leaves those out. The rest are the ported bot brain's own
  (`sim::ai`, held to the goldens): a bot hunting a seat on the far side of a wall walks into
  it, a bot whose way to its refuge or a bonus runs through a crowd waits behind it. They match
  the reference's logic line for line and are left as they are.
- **Memory, not a leak.** The first full sweep reached 15 GB at 59 of 160 matches. Every match
  frees what it made once dropped (under 0.5 MB kept, the outcome's own strings; 36 small
  matches in a row on one thread stay at 12–21 MB), and the process grew because the heaviest
  ten matches, the Titanic crowds, all played at once and each holds more the longer it runs.
  A Titanic match: her shapes (the config's `ShapeStock`, her faces, frames and pieces as she
  breaks and tumbles) 87 MB loaded and 250 MB by her end; each bot's floors, its own copy of
  her decks' walk graph and `Surfaces` (ADR 0005, ADR 0010), about 7 MB loaded and 15 MB once
  she has broken; the input log, 28 bytes a seat a tick. So 8 seats are 140 MB loaded and
  440–690 MB by her end, 64 seats 590 MB loaded, 780–990 MB by 400 s and 1.8–2.9 GB by her
  end. The sim alone with 64
  idle seats grows 68 MB in 400 s. Per-bot copies are how the bots stay independent of each
  other (ADR 0005), so they stay; the soak gained the budget above.

## Consequences

- `cargo run --release -p bots --example soak -- --quick` (5 small ships, seeds 1–4, 8 seats)
  takes about 10 s on 20 threads; the default (every ship, seeds 1–3, 8 seats) 3 to 5 minutes,
  a Titanic's 900–1,400 s of match the longest. Every ship at seeds 1–10 and 8 seats takes
  about 5 minutes. A 64-seat Titanic plays in turn at about 21 ms a tick, 12 minutes of wall
  time a match, and holds up to 3 GB: within the default 8 GB budget two play at once, so
  the full sweep (`--seats 8,64`) takes over an hour. Use `--memory-gb` to fit the machine.
- The remaining spike when she parts is the first bot's build of her pieces' graphs (0.2–0.6 s).
  A `ShapeWarmer` run ahead of the match (C#'s MatchLoop did) would take it off the tick; the
  game runs one since ADR 0060 (the soak does not).
