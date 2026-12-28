# 0585 — Skip to result from the pause

Status: accepted (2026-12-28), amended 2026-12-28, revises ADR 0108

Summary: once the seat played is out, the pause offers Skip to result as the out plate does (`PauseModel::skip`): it resumes the match, brings the out plate back to say how far the skip has got, and skips; never online, where nothing is skipped

## Context

The out plate is offered once a match (ADR 0108). A player who chose Keep watching, by the button or by Escape, had no way back to
Skip to result: they watched to the end, minutes on a steep deck, or left by the menu and lost the result.

## Decision

- The pause of a match whose seat played is out has a button more, Skip to result, under Resume. The out plate comes back with the
  skip, with the words and the way to stop it that it had.

## Consequences

- A match only watched has no out plate, so no skip: its pause is as before.

## Amendment (2026-12-28): the lifts' gates were never the first to go

This ADR first also moved the lifts' gates ahead of the rooms' openings in `RoomDaylight::show`, to keep their light when the
renderer's table of 256 is full (the Titanic's log warned of 1 to 11 left out). That was wrong, and is undone: `rooms::pack` groups
the openings by room, in the rooms' order and not the openings', and her lifts' boxes are the first rooms. What a full table leaves
out was, and is, the light of the last rooms by the way to them from the eye. A test in `rooms.rs` now says so.
