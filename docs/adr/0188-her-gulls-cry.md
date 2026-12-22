# 0188 — Her gulls cry

Status: accepted (2026-12-18)

Summary: Her gulls cry: each wheeling gull now and then from where it flies, by the sea's clock alone (`gulls::Wheel::cries`), and one put up from her rail as it goes; three synthesised cries, played as the client's own cue kind

## Context

ADR 0182 held that what is seen is heard. Her gulls were the exception left: up to twelve wheel
about her by day and more sit on her rails and take off from who comes near, all in silence.

## Decision

1. **A wheeling gull cries now and then from where it flies** (`gulls::Wheel::cries`): each has
   a chance every 12 s and takes about one in five, at a moment of that span and by its own
   phase, so no two keep time. It is a function of the sea's clock alone: the same cries on
   every run, each once however the frames fall. None at night, when none fly.
2. **A gull put up from her rail goes with a cry**, from its perch.
3. **The cries are made where the gulls are drawn** (`client::aloft`), handed to the audio each
   frame and played as a cue kind of their own (`CueKind::Gull`, the client's, never the
   planner's). Under a deck they come as faint as the sky does.
4. **Three cries** (`tools/make_sounds.py`): a long mew, a mew of two notes, and the long call
   quickening to a wail. Each note is a tone rising fast and falling slow through a nasal
   throat (most of it between 1.5 and 5 kHz, as a herring gull's), with a rasp in it.

## Consequences

- Measured, not heard (`--example listen`, a run with the cries against one without): a liner's
  twelve birds cry about once in 5 s, a tug's five once in 11 s; a cry sits 19 dB under a
  brawl's mix at the median and 7 dB under at its loudest. The time at the limiter is unchanged.
- The listen example flies her gulls on the match's clock, the window on the sea's: the cries
  differ in their moments, not in their kind.
- Not captioned (ADR 0187): a gull tells a player nothing.
