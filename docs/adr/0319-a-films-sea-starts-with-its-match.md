# 0319 — A film's sea starts with its match

Status: accepted (2026-12-22); extends 0121, 0179

Summary: A film's sea starts with its match: in a recorded run the sea, the people and the gulls are drawn at the time since the match was made (`Counted::drawn`), its loading's 61 to 117 frames left out, so one script filmed twice shows the same water (12.8 levels apart at a door, now 0.1) and main's film can be held to a branch's

Changes: extends 0121, 0179

## Context

Sessions judge her water by filming one script on main and on their branch and comparing the two.
ADR 0179 has a filmed frame wait for its water so that "two films of one moment are the same". They
were not. The same script filmed twice by the same build showed the same match, bodies and
light, but other foam: at a door, 12.8 of 255 levels apart on average, more than many a change
to the water makes. A blind review of such films judges the foam's luck too, and took 16 pairs
over two films to say anything.

The sea, the people and the gulls are drawn at the run's time, and a recorded run's time is its
frames' (ADR 0121), those of the loading included: 61 to 117 of them before the match was made,
as the machine was busy or not. So each film's sea, and the first step of its people's water,
was up to 2 s from the other's.

## Decision

In a recorded run, what is drawn by the run's time counts it from its match's making
(`Counted::drawn`). The match's own clock already did. A run by the wall's clock is as before.

## Consequences

- The same script filmed twice: 0.1 levels apart at the same door, 0.03 with both pictures
  shrunk eight times.
- Two drafts (ADR 0318) are 1.5 apart, 0.29 shrunk: the grain and the jitter still go by the
  renderer's own count of frames, the loading's too. Their water is the same.
- What differs between a film of main and one of a branch is now the change, at the same `pace`
  and the same script: the water carries on from what came before it.
