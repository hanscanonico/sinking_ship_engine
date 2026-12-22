# 0307 — A prop afloat lies

Status: accepted (2026-12-21)

Summary: A slender prop the water lifts lies over the way her slope pulls it, clear of bodies as a struck one (0305), floats by the height it lies and is drawn lying afloat: a chair floats awash on its side, not upright half out of the water

## Context

A chair goes over when struck (ADR 0302) and as she lists (ADR 0304). The water that
lifted one left it standing: a dining chair 0.9 m high floated upright with half of it out
of the water, leaning a little, as no chair floats. One that had fallen first was worse:
its box lay, and afloat it was drawn upright again, so a body was held by what it did not
see.

## Decision

- **Lifted, it lies.** A slender, light prop (what a strike can send over) goes over on
  the tick the water lifts it, the way her slope pulls it most of the ways it can lie; on
  an even keel one lies one way and the next the other.
- **Clear of bodies.** It lies where ADR 0305 lets a struck one lie; held up, it is asked
  again every eighth tick.
- **It floats by the height it lies.** Its draught and the deck over it are taken from
  the box it lies in: a chair lies awash, 5 cm of its side out.
- **Drawn as its box.** A fallen prop afloat is drawn lying; the lean of a prop afloat
  goes as it goes over.
- Off under the reference's rules (`fall_over_speed` 0), as every fall.

## Consequences

- Two tests in the sim (a chair the rising sea lifts lies over that tick and floats
  awash, and stands under the reference's rules; one pressed under a deck lies under
  it) and one in the drawing (afloat and fallen it is drawn lying).
- The contact probe finds what it found: 476.
- The bots' own goldens and the soak's digests move: props lie other ways.
- Not seen in the game: in the Titanic's dining saloon her list had laid the chairs
  before the water reached them, so the shots taken there show no change.
