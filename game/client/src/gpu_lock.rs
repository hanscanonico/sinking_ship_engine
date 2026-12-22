//! One game played by hand and one scripted run, by locks the OS drops at exit (ADR 0290).

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The lock goes with the handle.
static HELD: OnceLock<File> = OnceLock::new();

/// How often a run told to wait looks for a place again.
const AGAIN: Duration = Duration::from_secs(2);

/// Scripted runs side by side, as long as there is memory for each (ADR 0346).
const RUNS: usize = 3;
/// What a run takes of memory at most: the Titanic's, and any other ship's.
const TITANIC_NEEDS: u64 = 6_500_000_000;
const SHIP_NEEDS: u64 = 3_500_000_000;
/// A run younger than this may not have taken its memory yet.
const STARTING: Duration = Duration::from_secs(45);
/// How a run that wants the GPU to itself starts what it writes of itself.
const ALONE: &str = "alone, ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// A game played by hand.
    Seat,
    /// A scripted run: a playtest, a shot, a film, a timed run.
    Bench { alone: bool },
}

impl Side {
    /// `SHOAL_GPU_LOCK=seat|bench` over what the arguments say.
    fn argued(scripted: bool, alone: bool, env: Option<&str>) -> Side {
        match env {
            Some("seat") => Side::Seat,
            Some("bench") => Side::Bench { alone },
            _ if scripted || alone => Side::Bench { alone },
            _ => Side::Seat,
        }
    }
}

fn seat(dir: &Path) -> (PathBuf, PathBuf) {
    files(dir, "last_one_dry.seat")
}

/// The first keeps ADR 0070's file, so a build from before still takes turns with it.
fn run(dir: &Path, slot: usize) -> (PathBuf, PathBuf) {
    match slot {
        0 => files(dir, "last_one_dry.gpu"),
        n => files(dir, &format!("last_one_dry.gpu.{n}")),
    }
}

fn files(dir: &Path, stem: &str) -> (PathBuf, PathBuf) {
    (
        dir.join(format!("{stem}.lock")),
        dir.join(format!("{stem}.holder")),
    )
}

/// The memory a run on `ship` takes at most; with none named it may be the Titanic.
pub fn needs(ship: Option<&str>) -> u64 {
    match ship {
        None | Some("titanic") => TITANIC_NEEDS,
        Some(_) => SHIP_NEEDS,
    }
}

/// Who a scripted run goes beside; exit 3 if no place is left; a replay takes none (ADR 0244).
pub fn take(
    scripted: bool,
    alone: bool,
    replay: bool,
    needs: u64,
    wait: Duration,
) -> Option<String> {
    if replay && !alone {
        log::info!("a replay shares the GPU: no lock taken, none waited for");
        return None;
    }
    let env = std::env::var("SHOAL_GPU_LOCK").ok();
    if env.as_deref() == Some("0") {
        return None;
    }
    let side = Side::argued(scripted, alone, env.as_deref());
    let temp = std::env::temp_dir();
    let given: Vec<String> = std::env::args().skip(1).collect();
    let cwd = std::env::current_dir().unwrap_or_default();
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let who = format!(
        "pid {} since {started} (unix s) in {}: {given:?}",
        std::process::id(),
        cwd.display()
    );
    let waits = |holder: &str| {
        let text = format!(
            "waiting up to {} s for a place on the GPU: {holder}",
            wait.as_secs()
        );
        log::info!("{text}");
        eprintln!("{text}");
    };
    // Alone it is beside nothing, and a game played by hand always starts.
    let short = || match side {
        Side::Bench { alone: false } => short_of_memory(&temp, memory_left()?, needs),
        _ => None,
    };
    match take_waiting(&temp, side, &who, wait, AGAIN, short, waits) {
        Ok((file, beside)) => {
            let _ = HELD.set(file);
            beside
        }
        Err(Taken::By(holder)) => {
            let text = match side {
                Side::Seat => format!("another Last One Dry is being played: {holder}"),
                Side::Bench { alone: true } => {
                    format!("--alone, and another Last One Dry is on the GPU: {holder}")
                }
                Side::Bench { alone: false } => format!(
                    "no place left ({RUNS} scripted runs at most and memory for each, or one alone; `--wait S` waits for one): {holder}"
                ),
            };
            log::error!("{text}");
            eprintln!("{text}");
            std::process::exit(3)
        }
        Err(Taken::Unknown(e)) => {
            log::warn!("GPU lock in {}: {e}; going on without it", temp.display());
            None
        }
    }
}

/// Behind a game played by hand for as long as one is on, else as any other program (ADR 0349).
pub fn give_way_to_the_seat() {
    shoal_jobs::on_any_core();
    let seat = seat(&std::env::temp_dir());
    let mut played = held(&seat).is_some();
    shoal_jobs::behind_others(played);
    let watch = move || -> ! {
        loop {
            std::thread::sleep(AGAIN);
            let now = held(&seat).is_some();
            if now != played {
                played = now;
                shoal_jobs::behind_others(played);
                log::info!("a game played by hand is on: {played}; giving way to it: {played}");
            }
        }
    };
    if let Err(e) = std::thread::Builder::new()
        .name("seat watch".into())
        .spawn(watch)
    {
        log::warn!("no thread to watch for a game played by hand: {e}; giving way throughout");
        shoal_jobs::behind_others(true);
    }
}

#[derive(Debug)]
enum Taken {
    /// What the holder wrote beside it.
    By(String),
    Unknown(std::io::Error),
}

/// Why a run needing `needs` bytes is not to start with `left` of them; the only one on always may.
fn short_of_memory(dir: &Path, left: u64, needs: u64) -> Option<String> {
    let places = (0..RUNS).map(|slot| run(dir, slot)).chain([seat(dir)]);
    let on: Vec<_> = places.filter(|place| held(place).is_some()).collect();
    if on.is_empty() {
        return None;
    }
    let starting = on.iter().filter(|(_, holder)| {
        let written = std::fs::metadata(holder).and_then(|file| file.modified());
        written.is_ok_and(|at| at.elapsed().is_ok_and(|age| age < STARTING))
    });
    let spoken_for = starting.count() as u64 * TITANIC_NEEDS;
    (left.saturating_sub(spoken_for) < needs).then(|| {
        let gb = |bytes: u64| bytes as f64 / 1e9;
        format!(
            "{:.1} GB of memory left, {:.1} of it for runs just started, and this one takes up to {:.1}",
            gb(left),
            gb(spoken_for.min(left)),
            gb(needs)
        )
    })
}

/// What the system can still give out, page file and all; None where it is not asked.
fn memory_left() -> Option<u64> {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct MemoryStatus {
            length: u32,
            load: u32,
            physical: [u64; 2],
            page_file: u64,
            page_file_left: u64,
            address_space: [u64; 3],
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
        }
        let mut status = MemoryStatus {
            length: std::mem::size_of::<MemoryStatus>() as u32,
            ..Default::default()
        };
        // SAFETY: `status` is laid out as MEMORYSTATUSEX, its length given, and outlives the call.
        let read = unsafe { GlobalMemoryStatusEx(&raw mut status) };
        (read != 0).then_some(status.page_file_left)
    }
    #[cfg(not(windows))]
    None
}

/// `take_in`, tried again until `wait` is over; `waits` is told once whom or what it waits for.
fn take_waiting(
    dir: &Path,
    side: Side,
    who: &str,
    wait: Duration,
    again: Duration,
    short: impl Fn() -> Option<String>,
    waits: impl Fn(&str),
) -> Result<(File, Option<String>), Taken> {
    let since = Instant::now();
    let mut told = false;
    loop {
        let taken = match short() {
            Some(why) => Err(Taken::By(why)),
            None => take_in(dir, side, who),
        };
        match taken {
            Err(Taken::By(holder)) if since.elapsed() < wait => {
                if !told {
                    waits(&holder);
                    told = true;
                }
                std::thread::sleep(again.min(wait.saturating_sub(since.elapsed())));
            }
            taken => return taken,
        }
    }
}

/// The side's lock, and whom a scripted run goes beside.
fn take_in(dir: &Path, side: Side, who: &str) -> Result<(File, Option<String>), Taken> {
    let played = || held(&seat(dir)).map(|who| format!("the game played by hand ({who})"));
    match side {
        Side::Seat => {
            let (lock, holder) = seat(dir);
            // A run looking whether it is held holds it for an instant.
            let taken = lock_at(&lock, &holder, who).or_else(|_| {
                std::thread::sleep(Duration::from_millis(20));
                lock_at(&lock, &holder, who)
            });
            Ok((taken?, None))
        }
        Side::Bench { alone: true } => {
            let (lock, holder) = run(dir, 0);
            let file = lock_at(&lock, &holder, &format!("{ALONE}{who}"))?;
            let others = (1..RUNS).find_map(|slot| held(&run(dir, slot)));
            match others.or_else(played) {
                Some(other) => Err(Taken::By(other)),
                None => Ok((file, None)),
            }
        }
        Side::Bench { alone: false } => {
            let first = held(&run(dir, 0));
            if let Some(first) = first.as_ref().filter(|first| first.starts_with(ALONE)) {
                return Err(Taken::By(first.clone()));
            }
            for slot in 0..RUNS {
                let (lock, holder) = run(dir, slot);
                match lock_at(&lock, &holder, who) {
                    Ok(file) => {
                        let run = first.map(|who| format!("another scripted run ({who})"));
                        return Ok((file, played().or(run.filter(|_| slot > 0))));
                    }
                    Err(Taken::By(_)) => {}
                    Err(unknown) => return Err(unknown),
                }
            }
            Err(Taken::By(first.unwrap_or_default()))
        }
    }
}

/// Who holds a lock just now, without keeping it.
fn held((lock, holder): &(PathBuf, PathBuf)) -> Option<String> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock)
        .ok()?;
    match file.try_lock() {
        Err(TryLockError::WouldBlock) => {
            let read = std::fs::read_to_string(holder).unwrap_or_default();
            Some(read.trim().to_string())
        }
        _ => None,
    }
}

/// `who` goes in a file beside: a locked file cannot be read on Windows.
fn lock_at(lock: &Path, holder: &Path, who: &str) -> Result<File, Taken> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock)
        .map_err(Taken::Unknown)?;
    match file.try_lock() {
        Ok(()) => {
            let _ = std::fs::write(holder, format!("{who}\n"));
            Ok(file)
        }
        Err(TryLockError::WouldBlock) => {
            let read = std::fs::read_to_string(holder).unwrap_or_default();
            Err(Taken::By(read.trim().to_string()))
        }
        Err(TryLockError::Error(e)) => Err(Taken::Unknown(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gpu_lock_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_second_taker_is_told_who_holds_it_until_the_first_lets_go() {
        let dir = folder("second");
        let (lock, holder) = (dir.join("gpu.lock"), dir.join("gpu.holder"));
        let first = lock_at(&lock, &holder, "first").expect("a free lock is taken");
        match lock_at(&lock, &holder, "second") {
            Err(Taken::By(who)) => assert_eq!(who, "first"),
            other => panic!("a held lock was not refused: {other:?}"),
        }
        drop(first);
        lock_at(&lock, &holder, "second").expect("a lock let go is taken again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    const RUN: Side = Side::Bench { alone: false };
    const ALONE_RUN: Side = Side::Bench { alone: true };

    fn refused(dir: &Path, side: Side) -> String {
        match take_in(dir, side, "refused") {
            Err(Taken::By(who)) => who,
            other => panic!("{side:?} was let in: {other:?}"),
        }
    }

    #[test]
    fn a_scripted_run_goes_beside_a_game_played_by_hand_and_is_told_whose() {
        let dir = folder("beside");
        let (alone, beside) = take_in(&dir, RUN, "shots").unwrap();
        assert_eq!(beside, None, "no game is played");
        drop(alone);
        let (_played, beside) = take_in(&dir, Side::Seat, "the owner").unwrap();
        assert_eq!(beside, None, "a game played by hand is beside nothing");
        let (_shots, beside) = take_in(&dir, RUN, "shots").unwrap();
        assert_eq!(
            beside.as_deref(),
            Some("the game played by hand (the owner)")
        );
        assert_eq!(refused(&dir, Side::Seat), "the owner");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_game_played_by_hand_starts_whatever_scripted_run_is_on() {
        let dir = folder("seat");
        let (_shots, _) = take_in(&dir, RUN, "shots").unwrap();
        let (_played, beside) = take_in(&dir, Side::Seat, "the owner").unwrap();
        assert_eq!(beside, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scripted_runs_go_side_by_side_up_to_their_number() {
        let dir = folder("runs");
        let (first, beside) = take_in(&dir, RUN, "first").unwrap();
        assert_eq!(beside, None);
        let mut later = Vec::new();
        for _ in 1..RUNS {
            let (run, beside) = take_in(&dir, RUN, "later").unwrap();
            assert_eq!(beside.as_deref(), Some("another scripted run (first)"));
            later.push(run);
        }
        assert_eq!(refused(&dir, RUN), "first");
        drop(first);
        let (_again, beside) = take_in(&dir, RUN, "again").unwrap();
        assert_eq!(
            beside, None,
            "the first place, though others are on: not hidden"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_run_alone_takes_no_one_beside_it_and_lets_no_one_in() {
        let dir = folder("alone");
        let (alone, _) = take_in(&dir, ALONE_RUN, "timed").unwrap();
        assert_eq!(refused(&dir, RUN), "alone, timed");
        assert_eq!(refused(&dir, ALONE_RUN), "alone, timed");
        drop(alone);
        let (_played, _) = take_in(&dir, Side::Seat, "the owner").unwrap();
        assert_eq!(
            refused(&dir, ALONE_RUN),
            "the game played by hand (the owner)"
        );
        drop(_played);
        let (_first, _) = take_in(&dir, RUN, "first").unwrap();
        let (_second, _) = take_in(&dir, RUN, "second").unwrap();
        assert_eq!(refused(&dir, ALONE_RUN), "first");
        drop(_first);
        assert_eq!(refused(&dir, ALONE_RUN), "second");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_run_told_to_wait_takes_the_place_once_it_is_let_go() {
        let dir = folder("wait");
        let tick = Duration::from_millis(5);
        let (first, _) = take_in(&dir, ALONE_RUN, "timed").unwrap();
        let told = std::cell::RefCell::new(Vec::new());
        let waits = |who: &str| told.borrow_mut().push(who.to_string());
        for wait in [Duration::ZERO, tick * 4] {
            match take_waiting(&dir, RUN, "refused", wait, tick, || None, waits) {
                Err(Taken::By(who)) => assert_eq!(who, "alone, timed"),
                other => panic!("let in beside a run alone: {other:?}"),
            }
        }
        assert_eq!(told.take(), ["alone, timed"], "told once, and only waiting");
        let lets_go = std::thread::spawn(move || {
            std::thread::sleep(tick * 10);
            drop(first);
        });
        let long = Duration::from_secs(60);
        take_waiting(&dir, ALONE_RUN, "next", long, tick, || None, |_| ()).expect("its turn comes");
        lets_go.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_run_beside_another_starts_only_with_memory_for_it_and_the_only_one_always() {
        let dir = folder("memory");
        let short = |left, needs| short_of_memory(&dir, left, needs).is_some();
        assert!(!short(0, TITANIC_NEEDS), "nothing else is on");
        let (first, _) = take_in(&dir, RUN, "first").unwrap();
        let plenty = TITANIC_NEEDS + SHIP_NEEDS;
        assert!(!short(plenty, SHIP_NEEDS), "room for both");
        assert!(
            short(plenty, TITANIC_NEEDS),
            "the first is still to take its"
        );
        let (_, holder) = run(&dir, 0);
        let written = File::options().write(true).open(&holder).unwrap();
        let before = std::time::SystemTime::now() - STARTING * 2;
        written.set_modified(before).unwrap();
        assert!(!short(TITANIC_NEEDS, TITANIC_NEEDS), "it has taken it");
        assert!(short(TITANIC_NEEDS - 1, TITANIC_NEEDS));
        assert!(!short(TITANIC_NEEDS - 1, SHIP_NEEDS), "a smaller ship");
        drop(first);
        let (_played, _) = take_in(&dir, Side::Seat, "the owner").unwrap();
        assert!(short(SHIP_NEEDS, SHIP_NEEDS), "beside the owner's game too");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_run_short_of_memory_waits_for_it() {
        let dir = folder("memory_wait");
        let tick = Duration::from_millis(1);
        let asked = std::cell::Cell::new(0);
        let short = || {
            asked.set(asked.get() + 1);
            (asked.get() < 4).then(|| "1.0 GB left".to_string())
        };
        let told = std::cell::RefCell::new(Vec::new());
        let waits = |why: &str| told.borrow_mut().push(why.to_string());
        match take_waiting(&dir, RUN, "refused", Duration::ZERO, tick, short, waits) {
            Err(Taken::By(why)) => assert_eq!(why, "1.0 GB left"),
            other => panic!("let in without the memory: {other:?}"),
        }
        let long = Duration::from_secs(60);
        take_waiting(&dir, RUN, "next", long, tick, short, waits).expect("the memory comes");
        assert_eq!((asked.get(), told.take()), (4, vec!["1.0 GB left".into()]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn the_memory_left_is_read() {
        let left = memory_left().expect("Windows says");
        assert!((1 << 20..1 << 50).contains(&left), "{left} bytes");
    }

    #[test]
    fn the_side_is_the_arguments_unless_the_environment_names_one() {
        assert_eq!(Side::argued(true, false, None), RUN);
        assert_eq!(Side::argued(false, false, None), Side::Seat);
        assert_eq!(Side::argued(false, true, None), ALONE_RUN);
        assert_eq!(Side::argued(true, false, Some("seat")), Side::Seat);
        assert_eq!(Side::argued(false, false, Some("bench")), RUN);
        assert_eq!(Side::argued(true, false, Some("1")), RUN);
    }
}
