# 0374 — A crate puts a body out by the same step, and a corner's first step rests

Status: accepted (2026-12-23)

Summary: The 0.1 m a tick a body may be put beyond its own way (`Movement::PART_STEP`; ours only) is one allowance, shared by the move and by the crates it meets after it (`Hazards::eased`); a cornered body rests when put back by up to 0.045 m (`corner_rest`, 0.03 before), what its first tick from rest takes it; the contact probe says how many ticks on end a body lies sunk in; 397 findings to 365

Changes: extends 0359; revises 0264 (`corner_rest`)

## Context

The contact probe held 397 findings. Each kind was traced, tick by tick:

- **Thrown**: 16 of the steamer's and both of the freighter's were bodies that dropped past a
  crate's rim, off her forecastle, and were put 0.2 to 0.3 m out of it in the tick they fell
  under its top. `Movement::put_a_step` (ADR 0332, 0340, 0359) caps the move, but a crate and a
  body are parted after the move, in `Hazards::collide`, over their whole overlap at once.
- **Buzz**: bodies in a corner that stepped in and were put back, every other tick, for as long
  as the stick was held. ADR 0264 rests a cornered body put back by under 0.03 m. A body's first
  tick from rest takes it 0.036 m or a little more, so these fell just outside.
- **Sunk in**: 306 of them, and the probe could not say which would be seen. Most are a body put
  out over a tick or two, as the decisions above mean it to be.
- **Hop**: all six are walks over the two open hatches of the steamer's stokehold. No fault.

## Decision

- **A crate puts a body out by what their speeds closed, and by what the move has left of the
  body's `PART_STEP`.** The move tells `Hazards` what it used, by seat (`Hazards::eased`); each
  crate in turn uses of the rest. The crate gives way by what their speeds closed and a step. A
  wall behind the body gives back the crate's push and what is left of the step, no more. Under
  the reference's rules both part at once, as before.
- **`corner_rest` is 0.045 m**: a first tick from rest, with a little over. 0.06 and 0.08 were
  tried and rest one or two walks more.
- **The probe says how many ticks on end a body lies over 10 cm in** beside how deep. What
  counts as a finding is unchanged.

## Tried

- A step of its own for the crates: a body in both was still put 0.2 m a tick, and 12 of the
  steamer's 16 throws stayed.
- No step at all in the crates' part, only what the speeds closed: an overlap with a chair
  walked into grew over a few ticks, then put its walker 5 cm back. The Titanic's throws went
  from 5 to 14.

## Consequences

- The contact probe goes from 397 findings to 365:

  | | before | after |
  |---|---|---|
  | thrown | 23 | 5 |
  | buzz | 62 | 48 |
  | of them, over 10 cm walked in the half second | 27 | 14 |
  | hop | 6 | 6 |
  | sunk in | 306 | 306 |

- Of the 306 sunk in, 295 last one tick or two, and 11 last longer. The longest, 11 ticks, is
  by the Titanic's stair in the third-class general room: a table pushed at a run breaks the
  railing, and its pusher follows it into a slot narrower than a body.
- Over 3,840 matches each way (five ships, seeds 1 to 768), bodies thrown go from 487 to 351:
  the 111 on their feet or off them are gone, and the 351 left are 350 swimmers and one body
  into or out of a swim. Stuck bots (106 and 108) and seats out (29,174 and 29,175) are level.
- The rules' hash changes with `corner_rest`: replays from before play no more.
