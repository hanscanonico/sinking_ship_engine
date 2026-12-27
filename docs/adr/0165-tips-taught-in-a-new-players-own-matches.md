# 0165 — Tips taught in a new player's own matches

Status: accepted (2026-12-17), revised by 0562 (when a tip goes)

Summary: Tips taught in a new player's own matches: one at a time until done (walk, jump, shove, held shove, brace, grab), swimming and climbing as they are needed; what is learned kept in the settings, a toggle in Controls; read from the snapshots (`shell::lessons`), the sim unchanged

## Context

All a new player was told was one line of every key, gone 6 s after the countdown. Nothing said
that a shove held is a harder one, that bracing stops a shove, that bonuses are taken by hand,
or what to do in the water, where the cold leaves 8 s.

## Decision

1. **No tutorial mode.** The tips come in the player's own matches, one at a time, and each
   stands until they have done what it says: walk, jump, shove, a held shove, brace, grab. A
   match apart would need a ship, bots and rules of its own, and would be skipped.
2. **Two come as they are needed, before the others:** swim to her and climb out, while in the
   sea; find the stairs and go up, once wet to the skin in her rooms.
3. **What is done unasked is learned too**, so who knows the game sees next to nothing. One left
   undone gives way after 20 s, and comes back in the next match.
4. **What is learned is the player's** (`GameSettings::learned`, a bit a lesson), saved as each
   is, so going out early starts nothing over. Settings → Controls → "Tips for new players"
   puts them out for good, or starts them again.
5. **It is the window's alone** (`shell::lessons`): read from the snapshots shown, timed by
   their ticks. The sim, the replays and the protocol are unchanged. It speaks only to a seat
   the player holds and sees by, still in, with no plate up.
6. **On screen**: a plate under the prompt naming the keys bound, or the pad's; gold for 1.2 s
   and a click once done. While one is up, the line of all the keys gives way to it.

## Consequences

- A new action worth a tip is a `Lesson`, its line in `Words::lesson` and its sign in
  `Lessons::watch`; its bit goes last, since the players' files hold them.
- `scripts/playtests/lessons.txt` does each in turn (run with `--menu`).

## Not done

- Nothing teaches the powers the bonuses give, the ghost, or the free camera.
- Online the tips show as they do at home; nobody else sees them.
