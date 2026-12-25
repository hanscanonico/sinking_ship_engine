# 0516 — A foot that is down stays there

Status: accepted (2026-12-25)

Summary: A figure's foot that comes down is held where it landed (`foot_hold::FootHolds`) while its body goes on; left 0.3 m behind it takes a lifted step of 0.16 s to where its clip has it, one foot at a time; lifted by its clip it eases back into it; near figures on their feet on her only

Changes: extends 0515 (its last consequence)

## Context

ADR 0515 made the legs go the way the body goes. In a fight a body changes its course several
times a second, and no walk or run matches that: a foot touching the deck went over it at more than
1.5 m/s in 79 of 100 frames of a going body, and in 48 of a standing one, as it turned.

## Decision

1. **Held where it landed.** A foot under 4.5 cm over its floor is down, and up again over 7.5 cm.
   Down, its ankle stays at the place it came to, height and all, in her own space, and the leg is
   bent to it (`people::plant_feet`, which already lifted a foot out of a floor).
2. **Then it steps.** With its clip's place 0.3 m away it goes there in 0.16 s, lifted by up to
   9 cm. The other foot waits for it, up to 0.5 m. Over 1.2 m the figure was put elsewhere, and so
   are its feet.
3. **Going down a stair** a foot is let go once it is 12 cm over its clip's place: held longer, a
   knee came up to the chest.
4. Only figures close enough to be posed each frame, on their feet, on her decks.
- Rejected: a height made again from the floor under the clip's foot and the one under the held
  foot. At a stairwell those are two decks, and a foot went up 1.7 m.

## Consequences

Over 90 s of five matches, eight seats each, against main before ADR 0515 and with it:

| | Before 0515 | With 0515 | Now |
|---|---|---|---|
| Frames a foot on the deck slides, body going | 86% | 79% | 39% |
| Body standing | 47% | 48% | 19% |
| Feet moved over 0.4 m in a frame more than the body | 169 | 75 | 67 |

- Two or three floor queries more a near figure a frame.
- Left: a foot turns with its body while it is held, and one landing or leaving still slides a little.
