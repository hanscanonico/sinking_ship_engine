# 0392 — Her lifts go their round

Status: accepted (2026-12-23)

Summary: The Titanic's four lifts run: a lift (`ShipLift`: its landings, its gate's line, its share of the round gone at the start) has its car stop at every landing up and down again by the clock, so its place is a function of the tick (`ShipPose::lifts`); a car is a blocker whose top rises, its gates leaves shut but where it stands; it stops for good at its last landing, gate open, as her power, her lean or its pit fails; bots take none; the shafts lined, lit (`RoomLight::apart`) and heard as no room is, the cars, gates, fronts and winding engines modelled here

Changes: extends 0045 (a light box apart), 0134 (what counts as her own piece) and 0176 (a shaft carries sound); revises 0073 item 4 (38 lamps cast a shadow, not 32)

## Context

The owner asked where her elevators were. She had three for the first class, abreast before the grand staircase
from A deck to E, and one for the second in the well of its stairs, from the boat deck to F. Her data had a
solid block where they stood on some decks and bare floor on the others.

## Decision

- **By the clock, not by a button.** A gate stands open 4 s at each landing, then the car goes on at a metre a
  second. A call would be a state that a seat sets, to be sent, replayed and pressed by bots. By the clock an
  online match, a replay and a sinking looked at ahead of time have every car in the same place for nothing.
- **A car is a floor that moves.** `Surfaces` has its top where the pose has it, and who stands in it ends each
  tick on the floor of the next, so nothing sinks or hops. Its gates are leaves as her watertight doors are, two
  to a gate, seen through where they are of iron.
- **It fails with her.** Once a landing is off her generators, she leans past 10° or its pit is wet, it stands
  at the landing it last came to with its gate open: no seat is shut in one to drown.
- **Bots walk.** Put in one, a bot leaves by the next gate; after a seat in one, it waits before the gate.
  Riding would cost every search a clock, for a way slower than her stairs.
- **A shaft is none of the rooms it passes.** It had a pantry's tiles, a hall's daylight and the open sea in the
  ears. A light box may stand apart now: what it holds is in it and in no other. For sound a shaft is one more
  room, joined to the hall before each gate.
- **Drawn from photographs** of the Olympic's (`tools/models/lifts.py`): an oak front, black wrought iron, a dial
  whose hand goes with the car, white cars with a leather seat, oak doors for the second class. `Oak` is a new
  finish: the light oak both classes' halls were panelled in.
- **38 lamps cast a shadow, not 32.** The hall's lamps moved clear of the shaft, and one of them, past the 32,
  shone through the smoking room's wall. Two lights in one place (an electrolier's glow and its cone) had a
  shadow each; they share one now, which leaves the atlas's 42 for 38 lamps and the four cars'.
- **Heard**: the loudest car under way, at the pace it goes, and a cue as a gate starts to run. No caption:
  before three lifts its line would never go.

## Consequences

- `lifts.rs` (sim) holds a rider, a shove, a jump, a chair, a shutting gate and two bots to it; `titanic_lifts.rs`
  (the sim's bake, the drawing) holds her own four.
- Any ship may have one: `lifts` in her data, a blocker of its name, a hole through each deck it passes. The
  layout's lint says what is missing.
- The furnisher took a lift's thick wall for a piece of hers and left that hall bare: what rises over 2 m is no
  piece now, and none stands before a gate.
- Her walk graph, drawn snapshot and looks are written again; older replays aboard her play out otherwise.
