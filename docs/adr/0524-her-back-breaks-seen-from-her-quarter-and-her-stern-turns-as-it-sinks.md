# 0524 — Her back breaks seen from her quarter, and her stern turns as it sinks

Status: accepted (2026-12-25); revised by 0552, 0553

Summary: intro film's climax, third round: `hinges` sees her whole from low off her port quarter, eight degrees down by the head, and in five seconds her stern falls back from a line that bends, her lamps failing by stretches from the wound both ways, panes, ports and deck lamps with them (`her_lights::dark`, `DARK_AT` in `livery.rs`); what is torn of her is bare steel behind its paint (`film_tear.py`'s `painted`); in `gone` her stern swings round while it sinks (`gape`'s `swings`) and gathers way, her last people on its rails, down its deck and over its side

Changes: revises 0399 (how her break is seen), revises 0483 (her lamps by sections), revises 0513 (the break, `gone`), extends 0508 (`failing`)

## Context

Three reviewers in a row wrote that she never breaks: a slit two windows wide, a puff of steam, two halves lit and
rigid. The lens stood abeam, where a hinge of a few degrees is a kink in a line three hundred metres long, and a
stretch whose lamps failed kept its lit panes and ports, for those go by `mains`. Her end was told as a lift: the stern
went straight down at an even pace, with a ring of foam about it.

## Decision

- **Her break is told by the bend of her whole line.** From low astern, a hundred metres off, the near half towers and
  the line of her decks points at the wound: sixteen degrees between her halves are then half the picture's height.
  She begins whole, eight degrees by the head (`gape` turns both halves alike), so that what is seen is a fall.
- **What fails is dark altogether.** Under half its share a stretch shows no pane, port or deck lamp lit. Her shell's
  ports are one material, told one stretch that is out: from the aftmost of those that are to the foremost.
- **Torn plate has two sides.** Paint on the one that was seen, bare steel on the other and at its lips: white on both
  it was paper under any lamp.
- **She turns as she goes.** `swings` is the degrees her stern has gone round, by seconds, about the upright through
  the hinge's place on her; no piece comes back by it. Ninety-seven of them show her side, then her deck, then her
  keel as she shuts; past a hundred and ten, or the other way about, she is a blank tombstone. She hangs, then `pace`
  runs from 1.2 to 36 times the match's.
- **Her last people** hang from her rails and her docking bridge, four slide down her deck, three go over her side and
  each strikes the sea (`plunges`). Nobody falls free from a deck at sixty degrees: they slide.

## Consequences

- Her swing moves the hull the sea about her is simulated round: `paths.json` is taken from a studio's log again, and
  `stern.pour` made again, after any change of `swings` or `pace`.
- What lights the far side of such a hull shows as she turns: keep her deck's side dark.
