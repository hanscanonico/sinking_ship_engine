# 0106 — Scrambling up steep faces, and catching railings and deck edges

Status: accepted (2026-12-11); revised by 0356; amended 2026-12-22

Summary: Scrambling up steep faces, and catching railings and deck edges: Grab held on a face between the stand limit and the brace's hold (lower in water) goes any way at 0.9 m/s easing to 0.25 m/s, spending 8 stamina a second; a Grab press falling or sliding catches a railing or open deck edge in reach and hangs by it (hand over hand 0.6 m/s, pull up onto the deck by pressing onto it or Jump, Grab lets go, 6 stamina a second, a shove knocks it off); the bots use both; `scramble_and_hang` off for the reference's goldens

Changes: revises 0059 (the sim's rules part from the reference's behind a switch the Unity goldens turn off)

## Context

The owner's replays (the "more items" spec, Q10) end with minutes on decks of 25–45°: under the
stand limit (35°) a body walks, past it the face is no floor and every body slides into the
corner unless it braces, which holds it still and spends its stamina. Nothing gets it up the
deck again. The bots fare no better: on the Titanic, the steamer and the trawler (seeds 1–3,
eight seats) they spent 2 248 seat-seconds on a face past the stand limit, 1 724 of them
making no headway up it, and lost 889 m downhill for 146 m gained.

The port's rules (BrawlRules, `Movement::forces`) and the Unity port's goldens that hold them
know neither; the goldens press Grab, and walk every way, at random.

## Decision

1. **Scrambling, with Grab held.** On a face past the seat's stand limit and up to the brace's
   hold, a seat that holds Grab and walks goes the way it walks on hands and feet, held from
   sliding: up, across or down the face, at `scramble_pace_low` (0.9 m/s) by the stand limit
   easing to `scramble_pace_high` (0.25 m/s) by the hold, a share of it for a share of the
   stick. It spends `scramble_drain` (8 a second: 12 s from full); run dry (`exhausted`) it
   slides again, as it would without Grab. Past the hold nothing changes. Water lowers both
   ends of the band as it lowers the stand limit (`BrawlRules::wet_angle`), so 0.25 m deep a
   seat scrambles at 30° and not at 38°. The snapshot's `scrambling` says it did this tick.
2. **Holds caught at a Grab press.** A seat with stamina (not `exhausted`: arms run dry catch
   nothing, as they keep nothing), falling (but for its own jump, still rising), or
   sliding on its feet past its stand limit at `hang_slide` (1 m/s) or faster, catches at a
   Grab press the nearest railing or open deck edge (a platform's side with no floor within a
   step past it) whose line passes within `hang_reach` (0.5 m) of its circle, its hands
   between its waist and `hang_reach` over its head (`sim::hang_holds`). In the air it hangs
   off the hold, its hands on it; on its feet it holds on from the deck where it stands, its arm
   reaching, and goes no further along it than her deck runs. The hold wins over a
   prop or a bonus only so: a seat standing still or walking grabs what it grabbed before.
   The snapshot's `hang` names the hold: a railing's index plus one, an edge below zero.
3. **Hanging.** A hanger stands where its hold has it, out of the move and the landing:
   - its walk along the hold takes it hand over hand at `hang_speed` (0.6 m/s);
   - off her, pressing onto the deck (the stick `pull_up_press`, 0.5, of the way, within
     `pull_up_onto`, a cosine of 0.5, of the way onto it), or Jump, pulls it up where a swimmer's climb could stand
     it past the hold (`Surfaces::standing`), in `climb_time`, landing on the deck (`Landed`,
     no splash: no new event);
   - Grab again lets go: off her it falls from where it hung;
   - it spends `hang_drain` (6 a second: 17 s from full) and lets go run dry;
   - a shove that lands knocks it off, pulling up or not; it neither shoves, braces nor jumps;
   - its hold broken or gone, its frame turned or her pieces parted, it lets go;
   - other bodies pass it as they pass a climber: nothing pushes it off its line.
4. **Every number is in `data/rules/brawl.json`**, and `scramble_and_hang` switches the lot:
   on in every match; off where the Unity port's goldens (`match_sim_golden`,
   `wet_match_golden`, `movement_golden`) hold the sim to the reference's rules, which have
   neither (`tests/common::matches::reference_rules`). Their answers are unchanged. This
   revises ADR 0059: the sim's rules part from the reference's, behind a switch.
5. **The bots use both.** A bot on its feet in the band, with stamina, holds Grab while it walks
   up or across the face (its tier's `climb_across`, 0.3 of its way uphill, telling up from across) (not down it: there it slides faster); one falling, or sliding at
   the hold's speed toward water or an edge (`BotFooting::slipping`), presses Grab when a hold
   is in its reach, arms not run dry (falling, only one it could pull itself up from). Hanging off her it presses onto the deck, and along the
   hold uphill, or along a level one to its end and back, looking for room to pull up; on
   her deck it goes hand over hand up a hold that climbs, else lets go and scrambles on. It
   presses only once its view shows its last press. Its aggression is unchanged.
6. **The figure** (`game/drawing`): a hanger, pulling up or not, shows the climb (its arms the
   climb's too); a scrambler the crawl, its arms the climb's.
7. **The prompt says it** (`seat_marks::prompt`): "Hold Grab to scramble" on a face in the band,
   "Grab — catch hold" while a press would catch one, "Grab — let go" while hanging; in French
   and Spanish too.

## Consequences

- Soak, the Titanic, the steamer and the trawler, seeds 1–3, eight seats, `scramble_and_hang`
  off (as before it) and on (seat-seconds on a face past the stand limit and within the
  brace's hold, on their feet; metres along the slope):

  | | Off | On |
  |---|---:|---:|
  | On such a face | 2 385 s | 3 129 s |
  | ... making no headway | 1 433 s | 1 305 s |
  | ... standing still | 874 s | 799 s |
  | Gained uphill there | 331 m | 708 m |
  | Lost downhill there | 1 101 m | 1 177 m |
  | Hanging by a hold | 0 s | 153 s |
  | Seat-seconds in the match | 42 351 | 44 028 |

  More time on such faces, less of it still: the bots climb where they slid into the sea.
  Every match ends, with no hard finding. The soft ones move with where the bots stand, both
  ways: over seeds 1–8 eyes in her solids 10 off, 6 on; stuck bots 68 off, 86 on, 14 of the
  rise from one match, five bots brawling on a wall of her upended stern they lived to reach.
- The bots' goldens (`whole_matches`) and every quick soak digest moved (ADR 0059): the bots
  scramble and catch holds. The rules' goldens did not.
- The rules' data hash moved, so a replay recorded before this change is refused rather than
  played to another end. The data's fingerprint (`tests/golden/data_numbers.txt`) takes
  brawl.json's new numbers: 105 of them, where the reference's file had 98.
- The snapshot's version is 14 (`hang`, `scrambling`). `seen_once`'s lobby plays with the
  switch off: it checks the bots' framing, and needs them where they stood for it.

## Amendment (2026-12-22): a stagger wears off while a seat hangs

It wore off only on foot and swimming. A seat hit as it caught a hold stayed staggered for as
long as it hung, its Grab and Jump unheard till its arms ran dry, a player's as a bot's. It
wears off tick by tick there too (`Movement::hang`). Found by the soak's `hung`, which looks
for the floor under a hanging seat the way it falls: read in her own frame, 20 of its first 21
findings were of seats in her tipped over, with no floor to drop to.
