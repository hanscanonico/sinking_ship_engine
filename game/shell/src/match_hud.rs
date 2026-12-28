//! The match's HUD as a model, from the snapshot, the sim's schedule and the eye's view.

use crate::keys::Action;
use std::sync::Arc;

use sim::bonus_kind::BonusKind;
use sim::bonus_rules::BonusRules;
use sim::brawl_rules::BrawlRules;
use sim::faces::Up;
use sim::match_sim::MatchSim;
use sim::match_state::{MatchPhase, MatchState};
use sim::match_transcript::MatchTranscript;
use sim::player_state::{Cause, PlayerBody};
use sim::room_index::RoomIndex;
use sim::seat_rules::SeatRules;
use sim::ship_pose::ShipPose;
use sim::shove_resolver::ShoveResolver;
use sim::sinking::cell_map::CellMap;
use sim::snapshot_field::{field, Snapshot};
use sim::ticks::Ticks;

use crate::dial_text;
use crate::f;
use crate::hud_text::{self, OutLine, ViewLine, Words};
use crate::language::Language;
use crate::seat_room;

/// Seconds the sinking's banner stands once its phase begins.
const BANNER_SECONDS: f64 = 4.0;

/// Ticks a chip is lit, then dark, blinking.
pub const BLINK_TICKS: i32 = 6;

/// The warmth bar turns to freezing under this share of the meter.
const COLD_LOW: f64 = 0.35;

/// Metres over the sea.
const LOW_OVER_SEA: f64 = 1.0;

/// SwimVeil.Levels.
pub const VEIL_LEVELS: i32 = 24;

/// A share of a full breath (SwimVeil.BreathLow).
const BREATH_LOW: f32 = 0.35;

/// Linear RGBA.
pub mod colours {
    pub const INK: [f32; 4] = [0.06, 0.09, 0.13, 0.9];
    /// A dial while her slope is too steep to grip.
    pub const STEEP: [f32; 4] = [1.0, 0.72, 0.2, 1.0];
    pub const AIM: [f32; 4] = [1.0, 1.0, 1.0, 0.75];
    /// The crosshair while a shove would land.
    pub const AIM_LIT: [f32; 4] = [1.0, 0.85, 0.3, 1.0];
    pub const AIR: [f32; 4] = [0.78, 0.93, 1.0, 1.0];
    pub const GASPING: [f32; 4] = [1.0, 0.3, 0.25, 1.0];
}

/// Her section seen from astern, as the Godot game draws it, in shares of the radius, y down.
pub const SECTION: [[f32; 2]; 5] = [
    [-0.8, 0.0],
    [-0.55, 0.45],
    [0.55, 0.45],
    [0.8, 0.0],
    [-0.8, 0.0],
];

/// Her profile seen from starboard, her bow to the right.
pub const PROFILE: [[f32; 2]; 5] = [
    [-0.8, -0.05],
    [-0.7, 0.3],
    [0.6, 0.3],
    [0.9, -0.05],
    [-0.8, -0.05],
];

/// The screen's way round (y down): a positive heel puts her starboard side, on the right, down.
pub fn turned(point: [f32; 2], angle_deg: f64) -> [f32; 2] {
    let angle = (angle_deg * std::f64::consts::PI / 180.0) as f32;
    let (sin, cos) = angle.sin_cos();
    [
        point[0] * cos - point[1] * sin,
        point[0] * sin + point[1] * cos,
    ]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HudView {
    /// Or -1 (MatchView.EyeSeatShown).
    pub eye_seat: i32,
    /// The seat viewed or watched, or -1 (MatchView.Viewed).
    pub viewed: i32,
    pub observer: bool,
    pub free: bool,
    pub following: bool,
    pub ghost: bool,
    /// Free only since a ghost was asked for and had nowhere to stand.
    pub no_floor: bool,
    /// The HUD stays up to the replay's last tick.
    pub replay: bool,
    /// A capture run: no watcher's line.
    pub capture: bool,
    /// A capture station holds the eye: no HUD.
    pub station: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dials {
    /// Starboard down positive.
    pub heel_deg: f64,
    /// Bow down positive.
    pub trim_deg: f64,
    /// "Heel +3.1°" over "starboard low".
    pub heel_text: String,
    pub trim_text: String,
    /// Her slope is past what feet grip.
    pub steep: bool,
}

/// A run of one bonus kind held (BonusIcons).
#[derive(Clone, Debug)]
pub struct Badge {
    pub kind: Arc<BonusKind>,
    pub count: i32,
}

/// Shown while the eyes are a seat's still in.
#[derive(Clone, Debug)]
pub struct Readouts {
    /// The room or deck the seat is in, or "".
    pub place: String,
    /// "5.0 m above the sea", "In the sea".
    pub height: String,
    pub low: bool,
    /// 0…1.
    pub stamina: f64,
    pub exhausted: bool,
    /// 0…1.
    pub warmth: f64,
    /// Stamina's and warmth's.
    pub names: [String; 2],
    pub freezing: bool,
    pub crosshair_lit: bool,
    pub badges: Vec<Badge>,
    /// The spare meters the bonuses held bring, a strip each.
    pub spares: i32,
}

/// SwimVeil: the cold's frost and the breath's dark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Veil {
    /// 0 for none, to [`VEIL_LEVELS`].
    pub frost_step: i32,
    pub dark_step: i32,
    /// 0…1; the bar is up under 1.
    pub breath: f32,
    pub gasping: bool,
}

impl Default for Veil {
    fn default() -> Veil {
        Veil {
            frost_step: 0,
            dark_step: 0,
            breath: 1.0,
            gasping: false,
        }
    }
}

/// A text left empty, or a part `None`, is hidden.
#[derive(Clone, Debug)]
pub struct HudModel {
    pub tick: i32,
    pub seats_left: String,
    /// "01:30.0".
    pub clock: String,
    pub banner: String,
    pub countdown: String,
    pub goal: String,
    pub controls: String,
    /// `controls`, one by one.
    pub hints: Vec<hud_text::Hint>,
    /// The line along the bottom once the local seat is out, or for a watcher.
    pub spectating: String,
    /// The spectating line sits over a replay's plate.
    pub over_replay: bool,
    /// How the match is seen ("through Bot 3's eyes", "ghost"), for a replay's plate.
    pub viewing: String,
    pub dials: Dials,
    /// A lurch, a deck going.
    pub chips: Vec<String>,
    /// The chips are in their dark half of a blink.
    pub blink: bool,
    pub readouts: Option<Readouts>,
    pub veil: Veil,
    /// The breath bar's name.
    pub breath: String,
}

/// SwimVeil.Step.
fn veil_step(share: f32) -> i32 {
    ((share * VEIL_LEVELS as f32).ceil() as i32).clamp(0, VEIL_LEVELS)
}

/// 0…1: the share of its cold meter gone while it swims (SwimVeil.ColdGone).
fn cold_gone(swimming: bool, out: bool, cold: f64, cold_meter: f64) -> f32 {
    if !swimming || out {
        0.0
    } else {
        (1.0 - (cold / cold_meter) as f32).clamp(0.0, 1.0)
    }
}

/// 0…1; a full one for a seat out (SwimVeil.BreathLeft).
fn breath_left(out: bool, breath: f64, breath_meter: f64) -> f32 {
    if out {
        1.0
    } else {
        ((breath / breath_meter) as f32).clamp(0.0, 1.0)
    }
}

/// A room straining now would throw this seat from where it stands (ADR 0311).
pub fn before_a_burst(
    sim: &MatchSim,
    snapshot: &Snapshot,
    seat: &Snapshot,
    pose: &Arc<ShipPose>,
) -> bool {
    let schedule = &sim.schedule;
    let tick = field(snapshot, "tick").as_i32();
    let rules = &sim.config.rules;
    let piece = field(seat, "piece").as_i32();
    let feet = field(seat, "pos").as_vec3();
    schedule.bursts().iter().any(|burst| {
        burst.strains(tick)
            && burst.piece == piece.max(0)
            && burst
                .throws(
                    rules,
                    &schedule.structure_of(burst.piece),
                    &pose.of_piece(piece),
                    feet,
                    rules.body_height,
                )
                .is_some()
    })
}

fn view_line(seats: &[Arc<Snapshot>], view: &HudView) -> ViewLine {
    let seen = usize::try_from(view.viewed).ok();
    let seen = seen.and_then(|seat| seats.get(seat));
    ViewLine {
        eyes: view.viewed,
        observer: view.observer,
        out: seen.is_some_and(|seat| field(seat, "out").as_bool()),
        free: view.free,
        following: view.free && view.following,
        ghost: view.ghost,
        no_floor: view.no_floor,
    }
}

/// What an own seat that is out reads, or a watcher; empty for a seat still in.
fn spectating(words: &Words, seats: &[Arc<Snapshot>], view: &HudView, aboard: bool) -> String {
    if view.viewed < 0 {
        return String::new();
    }
    let line = view_line(seats, view);
    if view.replay {
        // Its plate says whose eyes.
        return words.view_keys(&line);
    }
    let Ok(local) = usize::try_from(words.seats.local) else {
        return match view.capture {
            true => String::new(),
            false => words.watching(&line),
        };
    };
    let mine = seats.get(local).filter(|seat| field(seat, "out").as_bool());
    mine.map_or_else(String::new, |mine| {
        let out = OutLine {
            cause: Cause::from_i32(field(mine, "out_cause").as_i32()).unwrap_or_default(),
            place: field(mine, "place").as_i32(),
            seats: seats.len(),
            aboard,
        };
        words.spectating_from(&out, &line)
    })
}

fn veil_of(seat: &Snapshot, rules: &BrawlRules) -> Veil {
    let swimming = field(seat, "state").as_i32() == PlayerBody::Swimming as i32;
    let out = field(seat, "out").as_bool();
    let cold = field(seat, "cold").as_f64();
    let breath = field(seat, "breath").as_f64();
    let breath = breath_left(out, breath, rules.breath_meter);
    Veil {
        frost_step: veil_step(cold_gone(swimming, out, cold, rules.cold_meter)),
        dark_step: veil_step(1.0 - breath),
        breath,
        gasping: breath < BREATH_LOW,
    }
}

pub fn heading(lang: &Language, phase: &str) -> String {
    lang.t(&crate::language::capital(phase))
}

/// What the HUD remembers from tick to tick: the place last named, her rooms.
#[derive(Default)]
pub struct MatchHud {
    rooms: Option<RoomIndex>,
    place_shown: String,
    place_seat: i32,
    /// Whether the local seat went out aboard, as she lay then; None while it is in.
    out_aboard: Option<bool>,
}

impl MatchHud {
    pub fn new() -> MatchHud {
        MatchHud {
            place_seat: -1,
            ..MatchHud::default()
        }
    }

    fn went_out_aboard(&mut self, sim: &MatchSim, snapshot: &Snapshot, local: i32) -> bool {
        let seats = field(snapshot, "seats").as_records();
        let mine = usize::try_from(local).ok().and_then(|seat| seats.get(seat));
        if !mine.is_some_and(|mine| field(mine, "out").as_bool()) {
            self.out_aboard = None;
            return false;
        }
        let rooms = self
            .rooms
            .get_or_insert_with(|| RoomIndex::new(sim.config.ship.clone()));
        *self
            .out_aboard
            .get_or_insert_with(|| seat_room::out_aboard(rooms, sim, snapshot, local))
    }

    /// Down once the match has ended, but a replay keeps it up to its last tick.
    pub fn shown(snapshot: &Snapshot, view: &HudView) -> bool {
        !snapshot.is_empty()
            && !view.station
            && (view.replay
                || MatchPhase::from_i32(field(snapshot, "phase").as_i32())
                    != Some(MatchPhase::Ended))
    }

    /// Once a tick (the model only changes with it); the feed is aged every frame.
    pub fn model(
        &mut self,
        words: &Words,
        sim: &MatchSim,
        snapshot: &Snapshot,
        view: &HudView,
    ) -> HudModel {
        let lang = words.lang;
        let config = &sim.config;
        let tick = field(snapshot, "tick").as_i32();
        let seats = field(snapshot, "seats").as_records();
        let local = words.seats.local;

        let countdown = words.countdown(tick, config.countdown_ticks);
        let goal = if countdown.is_empty() {
            String::new()
        } else {
            words.goal(local >= 0)
        };
        let controls = if local >= 0 && hud_text::hinting(tick, config.countdown_ticks) {
            words.controls()
        } else {
            String::new()
        };
        let hints = if controls.is_empty() {
            Vec::new()
        } else {
            words.hints()
        };

        let schedule = &sim.schedule;
        let pose = schedule.pose_at(tick);
        let dials = Dials {
            heel_deg: pose.heel_deg,
            trim_deg: pose.trim_deg,
            heel_text: dial_text::heel(lang, pose.heel_deg),
            trim_text: dial_text::trim(lang, pose.trim_deg),
            steep: pose.slope_deg() > config.rules.grip_angle_deg,
        };
        let phase = schedule.phase_at(tick);
        let banner = if !phase.is_empty()
            && phase != schedule.phase_at(tick - Ticks::from_seconds(BANNER_SECONDS))
        {
            heading(lang, &phase)
        } else {
            String::new()
        };

        // A ghost and a free eye have no room, meters or cold of the seat they left.
        let eyes = usize::try_from(view.eye_seat).ok();
        let eyes = eyes.filter(|_| !view.free && !view.ghost);
        let seeing = eyes.and_then(|eyes| seats.get(eyes));
        let seeing = seeing.filter(|seat| !field(seat, "out").as_bool());
        let mut chips = Vec::new();
        if pose.lurch_soon != 0.0 {
            let brace = if seeing.is_some() && view.eye_seat == local {
                words.keys.word(Action::Brace)
            } else {
                ""
            };
            chips.push(dial_text::lurch(lang, pose.lurch_warning, brace));
        }
        for going in &pose.collapsing {
            let named = lang.named(&going.replace('_', " ")).to_uppercase();
            chips.push(f!(lang, "THE %s IS GOING", named));
        }
        if seeing.is_some_and(|seat| before_a_burst(sim, snapshot, seat, &pose)) {
            chips.push(lang.t("PRESSURE — STAND CLEAR"));
        }
        let readouts = seeing.map(|seat| self.readouts(words, sim, snapshot, seat, &pose));
        let veil = seeing.map_or_else(Veil::default, |seat| veil_of(seat, &config.rules));
        let aboard = self.went_out_aboard(sim, snapshot, local);

        HudModel {
            tick,
            seats_left: words.seats_left(seats),
            clock: MatchTranscript::clock(tick),
            banner,
            countdown,
            goal,
            controls,
            hints,
            spectating: spectating(words, seats, view, aboard),
            over_replay: view.replay,
            viewing: words.viewing(&view_line(seats, view)),
            dials,
            chips,
            blink: tick / BLINK_TICKS % 2 == 1,
            readouts,
            veil,
            breath: words.lang.t("Breath"),
        }
    }

    fn readouts(
        &mut self,
        words: &Words,
        sim: &MatchSim,
        snapshot: &Snapshot,
        seat: &Snapshot,
        pose: &Arc<ShipPose>,
    ) -> Readouts {
        let config = &sim.config;
        let rules = &config.rules;
        let lang = words.lang;
        let own = pose.of_piece(field(seat, "piece").as_i32());
        let feet = field(seat, "pos").as_vec3();
        let seat_id = field(seat, "seat").as_i32();
        // The whole ship's Surfaces answer it: asked only while she is whole and the seat aboard.
        let decks = MatchState::up_of(snapshot, seat) == Up::Deck as i32;
        let crosshair_lit = pose.is_whole()
            && decks
            && ShoveResolver::would_hit(snapshot, seat_id, rules, &sim.surfaces.borrow());
        let above = own.world_height(feet);
        let swimming = field(seat, "state").as_i32() == PlayerBody::Swimming as i32;

        // The place stays named while a seat crosses a stair or a lid.
        let rooms = self
            .rooms
            .get_or_insert_with(|| RoomIndex::new(config.ship.clone()));
        let place = words.seat_place(&config.ship, rooms, snapshot, seat, rules.step_height);
        if !place.is_empty() || swimming || !decks || seat_id != self.place_seat {
            self.place_shown = place;
            self.place_seat = seat_id;
        }

        let height = if swimming {
            dial_text::swimming(lang, own.cell_at(feet) != CellMap::NONE)
        } else {
            dial_text::height(lang, above)
        };
        let stamina = SeatRules::stamina_share(seat, rules, config.bonus_rules.as_ref());
        let warmth = (field(seat, "cold").as_f64() / rules.cold_meter).clamp(0.0, 1.0);
        let held = hud_text::held(&BonusRules::of_seat(
            config.bonus_rules.as_ref(),
            snapshot,
            seat_id,
        ));
        let spares = held
            .iter()
            .map(|(kind, count)| if kind.spare_meter { *count } else { 0 })
            .sum();
        Readouts {
            place: self.place_shown.clone(),
            height,
            low: above < LOW_OVER_SEA,
            stamina,
            exhausted: field(seat, "exhausted").as_bool(),
            warmth,
            names: [lang.t("Stamina"), lang.t("Warmth")],
            freezing: warmth < COLD_LOW,
            crosshair_lit,
            badges: held
                .into_iter()
                .map(|(kind, count)| Badge { kind, count })
                .collect(),
            spares,
        }
    }
}
