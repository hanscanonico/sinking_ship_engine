# 0585 — Skip to result from the pause

Status: accepted (2026-12-28), revises ADR 0108

Summary: once the seat played is out, the pause offers Skip to result as the out plate does (`PauseModel::skip`): it resumes the match, brings the out plate back to say how far the skip has got, and skips; never online, where nothing is skipped; and her lifts' gates are handed to the renderer before the rooms' openings, so that a full table leaves out the farthest rooms' and not theirs

## Context

The out plate is offered once a match (ADR 0108). A player who chose Keep watching, by the button or by Escape, had no way back to
Skip to result: they watched to the end, minutes on a steep deck, or left by the menu and lost the result.

The QA pass that noted it also noted the log's warning of 1 to 11 room openings left out on the Titanic. The renderer keeps the first
256, and the lifts' gates came last although their rooms come first: a lift beside the eye went dark for a cabin far off.

## Decision

- The pause of a match whose seat played is out has a button more, Skip to result, under Resume. The out plate comes back with the
  skip, with the words and the way to stop it that it had.
- `RoomDaylight::show` gives the lifts' gates first, then the rooms' openings by the way to them from the eye.

## Consequences

- A match only watched has no out plate, so no skip: its pause is as before.
- The table's size stays. What is left out past it is the light of the rooms farthest from the eye, as was meant.
