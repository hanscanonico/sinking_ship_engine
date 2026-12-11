//! C#'s `Sims` and the parts of `TestData` it reads (SimFixtures in the Godot tests): small
//! matches made, placed and stepped by hand, for the tests of MatchSim and what it steps.
//! Every match is seeded 1 unless said.

use super::{deck, matches};
use indexmap::IndexMap;
use sim::bonus_rules::BonusRules;
use sim::bonus_state::BonusState;
use sim::brawl_rules::BrawlRules;
use sim::input_frame::InputFrame;
use sim::input_source::{IdleSource, InputSource};
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::player_state::{PlayerBody, PlayerState};
use sim::prop_kinds::PropKinds;
use sim::prop_state::PropBody;
use sim::rect2::Rect2;
use sim::ship_bonus_spot::ShipBonusSpot;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_prop::ShipProp;
use sim::ship_room::ShipRoom;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sink_keyframe::SinkKeyframe;
use sim::sink_scenario::SinkScenario;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// A frame's look that keeps the seat's last one (C#'s `Sims.KeepLook`).
pub const KEEP_LOOK: i32 = -1;

/// SimFixtures.HOLD_AFT, HOLD_LENGTH and HOLD_FLOOR: where BelowDecks' holds start aft, how
/// long each is, and how far under the main deck their floors stand.
pub const HOLD_AFT: f64 = -12.0;
pub const HOLD_LENGTH: f64 = 5.0;
pub const HOLD_FLOOR: f64 = -2.0;

/// SimFixtures.scenario: a scenario from rows of at, sink, trim_deg, heel_deg.
pub fn scenario_of(rows: &[[f64; 4]], starts_at: f64) -> SinkScenario {
    SinkScenario {
        starts_at,
        keyframes: rows
            .iter()
            .map(|row| SinkKeyframe {
                at: row[0],
                sink: row[1],
                trim_deg: row[2],
                heel_deg: row[3],
                ..SinkKeyframe::default()
            })
            .collect(),
        ..SinkScenario::default()
    }
}

/// SimFixtures.calm: a ship that never moves — held so for HELD seconds, so a match on her plays
/// on with one seat left (every match is played for survival, ADR 0056).
pub fn calm() -> SinkScenario {
    scenario_of(&[[0.0, 0.0, 0.0, 0.0], [HELD, 0.0, 0.0, 0.0]], 0.0)
}

/// How long the fixtures that hold her still hold her: a sinking over sooner would end a match
/// of one seat then.
pub const HELD: f64 = 3600.0;

/// SimFixtures.config: a match on the flat deck, or on a layout when one is given, on a calm
/// sea unless a sinking is (C#'s `TestData.Config`).
pub fn config(
    seats: i32,
    sinking: Option<SinkScenario>,
    seed: i64,
    layout: Option<ShipLayout>,
) -> MatchConfig {
    MatchConfig::new(
        &matches::root(),
        seed,
        seats,
        Arc::new(matches::rules()),
        Arc::new(layout.unwrap_or_else(|| deck::layout("flat_deck"))),
        Arc::new(super::sinking::held(sinking.unwrap_or_else(calm))),
        0,
    )
}

/// SimFixtures.below_decks: the flat deck with some holds under it (#307) — rooms below her
/// main deck, HOLD_FLOOR down, side by side aft to fore from the deck's after end, HOLD_LENGTH
/// long and a gap apart, each its own floor and one bonus spot in its middle.
pub fn below_decks(holds: i32) -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    // C# keeps the deck's platforms and adds the holds', but replaces its rooms and spots.
    layout.rooms.clear();
    layout.bonus_spots.clear();
    for index in 0..holds {
        let area = Rect2::new(
            Vec2::new(HOLD_AFT + (index as f64 * (HOLD_LENGTH + 1.0)), -3.0),
            Vec2::new(HOLD_LENGTH, 6.0),
        );
        layout.platforms.push(ShipPlatform {
            name: "hold".into(),
            area,
            height: HOLD_FLOOR,
            ..ShipPlatform::default()
        });
        layout.rooms.push(ShipRoom {
            name: "hold".into(),
            area,
            floor_height: HOLD_FLOOR,
            ..ShipRoom::default()
        });
        layout.bonus_spots.push(ShipBonusSpot {
            point: hold_spot(index),
            room: index,
        });
    }

    layout
}

/// SimFixtures.hold_spot: where BelowDecks' hold has its bonus spot, the middle of its floor.
pub fn hold_spot(index: i32) -> Vec3 {
    Vec3::new(
        HOLD_AFT + (index as f64 * (HOLD_LENGTH + 1.0)) + (HOLD_LENGTH * 0.5),
        HOLD_FLOOR,
        0.0,
    )
}

/// A match of so many seats, seeded 1.
pub fn sim(seats: i32, sinking: Option<SinkScenario>, layout: Option<ShipLayout>) -> MatchSim {
    MatchSim::create(&Arc::new(config(seats, sinking, 1, layout)))
}

/// A match on a sinking as it is given, not held (sinking::held): over at its last keyframe — a
/// scene after her plunge, where a lone seat left has outlasted her at once.
pub fn config_over(
    seats: i32,
    sinking: SinkScenario,
    seed: i64,
    layout: Option<ShipLayout>,
) -> MatchConfig {
    let mut made = config(seats, None, seed, layout);
    made.scenario = Arc::new(sinking);
    made
}

/// config_over's match, seeded 1.
pub fn sim_over(seats: i32, sinking: SinkScenario, layout: Option<ShipLayout>) -> MatchSim {
    MatchSim::create(&Arc::new(config_over(seats, sinking, 1, layout)))
}

/// A sea that stays calm until so many seconds in.
pub fn calm_until(seconds: f64) -> SinkScenario {
    scenario_of(&[[0.0, 0.0, 0.0, 0.0], [seconds, 0.0, 0.0, 0.0]], 0.0)
}

/// A sea that floods BelowDecks' holds at so many seconds, a metre over their floors a second on.
pub fn flooding(floods: f64) -> SinkScenario {
    let floors = deck::layout("flat_deck").freeboard + HOLD_FLOOR;
    scenario_of(
        &[
            [0.0, 0.0, 0.0, 0.0],
            [floods, floors, 0.0, 0.0],
            [floods + 1.0, floors + 1.0, 0.0, 0.0],
            [600.0, floors + 1.0, 0.0, 0.0],
        ],
        0.0,
    )
}

/// A ship held at a trim and a heel, for HELD seconds.
pub fn tilted(trim_deg: f64, heel_deg: f64) -> SinkScenario {
    scenario_of(
        &[
            [0.0, -10.0, trim_deg, heel_deg],
            [HELD, -10.0, trim_deg, heel_deg],
        ],
        0.0,
    )
}

/// The middle of the flat deck's gap in its railing along an edge.
pub fn rail_gap(edge_z: f64) -> Vec2 {
    let mut ends = Vec::new();
    for railing in &deck::layout("flat_deck").railings {
        if SimMath::is_equal_approx(railing.from.y, edge_z) {
            ends.push(railing.from.x);
            ends.push(railing.to.x);
        }
    }

    ends.sort_by(f64::total_cmp);
    Vec2::new((ends[1] + ends[2]) * 0.5, edge_z)
}

/// Beside a hold's bonus spot, aft of it.
pub fn by_hold_spot(index: i32) -> Vec3 {
    hold_spot(index) - Vec3::new(0.9, 0.0, 0.0)
}

pub fn table(at: Vec3) -> ShipProp {
    furniture("dining_table", at, 45.0, 22.0, 7.0)
}

pub fn chair(at: Vec3, facing_deg: f64) -> ShipProp {
    let mut made = furniture("dining_chair", at, 6.0, 20.0, 6.5);
    made.facing_deg = facing_deg;
    made
}

fn furniture(kind_name: &str, at: Vec3, mass: f64, grip_deg: f64, friction: f64) -> ShipProp {
    let kinds = Arc::new(PropKinds::new(&matches::root()));
    let kind = kinds.named(kind_name).expect("a kind of prop");
    ShipProp {
        kinds: Some(Arc::clone(&kinds)),
        kind: kind_name.into(),
        pos: at,
        radius: kind.radius,
        height: kind.height,
        mass,
        grip_angle_deg: grip_deg,
        friction,
        ..ShipProp::default()
    }
}

/// A match with bonus rules, on BelowDecks' one hold unless a layout is given, calm for ten
/// minutes unless a sinking is.
pub fn bonus_sim(
    rules: Option<BonusRules>,
    seats: i32,
    layout: Option<ShipLayout>,
    sinking: Option<SinkScenario>,
) -> MatchSim {
    let mut made = config(
        seats,
        Some(sinking.unwrap_or_else(|| calm_until(600.0))),
        1,
        Some(layout.unwrap_or_else(|| below_decks(1))),
    );
    made.bonus_rules = rules.map(Arc::new);
    MatchSim::create(&Arc::new(made))
}

/// A match of one kind of bonus, seat 0 holding one when taken.
pub fn kind_sim(
    kind: Arc<sim::bonus_kind::BonusKind>,
    taken: bool,
    seats: i32,
    layout: ShipLayout,
    sinking: Option<SinkScenario>,
) -> MatchSim {
    let rules = matches::bonus_rules_of(600.0, 45.0, 0.0, Some(vec![kind]));
    let mut made = bonus_sim(Some(rules), seats, Some(layout), sinking);
    if taken {
        made.state.seats[0].bonuses = vec![0];
    }

    made
}

/// A bonus of a kind lying at a spot, brought by no plan.
pub fn bring_aboard(match_sim: &mut MatchSim, spot: i32, kind: i32) {
    let mut bonus = BonusState::new(-1, kind, spot);
    bonus.id = match_sim.state.next_bonus_id();
    bonus.pos = match_sim.config.ship.bonus_spots[spot as usize].point;
    match_sim.state.bonuses.push(bonus);
}

/// Stands a seat at a point on whatever surface is under it, at rest, facing so.
pub fn place(match_sim: &mut MatchSim, seat: i32, pos: Vec3, facing_deg: f64) {
    let step = match_sim.config.rules.step_height;
    let surface = {
        let held = pos.held();
        match_sim
            .surfaces
            .borrow()
            .under(held, step, Surfaces::NONE)
    };
    let player = &mut match_sim.state.seats[seat as usize];
    player.pos = pos.held();
    player.vel = Vec3::ZERO;
    player.last_look = InputFrame::quantize_yaw(SimMath::deg_to_rad(facing_deg));
    player.facing = InputFrame::yaw_angle(player.last_look);
    player.body = PlayerBody::Grounded;
    player.surface = surface;
}

/// Puts a prop in a seat's hands.
pub fn hand(match_sim: &mut MatchSim, seat: i32, prop: i32) {
    let pos = match_sim.state.seats[seat as usize].pos;
    let held = &mut match_sim.state.props[prop as usize];
    held.body = PropBody::Held;
    held.holder = seat;
    held.pos = pos;
    held.vel = Vec3::ZERO;
    held.surface = Surfaces::NONE;
}

/// Where a seat is sent along the deck: its velocity, or the one held while it is frozen.
pub fn sent(player: &PlayerState) -> Vec2 {
    let moving = if player.is_frozen() {
        player.held_vel
    } else {
        player.vel
    };
    Vec2::new(moving.x, moving.z)
}

/// Puts a seat in the sea at a point, swimming at its depth.
pub fn swim(match_sim: &mut MatchSim, seat: i32, pos: Vec3, facing_deg: f64) {
    place(match_sim, seat, pos, facing_deg);
    let sea = match_sim.pose().water_height(pos);
    let depth = match_sim.config.rules.swim_depth;
    let player = &mut match_sim.state.seats[seat as usize];
    player.pos = player.pos.with_y(sea - depth).held();
    player.body = PlayerBody::Swimming;
    player.surface = Surfaces::NONE;
}

/// Throws a seat from a point at a velocity.
pub fn fly(match_sim: &mut MatchSim, seat: i32, pos: Vec3, vel: Vec3) {
    place(match_sim, seat, pos, 0.0);
    let player = &mut match_sim.state.seats[seat as usize];
    player.vel = vel.held();
    player.body = PlayerBody::Airborne;
    player.surface = Surfaces::NONE;
    player.fall_from = pos.y;
}

/// The flat deck at a freeboard.
pub fn low_deck(freeboard: f64) -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    layout.freeboard = freeboard;
    layout
}

/// Ticks enough for the cold to take a seat in the sea.
pub fn to_the_cold() -> i32 {
    let rules: BrawlRules = matches::rules();
    Ticks::from_seconds(rules.cold_meter + 6.0)
}

/// A seat's frame: a move, buttons, and a look in degrees, or the seat's last look for NaN.
pub fn frame(seat: i32, move_: Vec2, buttons: i32, look_deg: f64) -> InputFrame {
    let look = if look_deg.is_nan() {
        KEEP_LOOK
    } else {
        InputFrame::quantize_yaw(SimMath::deg_to_rad(look_deg))
    };
    InputFrame::new(seat, 0, InputFrame::quantize(move_), buttons, look)
}

/// Frames by their seat.
pub fn frames(frames: &[InputFrame]) -> IndexMap<i32, InputFrame> {
    let mut by_seat = IndexMap::new();
    for frame in frames {
        by_seat.insert(frame.seat, *frame);
    }

    by_seat
}

/// Steps a match so many ticks, the seats given frames sending them every tick, the rest
/// none; a frame keeping its look sends the seat's last.
pub fn step(
    match_sim: &mut MatchSim,
    frames: Option<&IndexMap<i32, InputFrame>>,
    ticks: i32,
) -> Vec<SimEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        let mut row: Vec<Option<InputFrame>> = vec![None; match_sim.config.seats as usize];
        if let Some(frames) = frames {
            for (&seat, frame) in frames {
                let mut sent = *frame;
                if sent.look_yaw == KEEP_LOOK {
                    let look = match_sim.state.seats[seat as usize].last_look;
                    sent = InputFrame::new(seat, 0, sent.move_, sent.buttons, look);
                }

                row[seat as usize] = Some(sent);
            }
        }

        events.extend(match_sim.step(&row));
    }

    events
}

/// Steps a match so many ticks with one seat's frame.
pub fn step_frame(match_sim: &mut MatchSim, frame: InputFrame, ticks: i32) -> Vec<SimEvent> {
    step(match_sim, Some(&frames(&[frame])), ticks)
}

/// Steps a match so many ticks, no seat sending a frame.
pub fn step_ticks(match_sim: &mut MatchSim, ticks: i32) -> Vec<SimEvent> {
    step(match_sim, None, ticks)
}

/// The events of a kind, in their order.
pub fn of(events: &[SimEvent], kind: EventKind) -> Vec<SimEvent> {
    events.iter().filter(|e| e.kind == kind).cloned().collect()
}

/// A source per seat that sends nothing.
pub fn still(seats: i32) -> Vec<Box<dyn InputSource>> {
    (0..seats)
        .map(|_| Box::new(IdleSource) as Box<dyn InputSource>)
        .collect()
}

/// NUnit's `Is.EqualTo(expected).Within(tolerance)`.
#[track_caller]
pub fn within(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: {actual}, not {expected} within {tolerance}"
    );
}
