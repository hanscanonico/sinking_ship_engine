# 0446 — Cloudy water is darker and mirrors more

Status: accepted (2026-12-24)

Summary: Her fast water's cloud of air is some 40% darker (`AIR_HUE` 0.021, 0.031, 0.028 for 0.035, 0.050, 0.045 in `clear.wgsl`), and seen along its face it mirrors the room 0.3 less and no longer 0.65 (`AIR_DIMS`): painted apart, nearly all the light of the water near the eye was its own cloudy body and foam, which are matt, and next to none the room it mirrors; 30 of 32 blind, in the Titanic's corridor

Changes: revises 0411 (`AIR_DIMS`), 0426 (`AIR_HUE`)

## Context

Reviewers of every round called the flood matt, "like cloth" or "modelling clay", with few glints of the
lamps. One film was drawn with the water's light painted apart: what it mirrors red, its body and foam
green, the lamps' highlights blue. Near the eye the mirror was all but black. ADR 0411 had dimmed it, as
cream walls and dark panels mirrored whole read as foil, and the pale cloud under it hid what was left.
ADR 0353 had met the same in the engine rooms: when water looks matt, darken its body first.

## Decision

- `AIR_HUE` 0.021, 0.031, 0.028: the same grey-green, some 40% darker.
- `AIR_DIMS` 0.3. The mirror is still blurred and still broken into glints at a low look.

## How it was judged

Blind, 16 pairs to each of two new reviewers, against main: 16 and 14 of 16, realism 5.9 to 5.1. Both gave
one reason for nearly every pair, darker troughs and foam that parts from them, so it is one judgement
repeated and not many. The squash court, the tug and the swimmer were looked at by eye: the court is a
little darker, the tug's fouled water as it was, the swimmer as easily seen.

## Consequences

- It is two numbers: nothing more is worked out, and it was not timed.
- A dark patch opened in the foam between the hands in one pair, and lost it.
- Reviewers still miss broken, warm, sharp highlights down the corridor.
