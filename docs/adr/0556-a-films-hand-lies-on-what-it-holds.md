# 0556 — A film's hand lies on what it holds

Status: accepted (2026-12-25); revised by 0597

Summary: intro film's hands: a stick lies aslant across a palm (22 degrees, its middle 8.5 cm from the wrist), an arm can be held (`{"extra": n, "arm": …, "along": …}`), an elbow told which way it is out (`elbow`), and an arm raised past 50 degrees lifts its shoulder (`grasp.rs`); how far a belt and a coat stand before a breast is measured; a cheek is held by a curled hand 5 cm out from the skin; rank rings, shirt cuffs and lace are laid on cuts of the sleeve they go round (`film_wear.py`)

Changes: revises 0431 (what a hand may hold, and how), 0480 (cuffs and collars), 0526 (a hand on a thing)

## Context

Hands had 3 of 10, the least mark of the film. Fingers went through a wheel's spoke and stood off a rail; a hand laid
on a chest was sunk to the wrist in cork; a flat palm against a face was a claw. The rings on an officer's sleeve were a
band that hung about it like a bracelet.

## Decision

- **A hand is told where the thing is, and the thing's own shape says how the palm lies**: `round_a_stick` works out the
  palm, its way and the slant from a stick's middle, its line and its thickness.
- **Nothing is held out of reach.** A palm comes 62 cm from its shoulder and stops; the studio's log says where each hand
  is, and a goal is moved until the two agree.
- **The elbow is told where it shows.** Held out straight across the picture it bars two faces.
- **What goes round a sleeve is cut from it**: the sleeve is sliced at that height and the band follows the slice, folds
  and all.

## Consequences

- A match's climbers have their hands from the same code (ADR 0545), and its shoulders.
- Until 0558 the five men's fingers were inside out, in the film and in a match: the skin sunk beneath a shirt's front
  went on past the wrist, 11 mm into a finger thinner than that (`sunk`). A test holds every hand's faces outward now
  (`no_hand_is_turned_inside_out`): look at the hands after a change to what is sunk.
