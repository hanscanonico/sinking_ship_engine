# Porting the sim: the plan, finished

Status: finished (2026-12-06). Every file of the C# sim but `Net/` has its Rust module in
`game/sim/src`, every `todo!()` body is ported, and the sim is held to the Unity port's
goldens (`cargo test -p sim`), the three whole-match digests included. The five work packages
this plan cut it into (P1 flooding, P2 sinking over time, P3 the deck, P4 the match, P5 the
bots, about 10 000 C# lines each) are in git history (`git log -- docs/port-plan.md`).

What still holds when a C# file is ported or brought up to date (with `docs/porting.md` and
`docs/sim-architecture.md`):

- Port bodies, not designs; keep the signatures. A signature that must change changes with
  every caller in the same commit, and its message says so.
- Port each file's C# tests with it (`porting.md`, "Layout"). A C# `*Goldens.cs` file is
  data: it goes to `game/sim/tests/golden/<name>.txt` (or a Rust table under `tests/`)
  unchanged, by a script, never by hand.
- Test helpers (`TestData.cs` and its friends) live in `game/sim/tests/common/`, a file per
  domain (`sinking.rs`, `deck.rs`, `bots.rs`, …), each with one `pub mod` line in `mod.rs`.
- A class's `Problems()` (validation) is ported with the class.
- `Net/` is not ported (no online play, ADR 0001 §8). Tests that touch its types were ported
  without those cases (ContactWatchTests, SnapshotFieldsTests, QuickGamesTests in part); the
  Net-only ones were skipped: HandshakeTests, HostTests, LoopbackTests, PredictionTests,
  RoomFixtures, RoomLogTests, RoomsTests, SecureDrawsTests, ServerLoopTests, ServerRulesTests,
  TimelineStreamTests, UntrustedPeersTests, WebSocketTransportTests, WireCodecTests.
- The bot's world stays `Send`: one world per bot, shared data only through `Arc`
  (`sim-architecture.md`).
