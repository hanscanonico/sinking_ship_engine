# 0144 — The flow's match as one value, its rules asked of its kind

Status: accepted (2026-12-13)

Summary: The flow's match as one value: `Flow::on`, an `OnMatch` (`Here { seat }`, `Replay(Watching)` with its file, where leaving goes, standing still and pace, `Online { seat }`) set where the match is asked for and cleared with it, in place of `online`, `watching`, `replay_paused`, `replay_pace` and `replay_starts_paused`; the rules drawn from them by hand now `Kind`'s (`pauses_the_match`, `in_a_room`, `rematches`, `holds_seat`, with `records` for the replay offered), one table of them; nothing the player sees changes

Changes: revises 0127 item 2 (the flow's `online` folded into the value), 0120 item 5 (its rules asked of `Kind`)

## Context

ADR 0127 made a match's kind one value, `match_start::Kind` (Played, Watched, Replay, Online),
for `MatchLoop` and `Ticking`, but left the flow's own fields: "the flow's `online` stays". The
flow (`flow.rs`, ADR 0019) still pieced the kind together from `online: Option<i32>` (a
server's match at this seat, -1 watched), `watching: Option<(file, WatchedFrom)>`,
`replay_paused`, `replay_pace`, `replay_starts_paused` and `state == Joining` checks. About
fifteen sites drew a rule from them by hand: Play again's match baked ahead only offline (in
`bake_ahead` and at the ending), the pause overlay that pauses nothing online, the pause key and
Resume asking a pause only offline, an online watcher's seat held (`online.is_some_and(|s| s <
0)`, twice), Leave and Again online leaving or going back to the room (the pause menu, the
results), no replay offered online, a failed match leaving the session, and the resets of
`back_to_menu` and `open_online`. A new kind, or a rule changed, meant finding them all.

## Decision

1. **The flow holds the match asked for, then shown, as one value**: `on: Option<OnMatch>`, with
   `OnMatch::Here { seat }` (the menu's Play or Watch, `--play`; -1 watches), `Replay(Watching)`
   (its file, where leaving goes, standing still, its pace; `--replay --at`'s standing still is
   its first `paused`) and `Online { seat }` (-1 watched). `OnMatch::kind()` is the match's
   `Kind`, `seat()` its seat. It is set where the match is asked for (`play`, `play_config`,
   `watch`, a session's match begun) and cleared with the match (`back_to_menu`,
   `open_online`). `online`, `watching`, `replay_paused`, `replay_pace` and
   `replay_starts_paused` are gone; `watching()`, `watched_from()`, `replay_paused()`,
   `replay_pace()` and `is_online()` read the value.
2. **The rules that follow from the kind are `Kind`'s methods, named by what they mean**:
   `pauses_the_match` (not online: the pause key and Resume ask a pause only of such a match,
   and the overlay is the online one otherwise; `allows(Pause)` asks it too), `in_a_room`
   (online: Leave leaves the room, Again goes back to it, a failed match leaves the session,
   the screens are the session's), `rematches` (played or watched: Play again's match is baked
   ahead behind the results) and `holds_seat(local_seat)` (an online watcher's seat stays held
   as the pause menu resumes or the match is joined). The results offer a replay only of a
   match that `records` (ADR 0127). Every site asks the value; none reads a field for it.
3. **One table for them**, beside the one of ADR 0127 and 0132: a row per kind, a column per
   rule (pauses, in a room, rematches, its replay offered, an unseated eye held).

## Consequences

- Nothing the player sees changes: the same effects in the same order on every press; the
  flow's, online and client tests pass unchanged.
- A new kind is a variant and a row of the table; a rule changed is one method.
- Left as they were: the flow's `State` routing (`Joining` still routes `made` to `joined`;
  the failure guard still names it), the online room and session in the flow (ADR 0120 item 1),
  `MatchLoop`'s private `is_replay` (a replay's ending is its log's) and the seat-based rules
  (`local_seat < 0` for the HUD's watching words, a win, the playtest's `give`), which are about
  a seat, not a kind.

Revises ADR 0127 item 2 (the flow's `online` is folded into the match's value) and ADR 0120
item 5 (its rules asked of `Kind`).
