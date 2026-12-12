//! What the bots of a match make once of a snapshot (SeenOnce, ADR 0089) is what each bot made
//! of it alone, to the bit: its crates and broken railings, its seats in a piece's space, its
//! seats in a frame. On the weak hull, which parts and turns; and each is made once, not per bot.

use crate::common;

use std::sync::Arc;

use common::{bots, sinking};
use sim::ai::seen_once::{SeenFacts, SeenOnce};
use sim::ai::{BotFloors, BotInputSource, BotView};
use sim::faces::Up;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::{Faces, MatchConfig, MatchSim, Pieces, Shared, ShipPose};

const DECK_UP: i32 = Up::Deck as i32;

/// The tiers of a lobby's seats in turn: they read snapshots 4, 7 and 12 ticks old.
const TIERS: [&str; 3] = ["hard", "normal", "easy"];

/// Where two snapshots first differ, key by key in their order, every number by how it is
/// written out (a zero's sign too); empty where they are the same. A list both share is one.
fn differs(one: &Snapshot, other: &Snapshot, at: &str) -> String {
    if one.len() != other.len() {
        return format!("{at}: {} keys, not {}", one.len(), other.len());
    }

    for ((key, value), (their_key, theirs)) in one.iter().zip(other.iter()) {
        if key != their_key {
            return format!("{at}: {key} where the other has {their_key}");
        }

        match (value, theirs) {
            (SnapValue::Records(mine), SnapValue::Records(others)) => {
                if Arc::ptr_eq(mine, others) {
                    continue;
                }

                if mine.len() != others.len() {
                    return format!("{at}.{key}: {} long, not {}", mine.len(), others.len());
                }

                for (index, (entry, their_entry)) in mine.iter().zip(others.iter()).enumerate() {
                    let differs = differs(entry, their_entry, &format!("{at}.{key}[{index}]"));
                    if !differs.is_empty() {
                        return differs;
                    }
                }
            }
            (value, theirs) => {
                let (mine, others) = (format!("{value:?}"), format!("{theirs:?}"));
                if mine != others {
                    return format!("{at}.{key}: {mine}, not {others}");
                }
            }
        }
    }

    String::new()
}

/// The weak hull's match with so many seats, every one a bot with floors of its own, as a
/// runner plays it: each bot answers for the tick, the sim steps, each is shown what came of it.
struct Lobby {
    sim: MatchSim,
    bots: Vec<BotInputSource>,
}

impl Lobby {
    fn new(seats: i32) -> Lobby {
        // Without scrambling and holds (ADR 0106): what is checked is the framing, and the bots
        // must stand where the checks find a turned frame and seats out of sight, as they did.
        let mut made = sinking::breaking(seats, None);
        let mut rules = (*made.rules).clone();
        rules.scramble_and_hang = false;
        made.rules = Arc::new(rules);
        let config: Arc<MatchConfig> = Arc::new(made);
        let mut sim = MatchSim::create(&config);
        let mut bots = Vec::new();
        for seat in 0..seats {
            let profile = Arc::new(bots::tier(TIERS[seat as usize % TIERS.len()]));
            let floors = BotInputSource::floors_of(&config);
            let mut bot = BotInputSource::new(seat, profile, Arc::clone(&config), Some(floors));
            bot.observe(&sim.snapshot(), &sim.pose());
            bots.push(bot);
        }

        Lobby { sim, bots }
    }

    /// MatchRunner.Step; false once the match is over.
    fn step(&mut self) -> bool {
        if self.sim.is_over() {
            return false;
        }

        let tick = self.sim.state.tick;
        let frames: Vec<_> = self
            .bots
            .iter_mut()
            .map(|bot| bot.next_frame(tick))
            .collect();
        self.sim.step(&frames);
        let (snapshot, pose) = (self.sim.snapshot(), self.sim.pose());
        for bot in &mut self.bots {
            bot.observe(&snapshot, &pose);
        }

        true
    }
}

/// What each bot of a lobby is shown, every tick of a match that parts and turns, is what it
/// perceived with its seats turned into its frame one by one, as each bot turned them before:
/// the seats it sees, taken from the framing all share, and those it remembers, framed here.
#[test]
fn every_bot_is_shown_what_it_would_have_framed_alone() {
    let mut lobby = Lobby::new(8);
    let once = SeenOnce::of(&lobby.sim.config);
    let (mut turned, mut partly, mut remembered, mut ticks) = (0u64, 0u64, 0u64, 0u64);
    while lobby.step() {
        ticks += 1;
        for bot in &mut lobby.bots {
            let shown = bot.view.snapshot();
            let (plain, frame) = bot.view.unframed().expect("perceived by now");
            let alone = Faces::framed_snapshot(&plain, frame);
            let at = format!("tick {ticks}, frame {frame}");
            assert_eq!(differs(&shown, &alone, &at), "");
            if frame == DECK_UP {
                continue;
            }

            turned += 1;
            let seats = shown["seats"].as_records();
            partly += u64::from((seats.len() as i32) < lobby.sim.config.seats);
            let memories = seats
                .iter()
                .filter(|seat| seat.contains_key(BotView::REMEMBERED));
            remembered += memories.count() as u64;
        }
    }

    let (_, carried, framed) = once.made();
    assert!(turned > 0, "no bot ever stood in a frame she turned onto");
    assert!(partly > 0, "no bot there saw less than every seat");
    assert!(remembered > 0, "no bot there remembered a seat");
    assert!(carried > 0, "she never parted under a bot");
    assert!(
        framed > 0 && framed * 2 < turned,
        "{framed} framings made for {turned} shown in {ticks} ticks"
    );
}

/// Floors of three bots that read 4, 7 and 12 ticks back, each asked every tick of her sinking
/// for the facts of the snapshot its bot reads: each is handed the crates one bot alone made
/// of it, the very same list for all three, made once a snapshot however many floors ask.
#[test]
fn a_snapshots_crates_are_made_once_for_every_bots_floors() {
    let config: Arc<MatchConfig> = Arc::new(sinking::breaking(3, None));
    let mut sim = MatchSim::create(&config);
    let mut floors: Vec<(Shared<BotFloors>, i32)> = Vec::new();
    for (seat, tier) in TIERS.iter().enumerate() {
        let profile = Arc::new(bots::tier(tier));
        let own = BotInputSource::floors_of(&config);
        let _view = BotView::new(seat as i32, Arc::clone(&profile), own.clone());
        floors.push((own, profile.reaction_ticks));
    }

    let once = SeenOnce::of(&config);
    let longest = floors.iter().map(|(_, back)| *back).max().unwrap();
    let mut snapshots: Vec<Arc<Snapshot>> = Vec::new();
    let (mut read, mut moved) = (0u64, 0u64);
    let mut before = String::new();
    while !sim.is_over() && snapshots.len() < 6000 {
        snapshots.push(sim.snapshot());
        sim.step(&[None, None, None]);
        let now = snapshots.len() as i32 - 1;
        if now < longest {
            continue;
        }

        for (own, back) in &floors {
            let seen = &snapshots[(now - back) as usize];
            let facts = own.borrow_mut().facts_of(seen);
            let alone = SeenFacts::new(seen, None);
            let shared = once.facts(seen);
            assert!(
                std::ptr::eq(&facts.props, &shared.props),
                "the match's list"
            );
            assert_eq!(facts.broken, alone.broken, "tick {now}, {back} back");
            if *back != longest {
                continue;
            }

            // Every crate written out, a zero's sign and all: once a snapshot, by the slowest.
            let written = format!("{:?}", facts.props);
            assert_eq!(written, format!("{:?}", alone.props), "tick {now}");
            moved += u64::from(written != before);
            before = written;
        }

        read = (now - floors[0].1) as u64 + 1;
    }

    assert!(moved > 100, "her crates moved in {moved} snapshots only");
    assert_eq!(once.made().0, read, "once for each snapshot read");
    for (own, _) in &floors {
        let worked_out = own.borrow().facts_worked_out() as u64;
        assert!(worked_out <= read, "{worked_out} for {read} snapshots");
    }
}

/// The weak hull's match stepped to a moment after she parts: its snapshot and her pose then.
fn parted() -> (Arc<MatchConfig>, Arc<Snapshot>, Arc<ShipPose>) {
    let config: Arc<MatchConfig> = Arc::new(sinking::breaking(4, None));
    let mut sim = MatchSim::create(&config);
    let until = sinking::after_parting(&sim.schedule, 1.0);
    while sim.state.tick < until && !sim.is_over() {
        sim.step(&[None, None, None, None]);
    }

    let pose = sim.pose();
    assert!(!pose.pieces.is_empty(), "she has parted");
    (config, sim.snapshot(), pose)
}

/// Asked by many at once, each thing is made once and every asker reads that one; and it is
/// what one asker alone makes: the facts, the seats from each piece, the seats in each frame.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test's own threads, asking at once: no match is played on them"
)]
fn asked_side_by_side_each_is_made_once_and_is_what_one_alone_makes() {
    let (config, snapshot, pose) = parted();
    let once = SeenOnce::of(&config);
    once.reads_back(3);
    let pieces = pose.pieces.len() as i32;
    let asked = std::thread::scope(|scope| {
        let askers: Vec<_> = (0..12)
            .map(|_| {
                scope.spawn(|| {
                    let facts = once.facts(&snapshot);
                    let mut seen = Vec::new();
                    for piece in 0..pieces {
                        let from = once.seen_from(&snapshot, piece, &pose);
                        for up in 1..Up::COUNT {
                            seen.push(once.framed(&from, up));
                        }

                        seen.push(from);
                    }

                    (facts, seen)
                })
            })
            .collect();
        let asked: Vec<_> = askers
            .into_iter()
            .map(|asker| asker.join().unwrap())
            .collect();
        asked
    });

    let made = (1, pieces as u64, (pieces * (Up::COUNT - 1)) as u64);
    assert_eq!(once.made(), made, "each made once");
    let (facts, seen) = &asked[0];
    for (their_facts, their_seen) in &asked[1..] {
        assert!(Arc::ptr_eq(facts, their_facts), "the one list of crates");
        for (mine, theirs) in seen.iter().zip(their_seen) {
            assert!(Arc::ptr_eq(mine, theirs), "the one snapshot");
        }
    }

    let alone = SeenFacts::new(&snapshot, None);
    assert_eq!(facts.broken, alone.broken);
    assert_eq!(format!("{:?}", facts.props), format!("{:?}", alone.props));
    let mut next = seen.iter();
    let mut carried = 0;
    for piece in 0..pieces {
        let from = Pieces::seen_from(&snapshot, piece, &pose);
        for up in 1..Up::COUNT {
            let framed = Faces::framed_snapshot(&from, up);
            let at = format!("piece {piece}, frame {up}");
            assert_eq!(differs(next.next().unwrap(), &framed, &at), "");
        }

        let shared = next.next().unwrap();
        assert_eq!(differs(shared, &from, &format!("piece {piece}")), "");
        carried += usize::from(!Arc::ptr_eq(
            shared["seats"].as_records(),
            snapshot["seats"].as_records(),
        ));
    }

    assert!(carried > 0, "no seat carried from another piece");
}

/// A snapshot no longer among the latest kept is made again when asked, the same as it was:
/// what is kept only spares the making.
#[test]
fn a_snapshot_let_go_of_is_made_again_the_same() {
    let (config, snapshot, _) = parted();
    let once = SeenOnce::of(&config);
    let first = once.framed(&snapshot, Up::Port as i32);
    let facts = once.facts(&snapshot);
    for _ in 0..40 {
        let other = Arc::new((*snapshot).clone());
        other_facts(&once, &other);
        once.framed(&other, Up::Port as i32);
    }

    let again = once.framed(&snapshot, Up::Port as i32);
    assert!(!Arc::ptr_eq(&first, &again), "let go of, and made again");
    assert_eq!(differs(&first, &again, "framed"), "");
    let facts_again = once.facts(&snapshot);
    assert!(
        !Arc::ptr_eq(&facts, &facts_again),
        "let go of, and made again"
    );
    assert_eq!(
        format!("{:?}", facts.props),
        format!("{:?}", facts_again.props)
    );
}

/// The facts of a copy of a snapshot with crate and railing lists of its own.
fn other_facts(once: &SeenOnce, snapshot: &Snapshot) {
    let mut copy = snapshot.clone();
    let props = snapshot["props"].as_records().to_vec();
    let hp = snapshot["railing_hp"].as_amounts().to_vec();
    copy.insert("props".into(), SnapValue::Records(Arc::new(props)));
    copy.insert("railing_hp".into(), SnapValue::Amounts(Arc::new(hp)));
    once.facts(&copy);
}
