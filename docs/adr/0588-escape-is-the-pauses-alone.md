# 0588 — Escape is the pause's alone, and no action is left without a key

Status: accepted (2026-12-28), extends ADR 0584

Summary: a key given to the pause that another action shows is refused ("Key in use"), as the exchange would hand that action Escape, which pauses whatever is bound and is not read back from the file; a saved file that leaves an action without a key gives it its own again (`KeyBindings::clashes`, `give_back_the_last_keys`)

## Context

An action given a key that another one shows hands it the old one in exchange. The pause's is Escape, which no row takes: it stops the
listening, is Back, and opens the pause menu whatever the pause is bound to. The pause on Space gave the jump Escape, so one press jumped
and paused; and read back, the file's Escape was left out as unbindable while Space stayed the pause's, so the jump had no key at all.
Found by changing the settings at random (`flow/settings_walked.rs`).

## Decision

- Such an exchange is refused, as one that leaves a switch of view on a replay's key is. The row says "Key in use".
- A file read is mended where an action has no key left: what took its own keys is let go, and that action has the game's again.

## Consequences

- To pause with the jump's key, the jump is given another first.
- A player whose file held the fault has the jump and the pause back on the game's keys, their others kept.
