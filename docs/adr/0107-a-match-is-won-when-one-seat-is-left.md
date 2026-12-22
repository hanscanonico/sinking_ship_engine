# 0107 — A match is won when one seat is left; the epilogue changes nothing

Status: accepted (2026-12-11)

Summary: A match is won the tick one seat is left in (`MatchVerdict::place`): placed first and told then, the sim playing on (the epilogue) until the winner is out or her sinking is over, nothing in it changing the result (`MatchStats` stops at the win); the winner's seat gets a plate, Continue or Results, and Esc brings it back; older replays refused by the data hash

Changes: revises 0056 (the end: won when one seat is left, not at her end) and 0081 (the soak's matches end won, not all out)

## Context

ADR 0056 made every match one of survival: a lone seat left played on until her sinking was
over (`end_tick`), and won only then. Measured on the owner's replays, that left the last one in
standing on a steep deck for minutes with nothing to do; the owner quit 2.5 to 3 minutes early
three times, and twice was the last one in, went out to the cold before her end and lost. The
owner decided (Q19, Q22 of the items spec): the match is won when one seat is left, the win is
locked in then, and a popup offers to play on to her end.

## Decision

1. **Won the tick one seat is left in** (`MatchVerdict::place`). In a match of two seats or
   more, the tick the last but one goes out the seat still in is placed first and
   `MatchEnded` is told with it as the winner: the result. With nobody left on one tick, the
   rule is as it was: `all out`, placed by how long each lasted, one alone at the top the
   winner. A match of one seat has nobody to outlast and plays to her end, as before.
2. **The epilogue.** After a win the sim plays on (phase `Live`) until the winner is out or
   her sinking is over, then ends (`Ended`, no second `MatchEnded`). Nothing in it changes the
   result: the winner keeps its place out or not (`SeatOut` says place 1), `MatchState::winner`
   is the seat placed first alone (from the places, no new snapshot field), and `MatchStats`
   counts no event after the win, so the results' times and counts are the win's.
   `MatchSim::is_over` still means nothing more is stepped; `is_decided` (and
   `MatchState::decided`) says the result is in.
3. **What ends the epilogue**: the winner going out, or her end tick, in the sim; or the player
   asking for the results (the win's plate's Results) or leaving, in the client, where the
   replay's log ends with play as for any match left early (ADR 0019). A replay plays its log to
   its end, the epilogue with it, and shows the same result at the same tick.
4. **The client.** A match whose seat played is not the winner (out, or watched) stops at the
   win and shows the results, as before at its end. The winner's seat gets the win's plate, in
   the results' look (ADR 0098): "You won", that nothing from here changes it, and Continue
   (Esc) or Results (R). Continue gives the seat back; the line "You won · Esc — results" stays
   over the match, and Esc brings the plate back. Results stops the match thread's steps
   (`Ticking::finish`), records the replay there, and shows the results made at the win.
5. **Replays recorded before this are refused**, as the battle royale's were (ADR 0056): the
   data hash now takes in the rule (`,won at one left`), so an older log is "made with other
   data" and listed as such, rather than played to a result it never had (a lone seat lost to
   the cold before her end would now have won). Playing them under the old rule would have
   asked a rule switch in the config, kept in step through `winner()` and the snapshot, for
   files the items spec's data changes refuse anyway.
6. **Transcripts** close with `winner seat N at <the win's tick>`, then `· played on to
   <last tick>` where play went on; the epilogue's events (the winner's `out · place 1`) are
   listed before it. "Sinking at the end of the match" is read at the win.

## Consequences

- Our goldens moved (ADR 0059): `golden_1701_8` (seat 7 wins at 07:39.1, played on to 07:41.2)
  and `survival_1_8` (seat 4 at 05:55.1, played on to 05:56.7) were both `all out` under 0056:
  the last seat in went out to the cold before her end. Their digests move with the win's
  place. `fast_hit_digests`, the Unity goldens and the walk-graph and floor-way goldens are
  unchanged; no Unity golden covers the end of a match.
- The pinned data hashes moved (`tests/survival.rs`); the quick soak's digests moved with the
  places told at the win.
- The soak checks the epilogue: a lone seat left of several has won, the result told at the
  win is the result at the end, and a match over with its winner still in is over at her end.
  Soak matches play every epilogue to its end, so it is soaked too.
- The bots read nothing of the match's end (`end_tick` paces nothing of theirs): they play the
  epilogue as any other tick.
- A replay of a match left at the win's plate is listed with its winner (`ReplayFile::ended`
  is now "decided").
