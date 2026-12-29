# 0602 — All rights reserved

Status: accepted (2026-12-29)

Summary: the game is to be sold, so the licence of the code and of what was made for the game goes from MIT to all rights reserved (`LICENSE`): whoever got the game from the owner may play, record and stream it; others' parts keep their licences, what was published under MIT stays under it; crates are `publish = false`, which cargo-deny and cargo-about pass over; no release or post gives the source's address

Changes: revises 0001 (decision 11, the repo's licence)

## Context

The owner puts the game on itch.io on 2027-01-12 for 5 euros, no longer free. Under MIT anyone may
build it, give it away or sell it. Every commit so far is the owner's, so the licence is theirs to
change. The repo stays public until that day, when the owner makes it private.

## Decision

- **`LICENSE` says all rights reserved**, and one thing a buyer needs said: the game may be played
  on their own devices, recorded and streamed.
- **Others' parts keep their own licences** and are named in it: the art and sounds of the two
  registers, the fonts, the crates, DXC, fdlibm's lines in `exact_math.rs`.
- **What was given stays given.** Versions published under MIT stay under it, and the score and the
  sounds dedicated CC0 stay CC0: neither can be taken back.
- **The crates carry `license-file` and `publish = false`.** cargo-deny would call them unlicensed
  and cargo-about would list them as a third party's: `private = { ignore = true }` in `deny.toml`
  and `about.toml` passes over crates that are not published. A new crate takes both lines from the
  workspace (`license-file.workspace`, `publish.workspace`).
- **A release no longer gives the source's address** (`RUN.txt`).

## Consequences

- While the repo is public, GitHub's terms let anyone see it and fork it there.
- Once it is private, CI is no longer free: a run is about 24 minutes on Linux and 33 on Windows,
  some $0.47 at GitHub's prices, and the free plan holds $12 a month, about 25 runs. The mini PC
  fetches it with a key of its own that only reads (`deploy/README.md`).
