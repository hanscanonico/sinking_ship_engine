//! The match's HUD as a model (the Unity game's MatchHud): what it shows each tick, worked
//! out from the snapshot, the sim's schedule and the view the eye is in, for the client to
//! draw — seats left, the clock, the sinking's banner, the countdown and the goal, the keys,
//! the spectating line, the dials and their chips, the eyes' readouts (where, how high,
//! stamina, warmth, the bonuses held, the crosshair) and the veils of cold and breath.

use std::sync::Arc;

use sim::bonus_kind::BonusKind;
use sim::bonus_rules::BonusRules;
use sim::faces::Up;
use sim::match_sim::MatchSim;
use sim::match_state::{MatchPhase, MatchState};
use sim::match_transcript::MatchTranscript;
use sim::player_state::{Cause, PlayerBody};
use sim::room_index::RoomIndex;
use sim::ship_pose::ShipPose;
use sim::shove_resolver::ShoveResolver;
use sim::sinking::cell_map::CellMap;
use sim::snapshot_field::{field, Snapshot};
use sim::ticks::Ticks;

use crate::dial_text;
use crate::f;
use crate::hud_text::{self, OutLine, ViewLine, Words};
use crate::language::Language;

/// How long the sinking's banner stands once its phase begins, in seconds.
pub const BANNER_SECONDS: f64 = 4.0;

/// Ticks a chip is lit, then dark, blinking.
pub const BLINK_TICKS: i32 = 6;

/// The warmth bar turns to freezing under this share of the meter.
pub const COLD_LOW: f64 = 0.35;

/// The height readout warns under this many metres over the sea.
pub const LOW_OVER_SEA: f64 = 1.0;

/// What the HUD says while her decks are made and the match waits on them.
pub const BUILDING: &str = "Her decks are being laid out";

/// How many steps each veil is drawn at (SwimVeil.Levels).
pub const VEIL_LEVELS: i32 = 24;

/// The breath reads as gasping under this share of a full one (SwimVeil.BreathLow).
pub const BREATH_LOW: f32 = 0.35;

/// The dials' and readouts' colours, linear RGBA: the ink behind, the text, a slope too
/// steep to grip, the crosshair and the crosshair when a shove would land.
pub mod colours {
    /// The ink behind a dial.
    pub const INK: [f32; 4] = [0.06, 0.09, 0.13, 0.9];
    /// The text and the hull drawn on a dial.
    pub const TEXT: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
    /// A dial while her slope is too steep to grip.
    pub const STEEP: [f32; 4] = [1.0, 0.72, 0.2, 1.0];
    /// The crosshair.
    pub const AIM: [f32; 4] = [1.0, 1.0, 1.0, 0.75];
    /// The crosshair while a shove would land.
    pub const AIM_LIT: [f32; 4] = [1.0, 0.85, 0.3, 1.0];
    /// The breath bar's air.
    pub const AIR: [f32; 4] = [0.78, 0.93, 1.0, 1.0];
    /// The breath bar gasping.
    pub const GASPING: [f32; 4] = [1.0, 0.3, 0.25, 1.0];
}

/// The hull the heel's dial turns, as the Godot game draws it, in shares of the dial's
/// radius, y down: her section seen from astern.
pub const SECTION: [[f32; 2]; 5] = [
    [-0.8, 0.0],
    [-0.55, 0.45],
    [0.55, 0.45],
    [0.8, 0.0],
    [-0.8, 0.0],
];

/// The hull the trim's dial turns: her profile seen from starboard, her bow to the right.
pub const PROFILE: [[f32; 2]; 5] = [
    [-0.8, -0.05],
    [-0.7, 0.3],
    [0.6, 0.3],
    [0.9, -0.05],
    [-0.8, -0.05],
];

/// A point of a dial turned by an angle in degrees, the screen's way round (y down): a positive heel puts her starboard side, on the right, down.
pub fn turned(point: [f32; 2], angle_deg: f64) -> [f32; 2] {
    let angle = (angle_deg * std::f64::consts::PI / 180.0) as f32;
    let (sin, cos) = angle.sin_cos();
    [
        point[0] * cos - point[1] * sin,
        point[0] * sin + point[1] * cos,
    ]
}

/// The view the eye is in, as the client's cameras have it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HudView {
    /// The seat whose eyes the view is in, or -1 (MatchView.EyeSeatShown).
    pub eye_seat: i32,
    /// The seat viewed or watched, or -1 (MatchView.Viewed).
    pub viewed: i32,
    /// The observer camera is up.
    pub observer: bool,
    /// The free camera is active.
    pub free: bool,
    /// The free camera follows the seat watched.
    pub following: bool,
    /// The ghost walks.
    pub ghost: bool,
    /// A replay is playing: the HUD stays up to its last tick.
    pub replay: bool,
    /// A capture run: no watcher's line.
    pub capture: bool,
    /// A capture station holds the eye: no HUD.
    pub station: bool,
}

/// The two dials.
#[derive(Clone, Debug, PartialEq)]
pub struct Dials {
    /// Her heel, degrees, starboard down positive: the heel dial's turn ([`SECTION`]).
    pub heel_deg: f64,
    /// Her trim, degrees, bow down positive: the trim dial's turn ([`PROFILE`]).
    pub trim_deg: f64,
    /// "Heel +3.1°" over "starboard low".
    pub heel_text: String,
    /// "Trim +1.2°" over "bow low".
    pub trim_text: String,
    /// Her slope is past what feet grip: the dials in [`colours::STEEP`].
    pub steep: bool,
}

/// A run of one bonus kind held, as a badge (BonusIcons) and its tally.
#[derive(Clone, Debug)]
pub struct Badge {
    /// The kind.
    pub kind: Arc<BonusKind>,
    /// How many in a row.
    pub count: i32,
}

/// The eyes' own readouts: shown while the eyes are a seat's still in.
#[derive(Clone, Debug)]
pub struct Readouts {
    /// The room or deck the seat is in, or "".
    pub place: String,
    /// "5.0 m above the sea", "In the sea".
    pub height: String,
    /// Under [`LOW_OVER_SEA`]: the readout warns.
    pub low: bool,
    /// Stamina, 0…1.
    pub stamina: f64,
    /// Out of stamina.
    pub exhausted: bool,
    /// Warmth, 0…1.
    pub warmth: f64,
    /// The meters' names in the language: stamina's and warmth's.
    pub names: [String; 2],
    /// Under [`COLD_LOW`].
    pub freezing: bool,
    /// A shove now would land: the crosshair lit.
    pub crosshair_lit: bool,
    /// The bonuses held, a badge a run of one kind.
    pub badges: Vec<Badge>,
    /// The spare meters the bonuses held bring, a strip each.
    pub spares: i32,
}

/// The veils over the eyes (SwimVeil): the cold's frost and the breath's dark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Veil {
    /// The frost's step, 0 for none, to [`VEIL_LEVELS`].
    pub frost_step: i32,
    /// The dark's step, 0 for none, to [`VEIL_LEVELS`].
    pub dark_step: i32,
    /// The share of a full breath left, 0…1; the bar is up under 1.
    pub breath: f32,
    /// Under [`BREATH_LOW`]: the bar in [`colours::GASPING`].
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

/// What the HUD shows on a tick. A text left empty, or a part `None`, is hidden.
#[derive(Clone, Debug)]
pub struct HudModel {
    /// The tick it is of.
    pub tick: i32,
    /// "Seats left 2 / 3".
    pub seats_left: String,
    /// The match clock, "01:30.0".
    pub clock: String,
    /// The sinking's phase as a banner while it is fresh.
    pub banner: String,
    /// The countdown, then "Go!".
    pub countdown: String,
    /// What the match is played for, up with the countdown.
    pub goal: String,
    /// The keys, up through the countdown and after (for the seat played).
    pub controls: String,
    /// The line along the bottom once the local seat is out, or for a watcher.
    pub spectating: String,
    /// The spectating line sits over a replay's plate.
    pub over_replay: bool,
    /// The dials.
    pub dials: Dials,
    /// The warning chips: a lurch, a deck going.
    pub chips: Vec<String>,
    /// The chips are in their dark half of a blink.
    pub blink: bool,
    /// The eyes' readouts and crosshair, while the eyes are a seat's still in.
    pub readouts: Option<Readouts>,
    /// The veils.
    pub veil: Veil,
    /// The breath bar's name, in the language.
    pub breath: String,
}

/// A veil's step for a share come so far (SwimVeil.Step).
pub fn veil_step(share: f32) -> i32 {
    ((share * VEIL_LEVELS as f32).ceil() as i32).clamp(0, VEIL_LEVELS)
}

/// How far the frost has come over a seat's eyes, 0…1: the share of its cold meter gone while it swims (SwimVeil.ColdGone).
pub fn cold_gone(swimming: bool, out: bool, cold: f64, cold_meter: f64) -> f32 {
    if !swimming || out {
        0.0
    } else {
        (1.0 - (cold / cold_meter) as f32).clamp(0.0, 1.0)
    }
}

/// The share of a full breath a seat has left, 0…1; a full one for a seat out (SwimVeil.BreathLeft).
pub fn breath_left(out: bool, breath: f64, breath_meter: f64) -> f32 {
    if out {
        1.0
    } else {
        ((breath / breath_meter) as f32).clamp(0.0, 1.0)
    }
}

/// Whether a pose has her whole: only her first piece standing (PoseParts.Whole).
pub fn whole(pose: &ShipPose) -> bool {
    pose.standing.len() == 1 && pose.standing[0] == 0
}

/// The sinking's phase as the banner heads it: its first letter up, in the language.
pub fn heading(lang: &Language, phase: &str) -> String {
    lang.t(&crate::language::capital(phase))
}

/// The HUD of a match: what it remembers from tick to tick (the place last named, her rooms).
#[derive(Default)]
pub struct MatchHud {
    rooms: Option<RoomIndex>,
    place_shown: String,
    place_seat: i32,
}

impl MatchHud {
    /// A new match's HUD.
    pub fn new() -> MatchHud {
        MatchHud {
            rooms: None,
            place_shown: String::new(),
            place_seat: -1,
        }
    }

    /// Whether the HUD is up: a match with a snapshot, no station holding the eye, and the
    /// match not ended — but a replay keeps it up to its last tick.
    pub fn shown(snapshot: &Snapshot, view: &HudView) -> bool {
        !snapshot.is_empty()
            && !view.station
            && (view.replay
                || MatchPhase::from_i32(field(snapshot, "phase").as_i32())
                    != Some(MatchPhase::Ended))
    }

    /// What the HUD shows of a snapshot: call once a tick (the model only changes with the
    /// tick), and age the feed ([`crate::knockout_feed::KnockoutFeed::tick`]) every frame.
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

        let line_view = ViewLine {
            eyes: view.viewed,
            observer: view.observer,
            free: view.free,
            following: view.free && view.following,
            ghost: view.ghost,
        };
        let mut spectating = String::new();
        if local >= 0
            && (local as usize) < seats.len()
            && field(&seats[local as usize], "out").as_bool()
        {
            let mine = &seats[local as usize];
            let out = OutLine {
                cause: Cause::from_i32(field(mine, "out_cause").as_i32()).unwrap_or_default(),
                place: field(mine, "place").as_i32(),
                seats: seats.len(),
                aboard: false,
            };
            spectating = words.spectating_from(&out, &line_view);
        } else if local < 0 && view.viewed >= 0 && !view.capture {
            spectating = words.watching(&line_view);
        }
        if view.viewed < 0 {
            spectating.clear();
        }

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

        let eyes = view.eye_seat;
        let seeing = eyes >= 0
            && (eyes as usize) < seats.len()
            && !field(&seats[eyes as usize], "out").as_bool();
        let mut chips = Vec::new();
        if pose.lurch_warning != 0.0 {
            let brace = if seeing && eyes == local {
                words.keys.word("brace")
            } else {
                ""
            };
            chips.push(dial_text::lurch(lang, pose.lurch_warning, brace));
        }
        for going in &pose.collapsing {
            let named = lang.named(&going.replace('_', " ")).to_uppercase();
            chips.push(f!(lang, "THE %s IS GOING", named));
        }

        let readouts =
            seeing.then(|| self.readouts(words, sim, snapshot, &seats[eyes as usize], &pose));
        let veil = if seeing {
            let seat = &seats[eyes as usize];
            let swimming = field(seat, "state").as_i32() == PlayerBody::Swimming as i32;
            let out = field(seat, "out").as_bool();
            let cold = cold_gone(
                swimming,
                out,
                field(seat, "cold").as_f64(),
                config.rules.cold_meter,
            );
            let breath = breath_left(
                out,
                field(seat, "breath").as_f64(),
                config.rules.breath_meter,
            );
            Veil {
                frost_step: veil_step(cold),
                dark_step: veil_step(1.0 - breath),
                breath,
                gasping: breath < BREATH_LOW,
            }
        } else {
            Veil::default()
        };

        HudModel {
            tick,
            seats_left: words.seats_left(seats),
            clock: MatchTranscript::clock(tick),
            banner,
            countdown,
            goal,
            controls,
            spectating,
            over_replay: view.replay,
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
        // Whether a shove would land is the whole ship's Surfaces' question: asked while she is whole and the seat on her decks.
        let decks = MatchState::up_of(snapshot, seat) == Up::Deck as i32;
        let crosshair_lit = whole(pose)
            && decks
            && ShoveResolver::would_hit(snapshot, seat_id, rules, &sim.surfaces.borrow());
        let above = own.world_height(feet);
        let swimming = field(seat, "state").as_i32() == PlayerBody::Swimming as i32;

        // The place stays named while a seat crosses a stair or a lid, until it is somewhere else named.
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
        let stamina = (field(seat, "stamina").as_f64() / rules.stamina_max).clamp(0.0, 1.0);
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
