# 0305 — A prop falls clear of bodies

Status: accepted (2026-12-21)

Summary: A prop goes over where it throws no body, or stands: about its feet (the box lies ahead, what struck it never under it), else about its head; a place is taken when the box, a tick on, is over 5 cm into her, a prop or a body; held up only with a body within 2.5 m; one slowed by a strike stands; the contact probe 1,667 findings back to 476

## Context

ADR 0302 and 0304 lay a light, slender prop over in the box it lies in, on the tick it
is struck or her slope takes it. The contact probe was not run for either. Run after
them, it found 1,667 findings where it had found 477: on the Titanic, thrown 79 to 773
and sunk in 168 to 544, in her saloons.

A seat walking among her chairs pushes one into the next at walking speed, and that is
a strike. The box grew 0.2 m at both ends in a tick: into the seat behind it, or into
a wall, which put it out into a table, which was put out into the seat.

## Decision

A prop goes over where it throws no body, or stands.

- **About its feet.** Its near edge stays where it stood and the box lies ahead of it,
  the way it falls: what struck it is behind it and is never under the box. Its place
  moves by the difference (0.2 m for a chair) on the tick it goes over.
- **Else about its head.** Where the way ahead is taken, the far edge stays and its
  feet go out behind: a chair against a wall downhill slumps along the deck uphill.
- **Taken.** A place is taken when the box there, a tick on at the speed the strike
  gave, would be over 5 cm into her walls or railings, a prop, or a body a tick on.
- **Held up.** With both places taken and a body within 2.5 m, it stands: sent by the
  strike, upright. With no body near it goes over about its feet all the same, and
  what it is put out of throws no one: a pile at her low wall still goes over.
- **Sent, not stopped.** A prop that strikes another and is slowed by it stands; only
  one the strike sped up goes over.
- **Her slope asks an eighth of the ticks.** A prop held up is asked again on every
  eighth tick, by its index: the asking reads her walls.

## Consequences

- The contact probe: 476 findings, against 1,667; the Titanic's thrown 79, sunk in 168.
- Bots over 1,920 matches against the same main (five ships, the Titanic not among
  them): distinct bots stuck 92 to 91, shoves landed -0.1%, bonuses taken -0.3%, seats
  out the same, thrown +0.5%. Forty matches take as long to run (19.0 s against 19.1 s).
- A chair shoved by a seat pressed against it goes over and the seat is not moved; one
  between a wall and the seat that shoved it stands (two new tests).
- What is drawn moves 0.2 m with its place on the tick it goes over, turned about its
  middle as before: not seen in the game.
- The bots' own goldens and the soak's digests move.
- The probe is run before and after any change to a prop, as `docs/tools/her-checks.md`
  says: twice it was not.
