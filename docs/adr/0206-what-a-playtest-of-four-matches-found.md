# 0206 — What a playtest of four matches found

Status: accepted (2026-12-18)

Summary: What a playtest of four matches found: the lurch's chip only in its last 5 s (`SinkSchedule::lurch_in`; the bots' warning unchanged), a language change makes the HUD again at once even paused, the results and logbook read the HUD's clock (`MatchStats::on_clock`: the countdown in), `--help`'s crowd is 64 to 128 seats

## Context

Four matches were played by script and bot, each on a different ship and time of day (steamer,
Titanic, ferry at night, barque at dusk), along with five minutes of random presses through the
screens. The bugs found were filed from inside the game with F8 (ADR 0205). Three of them are
visible to a player:

- **The lurch's chip stood for minutes.** A ship's lurch is warned from the moment she loses
  her roll stiffness, if that comes earlier than `lurch_warning` before the lurch. The Godot
  game does this too. On the steamer, seed 1082196727, she lost it at 00:24 and lurched at
  08:32, so "LURCH TO PORT — BRACE" stood for eight minutes over a deck where nothing moved.
- **A paused match's HUD kept the old language.** The match thread makes the HUD once a tick,
  and a paused match has no ticks. After a language change in Settings, the pause menu spoke
  the new language and the HUD behind it the old one, until the match was resumed.
- **The results disagreed with the clock by the countdown.** The HUD's clock counts from tick
  0, and so do the replay's bar, `--at` and a report's clock. A time dry counts from the end of
  the countdown, 3.1 s later. A seat that went out with 04:22.7 on the clock read "Survived
  04:19.6".

## Decision

1. **The lurch's chip stands only its last 5 s** (`LURCH_CHIP_SECONDS`).
   `SinkSchedule::lurch_in` says how far the warned lurch is. The pose's `lurch_warning` is
   unchanged: the bots still brace and keep off the low rail through the whole warning, and the
   goldens stay the same.
2. **A language change makes the HUD again at once** (`MatchLoop::speak`), and the run loop
   publishes it, paused or not.
3. **The results, the out plate and the logbook read the HUD's clock**
   (`MatchStats::on_clock`: a time dry plus the countdown). The sim's `dry_ticks`, its
   snapshot and its digests are unchanged. Logbook records kept before this read 3.1 s short.
4. `--help` says what a crowd is: 64 to 128 seats, not anything past her most.

## Consequences

- A player sees the lurch's warning when bracing for it helps, not as a fixture of the HUD.
- What the HUD says always follows the settings, paused or not.
- A time on the results can be found at that time on the replay's bar.
