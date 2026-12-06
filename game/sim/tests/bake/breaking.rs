//! BreakingTests (from the Godot tests/unit/core/test_breaking.gd, test for test). Breaking
//! (§5b.1, §5b.3; SH33): a weak spot whose bending reaches its strength hinges and the hull parts
//! there into pieces (HullBreak), each its own stepper over its own cut of her structure
//! (PieceStructure), and a body belongs to the piece under it (Pieces). The barge is a box 40 m
//! long whose bow compartment floods through a hole and holds her by the head: her hull hogs,
//! most a third of her length from the bow — her weak spots stand along her where the test needs
//! them. The weak hull's match is its schedule here, built as a match builds it
//! (data::breaking_schedule) on the must-sink rule's choice, worked out once.
//! a_piece_numbers_its_gone_railings_again_only_when_the_broken_change reads a jumped match's
//! Pieces and props in the Godot suite; here her Pieces are built as a match builds them and
//! honoured with her props where she carries them. Pieces.gone hands back a copy here where C#
//! hands back the list it keeps, so "the same list, kept" is held as the same railings.

use std::sync::Arc;

use crate::box_barge::BoxBarge;
use crate::common::{sims, sinking as data, snapshots};
use sim::ai::{BotFloors, BotInputSource};
use sim::faces::Up;
use sim::input_frame::InputFrame;
use sim::player_state::PlayerBody;
use sim::shared::Shared;
use sim::sinking::outcome_classifier::Outcome;
use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::ship_wall::WallAxis;
use sim::sinking::sink_timeline::{Event, EventKind, TimelineEnd};
use sim::sinking::weak_spot::WeakSpot;
use sim::sinking::{Attitude, BakePiece, GirderStrength, HitDamage, HullBreak, MustSink};
use sim::sinking::{OutcomeClassifier, PieceStructure, SeaPhysics, ShipStructure, ShipWall};
use sim::sinking::{SinkBake, SinkStepper, SinkTimeline};
use sim::{Faces, MatchConfig, MatchJump, MatchSim, Pieces, PropState, ShapeStock, ShipLayout};
use sim::{ShipPose, ShipRailing, SimMath, SimText, SinkSchedule, Surfaces, Ticks};
use sim::{Vec2, Vec2i, Vec3};

const LENGTH: f64 = 40.0;
const WEAK_HULL: &str = "steamer_weak";

/// A share of her strength this close to a threshold is on it (HullBreak.Reached).
const REACHED: f64 = 1e-3;

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= by,
        "{what}: {actual:?}, not {expected:?} within {by:?}"
    );
}

/// A weak spot of the barge's: its name, where it stands along her, the share of her strength
/// it keeps.
#[derive(Clone, Copy)]
struct Spot {
    name: &'static str,
    x: f64,
    share: f64,
}

const fn spot(name: &'static str, x: f64, share: f64) -> Spot {
    Spot { name, x, share }
}

/// A strength in N·m hogging and sagging, with weak spots.
fn strength_of(strength: f64, weak: Vec<WeakSpot>) -> Option<Arc<GirderStrength>> {
    Some(Arc::new(GirderStrength {
        hog: strength,
        sag: strength,
        weak,
        ..Default::default()
    }))
}

fn weak_spots(spots: &[Spot]) -> Vec<WeakSpot> {
    spots
        .iter()
        .map(|spot| WeakSpot {
            name: spot.name.to_string(),
            x: spot.x,
            share: spot.share,
            ..Default::default()
        })
        .collect()
}

/// The barge: three cells end to end — aft, middle, the bow's that floods through a 1 m² hole —
/// and weak spots of hers, against a strength in N·m hogging and sagging.
fn barge(spots: &[Spot], strength: f64) -> ShipStructure {
    let mut barge = BoxBarge::new(LENGTH, 10.0, 8.0, 4.0, 3.0);
    barge.section_length = 2.0;
    barge.cell(
        "aft",
        Vec3::new(-20.0, -4.0, -5.0),
        Vec3::new(-4.0, 4.0, 5.0),
        1.0,
    );
    barge.cell(
        "middle",
        Vec3::new(-4.0, -4.0, -5.0),
        Vec3::new(12.0, 4.0, 5.0),
        1.0,
    );
    barge.cell(
        "bow",
        Vec3::new(12.0, -4.0, -5.0),
        Vec3::new(20.0, 4.0, 5.0),
        1.0,
    );
    barge.hole("bow", Vec3::new(16.0, -3.0, 5.0), 1.0, false);
    let mut structure = barge.structure();
    structure.strength = strength_of(strength, weak_spots(spots));
    structure
}

/// The barge's bake, to a cap in seconds (C#'s default 600), its hull breaking as the sea says.
fn baked(structure: ShipStructure, sea: SeaPhysics, cap: f64) -> SinkBake {
    let mut bake = SinkBake::of(
        &Arc::new(structure),
        &Arc::new(HitDamage::default()),
        &Arc::new(sea),
        cap,
    );
    bake.run(1i64 << 62);
    bake
}

/// The sea's physics, its breaking stage on or off.
fn sea(breaking: bool) -> SeaPhysics {
    let mut sea = data::sea();
    sea.breaking = breaking;
    sea
}

/// Per kept state of the barge's bake with breaking off, her bending moment at each x — as a
/// share of her strength, none of it kept back — and the state's second: [seconds, share at
/// xs[0], share at xs[1], …].
fn moments(structure: &ShipStructure, xs: &[f64]) -> Vec<Vec<f64>> {
    let sea = Arc::new(sea(false));
    let stepper = Shared::new(SinkStepper::new(
        Arc::new(structure.clone()),
        Arc::new(HitDamage::default()),
        Arc::clone(&sea),
    ));
    let mut bake = SinkBake::new(stepper.clone(), sea, 600.0, None);
    let failures = stepper.borrow().failures().expect("her failures");
    let mut found = Vec::new();
    while !bake.run(1) {
        let mut row = vec![bake.seconds()];
        let failures = failures.borrow();
        let girder = failures.girder().expect("her girder");
        for &x in xs {
            row.push(girder.share_at(x, 1.0));
        }

        found.push(row);
    }

    found
}

/// The most her bending comes to at an x over the bake with breaking off, as a share of her
/// strength.
fn peak(structure: &ShipStructure, x: f64) -> f64 {
    let mut most = 0.0;
    for row in moments(structure, &[x]) {
        most = SimMath::max(most, SimMath::abs(row[1]));
    }

    most
}

fn events_of(timeline: &SinkTimeline, kind: EventKind) -> Vec<Event> {
    timeline
        .events
        .iter()
        .filter(|happened| happened.kind == kind)
        .cloned()
        .collect()
}

fn labels(timeline: &Arc<SinkTimeline>) -> Vec<Outcome> {
    OutcomeClassifier::labels(timeline)
}

#[test]
fn ratio_under_one_never_breaks() {
    // Her weak spot where she bends most, her strength set so the most her bending comes to
    // there is 0.9 of it: no hinge, no break, one piece to the end.
    let spots = [spot("joint", 6.0, 1.0)];
    let probe = barge(&spots, 1e9);
    let strength = 1e9 * peak(&probe, 6.0) / 0.9;
    let weak = barge(&spots, strength);
    within(
        peak(&weak, 6.0),
        0.9,
        1e-6,
        "she bends to 0.9 of its strength there",
    );
    let timeline = baked(weak, sea(true), 600.0).timeline();
    assert!(
        SimMath::abs(timeline.bending) < 1.0,
        "and under her strength everywhere"
    );
    assert_eq!(
        events_of(&timeline, EventKind::Hinging).len(),
        0,
        "no hinge starts"
    );
    assert_eq!(
        events_of(&timeline, EventKind::Parted).len(),
        0,
        "she never parts"
    );
    assert_eq!(timeline.leaves.len(), 1, "she is one piece to the end");
    assert!(!labels(&timeline).contains(&Outcome::BrokeInTwo));
}

#[test]
fn the_first_station_past_one_is_where_she_breaks() {
    // Two weak spots: amidships, keeping less of her strength, and a third of her length from
    // her bow, where she bends most. Read with breaking off, the one whose bending reaches its
    // strength first is where the hinge starts, then, and where she parts.
    let spots = [spot("amidships", 0.0, 0.55), spot("forward", 6.0, 1.0)];
    let probe = barge(&spots, 1e9);
    let peak_at = peak(&probe, 6.0);
    let strength = 1e9 * peak_at / 1.6;
    let rows = moments(&probe, &[0.0, 6.0]);
    let mut first = "";
    let mut first_at = f64::INFINITY;
    for row in &rows {
        for (index, spot) in spots.iter().enumerate() {
            let share = SimMath::abs(row[1 + index]) * 1e9 / strength / spot.share;
            if share >= 1.0 - REACHED && row[0] < first_at {
                first_at = row[0];
                first = spot.name;
            }
        }
    }

    assert_ne!(first, "", "one of them is overloaded");
    let timeline = baked(barge(&spots, strength), sea(true), 600.0).timeline();
    let hinges = events_of(&timeline, EventKind::Hinging);
    let parts = events_of(&timeline, EventKind::Parted);
    assert!(!hinges.is_empty(), "a hinge starts");
    assert_eq!(hinges[0].name, first, "at the spot overloaded first");
    within(
        hinges[0].seconds,
        first_at,
        data::sea().step_max,
        "when it is",
    );
    assert_eq!(parts[0].name, first, "and she parts there");
    let x = if first == "amidships" {
        spots[0].x
    } else {
        spots[1].x
    };
    within(timeline.span_of(1).y, x, 1e-6, "her aft piece runs to it");
    within(timeline.span_of(2).x, x, 1e-6, "her fore piece from it");
    within(
        parts[0].seconds - hinges[0].seconds,
        data::sea().hinge_seconds,
        2.0,
        "the hinge runs its time",
    );
}

#[test]
fn each_piece_keeps_its_cells_and_mass() {
    // Cut at a weak spot, each piece has the part of every cell and of her mass on its side of
    // the cut — together hers — its own stepper over them, and its own pose.
    let structure = Arc::new(crate::common::flooding::fixture_structure(WEAK_HULL));
    let ends = PieceStructure::span_of(&structure).held();
    let cut = 2.0;
    let aft = PieceStructure::cut(&structure, ends.x, cut);
    let fore = PieceStructure::cut(&structure, cut, ends.y);
    within(
        aft.total_mass() + fore.total_mass(),
        structure.total_mass(),
        1e-6,
        "her mass, all of it",
    );
    for cell in &structure.cells {
        let mut parts = 0.0;
        for piece in [&aft, &fore] {
            let named = piece.cell_named(&cell.name);
            if named != -1 {
                parts += piece.cells[named as usize].volume();
            }
        }

        within(
            parts,
            cell.volume(),
            1e-9,
            &format!("every part of {}", cell.name),
        );
    }

    for piece in [&aft, &fore] {
        let span = PieceStructure::span_of(piece).held();
        for cell in &piece.cells {
            assert!(cell.low.x >= span.x - 1e-9 && cell.high.x <= span.y + 1e-9);
        }

        let centre = piece.mass_centre();
        assert!(
            centre[0] > span.x && centre[0] < span.y,
            "its mass on its own stretch"
        );
        assert!(
            piece.problems().is_empty(),
            "a structure the physics reads: {:?}",
            piece.problems()
        );
    }

    let mut torn = 0;
    for opening in &aft.openings {
        if opening.kind == OpeningKind::Torn {
            torn += 1;
            within(opening.centre.x, cut, 1e-9, "on the cut");
        }
    }

    assert!(torn > 0, "the cut face is open to the sea");

    // The barge broken: each piece's cells are its cut's, and its pose its own.
    let spots = [spot("joint", 6.0, 1.0)];
    let broken = barge(&spots, 1e9 * peak(&barge(&spots, 1e9), 6.0) / 1.5);
    let timeline = baked(broken.clone(), sea(true), 600.0).timeline();
    assert_eq!(timeline.leaves.len(), 2, "she broke in two");
    let broken = Arc::new(broken);
    for (leaf, &piece_id) in timeline.leaves.iter().enumerate() {
        let span = timeline.span_of(piece_id);
        let piece = PieceStructure::cut(&broken, span.x, span.y);
        assert_eq!(
            timeline.leaf_cells[leaf],
            piece.cells.len() as i32,
            "the leaf's cells its cut's"
        );
    }

    let last = timeline.count() - 1;
    assert_ne!(
        timeline.rotation_of(last, 0),
        timeline.rotation_of(last, 1),
        "a pose each"
    );
}

#[test]
fn a_cut_cell_splits_its_water_by_volume() {
    // One cell from -10 to 10 holding water, a weak spot at -2: cut there level, its aft part
    // keeps 40% of the water, its fore part 60% — all of it — and trimmed by the head the aft
    // part keeps what lies aft of the cut at the level.
    let mut box_barge = BoxBarge::new(LENGTH, 10.0, 8.0, 4.0, 3.0);
    box_barge.section_length = 2.0;
    box_barge.cell(
        "hold",
        Vec3::new(-10.0, -4.0, -5.0),
        Vec3::new(10.0, 2.0, 5.0),
        1.0,
    );
    let mut structure = box_barge.structure();
    structure.strength = strength_of(
        1e9,
        vec![WeakSpot {
            name: "joint".to_string(),
            x: -2.0,
            ..Default::default()
        }],
    );
    let structure = Arc::new(structure);
    let sea = Arc::new(data::sea());
    for pitched_deg in [0.0, -4.0] {
        let stepper = Shared::new(SinkStepper::new(
            Arc::clone(&structure),
            Arc::new(HitDamage::default()),
            Arc::clone(&sea),
        ));
        let mut state = stepper.borrow_mut().start();
        state.rotation = Attitude::pitched(&state.rotation, SimMath::deg_to_rad(pitched_deg));
        stepper.borrow_mut().pressures(&state);
        let water = 300.0;
        let trapped = 50.0;
        state.water[0] = water;
        state.heads[0] = stepper.borrow().head(0, water);
        state.air[0] = trapped;
        let mut piece = BakePiece::new(stepper.clone(), Arc::clone(&sea), &state, 0, None);
        piece.hinge = 0;
        let breaking = HullBreak::of(&structure, &Arc::new(HitDamage::default()), &sea)
            .expect("she can break");
        let parts = breaking.split(&mut piece, PieceStructure::span_of(&structure), 1);
        let aft = parts[0].state.water[0];
        let fore = parts[1].state.water[0];
        let at = SimText::round_trip(pitched_deg);
        within(
            aft + fore,
            water,
            1e-9,
            &format!("none made or lost, at {at}°"),
        );
        if pitched_deg == 0.0 {
            within(aft / water, 0.4, 1e-9, "level, by the halves' volumes");
        } else {
            assert!(aft / water < 0.4, "by the head, less aft of the cut");
        }

        within(
            parts[0].state.heads[0],
            state.heads[0],
            1e-6,
            "at its own level",
        );

        // Its trapped air the same way: by the room each half has over its water.
        let aft_air = parts[0].state.air[0];
        let fore_air = parts[1].state.air[0];
        within(aft_air + fore_air, trapped, 1e-9, "no air made or lost");
        if pitched_deg == 0.0 {
            within(aft_air / trapped, 0.4, 1e-9, "level, by the halves' room");
        } else {
            assert!(
                aft_air / trapped > 0.4,
                "by the head, more room aft of the cut"
            );
        }
    }
}

/// The barge of some spots (barge), the wall between her aft and middle cells, at x -4,
/// watertight and never giving way of itself, and her first weak spot wrecking it.
fn walled_barge(spots: &[Spot], strength: f64) -> ShipStructure {
    let mut structure = barge(spots, strength);
    structure.walls = vec![ShipWall {
        name: "wall_a".to_string(),
        axis: WallAxis::Across,
        at: -4.0,
        span: Vec2::new(-5.0, 5.0),
        bottom: -4.0,
        top: 4.0,
        cells: vec!["aft".to_string(), "middle".to_string()],
        ..Default::default()
    }];
    let mut weak = weak_spots(spots);
    weak[0].wrecks = vec!["wall_a".to_string()];
    structure.strength = strength_of(strength, weak);
    structure
}

#[test]
fn a_wall_the_spot_wrecks_gives_way_as_she_parts_there() {
    // Her weak spot a third of her length from her bow wrecks the wall aft of it: it stands
    // while she is whole, and gives way in her aft piece the second she parts there.
    let spots = [spot("joint", 6.0, 1.0)];
    let strength = 1e9 * peak(&walled_barge(&spots, 1e9), 6.0) / 1.5;
    let timeline = baked(walled_barge(&spots, strength), sea(true), 600.0).timeline();
    let parts = events_of(&timeline, EventKind::Parted);
    assert_eq!(parts.len(), 1, "she parts");
    let gave = events_of(&timeline, EventKind::GaveWay);
    assert_eq!(gave.len(), 1, "the wall gives way once");
    assert_eq!(gave[0].name, "panel_wall_a_aft_middle", "its panel");
    assert_eq!(
        gave[0].seconds, parts[0].seconds,
        "as she parts, never before"
    );
    within(
        timeline.span_of(gave[0].piece).y,
        6.0,
        1e-6,
        "in her aft piece",
    );
}

#[test]
fn a_parting_elsewhere_leaves_the_wall_standing() {
    // Parted at the weak spot that names it, the wall's panel has given way in the piece that
    // has it; parted at another, it stands shut, and nothing gives way.
    let structure = Arc::new(walled_barge(
        &[spot("joint", 6.0, 1.0), spot("other", -12.0, 1.0)],
        1e9,
    ));
    let sea = Arc::new(data::sea());
    let breaking =
        HullBreak::of(&structure, &Arc::new(HitDamage::default()), &sea).expect("she can break");
    for spot in 0..2 {
        let stepper = Shared::new(SinkStepper::new(
            Arc::clone(&structure),
            Arc::new(HitDamage::default()),
            Arc::clone(&sea),
        ));
        let start = stepper.borrow_mut().start();
        let mut piece = BakePiece::new(stepper, Arc::clone(&sea), &start, 0, None);
        piece.hinge = spot;
        let parts = breaking.split(&mut piece, PieceStructure::span_of(&structure), 1);
        let holder = if spot == 0 { &parts[0] } else { &parts[1] };
        let panel = holder
            .stepper
            .borrow()
            .opening_names()
            .iter()
            .position(|name| name == "panel_wall_a_aft_middle");
        let panel = panel.unwrap_or_else(|| panic!("the piece has the wall, parted at {spot}"));
        let wrecked = if spot == 0 {
            sim::sinking::SinkFailures::GAVE_WAY
        } else {
            0.0
        };
        assert_eq!(
            holder.state.opened[panel], wrecked,
            "given way only where she parts at it"
        );
        let gave: usize = parts
            .iter()
            .map(|part| {
                part.events()
                    .iter()
                    .filter(|happened| happened.kind == EventKind::GaveWay)
                    .count()
            })
            .sum();
        assert_eq!(
            gave,
            if spot == 0 { 1 } else { 0 },
            "and the event with it, parted at {spot}"
        );
    }
}

#[test]
fn three_pieces_at_most() {
    // Four weak spots keeping almost nothing, and hinges quick enough to part before the barge's
    // pieces go under: she breaks — but into three pieces at most, none shorter than
    // shortest_piece of her length.
    let spots = [
        spot("a", -12.0, 1e-4),
        spot("b", -4.0, 1e-4),
        spot("c", 3.0, 1e-4),
        spot("d", 10.0, 1e-4),
    ];
    let mut sea = sea(true);
    sea.hinge_seconds = 2.0;
    let most_pieces = sea.most_pieces;
    let shortest_piece = sea.shortest_piece;
    let timeline = baked(barge(&spots, 1e9), sea, 1200.0).timeline();
    assert_eq!(
        timeline.leaves.len() as i32,
        most_pieces,
        "three pieces, no more"
    );
    assert_eq!(
        events_of(&timeline, EventKind::Parted).len() as i32,
        most_pieces - 1
    );
    for &piece in &timeline.leaves {
        let span = timeline.span_of(piece);
        let stretch = SimMath::min(span.y, LENGTH * 0.5) - SimMath::max(span.x, -LENGTH * 0.5);
        assert!(
            stretch >= shortest_piece * LENGTH,
            "none shorter than its share: {stretch}"
        );
    }

    assert!(labels(&timeline).contains(&Outcome::BrokeInThree));
}

#[test]
fn a_hinge_that_would_make_one_piece_too_many_holds() {
    // Three weak spots, the barge hinged at the middle one long enough ago and overloaded past
    // what it keeps: while one more piece is allowed it parts there; with her already in
    // most_pieces — two pieces hinging at once, the first parted — it holds, and no threshold of
    // its hinge is left for the bake to land on; nor does it part where a piece would come out
    // shorter than shortest_piece.
    let spots = [
        spot("a", -10.0, 1.0),
        spot("b", 0.0, 1.0),
        spot("c", 10.0, 1.0),
    ];
    let structure = Arc::new(barge(&spots, 1.0));
    let sea = Arc::new(sea(true));
    let stepper = Shared::new(SinkStepper::new(
        Arc::clone(&structure),
        Arc::new(HitDamage::default()),
        Arc::clone(&sea),
    ));
    let mut state = stepper.borrow_mut().start();
    let bow = structure.cell_named("bow");
    state.water[bow as usize] = 300.0;
    state.heads[bow as usize] = stepper.borrow().head(bow, 300.0);
    let mut piece = BakePiece::new(stepper, Arc::clone(&sea), &state, 0, None);
    piece.hinge = 1;
    piece.hinged_at = state.seconds - sea.hinge_seconds - 1.0;
    let breaking =
        HullBreak::of(&structure, &Arc::new(HitDamage::default()), &sea).expect("she can break");
    let span = PieceStructure::span_of(&structure).held();
    let hinge = (breaking.count() - 2) as usize;
    assert!(
        breaking.gaps(&piece, span, &state, 2)[hinge + 1] < 0.0,
        "overloaded past its hold"
    );
    assert_eq!(
        breaking.follow(&mut piece, span, 2),
        1,
        "one more piece allowed: it parts"
    );
    let full = breaking.gaps(&piece, span, &state, sea.most_pieces);
    assert_eq!(
        breaking.follow(&mut piece, span, sea.most_pieces),
        -1,
        "one too many: it holds"
    );
    assert_eq!(full[hinge], f64::INFINITY, "no time left to land on");
    assert_eq!(full[hinge + 1], f64::INFINITY, "nor a hold");
    let short_span = Vec2::new(-sea.shortest_piece * LENGTH * 0.5, span.y).held();
    breaking.gaps(&piece, short_span, &state, 2);
    assert_eq!(
        breaking.follow(&mut piece, short_span, 2),
        -1,
        "too short a piece aft of it: it holds"
    );
}

#[test]
fn her_pieces_run_aft_to_fore_however_she_broke() {
    // Parted midships first, then her aft piece at its own weak spot: her leaves in the order the
    // bake made them are the bow, then the two aft; aft to fore, the stern first — the piece the
    // whole ship's pose follows, and the one her labels are read off.
    let timeline = SinkTimeline::opened(&header(
        &[-1, 0, 0, 1, 1],
        &[-21.0, 2.0, 2.0, 30.0, -21.0, -8.0, -8.0, 2.0],
    ));
    let mut timeline = timeline.expect("a header the bytes read");
    assert_eq!(
        timeline.leaves,
        [2, 3, 4],
        "the bake's order: the bow first"
    );
    assert_eq!(timeline.pieces_at(f64::INFINITY), [3, 4, 2], "aft to fore");
    assert_eq!(
        timeline.leaves[timeline.leaf_of(0) as usize],
        3,
        "the whole ship's numbers her stern's"
    );
    let level = Attitude::level();
    let mut rotations = Attitude::pitched(&level, SimMath::deg_to_rad(-20.0));
    rotations.extend_from_slice(&level);
    rotations.extend_from_slice(&level);
    timeline.rotations = rotations;
    let leans = OutcomeClassifier::leans_at(&Arc::new(timeline), 0);
    within(leans[0], 0.0, 1e-9, "her stern's trim, not her bow's");
}

#[test]
fn a_header_refuses_pieces_not_in_pairs() {
    // Past the whole ship her pieces come two to a break, each pair after the piece it broke,
    // none broken twice: a header saying otherwise is no timeline.
    let two = [-20.0, 0.0, 0.0, 20.0];
    let four = [-20.0, 0.0, 0.0, 20.0, -20.0, -10.0, -10.0, 0.0];
    assert!(SinkTimeline::opened(&header(&[-1, 0, 0], &two)).is_some());
    assert!(SinkTimeline::opened(&header(&[-1, 0, 0, 1, 1], &four)).is_some());
    let half = [-20.0, 0.0];
    assert!(
        SinkTimeline::opened(&header(&[-1, 0], &half)).is_none(),
        "one alone"
    );
    let three = [-20.0, 0.0, -20.0, -10.0, -10.0, 0.0];
    assert!(
        SinkTimeline::opened(&header(&[-1, 0, 0, 1], &three)).is_none(),
        "an odd one out"
    );
    assert!(
        SinkTimeline::opened(&header(&[-1, 0, 1], &two)).is_none(),
        "no sibling"
    );
    assert!(
        SinkTimeline::opened(&header(&[-1, 0, 0, 0, 0], &four)).is_none(),
        "broken twice"
    );
}

/// The header (SinkTimeline.Sections) of a timeline whose pieces broke from some parents,
/// running as the spans say past the whole ship, a cell per leaf.
fn header(parents: &[i32], spans: &[f64]) -> Vec<u8> {
    let mut timeline = SinkTimeline::default();
    timeline.parents = parents.to_vec();
    timeline.spans = spans.to_vec();
    let mut born = Vec::new();
    let mut leaf_cells = Vec::new();
    for piece in 0..parents.len() as i32 {
        born.push(10.0 * f64::from(piece));
        if !parents.contains(&piece) {
            leaf_cells.push(1);
        }
    }

    timeline.born = born;
    timeline.cells = leaf_cells.len() as i32;
    timeline.leaf_cells = leaf_cells;
    timeline.sections().swap_remove(0)
}

#[test]
fn a_broken_timeline_round_trips_its_bytes() {
    // FORMAT 5 (D11): a pose per piece — her pieces, where each runs and what it broke from,
    // each leaf's sea, attitude and cells, each event's piece — read back from the bytes as the
    // bake made them.
    let spots = [spot("joint", 6.0, 1.0)];
    let broken = barge(&spots, 1e9 * peak(&barge(&spots, 1e9), 6.0) / 1.5);
    let made = baked(broken, sea(true), 600.0).timeline();
    let read = SinkTimeline::from_bytes(&made.to_bytes()).expect("the bytes read back");
    assert_eq!(read.spans, made.spans, "where each piece runs");
    assert_eq!(read.parents, made.parents, "what each broke from");
    assert_eq!(read.born, made.born, "and when");
    assert_eq!(read.leaves, made.leaves);
    assert_eq!(read.leaf_cells, made.leaf_cells);
    assert_eq!(read.seas, made.seas, "each leaf's sea");
    assert_eq!(read.rotations, made.rotations, "each leaf's attitude");
    assert_eq!(read.heads, made.heads);
    assert_eq!(read.events.len(), made.events.len());
    for (read, made) in read.events.iter().zip(&made.events) {
        assert_eq!(read.piece, made.piece, "each event's piece");
    }

    assert_eq!(read.digest(), made.digest(), "byte for byte");
}

#[test]
fn a_piece_left_afloat_is_no_sinking_a_match_plays() {
    // §5b.1's must-sink rule with breaking: her aft end sealed, her bow holed, she parts
    // amidships — the bow goes, the aft piece floats on its sealed cell: she has not gone, so a
    // match draws such a hit again (MustSink.played).
    let mut box_barge = BoxBarge::new(LENGTH, 10.0, 8.0, 4.0, 3.0);
    box_barge.section_length = 2.0;
    box_barge.cell(
        "aft",
        Vec3::new(-20.0, -4.0, -5.0),
        Vec3::new(-6.0, 4.0, 5.0),
        1.0,
    );
    box_barge.cell(
        "middle",
        Vec3::new(-6.0, -4.0, -5.0),
        Vec3::new(12.0, 4.0, 5.0),
        1.0,
    );
    box_barge.cell(
        "bow",
        Vec3::new(12.0, -4.0, -5.0),
        Vec3::new(20.0, 4.0, 5.0),
        1.0,
    );
    box_barge.hole("bow", Vec3::new(16.0, -3.0, 5.0), 1.0, false);
    let mut structure = box_barge.structure();
    structure.strength = strength_of(
        1e6,
        vec![WeakSpot {
            name: "joint".to_string(),
            x: 0.0,
            share: 1e-3,
            ..Default::default()
        }],
    );
    let mut bake = baked(structure, sea(true), 7200.0);
    let timeline = bake.timeline();
    assert_eq!(timeline.leaves.len(), 2, "she parts");
    let gone = events_of(&timeline, EventKind::Gone);
    assert_eq!(gone.len(), 1, "one piece goes");
    assert_eq!(gone[0].piece, timeline.leaves[1], "her bow");
    assert_eq!(timeline.end, TimelineEnd::Afloat, "her aft piece floats on");
    assert_eq!(
        timeline.gone_at, -1.0,
        "she is not gone while a piece of her floats"
    );
    assert!(
        !MustSink::played(timeline.end),
        "a match draws the hit again"
    );
}

/// The weak hull's match on her pinned breaks_in_two seed, as a MatchConfig of her
/// (MatchConfig.from_rules on steamer_weak) has its schedule.
fn weak_schedule(layout: &Arc<ShipLayout>) -> SinkSchedule {
    data::breaking_schedule(layout)
}

fn first_parted(schedule: &SinkSchedule) -> Event {
    events_of(
        &schedule.timeline().expect("a physical sinking"),
        EventKind::Parted,
    )
    .swap_remove(0)
}

#[test]
fn a_tick_s_pose_is_built_once_and_shared() {
    // A tick's pose is asked for again and again — by the sim, the display, the planners — and
    // handed out as built the first time: the same pose, its values a fresh schedule's for that
    // tick, before the hit, whole and sinking, and once she has broken. Asked for in a scene's
    // order — the tick before and the tick now, frame after frame — and once many ticks later,
    // the answer is the same.
    let layout = Arc::new(data::weak());
    let schedule = weak_schedule(&layout);
    let fresh = weak_schedule(&layout);
    let parted = first_parted(&schedule);
    let broken = schedule.physics_tick(parted.seconds) + Ticks::RATE;
    assert_eq!(
        schedule.pose_at(broken).standing.len(),
        2,
        "she has broken by then"
    );
    for tick in [
        0,
        schedule.hit_tick() + Ticks::RATE,
        broken - 1,
        broken,
        broken + 1,
    ] {
        let pose = schedule.pose_at(tick);
        schedule.pose_at(tick - 1);
        assert!(
            Arc::ptr_eq(&schedule.pose_at(tick), &pose),
            "tick {tick}: the same pose again"
        );
        assert_poses_equal(&pose, &fresh.pose_at(tick), &format!("tick {tick}"));
    }

    assert_poses_equal(
        &schedule.pose_at(0),
        &fresh.pose_at(0),
        "the first tick, asked again late",
    );
}

#[test]
fn a_piece_numbers_its_gone_railings_again_only_when_the_broken_change() {
    // Once she has broken, every tick honours each piece with the railings of hers the match has
    // broken (Pieces.honour), numbered among the piece's own (Pieces.gone). The numbering is kept
    // and made again only when those railings change: the same ones in a fresh list are the
    // list kept, one more a new list with it, none an empty one. Each time the piece's Surfaces
    // stand as the list says.
    let layout = Arc::new(data::weak());
    let schedule = Arc::new(weak_schedule(&layout));
    let parted = first_parted(&schedule);
    let tick = schedule.physics_tick(parted.seconds) + Ticks::RATE;
    let pose = schedule.pose_at(tick);
    assert_eq!(pose.standing.len(), 2, "she is in two pieces");
    let rules = data::rules();
    let sea = Arc::new(data::sea());
    let stock = Arc::new(ShapeStock::new());
    let grid = data::grid();
    let deck = ShapeStock::deck_of(&stock, &layout, &grid);
    let surfaces = Shared::new(Surfaces::new(
        Arc::clone(&layout),
        Some(Arc::clone(&grid)),
        Some(&deck),
    ));
    let faces = Shared::new(Faces::new(
        Arc::clone(&layout),
        surfaces,
        rules.brace_holds_to,
        sea.capsized_movement,
        Some(Arc::clone(&stock)),
        0,
    ));
    let mut pieces = Pieces::new(
        Arc::clone(&layout),
        Arc::clone(&schedule),
        faces,
        rules.brace_holds_to,
        sea.capsized_movement,
        sea,
        Some(stock),
    );
    let props = PropState::from_layout(&layout);
    for &piece in &pose.standing {
        let surfaces = pieces
            .faces(piece)
            .borrow_mut()
            .surfaces(Up::Deck as i32, None);
        let railings = pieces.layout(piece).railings.clone();
        pieces.honour(piece, &pose, &[], &props, false);
        let standing: Vec<usize> = (0..railings.len())
            .filter(|&railing| railed(&surfaces.borrow(), &railings[railing]))
            .collect();
        assert!(standing.len() > 1, "piece {piece} has railings standing");
        let first = standing[0];
        let second = standing[standing.len() - 1];
        let mut hers = vec![pieces.rail(piece, first as i32)];
        let gone = pieces.gone(piece, &hers);
        assert_eq!(gone, [first as i32], "piece {piece}: the one of its own");
        let again = vec![pieces.rail(piece, first as i32)];
        assert_eq!(
            pieces.gone(piece, &again),
            gone,
            "piece {piece}: the same, kept"
        );
        pieces.honour(piece, &pose, &again, &props, false);
        assert_eq!(
            pieces.gone(piece, &hers),
            gone,
            "piece {piece}: honoured, still kept"
        );
        assert!(
            !railed(&surfaces.borrow(), &railings[first]),
            "piece {piece}: it is gone"
        );
        assert!(
            railed(&surfaces.borrow(), &railings[second]),
            "piece {piece}: the other stands"
        );
        hers.push(pieces.rail(piece, second as i32));
        let more = pieces.gone(piece, &hers);
        assert_eq!(
            more,
            [first as i32, second as i32],
            "piece {piece}: one more"
        );
        pieces.honour(piece, &pose, &hers, &props, false);
        assert!(
            !railed(&surfaces.borrow(), &railings[second]),
            "piece {piece}: both gone"
        );
        assert!(pieces.gone(piece, &[]).is_empty(), "piece {piece}: none");
        pieces.honour(piece, &pose, &[], &props, false);
        assert!(
            railed(&surfaces.borrow(), &railings[first]),
            "piece {piece}: standing again"
        );
    }
}

/// Whether a ship's Surfaces hold a body crossing a railing at its middle.
fn railed(surfaces: &Surfaces, railing: &ShipRailing) -> bool {
    let middle = ((railing.from + railing.to).held() / 2.0).held();
    let across = ((railing.to - railing.from)
        .held()
        .orthogonal()
        .normalized()
        .held()
        * 0.5)
        .held();
    let from = Vec3::new(middle.x - across.x, 0.0, middle.y - across.y).held();
    let to = Vec3::new(middle.x + across.x, 0.0, middle.y + across.y).held();
    surfaces.railed(from, to, railing.platform, &data::rules())
}

/// That a pose holds another's values, and each piece's its piece's.
fn assert_poses_equal(pose: &Arc<ShipPose>, expected: &Arc<ShipPose>, label: &str) {
    assert_eq!(
        pose.transform, expected.transform,
        "{label}: where she stands"
    );
    assert_eq!(pose.sink, expected.sink, "{label}: how far she has sunk");
    assert_eq!(pose.trim_deg, expected.trim_deg, "{label}: her trim");
    assert_eq!(pose.heel_deg, expected.heel_deg, "{label}: her heel");
    assert_eq!(pose.levels, expected.levels, "{label}: her cells' water");
    assert_eq!(pose.pockets, expected.pockets, "{label}: their air");
    assert_eq!(pose.lit, expected.lit, "{label}: their light");
    assert_eq!(pose.doors_shut, expected.doors_shut, "{label}: her doors");
    assert_eq!(pose.opened, expected.opened, "{label}: what has failed");
    assert_eq!(
        pose.falls.len(),
        expected.falls.len(),
        "{label}: her funnels' falls"
    );
    assert_eq!(
        pose.felled.len(),
        expected.felled.len(),
        "{label}: those landed"
    );
    assert_eq!(
        pose.collapsed, expected.collapsed,
        "{label}: what has collapsed"
    );
    assert_eq!(
        pose.collapsing, expected.collapsing,
        "{label}: what is collapsing"
    );
    assert_eq!(
        pose.broken_railings, expected.broken_railings,
        "{label}: her railings"
    );
    assert_eq!(pose.lurch, expected.lurch, "{label}: her lurch");
    assert_eq!(
        pose.lurch_warning, expected.lurch_warning,
        "{label}: its warning"
    );
    assert_eq!(
        pose.standing, expected.standing,
        "{label}: the pieces she is in"
    );
    assert_eq!(
        pose.pieces.len(),
        expected.pieces.len(),
        "{label}: her pieces"
    );
    for piece in 0..pose.pieces.len().min(expected.pieces.len()) as i32 {
        let own = pose.of_piece(piece);
        let theirs = expected.of_piece(piece);
        assert_eq!(
            own.transform, theirs.transform,
            "{label}: piece {piece} stands"
        );
        assert_eq!(own.levels, theirs.levels, "{label}: piece {piece}'s water");
        assert_eq!(own.pockets, theirs.pockets, "{label}: piece {piece}'s air");
        assert_eq!(own.lit, theirs.lit, "{label}: piece {piece}'s light");
    }
}

#[test]
fn the_weak_hull_breaks_in_two_on_her_pinned_seed() {
    // §5b.4 layer 3: her match hit on breaks_in_two — after the must-sink rule — parts her once,
    // and every piece goes; with its holes × 0.9 and × 1.1 the same, so the seed sits far from
    // the threshold.
    breaks_in("breaks_in_two", 2, Outcome::BrokeInTwo);
}

#[test]
fn with_her_second_weak_spot_she_breaks_in_three() {
    // The same on breaks_in_three: her second weak spot parts too — three pieces, all gone.
    breaks_in("breaks_in_three", 3, Outcome::BrokeInThree);
}

/// The weak hull's match hit on a pinned seed, baked with its holes × 0.9, × 1, × 1.1: in so
/// many pieces every time, labelled so, every piece gone.
fn breaks_in(seed_name: &str, pieces: usize, label: Outcome) {
    let weak = data::fixture_layout(WEAK_HULL);
    let scenario = data::scenario("steamer_open_sea");
    let sea = Arc::new(data::sea());
    let choice = data::weak_choice(seed_name);
    for scale in [0.9, 1.0, 1.1] {
        let mut timeline = choice.timeline.clone().expect("its timeline");
        if scale != 1.0 {
            let damage = choice.damage.as_ref().expect("its damage");
            let scaled = HitDamage {
                jammed: damage.jammed.clone(),
                left_open: damage.left_open.clone(),
                weakened: damage.weakened.clone(),
                weakened_to: damage.weakened_to,
                sea_depth: damage.sea_depth,
                wave_height: damage.wave_height,
                openings: damage
                    .openings
                    .iter()
                    .map(|opening| {
                        let mut hole = opening.copy();
                        hole.area = opening.area * scale;
                        hole
                    })
                    .collect(),
                ..Default::default()
            };
            timeline = SinkBake::of(
                weak.structure.as_ref().expect("her structure"),
                &Arc::new(scaled),
                &sea,
                scenario.bake_cap,
            )
            .timeline();
        }

        let times = format!(", × {}", SimText::round_trip(scale));
        assert_eq!(timeline.leaves.len(), pieces, "{pieces} pieces{times}");
        assert_eq!(timeline.end, TimelineEnd::Gone, "every piece gone{times}");
        assert!(labels(&timeline).contains(&label), "labelled so{times}");
    }
}

#[test]
fn bots_find_no_way_across_the_gap() {
    // D10: once she has broken, the way a bot finds on a piece of her is that piece's walk graph
    // alone (BotFloors.Footing): every doorway and stair it leads through stands on the piece's
    // own stretch, none across the gap to another.
    let config = Arc::new(data::breaking(2, None));
    let schedule = config.schedule();
    let parted = first_parted(&schedule);
    let pose = schedule.pose_at(schedule.physics_tick(parted.seconds) + Ticks::RATE);
    let floors = BotInputSource::floors_of(&config);
    assert_eq!(pose.standing.len(), 2, "she is in two pieces");
    for &piece in &pose.standing {
        let span = schedule.span_of(piece);
        let graph = floors
            .borrow_mut()
            .graph(BotFloors::footing(piece, Up::Deck as i32), None);
        let graph = graph.borrow();
        assert!(graph.zone_count() > 0, "piece {piece} has floors to walk");
        for portal in graph.portals() {
            for at in [portal.entry, portal.exit] {
                assert!(
                    at.x >= span.x - 1e-3 && at.x <= span.y + 1e-3,
                    "piece {piece}'s way at x {} stays on it",
                    at.x
                );
            }
        }
    }
}

/// The weak hull's match on her pinned breaks_in_two seed, as config.schedule() bakes it —
/// made anew each time here, its sinking baked with it.
fn weak_match() -> Arc<MatchConfig> {
    let mut weak = MatchConfig::from_rules(
        &Arc::new(data::match_rules("default")),
        data::pinned_seed("breaks_in_two"),
        2,
        "steamer_weak",
        Some(&data::fleet()),
    );
    weak.countdown_ticks = 0;
    Arc::new(weak)
}

#[test]
fn body_belongs_to_the_piece_under_it() {
    // The weak hull's match, jumped to just before she parts: once she has, every body is on
    // the piece under it, its points in that piece's space; one in the air past its piece's torn
    // end, over the other's stretch, is carried there through the world.
    let config = weak_match();
    let timeline = config.schedule().timeline().expect("a physical sinking");
    let parted = events_of(&timeline, EventKind::Parted).swap_remove(0);
    let tick = config.schedule().physics_tick(parted.seconds);
    let mut sim =
        MatchSim::from_snapshot(&MatchJump::snapshot(&config, tick - Ticks::RATE), &config);
    let idle: Vec<Option<InputFrame>> = (0..config.seats)
        .map(|seat| Some(InputFrame::new(seat, 0, Vec2i::ZERO, 0, 0)))
        .collect();

    // Through the first tick she stands in two pieces.
    while sim.pose().standing.len() < 2 {
        sim.step(&idle);
    }

    sim.step(&idle);
    let pose = sim.pose();
    assert_eq!(pose.standing.len(), 2, "she is in two pieces");
    for seated in &sim.state.seats {
        assert!(
            pose.standing.contains(&seated.piece),
            "seat {} on a piece she is in",
            seated.seat
        );
        if seated.body == PlayerBody::Grounded {
            let over = sim.pieces.borrow().piece_at(&pose.standing, seated.pos.x);
            assert_eq!(
                seated.piece, over,
                "seat {} on the piece under it",
                seated.seat
            );
        }
    }

    // Seat 0 in the air just past the aft piece's torn end, over the fore piece's stretch.
    let aft = pose.standing[0];
    let fore = pose.standing[1];
    let world = {
        let player = &mut sim.state.seats[0];
        player.piece = aft;
        player.body = PlayerBody::Airborne;
        player.surface = Surfaces::NONE;
        player.pos = Vec3::new(timeline.span_of(aft).y + 1.5, 3.0, 0.0).held();
        player.vel = Vec3::ZERO;
        player.fall_from = player.pos.y;
        (pose.of_piece(aft).transform * player.pos).held()
    };
    sim.step(&idle);
    let player = &sim.state.seats[0];
    assert_eq!(player.piece, fore, "carried onto the fore piece");
    let now = (sim.pose().of_piece(fore).transform * player.pos).held();
    assert!(
        now.distance_to(world) < 0.2,
        "where it was in the world, a tick's fall on: {}",
        now.distance_to(world)
    );
}

#[test]
fn continuation_is_exact_across_a_break() {
    // D5: the weak hull's match from a second before she parts to two after, two seats walking
    // fore and aft and shoving — resumed from a snapshot before, at and after the break, every
    // resumed match continues to the same snapshot.
    let config = weak_match();
    let parted = first_parted(&config.schedule());
    let tick = config.schedule().physics_tick(parted.seconds);
    let mut sim =
        MatchSim::from_snapshot(&MatchJump::snapshot(&config, tick - Ticks::RATE), &config);
    let scene = |at: i32| -> Vec<Option<InputFrame>> {
        let shove = if at % 40 == 20 { InputFrame::SHOVE } else { 0 };
        vec![
            Some(sims::frame(0, Vec2::new(1.0, 0.0), 0, 0.0)),
            Some(sims::frame(1, Vec2::new(-1.0, 0.0), shove, 180.0)),
        ]
    };
    let mut played = vec![sim.snapshot()];
    for at in 0..3 * Ticks::RATE {
        sim.step(&scene(at));
        played.push(sim.snapshot());
    }

    assert_eq!(sim.pose().standing.len(), 2, "she has parted by its end");
    for start in [
        0,
        Ticks::RATE - 1,
        Ticks::RATE,
        Ticks::RATE + 1,
        2 * Ticks::RATE,
    ] {
        let mut resumed = MatchSim::from_snapshot(&played[start as usize], &config);
        let mut diverged = -1;
        for at in start..played.len() as i32 - 1 {
            resumed.step(&scene(at));
            if diverged == -1 && !snapshots::same(&resumed.snapshot(), &played[at as usize + 1]) {
                diverged = at;
            }
        }

        assert_eq!(
            diverged, -1,
            "resumed {start} ticks in, every tick the same, events and all"
        );
    }
}
