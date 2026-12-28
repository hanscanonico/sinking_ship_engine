# 0108 — Skip to result

Status: accepted (2026-12-11); revised by 0132, 0585

Summary: Skip to result: the out plate offers Keep watching or Skip to result, and a skip steps the match thread flat out, unseen and unheard (`Ticking::skip`, the loop `quiet`), in 100 ms slices that publish how far it has got, to the result

## Context

Once the seat played is out, the match goes on to its result with the player watching: with
two or more seats still in that can be minutes (the owner's replays: 1 to 4 minutes on steep
decks). The owner decided (Q23 of the items spec) that the out plate offers to keep watching
or to skip to the result, the sim run ahead without drawing it. The sim is deterministic and
the input log holds every input, so the result is the one watching would have shown.

## Decision

1. **The out plate's buttons** are Keep watching (Esc, what Watch was), Skip to result, Rematch
   and Menu. It is up only while the seat played is out and the match is not won, so always
   with two or more seats in (ADR 0107).
2. **Skip runs the match thread flat out** (`Ticking::skip`, `Effect::SkipMatch`): it steps
   tick after tick with no wait, a slice of 100 ms at a time (`SKIP_SLICE`), publishing the
   tick it got to after each, so the window stays responsive and the plate shows how far it
   has got ("Skipping to the result · 03:12"). The skip stops between two slices when told to
   stop, paused, or asked to keep watching (Keep watching ends the skip, at the match's pace
   again).
3. **Unseen and unheard**: while skipping, the match loop is `quiet`: her sinking's drawing and
   the match's sounds are not told of its ticks; the tick it stops on tells them once. The
   shell's HUD, feed and `MatchStats` take every tick as ever, so the results are the same.
4. **It ends at the result**: the seat played is not the winner, so the match thread stops at
   the win (or the all out) and the results come up as they do after watching.
5. **Replays**: the log records every tick stepped, skipped or not: a skipped match's replay
   plays the same, at its pace.

## Consequences

- How fast a skip goes is how fast the ticks go: a Titanic match with many bots is CPU-bound
  at a few hundred ticks a second, a tug's at thousands; the plate's clock shows it.
- Her drawn effects (pours, particles) begun in the ticks skipped are not seen; behind the
  results' scrim, nothing shows it.
- `scripts/playtests/skip.txt` stands the seat idle until the sea takes it and presses Skip
  to result; `win.txt` reaches the win's plate with `--autopilot` on the tug, seed 19, 6 seats
  (seat 0 wins at 04:22.7 in the soak and plays on 52 s). A plate hears no press for 0.7 s of
  wall as it comes up (`PRESS_GUARD`), and a script waits the match's seconds: at `--speed N`
  it waits 0.7 × N s before a press, or the press is lost. Once the match is over, a script
  without `--menu` goes on by the wall clock, so it can wait on the results.
- The chain from the plate's click to the match thread is held on the CPU
  (`overlay::tests::a_match_skipped_from_its_plate_reaches_its_results`).
