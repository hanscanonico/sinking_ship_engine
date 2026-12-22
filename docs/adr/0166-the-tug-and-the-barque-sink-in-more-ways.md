# 0166 — The tug and the barque sink in more ways, and the census watches the dive

Status: accepted (2026-12-17); revises 0146 (the census's measure, the tug's and the barque's wounds) and 0117 (the tug is reworked)

Summary: The tug and the barque sink in more ways: coal bunkers down the tug's sides and a bow crush that reaches her crew mess, the barque's side tanks parted amidships and her causes leaning less on her sides; `bots::sink_variety` reads how she lies halfway down her dive, so the freighter's ends told at last; every ship held to 40% a way over 200 seeds (the ferry 50%); the soak's hull takes in her shell

Changes: revises 0146 (the census's measure, the tug's and the barque's wounds), 0117 (the tug is reworked)

## Context

ADR 0146 left three small ships mostly sinking one way: the tug 88%, the freighter 60%, the
barque 57%. Traced from afloat to gone, the three are not alike:

- **The census stopped looking too soon.** It judged a ship by her trim until her main deck went
  under, and called her level under 8°. The freighter is 180 m long with 2.5 m of freeboard: an end
  goes under at 1.6°, so she could never be told by the head or the stern. She is: she stands
  on one end or the other, at 45 to 70°, after the census stopped.
- **The tug's sameness is real.** Every compartment spans her beam, so she cannot hold a
  list; and a crushed bow opened only her small fore peak. She settled level and went by the stern.
- **The barque's too.** Each side tank is one space the length of her, 39 m, behind a lining
  that hardly leaks. A wound in her side fills a whole flank and turns her over.

## Decision

1. **The census reads how she lies halfway from her main deck under to gone**
   (`bots::sink_variety::Sinking::way`): on her side past 15° of heel that outdoes her trim, by
   the head or the stern past 8°, else level. Capsized, aground and afloat are as they were. Each
   line names its wounds' causes.
2. **The tug has coal bunkers down her sides** (`bunker_p`, `bunker_s`): 1.45 m wide, the length
   of her engine room, keel to deck, behind the walls her engine room already had (2.7 m from her
   centreline, her shell at 4.25). Nothing seen or walked on changes. A shallow wound fills one
   bunker and lists her; a deep one opens the engine room too. They breathe into her
   forecastle: an outlet on the towing deck let the sea down them, and sank her with her casing
   door shut.
3. **Her crushed bow reaches the crew mess** (start 4.6 to 7.5 m, 3.5 to 6 m long), so she
   lies 6 to 7° by the head for most of such a sinking.
4. **The barque's side tanks are parted amidships** by a bulkhead each (`side_tank_aft_*`,
   `side_tank_fwd_*`), and her causes lean less on her sides: scrape 2 and ram 1, crushed bow and
   raked bottom 3 each.
5. **The new cells come last in her list**, so every index the drawing and the goldens hold stays.
   `sinks_typically` and `sinks_after` are set from the new medians, as ADR 0146 sets them.
6. **The freighter is left as she is.** So is the ferry: she turns over in 46% of her
   sinkings, but with lists and trims of their own before it.
7. **The test holds every ship**, over 200 seeds each: no way over 40%, the ferry 50%.

## Measured

The commonest way, 200 seeds, by the new measure:

| ship | before | now | now, every way |
|---|---|---|---|
| tug | 44% (by the stern, level) | 37% | on her side 37%, level 33.5%, by the stern 23.5%, by the head 6% |
| barque | 53% (capsized) | 36% | capsized 36%, level 27%, on her side 20%, by the head 14.5%, by the stern 2.5% |
| freighter | 31% | 31% | as before |
| trawler | 31% | 31% | as before |
| steamer | 30% | 30% | as before |
| titanic | 28% | 28% | as before |
| ferry | 46% | 46% | as before |

The "before" of the tug and the barque is over 400 seeds. By the old measure the tug was 90% level.

## Consequences

- A replay recorded on the tug or the barque before this is refused as data that changed.
- The quick soak's digests of those two ships changed; the other twelve did not.
- The soak's `outside_hull` rule measured from her decks and ramps alone. One seat in 250 barque
  matches climbed onto her stem as she lay on her side, 2.1 m past her last deck and still on
  her. Its box now takes in her shell (`checks::hull_of`).

## Not done

- **The tug never capsizes**, and goes by the head in few sinkings: even bow down, the water
  runs aft down her open stairs and takes her stern at the last.
- **The barque seldom goes by the stern** (2%).
- **The Titanic's lasting list** still needs her cells split along her centreline (ADR 0146).
