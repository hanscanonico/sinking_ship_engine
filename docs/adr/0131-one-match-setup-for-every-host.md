# 0131 — One match setup for every host: config, her shapes and her seats made in one place

Status: accepted (2026-12-13)

Summary: One match setup for every host (`sim::match_setup`): the config with crowd mode from seats alone, a seat plan (bots, sources given, one wrapper for every bot, a profile), the bots' floors made through `Spread::each_of` (`JobSpread`'s pool, `net`'s `SideBySide`), her shapes `Warm::Ahead` with the rest handed back, `Whole` for a host with no thread to give it (the soak, the server's bake thread), `Cold` asked for; her sinking's bake left with the hosts

Changes: revises 0005 item 2 and 0010 item 4 (the setup makes the bots, through the spread), 0020 and 0084 item 6 (the soak warms as the game does, the rest at once), 0118 (the server warms, and makes its bots side by side)

## Context

Seven hosts made a match ready to step, each its own way: from choices to a config, her
sinking baked, her shapes warmed, the bots seated, the spread set.

- The client (`match_loop.rs`): offline through `bots::with_seats_on` after `Warming::ahead`,
  a replay through `MatchRunner::new` after another `Warming::ahead`, online warming the
  client's sim with a third call. `flow::config_of` built a crowd's config by hand from
  "seats >= `crowd::FEWEST`", and `MatchLoop::record` worked out crowd mode again for the replay.
- The server (`room_server.rs`, `room.rs`): `BotInputSource::fill`, every bot made in turn on
  the beat, no warming at all, and the seats a room's players take swapped for a `ClientSeat`
  after.
- The soak: `probed_runner`, a hand copy of `bots::with_seats` that put each bot behind a
  `Probe`, warmed with `ShapeWarmer::warm` (the whole match) where the game uses
  `ShapeWarmer::ahead` (a stretch ahead, the rest on a thread).
- `bots`: `config` built a crowd's config by hand too, beside `bots_only`, `with_seats`,
  `with_seats_on`; `RunMatch::chosen_config` and `RunMatch::bots_only` in the sim;
  `RoomChoices::config` in `net`, a fourth copy of "problems, config, its problems".
- `replay_check` (`dump::shadowed`) and a dozen tests made their bots with `BotInputSource::fill`
  and `MatchRunner::new` by hand.

What one host learnt (ADR 0010's prototype built once before the copies; ADR 0084's warming)
the others did not, and the server, which `net` keeps off `bots` (ADR 0118), had no way to make
its bots side by side.

## Decision

1. **`sim::match_setup`** makes a match ready to step, for every host. `MatchSetup` is the seat
   plan, built up and then made:

   ```rust
   let Ready { runner, rest } = MatchSetup::bots()          // every seat a bot of her tier
       .seat(0, Box::new(local))                            // a seat whose source the host gives
       .wrap(|seat, bot| Box::new(Probe { bot, .. }))       // every bot made, through one wrapper
       .profile(profile)                                    // else her tier, read from her data
       .warm(Warm::Ahead)                                   // the default
       .spread(Arc::new(JobSpread(pool)))                   // InOrder by default
       .make(&config);                                      // or .make_on(sim), a sim made elsewhere
   ```

   `MatchSetup::given(sources)` gives every seat (a replay's). The host gets back the runner,
   its spread set, and `rest`, what is left of her shapes to warm. Making builds her decks'
   walk graph once on the calling thread (ADR 0010), each bot's floors through the spread,
   gathered by seat, then the bots in seat order through the wrapper.
2. **Crowd mode is part of the config** (ADR 0006): `MatchSetup::config(rules, choices)` asks
   for a crowd from seats alone (`MatchSetup::chosen`: `crowd` once seats reach
   `crowd::FEWEST`), then the choices' problems, the config and its own problems, every reason
   back. `RunMatch::chosen_config`, `flow::config_of`, `RoomChoices::config` and `bots::config`
   call it; their copies of the crowd and of the problems are gone. A replay records the same
   `chosen` choices.
3. **The spread makes the bots too.** `Spread` gains `each_of(count, work)`, run once per index,
   in turn unless a spread says otherwise: `bots::JobSpread` runs it on its pool, `net`'s
   `SideBySide` on scoped threads of its own (each tick's seats in turn, as before), so the
   server makes its bots side by side without `bots`. The sim still starts no thread (ADR 0005).
4. **One rule for her shapes** (ADRs 0060, 0084): `Warm::Ahead` builds her first two minutes on
   the making thread and hands the rest back (`Ready::rest`, a `Rest`) for the host to build off
   the ticks and take in before `Rest::by`; the game runs it on a thread of its own (`Warming`,
   in the client), offline, replayed and online (`Warm::shapes_of` on the client's sim).
   `Warm::Whole` builds the rest too, on the making thread, for a host that has no thread to
   give it: the soak, whose memory is counted per thread (ADR 0020), and the server. `Warm::Cold`
   leaves them to their first readers: the soak's `--cold` and its replays (ADR 0084), the tools'
   and tests' `bots_only`, `replay_check`.
5. **The server warms.** Its bake thread (`room::Baking`, ADR 0118's amendment) makes her sim
   and warms it whole once her sinking is baked, off the beat; BEGIN goes once that is done,
   and `go` seats the bots over that sim (`make_on`), each player's seat a `ClientSeat` over its
   bot through the wrapper. A room whose match has no must-sink rule to bake goes at once, as
   before, warmed on the beat (`Room::warmed`).
6. **Her sinking's bake stays with the hosts.** `MatchSim::create` builds her schedule when no
   host has, so a host that does nothing still plays the right sinking; what the hosts add is
   how and where to wait for it, and those differ: the offline game bakes the must-sink rule's
   hits side by side, ahead of Play and stoppable (`BakeAhead`, `bots::bake`, ADR 0088); the
   online client bakes on a thread with its progress shown (ADR 0120); the server bakes off its
   beat, at most `max_bakes` at once, a test's bake injected through `net`'s `Bake`. A seam in
   `sim` wide enough for all three would hold each host's threads, stop flags and progress,
   and save none of them a line.

## Consequences

- Nothing a match computes changes: the same floors, bots and shapes, made in one place. Every
  test passes with its goldens untouched, and the quick soak ends on "soak digests: SAME (20
  held to the baseline)".
- Gone: `probed_runner`, `bots::with_seats`, `bots::with_seats_on`, `RunMatch::bots_only_sim`,
  the crowd built by hand in `bots::config` and `flow::config_of`, the server's and the tests'
  bots made by hand, `Warming::ahead`.
- The soak warms as the game does, its rest built at once on its thread: what `ShapeWarmer::warm`
  built, found the game's way.
- A server's BEGIN waits for her shapes as well as her sinking (a whole warm of the Titanic
  took 1.3 s in ADR 0084), and no tick of its matches builds them. A room closed mid-bake still
  counts against `max_bakes` until its thread ends, the warming included.
- Left as they are: `LoopbackMatch` (ported) takes its seats' sources, and its test makes them
  with `BotInputSource::fill`, which stays for harnesses handed sources; `load`, which times
  each part of making a match by hand; `copied_floors`' bots built without the copy.
