# 0291 — A grab press waits a moment, takes what touches, and sees to the near edge

Status: accepted (2026-12-20)

Summary: A grab press waits a moment, takes what touches, and sees to the near edge: a press that reaches nothing still stands 0.3 s (`grab_buffer`, a seat's `grab_left`) and takes the first thing that comes within reach; a thing touching the body is in reach whichever way it faces (`grab_touching`); sight runs to a thing's near edge, so one against a wall is taken by what shows on this side. Of the owner's 263 presses that did nothing in a match, 132 were a step short, 24 at a thing behind them touching, 10 at a bonus against a wall

## Context

The owner found that taking a thing struggles: the press takes time though they stand where
they should. Their last Titanic match (`2026-12-19_17-07-37_titanic_454803120`) replayed,
every rising edge of seat 0's grab with what lay within 2 m at that tick: 324 presses, 61
that took or let go of something. Of the 263 that did nothing:

- **132 short of reach**: the bonus ahead, 0.5 to 2 m from the body's edge where the reach
  is 0.5 m; 65 of them 0.6 to 1.0 m off. The owner presses while walking up to it, and a
  press counts only on the tick its key goes down: one a step early is lost, and only the
  next press, once there, takes it.
- **45 outside the 60° cone**, 24 of them with the thing touching the body: walked onto it,
  it lies behind the facing, which is the eye's.
- **10 at a loose bonus against a wall**: its middle 1 cm past a 6 cm wall, half of it
  showing on this side, the body standing on it; the sight line ran to its middle, through
  the wall.
- 63 with nothing within 2 m and 12 at one afloat below: as they should be.

## Decision

Three rules of `grab_reach` and the sim's grabs:

1. **A press that reaches nothing still stands** for `grab_buffer` (0.3 s): each tick it
   asks again, and takes the first bonus or prop that comes within reach, or catches a hold
   (ADR 0106). It is spent at once on a hold caught, a thing reached, full hands or a hang;
   never a let-go. The seat keeps it as `grab_left` (ticks) in its state, so a snapshot or a
   replay's checkpoint carries it.
2. **What touches a body is in reach whichever way it faces** (`grab_touching`): an edge
   gap of 0 or less skips the cone.
3. **Sight runs to the thing's near edge**, not its middle: a thing against a wall is taken
   by what shows on this side; one wholly behind it still is not.

`reference_rules()` turns 1 and 2 off (`grab_buffer` 0, `grab_touching` false); 3 holds in
both, and the reference's goldens are unchanged by it.

## Consequences

- Bots press grab too: the bots' own goldens (`golden_1701_8`, `survival_1_8`,
  `fast_hit_digests`) and the soak's digests are rewritten with it. Over 960 matches of
  bots (five ships, 8 seats) against main: stuck 140 against 136, seats out 7,291 against
  7,289, props grabbed 4,873 against 3,785, shoves landed 701,675 against 734,576.
- The reach (0.5 m) and the cone (60°) are as they were: presses made from where a player
  stops short of a thing still miss, and the HUD's prompt still names only what is within
  reach.
- Not tried by the owner's hands yet.
