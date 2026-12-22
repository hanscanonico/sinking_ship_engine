# 0354 — The client's tests a job of their own on Windows

Status: accepted (2026-12-22); revises 0310, 0135

Summary: CI on Windows in five jobs: the client's, `net`'s and `server`'s tests apart from the engine's, which was the last done by minutes; the baked art's cache keyed by the art and `shoal_asset` alone, not the client's code (30 copies of 187 MB in a store of 10 GB)

Changes: revises 0310 (four jobs), 0135 (that key)

## Context

A CI run lasts as long as its slowest job, and that was the engine's on Windows: 375 to 604 s in
six runs of 2026-12-22, when nearly every other job had ended within 400. It ran clippy, then built and
tested the engine and the client one after the other: in the slowest run, 310 s of build and 166 of
tests, 109 of these the client's, `net`'s and `server`'s. The machines differ too: the same steps took
390 s on one and 597 on another, so the longest job suffers most from a slow one.

The caches held 10.7 GB, over GitHub's 10, past which it drops the least used. Over 30 of the 52
were copies of the baked art, 187 MB each: the key held the client's code, which 186 of the last
365 merges changed, against 35 for the art or its bake.

## Decision

1. On Windows the client, `net` and `server` are tested in a fifth job, `client`; `engine` keeps
   clippy and every other crate, a new one's included. Linux keeps four, its longest job shorter.
2. The baked art's key is the art and `shoal_asset`'s code, no longer the client's. The bake checks
   each file against its sources, so what the client newly bakes costs its own bake a run until the
   art next changes.
3. The engine's Windows job has a dependency cache of a new name (`cache: engine-alone`). Without
   the client, wgpu and others are built with other features: under the old name the old copy was
   found whole, served none of them (17 crates, two minutes, built again) and would never have been
   saved anew.
4. On Windows the client's job saves that copy, as the one that reads the most of it.

## Consequences

- One more Windows machine a run, 11 jobs in all where there were 14 this morning (ADR 0345).
- The engine's libraries the client uses are built in both jobs.
