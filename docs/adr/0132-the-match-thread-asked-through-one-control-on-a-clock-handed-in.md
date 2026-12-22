# 0132 — The match thread asked through one control, on a clock handed in

Status: accepted (2026-12-13)

Summary: The match thread asked through one control, on a clock handed in: `Control` (pause, pace, skip, finish, hold, speak) by one call, `Ticking::control`, into one mailbox the thread takes whole, `Effect::Control` the flow's one effect for it, `Kind::allows` the one check; `clock::Clock` handed to every match, `Wall` or `--record`'s `Frames` (the tests' too); a framed frame waits for its asks taken; the thread's tests step exactly, with no sleep

Changes: revises 0101 item 1 (the pace in the mailbox), 0108 item 2 (`Control::Skip`), 0121 item 1 (the clock handed in, not `record::now`), 0127 item 2 (`Kind::allows`)

## Context

The match steps on a thread of its own (ADR 0007), driven from the window. Two things about the
way the window reached it had grown by accretion:

- **A pipe per control.** Stop was an `AtomicBool`, pause and its acknowledgement two more, a
  replay's pace an `AtomicU64` of an f64's bits (ADR 0101), skip and finish two more behind
  `Ahead` (ADR 0107, 0108), the settings' words a `Mutex`, hold a field of `Wish`. Each control
  also cost an `Effect` variant (`PauseMatch`, `PaceMatch`, `SkipMatch`, `FinishMatch`,
  `HoldInput`), its arm in `Play::perform`, a `Ticking` method, a `run()` parameter and a
  `Kind::may_*` (ADR 0127). Pace touched five files; skip and the win touched eleven.
- **The clock was a process global.** `record::now()` and `record::is_virtual()` (ADR 0121:
  `--record` films on a clock of its own) were read inside `Ticking::shown`, `catch_up`, `run`,
  the playtest and `Play`. The thread's tests could only run on the wall's time: they slept and
  asserted loosely ("more than 120 ticks skipped in a second", "at most 20 in half a second"),
  and the overlay's skip test copied `perform`'s three arms to reach the thread.

## Decision

1. **One control type**, `match_loop::Control`: `Pause(bool)`, `Pace(f64)`, `Skip(bool)`,
   `Finish`, `Hold(bool)`, `Speak(language, keys)`. It reaches the thread by one call on the
   running handle, `Ticking::control(c) -> bool`, which writes it into one mailbox (`Controls`,
   under one `Mutex`) the thread takes whole at each turn of its loop; hold alone goes into the
   seat's `Wish`, which its source reads as the runner asks. `Ticking::speak` keeps its check
   that the words changed and sends a `Speak`. Stop is the handle dropped, through the same
   mailbox. The mailbox holds states, the latest winning, as the atomics did: no queue grows.
2. **The flow says `Effect::Control(c)`** in place of the five variants; `Play::perform` has one
   arm for it, and the playtest's `pace` goes the same way (`Ticking::control`, warning where it
   is refused). The flow stays a pure Press → Effect machine.
3. **What a kind may be asked is one match**, `Kind::allows(&Control)` (pause and pace not
   online, skip played or watched only, the rest always), checked in `Ticking::control` alone;
   `may_pause`, `may_pace` and `may_skip` are gone.
4. **The clock is handed in.** `clock::Clock` (`now`, `framed`) has two adapters: `Wall`, the
   game's, and `Frames`, `--record`'s (a base and the frames' time, set from `Ctx::time` each
   frame), which is also the tests' clock, set by hand. `lib.rs` makes one for the run;
   `Play`'s `Start` holds it and hands it to every match (`Made::start(clock)`,
   `Ticking::start_at(.., clock)`), and the playtest reads it. `record` keeps only the frames'
   saving, and is `dev` only. The thread still steps by the clock as before: on a framed clock
   a tick is never late and never let go, and is published as of when it was due.
5. **A framed frame waits for its asks too.** `Ticking::shown` on a framed clock waits, as
   before, until no tick is due, and now also until the thread has gone once round its loop
   since taking every ask sent (`sent`/`taken` in the mailbox). The thread reads the clock
   before the asks at each turn, so a tick it finds due was due before any ask it misses.
   Together they make a control sent, then the clock moved, step to exactly the same tick.
6. **The thread's tests step exactly**, on a `Frames` clock with no sleep: a tick each tick of
   its clock (0 at 0.5, 10 at 10.5); paused, it stands still at 100.25 and goes on to exactly
   20 at 110.5; at pace 2 and 4 it steps 11 ticks over 5.25 and 2.625 ticks of its clock; its
   clock standing, a skip steps on, and let go it steps exactly 10 more at its pace; the words
   change the HUD at the next tick; a panic leaves tick 5 published. The overlay's skip goes
   from the flow's effects to `Ticking::control` as `perform` hands them, its frames on a
   `Frames` clock (no sleep for the press guard).

## Consequences

- Nothing the player sees changes: the same controls at the same moments, the wall's clock as
  before. A recorded run is the same frames, its controls now taken before the next frame is
  drawn (a frame waits at most one turn of the loop, a skip slice's 100 ms while skipping).
- A new control is one variant, one arm in `Ticking::control` (and one in the loop if the
  thread acts on it) and one line in `Kind::allows`.
- Left as they were: the skip slice (`SKIP_SLICE`) and a tick's milliseconds are measured on the
  wall, the CPU's time whatever the clock; a framed frame still polls every 200 µs (a stuck
  thread still let go after ten seconds of the wall); the playtest's `rec` and `at` are not
  the match's controls and stay its own; `Published` keeps its own mutex, swapped once a tick.

Revises ADR 0101 item 1 (the pace is a field of the one mailbox, not an atomic), ADR 0108 item
2 (`Control::Skip`, not `Ticking::skip` and `Effect::SkipMatch`), ADR 0121 item 1 (the clock is
handed in, `clock::Frames`, not `record::now`) and ADR 0127 item 2 (`Kind::allows` in place of
its `may_*`).
