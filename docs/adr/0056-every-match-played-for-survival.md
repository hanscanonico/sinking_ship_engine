# 0056 — Every match played for survival

Status: accepted (2026-12-09); revised by 0081, 0107, 0356

Summary: Every match played for survival

Changes: drops the battle royale goal (from the port, no ADR) and 0006's goal field; revises 0001 item 4 in part

## Context

The port came with two goals a match could be played for (`MatchRules.MatchGoal`, #60):

- **the battle royale** (`last_standing`, the default): over as soon as one seat is left, that
  seat the winner. Bots hunted the last few seats (`hunt_at_seats`, `BotSearch`), and they
  stopped sparring a fixed time after the match went live (`spar_for_s`).
- **survival** (the menu's Survival checkbox, `data/match/survival.json`): a lone seat plays on
  until her sinking is over. Seats are placed by how long they lasted. Bots fight only over their
  refuge and their highest ground, once refuge_from of her is under water. Until then they spar
  by a shove's whole carry more, and only the sinking takes that margin away.

The owner decided the two should be one, and that the one should be survival: the game is about
staying aboard while she goes down, and a lone survivor should have to outlast her too.

## Decision

1. **One goal.** `MatchGoal`, `MatchRules.goal`, `MatchConfig.goal` and the `goal` choice are
   gone, along with `--goal` on both command lines, the `goal` key in the match data and
   `data/match/survival.json`. `MatchVerdict::place` ends a match when nobody is left, or when
   one seat is left once her sinking is over (`end_tick`).
2. **The bots play survival's game only.** `BotTargeting` always fights over refuge and perch.
   `BotPacing` is paced by the sinking alone. `BotSearch`, `BotView::seats_left` and the profile
   knobs only the battle royale read (`hunt_at_seats`, `search_forget_s`, `spar_for_s`) are gone,
   from the code and from `data/bots/*.json`.
3. **Players see one mode.** The menu's Goal row is gone. The HUD asks "Stay aboard as long as
   she floats.", and the results and out plate always say how long a seat lasted ("Survived …",
   "Lasted longest: …"). The battle royale's phrases are gone from the code and the catalogues.
4. **Replays.** The data hash still adds survival's goal (`,1`) as it always did for survival.
   So the default match hashes as survival did before (pinned in `tests/survival.rs`), and a
   survival replay recorded before this change still plays. A battle-royale replay's hash lacks
   it, so it is refused as made with other data instead of being played wrong. Old replay files
   name a `goal` choice; `ReplayFile::GONE_CHOICES` reads it and lets it be.
5. **Transcripts** no longer open with `goal survival`. They always close with the count of
   seats in at the plunge, and with `all out` (never `draw`) when nobody is left.

## Consequences

- `golden_1701_8` and `fast_hit_digests` (formerly `battle_royale`) were battle-royale matches
  held to the C# answers. They are taken again under survival and are now the sim's own goldens.
  `survival_1_8` is the C#'s still, less its first line.
- The battle royale's tests are gone, not rewritten: the goal against goal comparisons, the last
  two fighting to the death, sparring that ends with the clock, and the last bot searching for a
  hidden seat. Tests that compared the two goals now check survival's side, with a control where
  one is needed.
- Test fixtures: a match of one seat now ends when her sinking does, and many fixtures were
  over in seconds or at once. `sinking::held` keeps every test scenario at its last keyframe
  for an hour (`sims::HELD`), so a lone seat plays on. A scene set after her plunge asks for
  `sims::config_over` / `sims::sim_over`, where her sinking is over from the first tick.
  Tests of how a bot gets to a seat give it `bots::goes_at_anyone`, which goes at a seat
  wherever it stands, as every bot did before. `wet_match_golden` compares a scene's events
  with Godot's only up to the tick Godot's battle royale ended it.
- On a dry, level ship the bots now spar and keep their ground instead of hunting. A match is
  quieter until she starts to go: that is the game survival was.
