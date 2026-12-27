# 0572 — The flow is a file a subject, and a match tells one outcome

Status: accepted (2026-12-27)

Summary: The flow's file is a folder (`flow/`: the states, the presses and the menu in `mod`, then `making`, `watching`, `online`, `outcome`, `settings`, `system`); what the match shown has told (its plates, its results, its place in the logbook) is one value, `Outcome`, begun anew with each match, and what is of a server alone is `Online`; a press is a line of `Flow::press` and a method; `Flow` holds 40 fields, from 54; `--name` holds for a playtest's `online` too

## Context

`flow.rs` was the client's largest file, 3,707 lines, and `Flow` held 54 fields that any of its
methods might change. Seven of them are what the match shown has told so far. Three places set
all seven back by hand, for a match made here, a server's and none, and a new one had to be
remembered in each. `Flow::press` was 184 lines, some of its arms a screen's whole behaviour.

## Decision

- **`outcome::Outcome`** is what the match shown has told. A match newly made has told nothing:
  `Outcome::default()`, in the three places. `Flow::hear` is a frame of its ending.
- **`online::Online`** is the server's rules, the room and the host's fields. Those fields and
  the roster they were last made to agree with are one value (`HostMenu`): neither is without
  the other.
- **`watching`** has the replays: the list, the one watched and every press of its plate.
- **`making`** has the matches made of the choices. `--play` and Play start one the same way.
- **`press`** says which press counts in which state, a line each; what it does is a method.
- `Flow` stays one struct with one interface: the screens' states are one machine, and its
  tests go through `press`, `update` and `made`, as the window does.

## Consequences

- Nothing the player sees changes: the flow's tests ask what they did, one of them of a field at
  its new place.
- A playtest's `online` goes under `--name`, as its table says; the name reached the flow only
  from `--online`. It is set once, as `--server` is (`Flow::set_name`).
- `Flow::watched_file` was `Flow::watching` again, and `ResultsScreen::new` its default: gone.
