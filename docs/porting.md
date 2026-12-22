# Porting the sim to Rust

`game/sim` is a **file-for-file translation of the Unity port's C# sim** (`../sinking_ship_unity/Packages/com.sinkingship.core/Runtime`, minus `Net/`), which is itself the Godot game's sim. Translate, do not redesign. The C# is the source of truth for behaviour; its `docs/porting.md` explains why each rule below exists — read it once.

**The bar: bit-for-bit.** The C# sim works in `f64` with its own trigonometry and no fused multiply-add. Rust does the same, so every golden in `game/sim/tests/golden/` (copied from the Unity repo, unchanged) must match **exactly**, not approximately. A golden that differs is a translation bug.

**The bots are ours (ADR 0059).** What hangs on the bots (`sim::ai`, whole matches of bots) is held to goldens of our own in `game/sim/tests/ours/`, written anew by `REWRITE_OURS=1 cargo test --profile play -p sim --test all -- whole_matches:: walk_graph_golden:: bot_floor_way_golden::`, with the reason in the commit. The bots may part from the C#; the rest of the sim may not.

## Layout

- One Rust module per C# file: `SinkStepper.cs` → `game/sim/src/sinking/sink_stepper.rs` (the C# `Sinking/` and `Ai/` folders become `sinking` and `ai` modules; the rest sits at the crate root). Type names stay as in C# (`SinkStepper`), members become `snake_case`.
- Tests live beside the code (`#[cfg(test)] mod tests`) or in `game/sim/tests/*.rs` for whole-sim tests. Port the C# test that pins a file in the same PR as the file, at least its golden and its most telling cases. Tests read `data/` and `game/sim/tests/fixtures/` (paths from `env!("CARGO_MANIFEST_DIR")`).

## Types

| C# | Rust |
|---|---|
| `double` | `f64` |
| `int` / `long` | `i32` / `i64` (keep the width: wrapping and overflow behaviour must match — use `wrapping_*` where C# is `unchecked`, which is its default) |
| `float` | never — the sim holds none; `SimMath::round_to_single` makes a 32-bit value in doubles |
| `Vec2`, `Vec3`, … | the sim's own `Vec2`, `Vec3` (`f64` fields), not glam |
| `List<T>` | `Vec<T>` |
| `Dictionary<K,V>` that is iterated | `indexmap::IndexMap` (insertion order); never `std::collections::HashMap` where order can reach state |
| `Dictionary<K,V>` only looked up | `HashMap` is fine, but prefer `IndexMap` when unsure |
| `HashSet<T>` | `IndexSet` or `BTreeSet`; same rule |
| `sealed class` | `struct` (`pub` fields as in C#); shared ownership only where C# genuinely shares: `Rc`/`Arc` |
| reference identity (`ReferenceEquals`, objects in lists by reference) | an index into the owning `Vec`, or `Arc` + `Arc::ptr_eq` |
| `T?` (nullable) | `Option<T>` |
| `virtual` method a test overrides | a trait or a `Box<dyn Fn>` hook — keep it narrow |
| exception the sim throws on bad data | `Result<_, DataError>` in loaders; `panic!` for invariant violations C# asserts |
| `static readonly` tables | `const` / `static` (immutable only — no mutable statics) |
| `IComparer`/`Sort` | `sort_by` with a **total** order, exactly the C# comparison (`sort_by` is stable; C#'s is not, which is why C# comparisons are total — keep them total) |
| `string` | `String` / `&str` |
| `enum` | `enum` with the same explicit discriminants |

## Determinism (enforced by `clippy.toml`)

- `f64::sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `powf`, `powi`, `exp`, `ln`, `log*`, `hypot`, `mul_add`, `round`, `cbrt`, `sinh`… are **banned** in `game/sim`: use `ExactMath` / `SimMath` exactly where C# does. Allowed from std: `sqrt`, `floor`, `ceil`, `abs`, and plain arithmetic.
- Never write a fused multiply-add. Rust never contracts `a * b + c` on its own; don't call `mul_add`.
- `as` casts from `f64` to an integer saturate in Rust and are undefined-ish in C#: where C# casts, the value is in range by construction; keep it so.
- Parse numbers with Rust's `str::parse::<f64>` (correctly rounded, like .NET Core 3.0+). Golden `data_numbers.txt` proves it.
- Write numbers in transcripts exactly as `SimText` does (port it faithfully; `SimText.Fixed` uses exact decimal expansion — implement it with integer arithmetic, no `format!("{}")` shortcuts unless proven identical).
- No `std::time`, no threads, no global RNG inside `game/sim`. Parallelism belongs to `game/bots` and the engine, which must produce the same results as one thread.

## Done means

`cargo test -p sim` green, `cargo clippy -p sim -- -D warnings` clean, the goldens for what you ported pass bit-for-bit, and a commit per coherent chunk with a present-tense imperative subject.

A function ported into `game/drawing` is not done until the game reaches it: tested but never called by the client is how the railings went undrawn for days. `game/client/tests/drawing_reached.rs` fails on a `pub fn` of drawing that only tests name; wire it in or delete it (ADR 0156); only a read-out or a fixture the tests hold live code with is listed, with its reason, in `drawing_reached.txt` beside it.

## Found while porting the foundations

- C#'s `double.NaN` has the sign bit set (`0xFFF8…`); Rust's `f64::NAN` does not. Where a NaN can be written or hashed, use the sim's `CS_NAN`.
- C#'s `double.Epsilon` is the smallest subnormal (`f64::from_bits(1)`), not `f64::EPSILON`.
- .NET's "R" text (`SimText::round_trip`) differs from Rust's `{}`: exponent form past 17 digits and below 1e-4, and ties between two shortest digit strings go to the even one. Never format a sim number with `format!` where C# used `SimText`.
- The JSON reader counts error columns in UTF-16 units, as C# does.
- C# overloads on `int` become `*_i32` functions (`SimMath::clamp_i32`). C# static classes are unit structs (`SimMath::lerp(...)`).

## Net (ADR 0118)

`game/net` is the Unity port's `Runtime/Net` translated by the same rules, one module per C#
file (`MatchClient.cs` → `game/net/src/match_client.rs`), its tests from `sim/Core.Tests`
(`WireCodecTests.cs`, `PredictionTests.cs`, `RoomsTests.cs`…) ported beside it or into
`game/net/tests/`. `game/server` is `sim/Server`.

- `Transport` is `shoal_net::Transport` (engine crates never depend on `game/*`); a C#
  `Transport` subclass is a type implementing it. `LoopbackTransport`, `NetConditions` and
  `NetClock` are the game's (`game/net`), their draws from the sim's `SimRng`.
- `OrderedMap` is `IndexMap`. A snapshot is the sim's `Snapshot` (`IndexMap<String,
  SnapValue>`, shared as `Arc<Snapshot>`); C#'s `ReferenceEquals` on an entry is `Arc::ptr_eq`.
- The net layer is not the sim: it may read the clock and run threads (the server's loop, the
  WebSocket transport), but what it hands the sim — frames, snapshots to restore — is all the
  sim sees, and the host's match plays exactly as `MatchRunner` plays it offline.
- C# events (`RoomServer.Logged += …`) become a `Vec` of boxed callbacks or a queue the caller
  drains; say which in the module.
