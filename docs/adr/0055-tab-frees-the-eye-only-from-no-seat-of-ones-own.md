# 0055 — Tab frees the eye only when there is no dry seat of one's own

Status: accepted (2026-12-09)

Summary: Tab frees the eye only when there is no dry seat of one's own

## Context

The owner reported, more than once, that "the camera lost my body". The replay of 2026-12-09
(titanic, seed 435919100) showed nothing wrong in the sim: seat 0 walked up stair 1444 onto
E deck at 04:43.7, and from 04:44.4 to the end its input was dead still: no stick, no
buttons, the same look yaw for 100 s, while it stood there till the sea took it. That is
exactly what the window sends while the eye flies free: `Play::wish` gives a free eye's seat
an empty stick and holds its yaw, and the keys and mouse fly the camera instead. Tab toggled
the free eye at any time, so in a match a stray Tab (Alt-Tab, or a habit from other games)
took the eye 2.5 m back out of the head and the controls with it. The older replays show
the same dead-still runs ending matches (tug 02:38 on, steamer 01:23 on).

## Decision

Tab frees the eye (`view::may_fly_free`) only for a watcher (no seat of its own, as in a
replay) or once the local seat is out. While the player's own seat is dry, Tab does nothing.
A free eye can always come back with Tab. A playtest's `free` command still frees it.
The spectating keys (Q, E, C once out) are unchanged.

## Consequences

- A player can no longer leave their own body by accident, and can no longer fly the eye
  around their own match before they are out. For views like that, a playtest has `free`,
  `outside` and `camera`.
