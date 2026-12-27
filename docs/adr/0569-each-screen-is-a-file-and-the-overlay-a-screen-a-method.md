# 0569 — Each screen is a file, and the overlay a screen a method

Status: accepted (2026-12-27)

Summary: The menus' file is a folder with a file a screen (`menus/`: `main_menu`, `online`, `room`, `settings`, `pause`, `replays`, `credits`, on `parts`, `tiles`, `wordmark`), and the overlay's is three (`overlay/`: `heard`, what the keys, the pointer and the pad said and which of it the screen up may hear; `screens`, a method a screen; the frame itself); a seed is typed in the same field as a name; a pure refactor

## Context

Every screen's drawing was in `menus.rs`, and what each did with its presses in one function of
`overlay.rs`, `Overlay::build`: 415 lines, a match on the flow's state with twelve arms, each
with the frame's lists, the scrolls and the input's many conditions in reach. Whether a pad's B
closed a page or was given to an action was worked out far from the row that asked for it, by
two flags the settings' arm then read again.

## Decision

- **`menus/`** has a file a screen, on the parts they share. The settings' own scroll
  (`PageScroll`) lives with them; the seed's field is `parts::text_field`, as the online names'.
- **`overlay::heard`** owns what was heard. `Listening::of` says whether a key's or a button's
  row waits, and `Heard::input` what of it the screen up hears: one place decides it, and the
  settings' screen reads the same `Listening`.
- **`overlay::screens::Screens`** is the screen a flow is at, for one frame, a method for each.
  A press is `clicked` (it sounds) or `keyed` (it does not).
- **`Overlay::build`** is the order things are drawn in: the match's HUD, the screen, the film's
  plate, a report's panel, then the sounds they asked for.

## Consequences

- Nothing drawn or heard changes.
- A new screen is a file in `menus/`, a method of `Screens` and a line of `Up`.
- A page that reads straight down, such as the online one, stays one function: cut up, its
  heights and its rows would be told in two places.
