# 0373 — Her froth tears from sheets and leaves a mist

Status: accepted (2026-12-23); extends 0372; revised by 0390 (what throws a mist)

Summary: What breaks throws torn sheets of water and a thin mist with its froth (`flood_spray`), as a pour's foot does, and the froth's lumps are soft at their edge, half as many again and more unlike in size: seen together as white water, not each as a flake; 29 of 32 blind, in the Titanic's corridor

Changes: extends 0372

## Context

ADR 0372's froth was preferred to none, yet every reviewer named it next: lumps all of one size and one
white, with nothing between them and the drops. Real spray runs from a white core through sheets
and strings to a mist.

## Decision

- **Torn sheets** (`SHEETS`, 7 to 26 cm, most of them small), about one to three drops where all is
  white, drawn with the picture a pour's foot already has (`SpriteLook::Splash`). They go nearly as fast
  as the lumps, so the lumps seem to tear off them.
- **A thin mist** (`PUFFS`, 14 to 42 cm), one to eleven drops, at under half the speed and gone within
  0.8 s. Faint (`HAZE`): white spray once read as smoke (ADR 0231).
- **Lumps soft to their edge** (`froth_picture`), twelve to a drop for eight, from 6 mm to 7 cm. Cut out
  sharp, each was a scrap of paper; soft and overlapping, many make one white.
- Sheets, mist and lumps all keep to where froth was thrown before: none over dark or shallow water.
- Tried first: sheets and mist over the old lumps, half as many sheets and a mist half as strong, which
  hardly showed; then fewer lumps, which left the hard ones standing alone.

## How it was judged

Blind, as ADR 0253 asks: sixteen moments evenly spaced over three views of the Titanic's corridor, to
two new reviewers, once. **29 of 32** preferred it, the bar being 24. Realism of ten, new and main: 5.5
and 4.5. Nobody took either for footage.

## Consequences

- Faults the reviewers saw in the new one alone: thin straight dashes in the largest bursts, like
  bristles, and in one view a burst of tiny white specks low by the left wall, the one pair both of them
  gave to main.
- Only the wave's few seconds in the corridor show it: the court's films differ by 0.4 % of their pixels
  at most, the tug's by 0.2 %.
- No cost that could be measured: seven runs of each build held at the wave's worst second, with the
  graphics card to itself, had medians of 19.0 to 21.3 ms, and main's 19.0 to 23.0. Now and then a run of
  either has a spell of frames over 50 ms (one in the new, two in main): other programs were at work.
- All 19 looks are the same: none of them holds hard water near the eye.
- Named still, on both sides: the water's body one smooth skin that rounds a door frame; water as clear
  under its foam as beside it, where so violent a flood would be milky with air; small hard white
  squiggles near the eye; the corridor's far hill.
