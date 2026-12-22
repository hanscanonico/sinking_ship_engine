# 0146 — Her wounds drawn from realistic causes

Status: accepted (2026-12-13); revised by 0166 (the census's measure, the tug's and the barque's wounds)

Summary: Her wounds drawn from realistic causes: a scenario's `HitBands.causes` (a scrape, a bow crushed head-on, a bottom raked, her stern swung in, sprung seams, a boiler burst, a ram, a fire weakening a bulkhead), 1 to 4 wounds a match, each mapped into one damage; a swell one match in three (`swell_chance`); a drawn bake gone too soon thrown (`sinks_after`); the match's length as the root of her sinking against her typical one, 0.5× to 1.5× (`sinks_typically`, `length_least`/`length_most`); the results tell the wounds and the compartments open; newer fields hashed only when set; `bots::sink_variety` counts how she goes down, a test failing past 40% (the Titanic's top way 80% → 27.5%)

Changes: revises 0088 (a choice holds its wounds; a bake too fast is drawn again), 0117 (the sinking scenarios and the pacing are ours)

## Context

The owner felt that the Titanic always sank the same way. Their replays showed the same
thing: any early list righted itself within two minutes, and she settled level, then went by
the head. A census of 200 seeds on main (`bots` example `sink_variety`) confirmed it:

| main, Titanic, 200 seeds | share |
|---|---|
| broke up (by the head, all but a few) | 80% |
| by the head, whole | 14.5% |
| by the stern | 5.5% |
| level, lasting list, capsized | 0% |
| chosen: the drawn hit / a heavier rung / the sure hit | 66% / 17% / 17% |

The reasons:

- Every match drew one side gash from one set of bands.
- The sea was always still.
- One match in three ended on a heavier version of the drawn hit, or on the ship's one sure
  hit. The sure-hit matches all sank identically.

The owner asked, in a grilling round, for these:

- **Damage:** each match draws its own realistic damage, from every realistic cause, ice
  and otherwise, with 1 to 4 wounds.
- **Names:** no named scenarios and no picker. The players learn what happened from the
  results.
- **Sea:** it varies, from flat calm to a moderate swell.
- **Match length:** it varies from about 0.5× to 1.5×, with a too-fast limit beside the
  existing too-slow one.
- **Fleet:** every ship, the Titanic first. The must-sink rule stays.

## Decision

1. **Wounds are drawn from causes in the scenario's hit bands.** These are `HitBands.causes`
   (`WoundCause`) and `HitBands.wounds` (the count, least to most). A cause has:
   - a name and words for the results (`told`);
   - a weight as the first wound;
   - bands for its gash (start, length, depth, width, bite) and a chance of starboard;
   - `mirrored`, holed on both sides alike (a bow crushed head-on);
   - `breach`. With `breach` false the cause makes no hole, and the watertight wall across
     her nearest its start is weakened (a bunker or engine-room fire);
   - `with`: the causes a later wound is drawn from, so a match's wounds belong together.

   `IcebergHit::draw_wounds` draws them in a fixed order from the sinking stream: one
   moment, the count, then each wound's cause and gash. `HitMapper::map_wounds` maps them
   into one `HitDamage`:
   - each wound's holes keep their own names (`gash_…`, then `gash1_…`);
   - the first wound's trace is the one drawn;
   - the fittings are drawn once.

   Bands without causes draw one hit exactly as before. That is how the reference's frozen
   data still loads and draws.
2. **The must-sink rule takes the wounds whole.** `MustSink::drawn` gives the hit (the first
   wound), the wounds and their damage. `Choice.wounds` holds them; it is empty for a lone
   hit. A rung makes the first wound heavier and keeps the others. A client draws the wounds
   again, and the origin's bits now hold each later wound's start and width.
   `SinkScenario.sinks_after` throws a drawn bake gone sooner than it, as `sinks_within`
   throws one too slow.
3. **The sea:** `SinkScenario.swell_chance`. Any waves at all come with this chance, drawn
   before their height. A chance of 1 draws nothing more, as before.
4. **The match's length follows her sinking.** `SinkPacing.length_least` and `length_most`
   (0.5 and 1.5) bound the share of `length` a sinking plays in. The share is the square
   root of its physics length against `SinkScenario.sinks_typically`. A typical of 0 plays
   every sinking in `length`, as before; the coasts keep 0.
5. **The results tell the damage.** `MatchTranscript::wounds_told` gives each wound's words
   once, and `HitDamage::compartments` counts the spans between her walls across that hold a
   hole. `Words::wounds` puts them before the fate line, for example "Struck head-on, her
   bow crushed; her seams sprang: 3 compartments open." The words are in `fr.po` and
   `es.po`. A lone hit with no words, as the sure hit is, is told as a strike along her side.
6. **Data:** every ship's scenarios draw from causes:
   - a scrape (each ship's old bands);
   - a bow crushed head-on;
   - a bottom raked by a spur;
   - her stern swung into the berg;
   - sprung seams (never first);
   - a boiler burst (steam ships);
   - a ram by another ship;
   - a bunker or engine-room fire (never first; none on the barque).

   The Titanic's bands are set on her compartments: a crush long enough to open four or
   more, a ram that crosses a bulkhead, and so on, since she floats on the lighter
   versions. The other ships' bands come from hers: start and length scaled to the hit
   zone, depth to her draught, bite to her beam, and width to her length, since her volume
   goes as its cube. One match in three has a swell. The Titanic has `bakes` 5,
   `sinks_after` 600 s and `sinks_typically` 2700 s. Each other ship has its median, and a
   quarter of it as its least.
7. **Hashing:** `describe_fields!` takes a `newer:` list. A newer field is described only
   when it is off its default, so data without it hashes as before.
8. **The reference:** the sinking scenarios and the pacing are ours (`reference_data.rs`'s
   reworked list). The ported tests whose seeds were picked on the old single hit read the
   reference's scenario (`common::sinking::reference_scenario`) beside our ships. The new
   behaviour is held by `tests/bake/wounds.rs`.

## Measured

The census is `bots::sink_variety` (on the bots' job pool, since the sim starts no thread).
The test `bots/tests/sink_variety.rs` fails when one way (how she lay going down, and whether
she broke up) takes more than 40% of the Titanic's 200 seeds; `cargo run --release -p bots
--example sink_variety -- --ship NAME --seeds 1..200` prints any ship's census.

| this change, Titanic, 200 seeds | share |
|---|---|
| level | 27.5% |
| by the head, broke up | 22.5% |
| by the stern, broke up | 20.5% |
| by the head | 14% |
| by the stern | 8.5% |
| level, broke up | 7% |
| chosen: drawn / sure hit | 97.5% / 2.5% |

- Breaking up fell from 80% to 50%.
- 17% go in under 20 minutes of physics and 17.5% take over an hour.

The other ships' top way, on main and now, over 60 seeds each:

| ship | main | now |
|---|---|---|
| barque | 87% | 57% |
| ferry | 68% | 47% |
| freighter | 52% | 60% |
| steamer | 50% | 27% |
| trawler | 57% | 48% |
| tug | 92% | 88% |

## Not done

- **A lasting list on the Titanic.** Her heel stays under about 10°, because 75 of her 121
  cells span her beam and the water in them lies level across her. A list that lasts, or a
  capsize, needs her cells split along her centreline: a rework of her data of its own.
- **The tug and the freighter** still go down mostly level.
- **The coasts** end aground by design.
- **Only the first wound's trace is drawn** (her rents and the berg's path). A later wound
  floods but shows no rent.
- **The fixed sure hit** still ends 2.5% of the Titanic's matches.
- **The 40% bar holds the Titanic only:** the tug, freighter, barque, trawler and ferry are
  still over it (table above).
- **The Titanic's longest match** is about 1.41× her length, not 1.5×: `sinks_within` (5400 s)
  against her typical 2700 s caps the share at the root of 2.
