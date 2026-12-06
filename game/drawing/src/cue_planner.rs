//! Turns one step of the match into the sounds it makes (Unity's `CuePlanner`, the Godot game's
//! CuePlanner, D12): the snapshot before it, the snapshot after it, the events it raised, and
//! her pose at both ticks as SinkSchedule answers them (D7); and a snapshot into the hums its
//! bonuses aboard keep up (`hums`). Nothing else — no live seat, no sim (D5). Its own memory —
//! how far through a stride each seat is, how far each crate has slid since it last scraped,
//! how far the hull has strained since it last complained and which of her water it has heard
//! — is presentation state; nothing it does reaches the sim.
//!
//! Once her hull has parted, every cue is on the piece of her it happens on (`fx_pieces`,
//! `SoundCue::piece`) — a seat's on its seat's piece, the rest on the piece their point lies
//! along —, her cells' floods and pours are read as the piece each lies on stands (the Godot
//! game's PieceViews), her decks heard as the sea crosses them as each piece has it
//! (FloodedDecks), and she strains as the piece of her moving most moves — a stern rising is
//! heard. Her hull is heard breaking, which the Godot game leaves silent: a creak from under
//! the weak spot as she bends past her strength, a groan as the hinge starts there, the tearing
//! and a groan as she parts, a groan from her keel as she grounds and from her low end as the
//! plunge begins.
//!
//! **Client glue.** At load, `CuePlanner::new(config, surfaces.platform_count(), schedule,
//! local_seat)` (the local seat, or -1 for none: it hears the win sting) and set
//! `listener_seat` to the seat whose ears the view is in (its own sounds are in the head), each
//! time the view changes seat. Each step, `plan(previous, current, events)` with the snapshots
//! either side of it and its events, and hand each `SoundCue` to `shoal_audio` (through
//! `game/sound`: its `CueKind` by `SoundCue::sound`), a positional one at its `position` set
//! in the world by the pose of its `piece`. While bonuses lie aboard, keep a hum looping at
//! each of `hums(snapshot)`. The schedule answers one thread at a time: plan on the thread
//! that draws.

use crate::figure_move::FigureMove;
use crate::figure_moves;
use crate::fx_pieces;
use crate::sea_planner::{records, sign};
use crate::seat_figure::{RUN_SECONDS, RUN_STRIDE, WALK_SECONDS, WALK_STRIDE};
use crate::sinking_fx::whole;
use crate::sound_cue::{CueKind, Ground, SoundCue};
use sim::brawl_rules::BrawlRules;
use sim::match_config::MatchConfig;
use sim::match_state::MatchPhase;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::prop_state::PropBody;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::FloodCell;
use sim::sinking::piece_structure::PieceStructure;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::ship_structure::ShipStructure;
use sim::sinking::sink_timeline::EventKind as TimelineKind;
use sim::snapshot_field::{field, Snapshot};
use sim::still_points::StillPoints;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

/// The quietest footfall, at a stroll; a full run is 1.
pub const STEP_SOFT: f64 = 0.45;
/// Metres a swimmer covers between strokes: about two a second at swim speed.
pub const SWIM_STROKE: f64 = 1.1;
/// A collapse's telegraph is the same wood giving way as the collapse, quieter.
pub const COLLAPSING_GAIN: f64 = 0.6;
/// Feet this close above the water they are in splash as they step, in metres.
pub const WET_ABOVE: f64 = 0.3;
/// A step as deep as wade depth lands this much louder, and this much further apart, than one
/// in a film of water.
pub const WADE_LOUD: f64 = 1.4;
pub const WADE_STRIDE: f64 = 1.3;
/// A landing that costs no stagger still thuds this loud; one that costs LANDING_LOUD_TICKS
/// or more lands at full.
pub const LANDING_SOFT: f64 = 0.35;
pub const LANDING_LOUD_TICKS: i32 = 12;
/// Climbing out of the water: the wet landing's splash of the water running off.
pub const CLIMB_OUT_SPLASH: f64 = 0.3;
/// A jump's effort is the shove's grunt, this much quieter.
pub const JUMP_EFFORT: f64 = 0.5;
/// The hull's strain: its change of trim and heel in degrees, plus SINK_STRAIN per metre she
/// settles; a creak every CREAK_STRAIN, a groan every GROAN_STRAIN.
pub const SINK_STRAIN: f64 = 4.0;
pub const CREAK_STRAIN: f64 = 1.0;
pub const GROAN_STRAIN: f64 = 5.0;
/// Strain a live ship builds every tick even while she holds still, so the hull is never
/// silent for long.
pub const SETTLE_STRAIN: f64 = 0.004;
/// How far round the listener a creak sounds from, and how far under her lowest deck she
/// groans from.
pub const CREAK_SPREAD: f64 = 6.0;
pub const KEEL_BELOW: f64 = 0.8;
/// Metres a crate slides between two scrapes, and the speed it scrapes loudest at.
pub const SCRAPE_STRIDE: f64 = 0.4;
pub const SCRAPE_LOUD: f64 = 3.0;
/// The quietest scrape and thud; a full one is 1.
pub const CARGO_SOFT: f64 = 0.4;
/// Speed a crate loses in a tick heard as a thud, and the loss heard loudest.
pub const THUD_DROP: f64 = 2.0;
pub const THUD_LOUD: f64 = 4.0;
/// A crate the water lifts off the deck splashes this soft; one a tick at most.
pub const AFLOAT_GAIN: f64 = 0.45;
/// Water this far over the lowest corner of a cell's floor is heard breaking in; the least
/// difference across an opening heard pouring.
pub const SHOWS: f64 = 0.02;
pub const POURS: f64 = 0.03;
/// Seconds a cell heard flooding must stand dry, and an opening heard pouring stand still,
/// before it is heard again.
pub const CELL_REARM: f64 = 10.0;
pub const POUR_REARM: f64 = 5.0;
/// The most of the water's cues heard in one tick, the nearest the listener's ears.
pub const WATER_CUES: usize = 6;

/// A slot's off-since while its water is on.
const ON: i32 = -1;

/// What a pose's water says of each cell — over its floor — and each opening — carrying water.
#[derive(Clone, Default)]
struct Reading {
    pose: Option<Arc<ShipPose>>,
    over: Vec<bool>,
    pouring: Vec<bool>,
}

pub struct CuePlanner {
    platform_count: i32,
    schedule: Arc<SinkSchedule>,
    layout: Arc<ShipLayout>,
    rules: Arc<BrawlRules>,
    charge_full: i32,
    local_seat: i32,
    walk_speed: f64,
    run_speed: f64,
    hull_low: Vec2,
    hull_high: Vec2,
    keel: f64,
    stride: Vec<f64>,
    scrape: Vec<f64>,
    cells: Vec<FloodCell>,
    openings: Vec<ShipOpening>,
    sides: Vec<i32>,
    shut: Vec<bool>,
    /// Per platform, its middle at its height, and its slot: its cell's, so the two flood as
    /// one, or its own past every cell's and opening's.
    decks: Option<StillPoints>,
    piece_decks: HashMap<i32, StillPoints>,
    deck_slots: Vec<usize>,
    /// Per piece of her asked of, per cell of hers, its place among the piece's own cells, -1
    /// where the piece has none of it.
    places: HashMap<i32, Vec<i32>>,
    /// Where her hull breaks, bends and parts: per event of the timeline's kinds, the tick it is
    /// announced at, its kind and the piece of her it happens to.
    breaks: Vec<(i32, TimelineKind, i32)>,
    heard: Vec<bool>,
    off_since: Vec<i32>,
    cell_rearm: i32,
    pour_rearm: i32,
    readings: [Reading; 2],
    deck_poses: [Option<Arc<ShipPose>>; 2],
    deck_flooded: [Vec<bool>; 2],
    next_decks: usize,
    next_reading: usize,
    creak_strain: f64,
    groan_strain: f64,
    /// Her pose at the step's tick, which every cue not a seat's is placed on the pieces of.
    now: Option<Arc<ShipPose>>,
    /// The seat whose ears the view is in: its own sounds are in the head; -1 for none.
    pub listener_seat: i32,
}

impl CuePlanner {
    /// A planner for a match: `platform_count` is her `Surfaces::platform_count` (every surface
    /// numbered after them rings as metal); `local_seat` the seat that wins the win sting.
    pub fn new(
        config: &MatchConfig,
        platform_count: i32,
        schedule: Arc<SinkSchedule>,
        local_seat: i32,
    ) -> CuePlanner {
        let layout = Arc::clone(&config.ship);
        let rules = Arc::clone(&config.rules);
        let mut low_x = f64::MAX;
        let mut low_z = f64::MAX;
        let mut high_x = f64::MIN;
        let mut high_z = f64::MIN;
        let mut keel = f64::MAX;
        for platform in &layout.platforms {
            low_x = low_x.min(platform.area.position.x);
            low_z = low_z.min(platform.area.position.y);
            high_x = high_x.max(platform.area.end().x);
            high_z = high_z.max(platform.area.end().y);
            keel = keel.min(platform.height - KEEL_BELOW);
        }

        let mut planner = CuePlanner {
            platform_count,
            charge_full: Ticks::from_seconds(rules.charge_full),
            walk_speed: (WALK_STRIDE / WALK_SECONDS) as f64,
            run_speed: (RUN_STRIDE / RUN_SECONDS) as f64,
            hull_low: Vec2::new(low_x, low_z),
            hull_high: Vec2::new(high_x, high_z),
            keel,
            stride: vec![0.5; config.seats.max(0) as usize],
            scrape: vec![0.0; layout.props.len()],
            cells: Vec::new(),
            openings: Vec::new(),
            sides: Vec::new(),
            shut: Vec::new(),
            decks: None,
            piece_decks: HashMap::new(),
            deck_slots: Vec::new(),
            places: HashMap::new(),
            breaks: Vec::new(),
            heard: Vec::new(),
            off_since: Vec::new(),
            cell_rearm: Ticks::from_seconds(CELL_REARM),
            pour_rearm: Ticks::from_seconds(POUR_REARM),
            readings: [Reading::default(), Reading::default()],
            deck_poses: [None, None],
            deck_flooded: [Vec::new(), Vec::new()],
            next_decks: 0,
            next_reading: 0,
            creak_strain: 0.0,
            groan_strain: 0.0,
            now: None,
            listener_seat: -1,
            local_seat,
            layout: Arc::clone(&layout),
            rules,
            schedule: Arc::clone(&schedule),
        };
        if let Some(structure) = layout.structure.as_ref() {
            planner.watch(structure);
        }

        // A deck in one of her cells floods with it; one in none — an open deck — is heard as
        // the sea crosses its middle, on a slot of its own.
        let mut slots = planner.cells.len() + planner.openings.len();
        let map = layout
            .structure
            .as_ref()
            .map(|s| CellMap::new(Arc::clone(s)));
        let mut middles = Vec::with_capacity(layout.platforms.len());
        for deck in &layout.platforms {
            let middle = deck.area.get_center();
            middles.push(Vec3::new(middle.x, deck.height, middle.y));
            let cell = map.as_ref().map_or(CellMap::NONE, |map| {
                map.cell_at(Vec3::new(middle.x, deck.height + CellMap::DRY, middle.y))
            });
            if cell != CellMap::NONE && (cell as usize) < planner.cells.len() {
                planner.deck_slots.push(cell as usize);
            } else {
                planner.deck_slots.push(slots);
                slots += 1;
            }
        }

        planner.decks = (!middles.is_empty()).then(|| StillPoints::new(&middles));
        if let Some(timeline) = schedule.timeline() {
            for told in &timeline.events {
                if matches!(
                    told.kind,
                    TimelineKind::HullStressed | TimelineKind::Hinging | TimelineKind::Parted
                ) {
                    planner.breaks.push((
                        schedule.physics_tick(told.seconds),
                        told.kind,
                        told.piece,
                    ));
                }
            }
        }

        planner.heard = vec![false; slots];
        planner.off_since = vec![ON; slots];
        planner
    }

    /// The cues of a step from one snapshot to the next, with the events that step raised.
    pub fn plan(
        &mut self,
        previous: &Snapshot,
        current: &Snapshot,
        events: &[SimEvent],
    ) -> Vec<SoundCue> {
        let mut cues = Vec::new();
        let tick = field(current, "tick").as_i32();
        let pose_then = self.schedule.pose_at(field(previous, "tick").as_i32());
        let pose_now = self.schedule.pose_at(tick);
        self.now = Some(Arc::clone(&pose_now));
        let then = records(previous, "seats");
        let now = records(current, "seats");
        for seat in 0..now.len() {
            self.footstep(&now[seat], &pose_now, tick, &mut cues);
            if seat < then.len() {
                self.shove(&then[seat], &now[seat], tick, &mut cues);
                self.take_off(&then[seat], &now[seat], tick, &mut cues);
            }
        }

        self.cargo(
            records(previous, "props"),
            records(current, "props"),
            tick,
            &mut cues,
        );
        for sim_event in events {
            self.of_event(sim_event, now, &pose_now, &mut cues);
        }

        if MatchPhase::from_i32(field(current, "phase").as_i32()) == Some(MatchPhase::Live) {
            self.hull_strain(&pose_then, &pose_now, now, tick, &mut cues);
        }

        self.water(&pose_then, &pose_now, now, tick, &mut cues);
        cues
    }

    /// The hum of every bonus aboard a snapshot, from its bonus spot.
    pub fn hums(&self, snapshot: &Snapshot) -> Vec<SoundCue> {
        let tick = field(snapshot, "tick").as_i32();
        records(snapshot, "bonuses")
            .iter()
            .map(|entry| {
                let mut cue = SoundCue::new(CueKind::Hum, tick, -1);
                cue.positional = true;
                cue.position =
                    self.layout.bonus_spots[field(entry, "spot").as_i32() as usize].point;
                cue
            })
            .collect()
    }

    /// A footfall each stride while the feet are drawn walking or running — a stride as long
    /// as SeatFigure draws one at that speed —, a stroke each SWIM_STROKE while a swimmer swims
    /// along; a body in a hit-stop holds its stride. Wading, steps come louder and further
    /// apart the deeper the water over the feet.
    fn footstep(
        &mut self,
        entry: &Snapshot,
        pose: &Arc<ShipPose>,
        tick: i32,
        cues: &mut Vec<SoundCue>,
    ) {
        let seat = field(entry, "seat").as_i32();
        if field(entry, "hitstop").as_i32() > 0 || seat < 0 || seat as usize >= self.stride.len() {
            return;
        }

        let seat = seat as usize;
        let own = pose.of_piece(field(entry, "piece").as_i32());
        let vel = field(entry, "vel").as_vec3();
        let speed = ((vel.x * vel.x) + (vel.z * vel.z)).sqrt();
        let figure_move = figure_moves::of(entry, speed, false);
        let walking = figure_move == FigureMove::Idle
            && speed >= figure_moves::WALK_FROM
            && PlayerBody::from_i32(field(entry, "state").as_i32()) == Some(PlayerBody::Grounded);
        if field(entry, "out").as_bool() || (!walking && figure_move != FigureMove::Swim) {
            self.stride[seat] = 0.5;
            return;
        }

        let mut stride = SWIM_STROKE;
        let mut wading = 0.0;
        if walking {
            let share =
                ((speed - self.walk_speed) / (self.run_speed - self.walk_speed)).clamp(0.0, 1.0);
            wading = self.wading(field(entry, "pos").as_vec3(), &own);
            stride = SimMath::lerp(WALK_STRIDE as f64, RUN_STRIDE as f64, share)
                * 0.5
                * SimMath::lerp(1.0, WADE_STRIDE, wading);
        }

        self.stride[seat] += speed * Ticks::SECONDS_PER_TICK / stride;
        if self.stride[seat] < 1.0 {
            return;
        }

        self.stride[seat] -= self.stride[seat].floor();
        if !walking {
            cues.push(self.at_seat(CueKind::Stroke, tick, entry));
            return;
        }

        let mut cue = self.at_seat(CueKind::Footstep, tick, entry);
        cue.gain = SimMath::lerp(STEP_SOFT, 1.0, (speed / self.rules.walk_speed).min(1.0))
            * SimMath::lerp(1.0, WADE_LOUD, wading);
        cue.on = self.ground_of(
            field(entry, "surface").as_i32(),
            field(entry, "pos").as_vec3(),
            &own,
        );
        cues.push(cue);
    }

    /// A grunt as a shove starts winding up and a whoosh as it is thrown, heavy at a full
    /// charge.
    fn shove(&self, then: &Snapshot, now: &Snapshot, tick: i32, cues: &mut Vec<SoundCue>) {
        let action = field(now, "action").as_i32();
        if field(now, "out").as_bool() || field(then, "action").as_i32() == action {
            return;
        }

        if action == PlayerAction::Windup as i32 {
            cues.push(self.at_seat(CueKind::Grunt, tick, now));
        } else if action == PlayerAction::Active as i32 {
            let mut whoosh = self.at_seat(CueKind::Whoosh, tick, now);
            whoosh.heavy = self.full_charge(now);
            cues.push(whoosh);
        }
    }

    /// An effort as a body jumps; its landing is the Landed event's thud.
    fn take_off(&self, then: &Snapshot, now: &Snapshot, tick: i32, cues: &mut Vec<SoundCue>) {
        if field(now, "out").as_bool()
            || !field(now, "jumped").as_bool()
            || field(then, "jumped").as_bool()
        {
            return;
        }

        let mut effort = self.at_seat(CueKind::Grunt, tick, now);
        effort.gain = JUMP_EFFORT;
        cues.push(effort);
    }

    /// The cargo, crate by crate: a scrape each SCRAPE_STRIDE a crate slides along the deck, a
    /// thud as it comes down or loses THUD_DROP of its speed in a tick, a splash as it goes
    /// into the sea, and a soft one as the water lifts it off the deck — one a tick.
    fn cargo(
        &mut self,
        then: &[Arc<Snapshot>],
        now: &[Arc<Snapshot>],
        tick: i32,
        cues: &mut Vec<SoundCue>,
    ) {
        let mut lifted = false;
        let mut index = 0;
        while index < now.len() && index < then.len() && index < self.scrape.len() {
            let before = &then[index];
            let entry = &now[index];
            let vel = field(entry, "vel").as_vec3();
            if vel == Vec3::ZERO
                && field(before, "vel").as_vec3() == Vec3::ZERO
                && field(entry, "pos").as_vec3() == field(before, "pos").as_vec3()
                && field(entry, "state").as_i32() == field(before, "state").as_i32()
            {
                index += 1;
                continue;
            }

            let state = PropBody::from_i32(field(entry, "state").as_i32());
            let was = PropBody::from_i32(field(before, "state").as_i32());
            if state == Some(PropBody::Lost) {
                if was != Some(PropBody::Lost) && was != Some(PropBody::Floating) {
                    cues.push(self.at_crate(CueKind::Splash, tick, entry));
                }
            } else if state == Some(PropBody::Floating) {
                if was != Some(PropBody::Floating) && !lifted {
                    let mut splash = self.at_crate(CueKind::Splash, tick, entry);
                    splash.gain = AFLOAT_GAIN;
                    cues.push(splash);
                    lifted = true;
                }
            } else {
                self.sliding(before, entry, index, tick, cues);
            }

            index += 1;
        }
    }

    fn sliding(
        &mut self,
        before: &Snapshot,
        entry: &Snapshot,
        index: usize,
        tick: i32,
        cues: &mut Vec<SoundCue>,
    ) {
        let state = PropBody::from_i32(field(entry, "state").as_i32());
        let vel = field(entry, "vel").as_vec3();
        let was = field(before, "vel").as_vec3();
        let speed = ((vel.x * vel.x) + (vel.z * vel.z)).sqrt();
        let lost = ((was.x * was.x) + (was.z * was.z)).sqrt() - speed;
        let landed = PropBody::from_i32(field(before, "state").as_i32())
            == Some(PropBody::Airborne)
            && state == Some(PropBody::Grounded);
        if landed || lost >= THUD_DROP {
            let mut thud = self.at_crate(CueKind::Thud, tick, entry);
            thud.gain = SimMath::lerp(
                CARGO_SOFT,
                1.0,
                (lost.max(-was.y) / THUD_LOUD).clamp(0.0, 1.0),
            );
            cues.push(thud);
        }

        if state != Some(PropBody::Grounded) {
            return;
        }

        self.scrape[index] += speed * Ticks::SECONDS_PER_TICK / SCRAPE_STRIDE;
        if self.scrape[index] < 1.0 {
            return;
        }

        self.scrape[index] -= self.scrape[index].floor();
        let mut scrape = self.at_crate(CueKind::Scrape, tick, entry);
        scrape.gain = SimMath::lerp(CARGO_SOFT, 1.0, (speed / SCRAPE_LOUD).min(1.0));
        cues.push(scrape);
    }

    /// What an event sounds like.
    fn of_event(
        &mut self,
        sim_event: &SimEvent,
        now: &[Arc<Snapshot>],
        pose: &Arc<ShipPose>,
        cues: &mut Vec<SoundCue>,
    ) {
        let tick = sim_event.tick;
        let seat = sim_event.seat;
        let at = (seat >= 0 && (seat as usize) < now.len()).then(|| &now[seat as usize]);
        let target = sim_event.target;
        match sim_event.kind {
            EventKind::ShoveLanded
                if at.is_some() && target >= 0 && (target as usize) < now.len() =>
            {
                let mut impact = self.at_seat(CueKind::Impact, tick, &now[target as usize]);
                impact.heavy = self.full_charge(at.unwrap());
                cues.push(impact);
            }
            EventKind::Vaulted if at.is_some() => {
                cues.push(self.at_seat(CueKind::Vault, tick, at.unwrap()));
            }
            EventKind::Fell if at.is_some() => {
                cues.push(self.at_seat(CueKind::Fall, tick, at.unwrap()));
            }
            EventKind::Landed if at.is_some() => {
                let at = at.unwrap();
                let mut landing = self.at_seat(CueKind::Landing, tick, at);
                landing.gain = SimMath::lerp(
                    LANDING_SOFT,
                    1.0,
                    (sim_event.stagger_ticks as f64 / LANDING_LOUD_TICKS as f64).min(1.0),
                );
                landing.on = self.ground_of(
                    sim_event.surface,
                    landing.position,
                    &pose.of_piece(field(at, "piece").as_i32()),
                );
                cues.push(landing);
            }
            EventKind::EnteredWater if at.is_some() => {
                cues.push(self.at_seat(CueKind::Splash, tick, at.unwrap()));
            }
            EventKind::ClimbedOut if at.is_some() => {
                let at = at.unwrap();
                let mut climbed = self.at_seat(CueKind::Landing, tick, at);
                climbed.gain = LANDING_SOFT;
                climbed.on = Ground::Wet;
                cues.push(climbed);
                let mut dripping = self.at_seat(CueKind::Splash, tick, at);
                dripping.gain = CLIMB_OUT_SPLASH;
                cues.push(dripping);
            }
            EventKind::PropHit if at.is_some() => {
                let mut struck = self.at_seat(CueKind::Thud, tick, at.unwrap());
                struck.heavy = true;
                cues.push(struck);
            }
            EventKind::Bowled if at.is_some() => {
                cues.push(self.at_seat(CueKind::Impact, tick, at.unwrap()));
            }
            EventKind::PropGrabbed | EventKind::PropLetGo | EventKind::KnockedLoose
                if at.is_some() =>
            {
                cues.push(self.at_seat(CueKind::Grab, tick, at.unwrap()));
            }
            EventKind::BonusTaken if at.is_some() => {
                cues.push(self.at_seat(CueKind::BonusTaken, tick, at.unwrap()));
            }
            EventKind::DoubleLifeSpent if at.is_some() => {
                cues.push(self.at_seat(CueKind::DoubleLifeSpent, tick, at.unwrap()));
            }
            EventKind::RailingBroke if sim_event.railing >= 0 => {
                let middle = self
                    .layout
                    .railing_middle(sim_event.railing, self.rules.railing_height * 0.5);
                cues.push(self.placed(CueKind::Crack, tick, middle));
            }
            EventKind::KnockedBackIn if at.is_some() => {
                let mut thrown = self.at_seat(CueKind::Splash, tick, at.unwrap());
                thrown.heavy = true;
                cues.push(thrown);
            }
            EventKind::MatchEnded => {
                let won = seat == self.local_seat && seat >= 0;
                cues.push(SoundCue::new(
                    if won {
                        CueKind::WinSting
                    } else {
                        CueKind::LossSting
                    },
                    tick,
                    -1,
                ));
            }
            EventKind::ShipLurching => {
                cues.push(self.placed(CueKind::Horn, tick, self.hull_middle()));
            }
            EventKind::Holed => self.holed(tick, cues),
            EventKind::FunnelStraining | EventKind::FunnelFalling => {
                self.funnel(sim_event, pose, cues);
            }
            EventKind::OpeningGaveWay => {
                let mut bursting =
                    self.placed(CueKind::Crack, tick, self.failing_at(&sim_event.cell));
                bursting.heavy = true;
                cues.push(bursting);
            }
            EventKind::KnockedDown if at.is_some() => {
                let mut down = self.at_seat(CueKind::Impact, tick, at.unwrap());
                down.heavy = true;
                cues.push(down);
            }
            EventKind::PlatformCollapsing | EventKind::PlatformCollapsed => {
                let mut giving = self.placed(
                    CueKind::Collapse,
                    tick,
                    self.platform_middle(&sim_event.platform),
                );
                if sim_event.kind == EventKind::PlatformCollapsing {
                    giving.gain = COLLAPSING_GAIN;
                }

                cues.push(giving);
            }
            EventKind::HullStressed | EventKind::HullHinging | EventKind::HullParted => {
                self.breaking(sim_event, cues);
            }
            EventKind::Grounded | EventKind::PlungeBegan => {
                let low = self.low_end(pose, self.lowest_standing(pose));
                let mut groan = self.placed(CueKind::Groan, tick, low);
                groan.heavy = true;
                cues.push(groan);
            }
            _ => {}
        }
    }

    /// Her hull breaking, from under the weak spot it breaks at — the cut between the two
    /// pieces the piece it happens to parts into, or that piece's middle where it never parts
    /// —, at her keel: a creak as she bends past her strength, a heavy groan as the hinge
    /// starts, and as she parts the tearing (a deck's giving way, at full) over a heavy groan.
    /// Each once per piece the timeline has it happen to on that tick.
    fn breaking(&self, sim_event: &SimEvent, cues: &mut Vec<SoundCue>) {
        let kind = match sim_event.kind {
            EventKind::HullStressed => TimelineKind::HullStressed,
            EventKind::HullHinging => TimelineKind::Hinging,
            _ => TimelineKind::Parted,
        };
        let mut pieces = Vec::new();
        for &(tick, told, piece) in &self.breaks {
            if tick == sim_event.tick && told == kind && !pieces.contains(&piece) {
                pieces.push(piece);
            }
        }

        if pieces.is_empty() {
            pieces.push(0);
        }

        for piece in pieces {
            let under = Vec3::new(
                self.cut_of(piece),
                self.keel,
                (self.hull_low.y + self.hull_high.y) * 0.5,
            );
            match kind {
                TimelineKind::HullStressed => {
                    cues.push(self.placed(CueKind::Creak, sim_event.tick, under));
                }
                TimelineKind::Hinging => {
                    let mut hinge = self.placed(CueKind::Groan, sim_event.tick, under);
                    hinge.heavy = true;
                    cues.push(hinge);
                }
                _ => {
                    let over = Vec3::new(under.x, self.deck_over(under.x), under.z);
                    cues.push(self.placed(CueKind::Collapse, sim_event.tick, over));
                    let mut parted = self.placed(CueKind::Groan, sim_event.tick, under);
                    parted.heavy = true;
                    cues.push(parted);
                }
            }
        }
    }

    /// Where along her a piece of her parts: where the fore of the two it breaks into begins;
    /// its middle, within her, where it never parts.
    fn cut_of(&self, piece: i32) -> f64 {
        let mut cut = f64::NAN;
        if let Some(timeline) = self.schedule.timeline() {
            for child in 1..timeline.parents.len() {
                if timeline.parents[child] == piece {
                    let from = self.schedule.span_of(child as i32).x;
                    cut = if cut.is_nan() { from } else { cut.max(from) };
                }
            }
        }

        if !cut.is_nan() && !cut.is_infinite() {
            return cut;
        }

        let span = self.schedule.span_of(piece);
        let low = span.x.max(self.hull_low.x);
        let high = span.y.min(self.hull_high.x);
        if low <= high {
            (low + high) * 0.5
        } else {
            (self.hull_low.x + self.hull_high.x) * 0.5
        }
    }

    /// The highest of her decks over a point along her — where her parting tears through —,
    /// or her keel where none is.
    fn deck_over(&self, x: f64) -> f64 {
        let mut top = self.keel;
        for platform in &self.layout.platforms {
            if x >= platform.area.position.x && x <= platform.area.end().x {
                top = top.max(platform.height);
            }
        }

        top
    }

    /// Of the pieces of her standing, the one whose middle stands lowest in the world: where
    /// the plunge is heard from.
    fn lowest_standing(&self, pose: &Arc<ShipPose>) -> i32 {
        if whole(pose) {
            return 0;
        }

        let mut lowest = pose.standing[0];
        let mut depth = f64::MAX;
        for &piece in &pose.standing {
            let stretch = self.piece_stretch(piece);
            let height = pose.of_piece(piece).world_height(Vec3::new(
                (stretch.x + stretch.y) * 0.5,
                self.keel,
                (self.hull_low.y + self.hull_high.y) * 0.5,
            ));
            if height < depth {
                depth = height;
                lowest = piece;
            }
        }

        lowest
    }

    /// The stretch of her a piece runs along, cut to her decks' ends: all of her for the whole
    /// ship.
    fn piece_stretch(&self, piece: i32) -> Vec2 {
        let span = self.schedule.span_of(piece);
        let low = span.x.max(self.hull_low.x);
        let high = span.y.min(self.hull_high.x);
        if low < high {
            Vec2::new(low, high)
        } else {
            Vec2::new(self.hull_low.x, self.hull_high.x)
        }
    }

    /// The keel at whichever end and side a piece of her — 0, the whole ship — stands lowest,
    /// as the pose stands that piece.
    fn low_end(&self, pose: &Arc<ShipPose>, piece: i32) -> Vec3 {
        let is_whole = whole(pose);
        let own = if is_whole {
            Arc::clone(pose)
        } else {
            pose.of_piece(piece)
        };
        let stretch = self.piece_stretch(if is_whole { 0 } else { piece });
        let x =
            ((stretch.x + stretch.y) * 0.5) + (sign(own.trim_deg) * (stretch.y - stretch.x) * 0.5);
        let z = ((self.hull_low.y + self.hull_high.y) * 0.5)
            + (sign(own.heel_deg) * (self.hull_high.y - self.hull_low.y) * 0.25);
        Vec3::new(x, self.keel, z)
    }

    /// A funnel creaking as its stays strain and groaning as it goes, from its top.
    fn funnel(&self, sim_event: &SimEvent, pose: &ShipPose, cues: &mut Vec<SoundCue>) {
        for fall in &pose.falls {
            if fall.fitting.name != sim_event.cell {
                continue;
            }

            let straining = sim_event.kind == EventKind::FunnelStraining;
            let top = fall.fitting.base + Vec3::new(0.0, fall.fitting.height, 0.0);
            let mut cue = self.placed(
                if straining {
                    CueKind::Creak
                } else {
                    CueKind::Groan
                },
                sim_event.tick,
                top,
            );
            cue.heavy = !straining;
            cues.push(cue);
        }
    }

    /// Where the opening of a name stands — one shut until it fails, or one of her
    /// structure's —, or her middle.
    fn failing_at(&self, named: &str) -> Vec3 {
        let structure = self
            .layout
            .structure
            .as_ref()
            .map(|s| s.openings.as_slice());
        self.schedule
            .failing()
            .iter()
            .chain(structure.unwrap_or(&[]).iter())
            .find(|opening| opening.name == named)
            .map_or_else(|| self.hull_middle(), |opening| opening.centre)
    }

    /// The iceberg striking: a boom from the middle of the gash, and the hull groaning from the
    /// keel under it.
    fn holed(&self, tick: i32, cues: &mut Vec<SoundCue>) {
        let Some(damage) = self.schedule.damage() else {
            return;
        };
        if damage.trace.is_empty() {
            return;
        }

        let gash = damage.trace[damage.trace.len() / 2];
        cues.push(self.placed(CueKind::Holed, tick, gash));
        cues.push(self.placed(
            CueKind::Groan,
            tick,
            Vec3::new(gash.x, self.keel, gash.z * 0.5),
        ));
    }

    /// She complains as she lists and settles: creaks round the listener as strain builds, a
    /// groan from her low end. Once she has parted, the strain is the piece of her moving
    /// most's, of those not yet gone under — a stern rising high once the bow has gone is
    /// heard straining, where the whole ship's pose follows her first piece alone —, and its
    /// groan from that piece's low end.
    fn hull_strain(
        &mut self,
        then: &Arc<ShipPose>,
        now: &Arc<ShipPose>,
        seats: &[Arc<Snapshot>],
        tick: i32,
        cues: &mut Vec<SoundCue>,
    ) {
        let mut strain = strain_of(then, now);
        let mut strained = 0;
        if !whole(now) {
            let mut most = f64::MIN;
            strained = now.standing[0];
            for &piece in &now.standing {
                // A piece gone under is past hearing strain.
                let gone = self.schedule.piece_gone_tick(piece);
                if gone >= 0 && gone <= tick {
                    continue;
                }

                let own = strain_of(&then.of_piece(piece), &now.of_piece(piece));
                if own > most {
                    most = own;
                    strained = piece;
                }
            }

            strain = if most == f64::MIN {
                SETTLE_STRAIN
            } else {
                most
            };
        }

        self.creak_strain += strain;
        self.groan_strain += strain;
        if self.creak_strain >= CREAK_STRAIN {
            self.creak_strain %= CREAK_STRAIN;
            let mut creak = self.placed(CueKind::Creak, tick, self.round_the_listener(seats, tick));
            if let Some(listener) = self.listener_of(seats) {
                creak.piece = field(listener, "piece").as_i32();
            }

            cues.push(creak);
        }

        if self.groan_strain >= GROAN_STRAIN {
            self.groan_strain %= GROAN_STRAIN;
            let mut groan = self.placed(CueKind::Groan, tick, self.low_end(now, strained));
            groan.piece = if whole(now) { 0 } else { strained };
            cues.push(groan);
        }
    }

    /// The sea breaking in and running on, each heard once as it comes and again only once it
    /// has stopped a while: a flood from the middle of a cell's floor as its water rises SHOWS
    /// over the floor's lowest corner, and from the middle of a deck as the water reaches it
    /// (`Surfaces::flooded`) — but for one in a cell, which floods with its cell, the one heard
    /// of the two first —, a pour from an opening as it starts carrying water; WATER_CUES of
    /// them at most, the nearest the listener. Once she has parted, each as the piece of her it
    /// lies on stands, and on that piece.
    fn water(
        &mut self,
        then: &Arc<ShipPose>,
        now: &Arc<ShipPose>,
        seats: &[Arc<Snapshot>],
        tick: i32,
        cues: &mut Vec<SoundCue>,
    ) {
        let mut heard = Vec::new();
        let cells = self.keeps_cells(then) && self.keeps_cells(now);
        let (was, reading) = if cells {
            let was = self.reading_of(then);
            (was, self.reading_of(now))
        } else {
            (Reading::default(), Reading::default())
        };
        for cell in 0..(if cells { self.cells.len() } else { 0 }) {
            if self.comes_on(
                cell,
                was.over[cell],
                reading.over[cell],
                tick,
                self.cell_rearm,
            ) {
                let flood = &self.cells[cell];
                let middle = Vec3::new(
                    (flood.low.x + flood.high.x) * 0.5,
                    flood.low.y,
                    (flood.low.z + flood.high.z) * 0.5,
                );
                heard.push(self.placed(CueKind::Flood, tick, middle));
            }
        }

        if self.decks.is_some() {
            let decks_then = self.decks_flooded(then);
            let decks_now = self.decks_flooded(now);
            for platform in 0..self.deck_slots.len() {
                if self.comes_on(
                    self.deck_slots[platform],
                    decks_then[platform],
                    decks_now[platform],
                    tick,
                    self.cell_rearm,
                ) {
                    let point = self.decks.as_ref().unwrap().point(platform as i32);
                    heard.push(self.placed(CueKind::Flood, tick, point));
                }
            }
        }

        for index in 0..(if cells { self.openings.len() } else { 0 }) {
            if self.comes_on(
                self.cells.len() + index,
                was.pouring[index],
                reading.pouring[index],
                tick,
                self.pour_rearm,
            ) {
                heard.push(self.placed(CueKind::Pour, tick, self.openings[index].centre));
            }
        }

        if heard.len() > WATER_CUES {
            let ears = self.ears(seats);
            heard.sort_by(|a, b| {
                a.position
                    .distance_squared_to(ears)
                    .total_cmp(&b.position.distance_squared_to(ears))
            });
            heard.truncate(WATER_CUES);
        }

        cues.extend(heard);
    }

    /// Per platform, whether the water stands over its middle under a pose
    /// (`Surfaces::flooded`): once she has parted, as the piece its middle lies along stands.
    /// The last two kept.
    fn decks_flooded(&mut self, pose: &Arc<ShipPose>) -> Vec<bool> {
        for slot in 0..2 {
            if self.deck_poses[slot]
                .as_ref()
                .is_some_and(|kept| Arc::ptr_eq(kept, pose))
            {
                return self.deck_flooded[slot].clone();
            }
        }

        let next = self.next_decks;
        self.next_decks = 1 - self.next_decks;
        self.deck_poses[next] = Some(Arc::clone(pose));
        let mut flooded = std::mem::take(&mut self.deck_flooded[next]);
        if flooded.len() != self.deck_slots.len() {
            flooded = vec![false; self.deck_slots.len()];
        }

        let decks = self.decks.as_mut().expect("her decks");
        if whole(pose) {
            mark(decks, pose, &mut flooded, -1, pose, &self.schedule);
        } else {
            for &piece in &pose.standing {
                let points = self.piece_decks.entry(piece).or_insert_with(|| {
                    let middles: Vec<Vec3> = (0..flooded.len())
                        .map(|platform| decks.point(platform as i32))
                        .collect();
                    StillPoints::new(&middles)
                });
                mark(
                    points,
                    &pose.of_piece(piece),
                    &mut flooded,
                    piece,
                    pose,
                    &self.schedule,
                );
            }
        }

        self.deck_flooded[next] = flooded.clone();
        flooded
    }

    /// Whether a slot's water is heard coming on: it is heard as it comes on, and once heard
    /// not again until it has stood off so many ticks. On already when first asked about, it
    /// is taken as heard.
    fn comes_on(&mut self, slot: usize, was: bool, now_on: bool, tick: i32, rearm: i32) -> bool {
        if now_on {
            self.off_since[slot] = ON;
        } else if self.off_since[slot] == ON {
            self.off_since[slot] = tick;
        } else if self.heard[slot] && tick - self.off_since[slot] >= rearm {
            self.heard[slot] = false;
        }

        if !now_on || self.heard[slot] {
            return false;
        }

        self.heard[slot] = true;
        !was
    }

    /// What a pose's water says of every cell — over its floor — and every opening — carrying
    /// water; the last two kept. Once she has parted, each cell and opening of hers as the
    /// piece its middle lies along stands, at that piece's own levels (the Godot game's
    /// PieceViews): a cell the piece has none of at the level of the piece standing that has it.
    fn reading_of(&mut self, pose: &Arc<ShipPose>) -> Reading {
        for kept in &self.readings {
            if kept
                .pose
                .as_ref()
                .is_some_and(|kept| Arc::ptr_eq(kept, pose))
            {
                return kept.clone();
            }
        }

        let next = self.next_reading;
        self.next_reading = 1 - self.next_reading;
        let mut reading = std::mem::take(&mut self.readings[next]);
        reading.pose = Some(Arc::clone(pose));
        if reading.over.len() != self.cells.len() {
            reading.over = vec![false; self.cells.len()];
            reading.pouring = vec![false; self.openings.len()];
        }

        if whole(pose) {
            let (mut over, mut pouring) = (
                std::mem::take(&mut reading.over),
                std::mem::take(&mut reading.pouring),
            );
            self.read(&mut over, &mut pouring, pose, &pose.levels, pose, -1);
            reading.over = over;
            reading.pouring = pouring;
        } else {
            let mut over = vec![false; self.cells.len()];
            let mut pouring = vec![false; self.openings.len()];
            for &piece in &pose.standing {
                let levels = self.levels_of(pose, piece);
                self.read(
                    &mut over,
                    &mut pouring,
                    &pose.of_piece(piece),
                    &levels,
                    pose,
                    piece,
                );
                for cell in 0..self.cells.len() {
                    let middle = (self.cells[cell].low.x + self.cells[cell].high.x) * 0.5;
                    if fx_pieces::along(&pose.standing, &self.schedule, middle) == piece {
                        reading.over[cell] = over[cell];
                    }
                }

                for index in 0..self.openings.len() {
                    if fx_pieces::along(
                        &pose.standing,
                        &self.schedule,
                        self.openings[index].centre.x,
                    ) == piece
                    {
                        reading.pouring[index] = pouring[index];
                    }
                }
            }
        }

        self.readings[next] = reading.clone();
        reading
    }

    /// `reading_of`'s walk of every cell and opening of hers under a view — a pose of hers or
    /// of a piece of her (-1: all of her) — with her cells' levels as that view has them; what
    /// has failed and the doors shut, the whole ship's.
    fn read(
        &self,
        over: &mut [bool],
        pouring: &mut [bool],
        view: &ShipPose,
        levels: &[f64],
        pose: &ShipPose,
        piece: i32,
    ) {
        for cell in 0..self.cells.len() {
            let flood = &self.cells[cell];
            let floor = lowest(
                view,
                flood.low,
                Vec3::new(flood.high.x, flood.low.y, flood.high.z),
            );
            over[cell] = levels[cell] > floor + SHOWS;
        }

        for index in 0..self.openings.len() {
            pouring[index] = false;
            if piece != -1
                && fx_pieces::along(
                    &pose.standing,
                    &self.schedule,
                    self.openings[index].centre.x,
                ) != piece
            {
                continue;
            }

            let first = self.sides[index * 2];
            let second = self.sides[(index * 2) + 1];
            let first_level = if first == -1 {
                0.0
            } else {
                levels[first as usize]
            };
            let second_level = if second == -1 {
                0.0
            } else {
                levels[second as usize]
            };
            let high = if first_level >= second_level {
                first
            } else {
                second
            };
            if high != -1 && !over[high as usize] {
                continue;
            }

            let opening = &self.openings[index];
            let failed = pose.opened.get(&opening.name).copied().unwrap_or(0);
            let shut = pose.doors_shut.get(&opening.name).copied().unwrap_or(0.0);
            if failed == 0 && (self.shut[index] || shut >= 1.0) {
                continue;
            }

            let half = opening.size * 0.5;
            let bottom = lowest(view, opening.centre - half, opening.centre + half);
            pouring[index] = first_level.max(second_level) > bottom + SHOWS
                && (first_level - second_level).abs() >= POURS;
        }
    }

    /// Per cell of hers, the world height its water stands at as a piece of her has it: the
    /// piece's own level where it has (a part of) the cell, else the level of the piece
    /// standing its middle lies along, else none (minus infinity).
    fn levels_of(&mut self, pose: &Arc<ShipPose>, piece: i32) -> Vec<f64> {
        let mut levels = vec![f64::NEG_INFINITY; self.cells.len()];
        for cell in 0..levels.len() {
            let mut from = piece;
            let mut place = self.places_of(piece)[cell];
            if place == -1 {
                let middle = (self.cells[cell].low.x + self.cells[cell].high.x) * 0.5;
                from = fx_pieces::along(&pose.standing, &self.schedule, middle);
                place = self.places_of(from)[cell];
            }

            let own = pose.of_piece(from);
            if place != -1 && (place as usize) < own.levels.len() {
                levels[cell] = own.levels[place as usize];
            }
        }

        levels
    }

    /// Per cell of hers, its place among a piece of her's own cells, -1 where the piece has
    /// none of it.
    fn places_of(&mut self, piece: i32) -> &[i32] {
        let cells = self.cells.len();
        let schedule = &self.schedule;
        self.places.entry(piece).or_insert_with(|| {
            let mut places = vec![-1; cells];
            let sources =
                PieceStructure::sources(&schedule.structure_of(0), &schedule.structure_of(piece));
            for (place, &source) in sources.iter().enumerate() {
                if source >= 0 && (source as usize) < cells && places[source as usize] == -1 {
                    places[source as usize] = place as i32;
                }
            }

            places
        })
    }

    /// The cells and the openings of her structure whose water is heard: the gash, a floor's
    /// gaps and a small leak only seep.
    fn watch(&mut self, structure: &ShipStructure) {
        self.cells.extend(structure.cells.iter().cloned());
        let mut openings = self.schedule.passages();
        let first_failing = openings.len();
        openings.extend(self.schedule.failing().iter().cloned());
        for (index, opening) in openings.into_iter().enumerate() {
            if matches!(
                opening.kind,
                OpeningKind::Gash | OpeningKind::FloorGaps | OpeningKind::Leak
            ) || opening.joins.len() != 2
            {
                continue;
            }

            self.sides.push(structure.cell_named(&opening.joins[0]));
            self.sides.push(structure.cell_named(&opening.joins[1]));
            self.shut.push(index >= first_failing);
            self.openings.push(opening);
        }
    }

    /// Whether a pose keeps a level for each of her cells — once she has parted, each piece of
    /// her standing for its own.
    fn keeps_cells(&self, pose: &Arc<ShipPose>) -> bool {
        if self.cells.is_empty() {
            return false;
        }

        if whole(pose) {
            return pose.levels.len() == self.cells.len();
        }

        pose.standing.iter().all(|&piece| {
            pose.of_piece(piece).levels.len() == self.schedule.structure_of(piece).cells.len()
        })
    }

    fn at_crate(&self, kind: CueKind, tick: i32, entry: &Snapshot) -> SoundCue {
        self.placed(kind, tick, field(entry, "pos").as_vec3())
    }

    fn at_seat(&self, kind: CueKind, tick: i32, entry: &Snapshot) -> SoundCue {
        let mut cue = SoundCue::new(kind, tick, field(entry, "seat").as_i32());
        cue.position = field(entry, "pos").as_vec3();
        cue.piece = field(entry, "piece").as_i32();
        cue.positional = cue.seat != self.listener_seat;
        cue
    }

    /// A cue from a point of her, on the piece of her it lies along under the step's pose
    /// (`fx_pieces`): 0, the whole ship, while she is whole.
    fn placed(&self, kind: CueKind, tick: i32, at: Vec3) -> SoundCue {
        let piece = match &self.now {
            Some(now) if !whole(now) => fx_pieces::along(&now.standing, &self.schedule, at.x),
            _ => 0,
        };
        let mut cue = SoundCue::new(kind, tick, -1);
        cue.position = at;
        cue.positional = true;
        cue.piece = piece;
        cue
    }

    fn ground_of(&self, surface: i32, feet: Vec3, pose: &ShipPose) -> Ground {
        if pose.world_height(feet) - pose.water_level(feet) < WET_ABOVE {
            return Ground::Wet;
        }

        // Planks are the platforms, numbered first; every surface after them — a stair or a
        // crate's lid — rings as metal.
        if surface != Surfaces::NONE && surface >= self.platform_count {
            Ground::Metal
        } else {
            Ground::Wood
        }
    }

    /// How deep the water stands over the feet, as a share of wade depth.
    fn wading(&self, feet: Vec3, pose: &ShipPose) -> f64 {
        let depth = pose.water_level(feet) - pose.world_height(feet);
        (depth / self.rules.wade_depth).clamp(0.0, 1.0)
    }

    /// Somewhere within CREAK_SPREAD of the listener's feet, walked round by the tick so
    /// creaks never come twice from one spot.
    fn round_the_listener(&self, seats: &[Arc<Snapshot>], tick: i32) -> Vec3 {
        let centre = self.ears(seats);
        let turn = tick as f64 * 2.39996;
        let reach = CREAK_SPREAD * ((tick as f64 * 0.618034) % 1.0);
        centre + Vec3::new(turn.cos() * reach, 0.0, turn.sin() * reach)
    }

    /// The listener's feet, or her middle when no seat is listening.
    fn ears(&self, seats: &[Arc<Snapshot>]) -> Vec3 {
        match self.listener_of(seats) {
            Some(listener) => field(listener, "pos").as_vec3(),
            None => self.hull_middle(),
        }
    }

    /// The entry of the seat listening, while it is in: none for no seat's ears.
    fn listener_of<'a>(&self, seats: &'a [Arc<Snapshot>]) -> Option<&'a Snapshot> {
        let seat = self.listener_seat;
        (seat >= 0
            && (seat as usize) < seats.len()
            && !field(&seats[seat as usize], "out").as_bool())
        .then(|| seats[seat as usize].as_ref())
    }

    fn hull_middle(&self) -> Vec3 {
        Vec3::new(
            (self.hull_low.x + self.hull_high.x) * 0.5,
            0.0,
            (self.hull_low.y + self.hull_high.y) * 0.5,
        )
    }

    /// The middle of the first platform of a name, at its height: where a deck giving way is
    /// heard from.
    fn platform_middle(&self, named: &str) -> Vec3 {
        match self.layout.platforms.iter().find(|p| p.name == named) {
            Some(platform) => {
                let middle = platform.area.get_center();
                Vec3::new(middle.x, platform.height, middle.y)
            }
            None => self.hull_middle(),
        }
    }

    fn full_charge(&self, entry: &Snapshot) -> bool {
        field(entry, "charge").as_i32() >= self.charge_full
    }
}

fn strain_of(then: &ShipPose, now: &ShipPose) -> f64 {
    (now.trim_deg - then.trim_deg).abs()
        + (now.heel_deg - then.heel_deg).abs()
        + ((now.sink - then.sink).abs() * SINK_STRAIN)
        + SETTLE_STRAIN
}

/// Marks the platforms on a piece of her (-1: all of her) flooded or not, as a view of the
/// pose has them.
fn mark(
    points: &mut StillPoints,
    view: &Arc<ShipPose>,
    flooded: &mut [bool],
    piece: i32,
    pose: &ShipPose,
    schedule: &SinkSchedule,
) {
    points.read(view);
    let wet = points.wet_all();
    for platform in 0..flooded.len() {
        if piece == -1
            || fx_pieces::along(&pose.standing, schedule, points.point(platform as i32).x) == piece
        {
            flooded[platform] = wet[platform] == 1;
        }
    }
}

/// The lowest of a box's corners in the world, as a pose stands her.
fn lowest(pose: &ShipPose, low: Vec3, high: Vec3) -> f64 {
    let mut lowest = f64::MAX;
    for corner in 0..8 {
        let at = Vec3::new(
            if corner & 1 == 0 { low.x } else { high.x },
            if corner & 2 == 0 { low.y } else { high.y },
            if corner & 4 == 0 { low.z } else { high.z },
        );
        lowest = lowest.min(pose.world_height(at));
    }

    lowest
}
