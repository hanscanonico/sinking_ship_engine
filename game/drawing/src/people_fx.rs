//! The life in the water and the cold air round the people (ADR 0030): a swimmer in the open
//! sea leaves a wake of foam lying on the sea and throws spray where its hands come down on each
//! stroke; a treader stirs a ring of foam round its shoulders; a swimmer chilled through, just
//! knocked in or shoved where it swims thrashes, throwing more and higher; and in the cold every
//! figure near the eye breathes out a puff of vapour every few seconds, quicker as it runs,
//! fights or swims, drifting downwind and carried on a little by its going. The eye's own seat
//! breathes too: a faint puff low before the eye while it stands still in the cold.
//!
//! Drawn only (D5): read off the snapshots' entries and the figures as posed, varied by each
//! seat's index; nothing goes back to the sim. Its random numbers are its own streams
//! (`particles::Draws`), never the wall clock's. Two clocks go in: the figures' (the seconds their
//! clips go on by), which the strokes are timed to (each hand's beat in its Swim or Tread clip)
//! and the breath goes by; and the match's, which a treader's rings are laid by. A wake is laid
//! by the ground a swimmer covers, so a sea standing still for a pause is not churned.
//!
//! Cheap, for a crowd of 128: only the SWIMMERS nearest the eye within WATER_RANGE throw water,
//! only the BREATHERS nearest within BREATH_RANGE breathe where it shows, and each system holds
//! at most so many grains. The wakes go to `GashFx::wake`, which keeps them within the
//! splashes' own cap (`gash_fx::SPLASHES_LYING`, at most `WAKES_LYING` of it).
//!
//! The spray is the sinking's own water drops (`SpriteLook::Water`); the vapour is a puff of
//! the smoke's sheet (`SpriteLook::Breath`), lit and hardly glowing. Both are `gash_fx::Sprite`s.
//!
//! # Client glue
//!
//! Each frame, once the figures are posed: a `Body` for each figure drawn near the eye (its
//! collar, hands and mouth where its pose has them, in the world; its move, how far through its
//! Swim or Tread clip it is and where each hand's stroke falls in that clip, `beat`; `State::of`
//! its entry), and the eye's own seat as an `Own`; `step` with the figures' and the match's
//! seconds gone by; then `sprites` to draw, and each of `wakes` handed to `GashFx::wake`.

use crate::axes;
use crate::figure_look::linear;
use crate::figure_move::FigureMove;
use crate::figure_moves;
use crate::gash_fx::{self, Sprite, SpriteLook, System, GRAVITY, SMOKE_FRAMES};
use crate::particles::{
    Amount, Curve, Drawn, Draws, Gradient, Grain, Limit, ParticleSystem, Settings, Sheet,
};
use crate::seat_figure::SWIM_LINE;
use glam::{Quat, Vec2, Vec3, Vec4};
use sim::brawl_rules::BrawlRules;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::snapshot_field::{field, Snapshot};

/// Only the SWIMMERS nearest the eye within WATER_RANGE metres throw water and lay foam; only
/// the BREATHERS nearest within BREATH_RANGE breathe where it shows.
pub const WATER_RANGE: f32 = 35.0;
pub const SWIMMERS: usize = 8;
pub const BREATH_RANGE: f32 = 15.0;
pub const BREATHERS: usize = 12;

/// The most grains each system holds: the strokes' spray, the breath in the open air and inside
/// her, and the eye's own breath.
pub const SPRAY_MOST: usize = 240;
pub const BREATH_MOST: usize = 72;
pub const BREATH_INSIDE_MOST: usize = 36;
pub const OWN_BREATH_MOST: usize = 12;

/// The longest step taken at once, in seconds: a stall is not a flurry.
pub const LONGEST_STEP: f32 = 0.25;

/// A swimmer's speed at full stroke, m/s (the rules' `swim_speed`): its share of it is how hard
/// it swims.
pub const SWIM_SPEED: f32 = 2.2;

/// A swimmer lays a patch of wake every WAKE_SPACING metres it swims: WAKE_BREADTH across and
/// WAKE_LENGTH along its way, its middle WAKE_BEHIND behind its collar, WAKE_LEAST to WAKE_MOST
/// strong and lying WAKE_SECONDS_LEAST to WAKE_SECONDS_MOST as it swims harder.
pub const WAKE_SPACING: f32 = 1.5;
pub const WAKE_BREADTH: f32 = 0.9;
pub const WAKE_LENGTH: f32 = 2.2;
pub const WAKE_BEHIND: f32 = 0.6;
pub const WAKE_LEAST: f32 = 0.25;
pub const WAKE_MOST: f32 = 0.55;
pub const WAKE_SECONDS_LEAST: f32 = 1.6;
pub const WAKE_SECONDS_MOST: f32 = 2.8;

/// The most ground a swimmer is taken to cover between two frames, in metres: more is a seat put
/// somewhere else, not swum.
pub const MOST_SWUM: f32 = 3.0;

/// A treader stirs a round patch TREAD_RING across round its shoulders every TREAD_EVERY
/// seconds of the match, TREAD_FOAM strong, lying TREAD_SECONDS.
pub const TREAD_RING: f32 = 1.5;
pub const TREAD_EVERY: f32 = 1.6;
pub const TREAD_FOAM: f32 = 0.3;
pub const TREAD_SECONDS: f32 = 2.4;

/// Each hand coming down on a stroke throws STROKE_GRAINS drops at full speed (fewer slower), a
/// treader's sculling hand TREAD_GRAINS; thrown STROKE_RISE_LEAST to STROKE_RISE_MOST up as it
/// swims harder, within STROKE_SPREAD degrees of straight up, each STROKE_DROP across.
pub const STROKE_GRAINS: f32 = 6.0;
pub const TREAD_GRAINS: f32 = 1.0;
pub const STROKE_RISE_LEAST: f32 = 0.15;
pub const STROKE_RISE_MOST: f32 = 0.35;
pub const STROKE_SPREAD: f32 = 35.0;
pub const STROKE_DROP: f32 = 0.07;

/// A swimmer struggles under STRUGGLE_WARMTH of its warmth (all out at none), for KNOCKED_IN
/// seconds after it comes into the water, and for SHOVED seconds after a shove lands on it
/// afloat: each hand's stroke then throws up to STRUGGLE_GRAINS more, STRUGGLE_RISE higher and
/// STRUGGLE_SPREAD degrees wider, and its wake and ring lie up to STRUGGLE_FOAM stronger.
pub const STRUGGLE_WARMTH: f32 = 0.35;
pub const KNOCKED_IN: f32 = 2.5;
pub const SHOVED: f32 = 1.5;
pub const STRUGGLE_GRAINS: f32 = 10.0;
pub const STRUGGLE_RISE: f32 = 0.45;
pub const STRUGGLE_SPREAD: f32 = 25.0;
pub const STRUGGLE_FOAM: f32 = 0.25;

/// A breath every BREATH_CALM seconds standing about, every BREATH_HARD at the hardest (running,
/// fighting, swimming, spent); each figure is OWN_PACE quicker or slower of its own, and SHIVER
/// quicker chilled through; never quicker than BREATH_FASTEST nor slower than BREATH_SLOWEST.
pub const BREATH_CALM: f32 = 3.6;
pub const BREATH_HARD: f32 = 1.4;
pub const OWN_PACE: f32 = 0.12;
pub const SHIVER: f32 = 0.8;
pub const BREATH_FASTEST: f32 = 1.1;
pub const BREATH_SLOWEST: f32 = 4.2;

/// How long a figure takes to lose its breath, or get it back, in seconds.
pub const WINDED_SECONDS: f32 = 1.2;

/// A breath out: BREATH_GRAINS puffs over EXHALE seconds from the mouth, each BREATH_PUFF across
/// growing to BREATH_SPREAD times that, blown BREATH_OUT m/s ahead of the mouth (more breathing
/// hard), carried on with CARRIED of the body's own going, slowed by the air to BREATH_SLOW m/s,
/// drifting downwind BREATH_DRIFT and rising BREATH_RISE m/s², gone in BREATH_LIFE seconds.
pub const BREATH_GRAINS: f32 = 3.0;
pub const EXHALE: f32 = 0.4;
pub const BREATH_PUFF: f32 = 0.16;
pub const BREATH_SPREAD: f32 = 2.2;
pub const BREATH_OUT: f32 = 0.4;
pub const CARRIED: f32 = 0.8;
pub const BREATH_SLOW: f32 = 0.25;
pub const BREATH_DRIFT: f32 = 0.35;
pub const BREATH_RISE: f32 = 0.06;
pub const BREATH_LIFE: f32 = 1.5;

/// The vapour's grey (sRGB), and how strong it shows in the open air and inside her, where it is
/// less cold.
pub const BREATH_COLOUR: Vec3 = Vec3::new(0.9, 0.92, 0.94);
pub const BREATH_OPACITY: f32 = 0.2;
pub const BREATH_INSIDE: f32 = 0.1;

/// The mouth: MOUTH_AHEAD before the head bone and MOUTH_UP over it, as the head is turned.
pub const MOUTH_AHEAD: f32 = 0.11;
pub const MOUTH_UP: f32 = 0.04;

/// How cold it is inside her, of the open air's 1.
pub const INSIDE_CHILL: f32 = 0.5;

/// The eye's own breath: only standing still where it is OWN_COLD cold or more (the open air,
/// or chilled through), a puff OWN_PUFF across OWN_AHEAD before the eye and OWN_BELOW under
/// it, low in the view and never over it, OWN_OPACITY strong, gone in OWN_LIFE seconds.
pub const OWN_COLD: f32 = 0.8;
pub const OWN_PUFF: f32 = 0.09;
pub const OWN_AHEAD: f32 = 0.45;
pub const OWN_BELOW: f32 = 0.2;
pub const OWN_OPACITY: f32 = 0.07;
pub const OWN_LIFE: f32 = 1.1;

/// What a seat's entry says of it, for its water and its breath.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    /// Across the deck or the sea, m/s.
    pub speed: f32,
    pub swimming: bool,
    /// Its warmth, the share of its cold meter left: 1 warm, 0 frozen.
    pub warmth: f32,
    /// How hard it is going, 0…1: running, fighting, climbing, swimming, spent (`exertion`).
    pub hard: f32,
    /// The tick the last shove on it landed (`last_hit_at`).
    pub hit_at: i32,
}

impl State {
    /// A seat's state as its entry has it, by the match's rules.
    pub fn of(entry: &Snapshot, rules: &BrawlRules) -> State {
        let velocity = field(entry, "vel").as_vec3();
        let speed = ((velocity.x * velocity.x) + (velocity.z * velocity.z)).sqrt() as f32;
        let swimming =
            PlayerBody::from_i32(field(entry, "state").as_i32()) == Some(PlayerBody::Swimming);
        let warmth = if rules.cold_meter > 0.0 {
            (field(entry, "cold").as_f64() / rules.cold_meter).clamp(0.0, 1.0) as f32
        } else {
            1.0
        };
        let fighting = matches!(
            PlayerAction::from_i32(field(entry, "action").as_i32()),
            Some(PlayerAction::Windup | PlayerAction::Charge | PlayerAction::Active)
        ) || field(entry, "stagger").as_i32() > 0;
        let climbing = field(entry, "climb").as_i32() > 0;
        let spent = field(entry, "exhausted").as_bool()
            || (rules.stamina_max > 0.0
                && field(entry, "stamina").as_f64() < rules.stamina_max * 0.25);
        let walk = if rules.walk_speed > 0.0 {
            rules.walk_speed as f32
        } else {
            5.0
        };
        State {
            speed,
            swimming,
            warmth,
            hard: exertion(speed, walk, swimming, fighting, climbing, spent),
            hit_at: field(entry, "last_hit_at").as_i32(),
        }
    }

    /// A body standing still, warm and at rest, never shoved.
    pub fn resting() -> State {
        State {
            speed: 0.0,
            swimming: false,
            warmth: 1.0,
            hard: 0.0,
            hit_at: -1,
        }
    }
}

/// How hard a body is going, 0…1: on its feet its speed's share of a run up to 0.7, swimming
/// 0.45 and up to 0.9 at full stroke; fighting (a shove wound up, loosed, or taken) at least
/// 0.85, climbing 0.8, spent (exhausted, or under a quarter of its stamina) all out.
pub fn exertion(
    speed: f32,
    walk_speed: f32,
    swimming: bool,
    fighting: bool,
    climbing: bool,
    spent: bool,
) -> f32 {
    let mut hard = if swimming {
        0.45 + (0.45 * (speed / SWIM_SPEED).clamp(0.0, 1.0))
    } else {
        0.7 * (speed / walk_speed.max(0.1)).clamp(0.0, 1.0)
    };
    if fighting {
        hard = hard.max(0.85);
    }
    if climbing {
        hard = hard.max(0.8);
    }
    if spent {
        hard = 1.0;
    }
    hard.clamp(0.0, 1.0)
}

/// Seconds between two breaths of a figure going so hard (0…1), its own share of the pace
/// (0…1, from its seat), chilled so far through (0…1): bounded by BREATH_FASTEST and
/// BREATH_SLOWEST.
pub fn breath_period(hard: f32, own: f32, chilled: f32) -> f32 {
    let pace = lerp(BREATH_CALM, BREATH_HARD, hard);
    let own = 1.0 + (OWN_PACE * ((own.clamp(0.0, 1.0) * 2.0) - 1.0));
    let shiver = lerp(1.0, SHIVER, chilled);
    (pace * own * shiver).clamp(BREATH_FASTEST, BREATH_SLOWEST)
}

/// How hard a swimmer struggles, 0…1: chilled under STRUGGLE_WARMTH, so many seconds after it
/// came into the water, so many after a shove landed on it there.
pub fn struggle(warmth: f32, afloat_for: f32, shoved: f32) -> f32 {
    let cold = ((STRUGGLE_WARMTH - warmth) / STRUGGLE_WARMTH).clamp(0.0, 1.0);
    let fresh = (1.0 - (afloat_for / KNOCKED_IN)).clamp(0.0, 1.0);
    let knocked = (1.0 - (shoved / SHOVED)).clamp(0.0, 1.0);
    cold.max(fresh).max(knocked)
}

/// Where in a clip a hand comes down into the sea, 0 to under 1, from its height over the
/// waterline at even shares of the clip (the first at its start): where it passes down through
/// the waterline, the steepest such between two samples; a hand that never leaves the water, or
/// never goes in, strokes where it sinks fastest. A hand that never moves strokes at the start.
pub fn beat(heights: &[f32]) -> f32 {
    let count = heights.len();
    if count < 2 {
        return 0.0;
    }

    let mut through: Option<(f32, f32)> = None;
    let mut fastest: Option<(f32, f32)> = None;
    for at in 0..count {
        let (from, to) = (heights[at], heights[(at + 1) % count]);
        let drop = from - to;
        if drop <= 0.0 {
            continue;
        }

        if from > 0.0 && to <= 0.0 && through.is_none_or(|(most, _)| drop > most) {
            let share = (at as f32 + (from / drop)) / count as f32;
            through = Some((drop, share));
        }
        if fastest.is_none_or(|(most, _)| drop > most) {
            fastest = Some((drop, (at as f32 + 0.5) / count as f32));
        }
    }

    through
        .or(fastest)
        .map_or(0.0, |(_, share)| share.rem_euclid(1.0))
}

/// Whether a clip going on from one share of it to another (wrapping round, never more than
/// half of it a frame) passed a beat: past it, or onto it.
pub fn crossed(from: f32, to: f32, beat: f32) -> bool {
    let gone = (to - from).rem_euclid(1.0);
    if gone <= 0.0 || gone > 0.5 {
        return false;
    }
    let ahead = (beat - from).rem_euclid(1.0);
    ahead > 0.0 && ahead <= gone
}

/// A head's mouth, in a figure's own space (its rest facing +Z): the head bone's place and its
/// turn from its rest; the mouth's point and the way it breathes out.
pub fn mouth(head: Vec3, turn: Quat) -> (Vec3, Vec3) {
    let ahead = turn * Vec3::Z;
    (
        head + (ahead * MOUTH_AHEAD) + (turn * Vec3::Y * MOUTH_UP),
        ahead,
    )
}

/// A figure drawn this frame, as its water and breath need it: all in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub seat: usize,
    /// How far it stands from the eye, metres.
    pub distance: f32,
    /// Whether it stands inside her.
    pub inside: bool,
    /// The move it is drawn in, how far through that move's clip, and where in it each hand's
    /// stroke comes down (`beat`; left, right).
    pub figure_move: FigureMove,
    pub phase: f32,
    pub beats: [f32; 2],
    /// Its collar (a swimmer's is at the sea's face), its hands, its mouth and the way it faces.
    pub collar: Vec3,
    pub hands: [Vec3; 2],
    pub mouth: Vec3,
    pub breathes: Vec3,
    /// Its going, m/s.
    pub velocity: Vec3,
    pub state: State,
}

impl Body {
    /// Whether it swims or treads water in the open sea: what throws water here.
    pub fn afloat(&self) -> bool {
        self.state.swimming
            && !self.inside
            && matches!(self.figure_move, FigureMove::Swim | FigureMove::Tread)
    }

    /// The height of the sea's face at it, a swimmer's.
    pub fn surface(&self) -> f32 {
        self.collar.y + SWIM_LINE
    }
}

/// The eye's own seat: where the eye is and the way it looks (world), whether it is inside her,
/// and its state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    pub eye: Vec3,
    pub looking: Vec3,
    pub inside: bool,
    pub state: State,
}

/// A patch of a swimmer's wake to lay on the sea (`GashFx::wake`): its middle (world), its way
/// along (level), how big across (x) and along (y), how strong (0…1), how long it lies, and how
/// far from the eye it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wake {
    pub at: Vec3,
    pub along: Vec3,
    pub size: Vec2,
    pub strength: f32,
    pub seconds: f32,
    pub distance: f32,
}

/// One seat's breath and water as kept from frame to frame.
#[derive(Clone, Copy, Debug)]
struct Kept {
    seen: bool,
    /// Its own share of the pace, 0…1, from its seat.
    own: f32,
    breath: Breath,
    afloat: bool,
    afloat_for: f32,
    shoved: f32,
    hit_at: i32,
    figure_move: FigureMove,
    phase: Option<f32>,
    last: Option<Vec2>,
    travelled: f32,
    ring: f32,
}

/// A breathing: how far through the breath it is (0…1), the breath out's seconds left, the puffs
/// owed and not yet blown (a share of one), and how hard it is going as followed.
#[derive(Clone, Copy, Debug, Default)]
struct Breath {
    at: f32,
    exhale: f32,
    owed: f32,
    hard: f32,
}

impl Breath {
    /// Goes on so many seconds going so hard (0…1), chilled so far: the puffs to blow now.
    fn go(&mut self, seconds: f32, hard: f32, own: f32, chilled: f32) -> usize {
        self.hard += (hard - self.hard) * (1.0 - (-seconds / WINDED_SECONDS).exp());
        self.at += seconds / breath_period(self.hard, own, chilled);
        if self.at >= 1.0 {
            self.at = self.at.fract();
            self.exhale = EXHALE;
        }
        if self.exhale > 0.0 {
            self.owed += seconds.min(self.exhale) * (BREATH_GRAINS / EXHALE);
            self.exhale -= seconds;
        }
        let puffs = self.owed.floor();
        self.owed -= puffs;
        puffs as usize
    }
}

impl Kept {
    fn new(seat: usize) -> Kept {
        let mut draws = Draws::new(0xB4EA_7400 ^ (seat as u64).wrapping_mul(0x9E37_79B9));
        let own = draws.share();
        Kept {
            seen: false,
            own,
            breath: Breath {
                at: draws.share(),
                ..Breath::default()
            },
            afloat: false,
            afloat_for: 0.0,
            shoved: f32::MAX,
            hit_at: i32::MIN,
            figure_move: FigureMove::Idle,
            phase: None,
            last: None,
            travelled: 0.0,
            ring: 0.0,
        }
    }

    /// Out of the water, or not drawn: its strokes and its wake start again when it swims.
    fn ashore(&mut self) {
        self.afloat = false;
        self.phase = None;
        self.last = None;
        self.travelled = 0.0;
    }
}

/// Which systems it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Spray,
    Breath,
    BreathInside,
    OwnBreath,
}

const HELD: [Held; 4] = [
    Held::Spray,
    Held::Breath,
    Held::BreathInside,
    Held::OwnBreath,
];

/// The water and breath round the people (see the module header).
pub struct PeopleFx {
    systems: Vec<ParticleSystem>,
    kept: Vec<Kept>,
    own: Breath,
    own_inside: bool,
    random: Draws,
    wakes: Vec<Wake>,
    picked: Vec<(f32, usize)>,
    chosen: Vec<u8>,
    swimmers: usize,
    breathers: usize,
    sprayed: usize,
    puffed: usize,
    laid: usize,
}

/// A body chosen to throw water, and to breathe.
const WATER: u8 = 1;
const BREATHES: u8 = 2;

impl PeopleFx {
    /// Nothing going; its streams seeded from a seed.
    pub fn new(seed: u64) -> PeopleFx {
        PeopleFx {
            systems: HELD
                .iter()
                .map(|held| settings(*held, seed))
                .map(ParticleSystem::new)
                .collect(),
            kept: Vec::new(),
            own: Breath::default(),
            own_inside: false,
            random: Draws::new(seed ^ 0x5EA_B1EA),
            wakes: Vec::new(),
            picked: Vec::new(),
            chosen: Vec::new(),
            swimmers: 0,
            breathers: 0,
            sprayed: 0,
            puffed: 0,
            laid: 0,
        }
    }

    /// The patches of wake laid this step, nearest swimmers first, for `GashFx::wake`.
    pub fn wakes(&self) -> &[Wake] {
        &self.wakes
    }

    /// How many grains are up: spray, breath (in the open and inside together), the eye's own.
    pub fn counts(&self) -> (usize, usize, usize) {
        (
            self.system(Held::Spray).count(),
            self.system(Held::Breath).count() + self.system(Held::BreathInside).count(),
            self.system(Held::OwnBreath).count(),
        )
    }

    /// How many swimmers threw water and how many figures breathed where it shows this step.
    pub fn chosen(&self) -> (usize, usize) {
        (self.swimmers, self.breathers)
    }

    /// How many drops of spray, puffs of breath and patches of wake have been asked for in all.
    pub fn made(&self) -> (usize, usize, usize) {
        (self.sprayed, self.puffed, self.laid)
    }

    /// Nothing going: a replay sought.
    pub fn clear(&mut self) {
        for system in &mut self.systems {
            system.clear();
        }
        for kept in &mut self.kept {
            kept.ashore();
        }
        self.wakes.clear();
    }

    /// A frame: the figures drawn near the eye and the eye's own seat, the figures' seconds gone
    /// by (their clips' and their breath's) and the match's (a treader's rings').
    pub fn step(&mut self, bodies: &[Body], own: Option<&Own>, seconds: f32, match_seconds: f32) {
        let seconds = seconds.clamp(0.0, LONGEST_STEP);
        let match_seconds = match_seconds.clamp(0.0, LONGEST_STEP);
        for system in &mut self.systems {
            system.advance(seconds);
        }
        self.wakes.clear();

        for kept in &mut self.kept {
            kept.seen = false;
        }
        for body in bodies {
            while self.kept.len() <= body.seat {
                let seat = self.kept.len();
                self.kept.push(Kept::new(seat));
            }
            self.kept[body.seat].seen = true;
        }
        for kept in &mut self.kept {
            if !kept.seen {
                kept.ashore();
            }
        }

        // The nearest swimmers throw water, the nearest figures breathe.
        self.chosen.clear();
        self.chosen.resize(bodies.len(), 0);
        self.swimmers = self.choose(bodies, WATER, WATER_RANGE, SWIMMERS, Body::afloat);
        self.breathers = self.choose(bodies, BREATHES, BREATH_RANGE, BREATHERS, |_| true);

        for (index, body) in bodies.iter().enumerate() {
            let chosen = self.chosen[index];
            self.water(body, chosen & WATER != 0, seconds, match_seconds);
            self.breathe(body, chosen & BREATHES != 0, seconds);
        }

        if let Some(own) = own {
            self.breathe_own(own, seconds);
        }
    }

    /// Marks the bodies so chosen: the nearest `most` within `range` for which `takes` holds.
    fn choose(
        &mut self,
        bodies: &[Body],
        mark: u8,
        range: f32,
        most: usize,
        takes: impl Fn(&Body) -> bool,
    ) -> usize {
        self.picked.clear();
        self.picked.extend(
            bodies
                .iter()
                .enumerate()
                .filter(|(_, body)| body.distance <= range && takes(body))
                .map(|(index, body)| (body.distance, index)),
        );
        self.picked
            .sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        self.picked.truncate(most);
        for &(_, index) in &self.picked {
            self.chosen[index] |= mark;
        }
        self.picked.len()
    }

    /// A body's time in the water, its strokes, its wake and its ring: thrown only if chosen.
    fn water(&mut self, body: &Body, chosen: bool, seconds: f32, match_seconds: f32) {
        let afloat = body.afloat();
        let kept = &mut self.kept[body.seat];
        if afloat && !kept.afloat {
            kept.afloat_for = 0.0;
            kept.shoved = f32::MAX;
            kept.ring = 0.0;
        } else {
            kept.afloat_for += seconds;
        }
        if body.state.hit_at != kept.hit_at {
            if afloat && kept.hit_at != i32::MIN && body.state.hit_at >= 0 {
                kept.shoved = 0.0;
            }
            kept.hit_at = body.state.hit_at;
        } else if kept.shoved < f32::MAX {
            kept.shoved += seconds;
        }
        if !afloat {
            kept.ashore();
            return;
        }
        kept.afloat = true;
        let struggle = struggle(body.state.warmth, kept.afloat_for, kept.shoved);

        // The strokes: each hand on its beat of the clip, as the clip passes it.
        let mut strokes = [false; 2];
        if let (Some(from), true) = (kept.phase, kept.figure_move == body.figure_move) {
            for (hand, stroke) in strokes.iter_mut().enumerate() {
                *stroke = crossed(from, body.phase, body.beats[hand]);
            }
        }
        kept.phase = Some(body.phase);
        kept.figure_move = body.figure_move;

        // The ground swum since the last frame, and the way.
        let xz = Vec2::new(body.collar.x, body.collar.z);
        let swum = kept.last.map_or(Vec2::ZERO, |last| xz - last);
        kept.last = Some(xz);
        let swimming = body.figure_move == FigureMove::Swim;
        let mut wake = false;
        if swimming {
            kept.travelled += swum.length().min(MOST_SWUM);
            if kept.travelled >= WAKE_SPACING {
                kept.travelled = (kept.travelled - WAKE_SPACING).min(WAKE_SPACING);
                wake = true;
            }
        } else {
            kept.travelled = 0.0;
        }

        let mut ring = false;
        if body.figure_move == FigureMove::Tread {
            kept.ring -= match_seconds;
            if kept.ring <= 0.0 {
                kept.ring = (kept.ring + TREAD_EVERY).max(0.0);
                ring = true;
            }
        }

        if !chosen {
            return;
        }
        for (hand, &stroke) in strokes.iter().enumerate() {
            if stroke {
                self.stroke(body, hand, struggle);
            }
        }
        let share = (body.state.speed / SWIM_SPEED).clamp(0.0, 1.0);
        if wake {
            let way = Vec3::new(body.velocity.x, 0.0, body.velocity.z);
            let way = if way.length_squared() > 1e-4 {
                way.normalize()
            } else {
                Vec3::new(swum.x, 0.0, swum.y).normalize_or(axes::BOW)
            };
            self.wakes.push(Wake {
                at: body.collar - (way * WAKE_BEHIND),
                along: way,
                size: Vec2::new(
                    WAKE_BREADTH * lerp(0.85, 1.15, share) * (1.0 + (0.3 * struggle)),
                    WAKE_LENGTH,
                ),
                strength: (lerp(WAKE_LEAST, WAKE_MOST, share) + (STRUGGLE_FOAM * struggle))
                    .min(1.0),
                seconds: lerp(WAKE_SECONDS_LEAST, WAKE_SECONDS_MOST, share),
                distance: body.distance,
            });
            self.laid += 1;
        }
        if ring {
            self.wakes.push(Wake {
                at: body.collar,
                along: axes::BOW,
                size: Vec2::splat(TREAD_RING * (1.0 + (0.4 * struggle))),
                strength: (TREAD_FOAM + (STRUGGLE_FOAM * struggle)).min(1.0),
                seconds: TREAD_SECONDS,
                distance: body.distance,
            });
            self.laid += 1;
        }
    }

    /// The drops a hand throws coming down on a stroke: more and higher the harder it swims, and
    /// the harder it struggles.
    fn stroke(&mut self, body: &Body, hand: usize, struggle: f32) {
        let swimming = body.figure_move == FigureMove::Swim;
        let share = (body.state.speed / SWIM_SPEED).clamp(0.0, 1.2);
        let calm = if swimming {
            STROKE_GRAINS * share
        } else {
            TREAD_GRAINS
        };
        let grains = (calm + (STRUGGLE_GRAINS * struggle)).round() as usize;
        if grains == 0 {
            return;
        }

        let rise = (lerp(STROKE_RISE_LEAST, STROKE_RISE_MOST, share)
            * if swimming { 1.0 } else { 0.6 })
            + (STRUGGLE_RISE * struggle);
        let up = (2.0 * GRAVITY * rise).sqrt();
        let life = (2.0 * up / GRAVITY).clamp(0.3, 1.2);
        let at = Vec3::new(body.hands[hand].x, body.surface(), body.hands[hand].z);
        let spread = STROKE_SPREAD + (STRUGGLE_SPREAD * struggle);
        for _ in 0..grains {
            let way = gash_fx::spread(Vec3::Y, spread, &mut self.random);
            let velocity = (way * (up * lerp(0.5, 1.0, self.next()))) + (body.velocity * 0.3);
            let off = Vec3::new(self.next() - 0.5, 0.0, self.next() - 0.5) * 0.16;
            let size = STROKE_DROP * lerp(0.6, 1.2, self.next()) * (1.0 + (0.4 * struggle));
            let lived = life * lerp(0.8, 1.0, self.next());
            let rotation = self.next() * 360.0;
            self.sprayed += 1;
            self.system_mut(Held::Spray).emit_one(Grain {
                position: at + off,
                velocity,
                size,
                life: lived,
                rotation: Some(rotation),
                seed: None,
            });
        }
    }

    /// A body's breath goes on; a breath out is blown from its mouth if chosen, and not under
    /// the sea.
    fn breathe(&mut self, body: &Body, chosen: bool, seconds: f32) {
        let afloat = body.afloat();
        let kept = &mut self.kept[body.seat];
        let hard = if afloat {
            body.state
                .hard
                .max(struggle(body.state.warmth, kept.afloat_for, kept.shoved))
        } else {
            body.state.hard
        };
        let puffs = kept
            .breath
            .go(seconds, hard, kept.own, 1.0 - body.state.warmth);
        let hard = kept.breath.hard;
        if !chosen || puffs == 0 || (afloat && body.mouth.y < body.surface() + 0.02) {
            return;
        }

        let held = if body.inside {
            Held::BreathInside
        } else {
            Held::Breath
        };
        for _ in 0..puffs {
            let out = gash_fx::spread(body.breathes, 15.0, &mut self.random)
                * (BREATH_OUT * lerp(0.7, 1.1, self.next()) * (1.0 + (0.6 * hard)));
            let grain = Grain {
                position: body.mouth + (self.jitter() * 0.015),
                velocity: out + (body.velocity * CARRIED),
                size: BREATH_PUFF * lerp(0.8, 1.2, self.next()) * (1.0 + (0.3 * hard)),
                life: BREATH_LIFE * lerp(0.85, 1.1, self.next()),
                rotation: Some(self.next() * 360.0),
                seed: None,
            };
            self.puffed += 1;
            self.system_mut(held).emit_one(grain);
        }
    }

    /// The eye's own breath: a faint puff low before the eye, standing still in the cold.
    fn breathe_own(&mut self, own: &Own, seconds: f32) {
        let state = own.state;
        let puffs = self.own.go(seconds, state.hard, 0.5, 1.0 - state.warmth);
        let chill = if own.inside { INSIDE_CHILL } else { 1.0 }.max(1.0 - state.warmth);
        let still = state.speed < figure_moves::WALK_FROM as f32;
        if puffs == 0 || !still || chill < OWN_COLD {
            return;
        }

        self.own_inside = own.inside;
        let looking = own.looking.normalize_or(axes::BOW);
        let right = looking.cross(Vec3::Y).normalize_or(axes::STARBOARD);
        let up = right.cross(looking).normalize_or(Vec3::Y);
        let at = own.eye + (looking * OWN_AHEAD) - (up * OWN_BELOW);
        for _ in 0..puffs {
            let grain = Grain {
                position: at + (self.jitter() * 0.02),
                velocity: gash_fx::spread(looking, 12.0, &mut self.random)
                    * (0.25 * lerp(0.8, 1.1, self.next()))
                    - (up * 0.05),
                size: OWN_PUFF * lerp(0.85, 1.15, self.next()),
                life: OWN_LIFE * lerp(0.9, 1.1, self.next()),
                rotation: Some(self.next() * 360.0),
                seed: None,
            };
            self.puffed += 1;
            self.system_mut(Held::OwnBreath).emit_one(grain);
        }
    }

    /// What to draw now: a sprite a grain, the spray, then the breath.
    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        for held in HELD {
            let system = self.system(held);
            let settings = system.settings();
            let (look, colour, inside) = match held {
                Held::Spray => (SpriteLook::Water, System::Water.tint(), false),
                Held::Breath => (
                    SpriteLook::Breath,
                    BREATH_COLOUR.extend(BREATH_OPACITY),
                    false,
                ),
                Held::BreathInside => (
                    SpriteLook::Breath,
                    BREATH_COLOUR.extend(BREATH_INSIDE),
                    true,
                ),
                Held::OwnBreath => (
                    SpriteLook::Breath,
                    BREATH_COLOUR.extend(OWN_OPACITY),
                    self.own_inside,
                ),
            };
            let colour: Vec4 = linear(colour);
            for particle in system.particles() {
                out.push(Sprite {
                    at: particle.position,
                    size: particle.size(settings),
                    rotation: particle.rotation.to_radians(),
                    colour,
                    fade: particle.colour(settings).w,
                    look,
                    stretch: None,
                    lying: None,
                    frame: particle.frame(settings),
                    inside,
                });
            }
        }
    }

    fn system(&self, held: Held) -> &ParticleSystem {
        &self.systems[held as usize]
    }

    fn system_mut(&mut self, held: Held) -> &mut ParticleSystem {
        &mut self.systems[held as usize]
    }

    fn jitter(&mut self) -> Vec3 {
        Vec3::new(
            (self.next() * 2.0) - 1.0,
            (self.next() * 2.0) - 1.0,
            (self.next() * 2.0) - 1.0,
        )
    }

    fn next(&mut self) -> f32 {
        self.random.share()
    }
}

/// Each system's settings, its own stream seeded from a seed.
fn settings(held: Held, seed: u64) -> Settings {
    let mut made = match held {
        // The sinking's own drops, falling as they do.
        Held::Spray => {
            let mut spray = System::Water.settings(seed);
            spray.max_particles = SPRAY_MOST;
            spray
        }
        Held::Breath | Held::BreathInside | Held::OwnBreath => {
            let most = match held {
                Held::Breath => BREATH_MOST,
                Held::BreathInside => BREATH_INSIDE_MOST,
                _ => OWN_BREATH_MOST,
            };
            let mut breath = Settings::new(most, Drawn::Billboard);
            // Out of the mouth small and quick, swelling and thinning as the air slows it.
            breath.size_over_lifetime = Some(Curve::eased(&[
                (0.0, 0.45),
                (0.3, 1.0),
                (1.0, BREATH_SPREAD),
            ]));
            breath.colour_over_lifetime = Some(Gradient {
                alpha: vec![(0.0, 0.0), (0.12, 1.0), (0.5, 0.55), (1.0, 0.0)],
            });
            breath.rotation_over_lifetime = Some((-0.5, 0.5));
            breath.force_over_lifetime =
                Some((gash_fx::wind() * BREATH_DRIFT) + (Vec3::Y * BREATH_RISE));
            breath.limit_velocity = Some(Limit {
                limit: Amount::Constant(BREATH_SLOW),
                dampen: 0.1,
            });
            breath.sheet = Some(Sheet {
                across: SMOKE_FRAMES,
                down: SMOKE_FRAMES,
            });
            breath
        }
    };
    made.seed = seed
        .wrapping_mul(0x100_0000_01B3)
        .wrapping_add(0xB0D1 + held as u64);
    made
}

/// `Mathf.Lerp`: the share clamped.
fn lerp(from: f32, to: f32, share: f32) -> f32 {
    from + ((to - from) * share.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A swimmer in the open at a place, going along +X so fast, its clip a stroke a second.
    fn swimmer(seat: usize, x: f32, speed: f32, phase: f32) -> Body {
        let figure_move = if speed >= figure_moves::SWIM_FROM as f32 {
            FigureMove::Swim
        } else {
            FigureMove::Tread
        };
        let collar = Vec3::new(x, 0.0, seat as f32 * 2.0);
        Body {
            seat,
            distance: 6.0 + seat as f32,
            inside: false,
            figure_move,
            phase,
            beats: [0.25, 0.75],
            collar,
            hands: [
                collar + Vec3::new(0.3, 0.0, -0.3),
                collar + Vec3::new(0.3, 0.0, 0.3),
            ],
            mouth: collar + Vec3::new(0.1, 0.25, 0.0),
            breathes: Vec3::X,
            velocity: Vec3::X * speed,
            state: State {
                speed,
                swimming: true,
                warmth: 1.0,
                hard: exertion(speed, 5.0, true, false, false, false),
                hit_at: -1,
            },
        }
    }

    /// A figure standing on her deck so far from the eye, going so hard.
    fn stander(seat: usize, distance: f32, hard: f32) -> Body {
        let at = Vec3::new(distance, 1.0, 0.0);
        Body {
            seat,
            distance,
            inside: false,
            figure_move: FigureMove::Idle,
            phase: 0.0,
            beats: [0.25, 0.75],
            collar: at + Vec3::Y * 0.45,
            hands: [at; 2],
            mouth: at + Vec3::Y * 0.6,
            breathes: Vec3::X,
            velocity: Vec3::ZERO,
            state: State {
                hard,
                ..State::resting()
            },
        }
    }

    /// Plays a scene for so many seconds at a frame rate: each body made by `at` from the
    /// seconds gone; the made counts at the end, and the most grains seen up at once.
    fn play(
        seconds: f32,
        rate: f32,
        mut at: impl FnMut(f32) -> Vec<Body>,
        own: Option<Own>,
    ) -> (PeopleFx, (usize, usize, usize)) {
        let mut fx = PeopleFx::new(7);
        let step = 1.0 / rate;
        let frames = (seconds * rate).round() as usize;
        let mut most = (0, 0, 0);
        for frame in 1..=frames {
            let bodies = at(frame as f32 * step);
            fx.step(&bodies, own.as_ref(), step, step);
            let (a, b, c) = fx.counts();
            most = (most.0.max(a), most.1.max(b), most.2.max(c));
        }
        (fx, most)
    }

    /// A swimmer swimming along at a speed, its stroke a second.
    fn swim(speed: f32) -> impl FnMut(f32) -> Vec<Body> {
        move |t| vec![swimmer(0, speed * t, speed, t.fract())]
    }

    #[test]
    fn a_wake_is_laid_by_the_ground_swum() {
        let (slow, _) = play(30.0, 60.0, swim(1.0), None);
        let (fast, _) = play(30.0, 60.0, swim(2.0), None);
        let (_, _, slow_laid) = slow.made();
        let (_, _, fast_laid) = fast.made();
        assert!((19..=21).contains(&slow_laid), "30 m swum: {slow_laid}");
        assert!((39..=41).contains(&fast_laid), "60 m swum: {fast_laid}");

        // A swimmer held still (a pause) lays none.
        let (held, _) = play(10.0, 60.0, |t| vec![swimmer(0, 0.0, 2.0, t.fract())], None);
        assert_eq!(held.made().2, 0);
    }

    #[test]
    fn a_harder_stroke_throws_more_spray() {
        let (slow, _) = play(20.0, 60.0, swim(0.8), None);
        let (fast, _) = play(20.0, 60.0, swim(2.2), None);
        let (slow_drops, _, _) = slow.made();
        let (fast_drops, _, _) = fast.made();
        // Two strokes a second for 20 s: forty strokes, each a hand's.
        assert!(fast_drops >= 40 * 5, "{fast_drops}");
        assert!(fast_drops > slow_drops * 2, "{slow_drops} → {fast_drops}");
    }

    #[test]
    fn a_swimmer_chilled_through_or_just_in_thrashes() {
        let warm = |t: f32| vec![swimmer(0, 2.0 * t, 2.0, t.fract())];
        let cold = |t: f32| {
            let mut body = swimmer(0, 2.0 * t, 2.0, t.fract());
            body.state.warmth = 0.05;
            body
        };
        let (warm_fx, _) = play(20.0, 60.0, warm, None);
        let (cold_fx, _) = play(20.0, 60.0, move |t| vec![cold(t)], None);
        assert!(cold_fx.made().0 > warm_fx.made().0 * 2);

        // Just in the water: the first strokes throw more than the strokes after.
        let mut fx = PeopleFx::new(3);
        let mut early = 0;
        for frame in 1..=600 {
            let t = frame as f32 / 60.0;
            fx.step(
                &[swimmer(0, 2.0 * t, 2.0, t.fract())],
                None,
                1.0 / 60.0,
                1.0 / 60.0,
            );
            if frame == 120 {
                early = fx.made().0;
            }
        }
        let late = fx.made().0 - early;
        assert!(
            early * 4 > late,
            "{early} in the first 2 s, {late} in the next 8 s"
        );
    }

    #[test]
    fn a_treader_stirs_a_ring_by_the_matchs_clock() {
        let mut fx = PeopleFx::new(1);
        let mut rings = 0;
        for frame in 1..=600 {
            let t = frame as f32 / 60.0;
            fx.step(
                &[swimmer(0, 0.0, 0.0, t.fract())],
                None,
                1.0 / 60.0,
                1.0 / 60.0,
            );
            rings += fx.wakes().len();
        }
        // Ten seconds, a ring each TREAD_EVERY, the first at once.
        assert_eq!(rings, (10.0 / TREAD_EVERY) as usize + 1);

        // The match paused: no rings.
        let before = fx.made().2;
        for frame in 1..=300 {
            let t = 10.0 + frame as f32 / 60.0;
            fx.step(&[swimmer(0, 0.0, 0.0, t.fract())], None, 1.0 / 60.0, 0.0);
        }
        assert_eq!(fx.made().2, before);
    }

    #[test]
    fn a_breath_comes_every_few_seconds_quicker_going_hard() {
        for hard in [0.0, 0.3, 0.6, 1.0] {
            for own in [0.0, 0.5, 1.0] {
                for chilled in [0.0, 0.5, 1.0] {
                    let period = breath_period(hard, own, chilled);
                    assert!(
                        (BREATH_FASTEST..=BREATH_SLOWEST).contains(&period),
                        "{hard} {own} {chilled}: {period}"
                    );
                }
            }
        }
        assert!(breath_period(1.0, 0.5, 0.0) < breath_period(0.0, 0.5, 0.0) * 0.5);

        let (calm, _) = play(60.0, 60.0, |_| vec![stander(0, 5.0, 0.0)], None);
        let (hard, _) = play(60.0, 60.0, |_| vec![stander(0, 5.0, 1.0)], None);
        let calm_breaths = calm.made().1 as f32 / BREATH_GRAINS;
        let hard_breaths = hard.made().1 as f32 / BREATH_GRAINS;
        assert!((14.0..=20.0).contains(&calm_breaths), "{calm_breaths}");
        assert!(hard_breaths > calm_breaths * 2.0, "{hard_breaths}");
    }

    #[test]
    fn only_the_nearest_breathe_and_throw_water_within_their_caps() {
        let crowd = |t: f32| {
            (0..128)
                .map(|seat| {
                    let mut body = if seat % 2 == 0 {
                        swimmer(seat, 2.0 * t, 2.0, (t + seat as f32 * 0.37).fract())
                    } else {
                        stander(seat, 2.0 + seat as f32 * 0.05, 1.0)
                    };
                    body.distance = 2.0 + seat as f32 * 0.05;
                    body.state.warmth = 0.0;
                    body.state.hard = 1.0;
                    body
                })
                .collect::<Vec<_>>()
        };
        let mut fx = PeopleFx::new(9);
        let mut most = (0, 0, 0);
        for frame in 1..=1800 {
            let bodies = crowd(frame as f32 / 60.0);
            fx.step(&bodies, None, 1.0 / 60.0, 1.0 / 60.0);
            let (swimmers, breathers) = fx.chosen();
            assert!(swimmers <= SWIMMERS && breathers <= BREATHERS);
            let (spray, breath, _) = fx.counts();
            most = (most.0.max(spray), most.1.max(breath), 0);
        }
        assert!(most.0 <= SPRAY_MOST && most.1 <= BREATH_MOST + BREATH_INSIDE_MOST);
        assert!(
            most.0 > SPRAY_MOST / 2,
            "struggling swimmers fill it: {}",
            most.0
        );

        // Beyond the range nobody breathes or throws water where it shows.
        let far = |t: f32| {
            let mut body = swimmer(0, 2.0 * t, 2.0, t.fract());
            body.distance = WATER_RANGE + 1.0;
            vec![body, stander(1, BREATH_RANGE + 1.0, 1.0)]
        };
        let (fx, _) = play(10.0, 60.0, far, None);
        assert_eq!(fx.made(), (0, 0, 0));
    }

    #[test]
    fn the_same_at_any_frame_rate() {
        let scene = |t: f32| {
            vec![
                swimmer(0, 1.8 * t, 1.8, (t * 0.9).fract()),
                swimmer(1, 0.0, 0.0, (t * 1.1).fract()),
                stander(2, 4.0, 0.5),
            ]
        };
        let (slow, _) = play(60.0, 30.0, scene, None);
        let (fast, _) = play(60.0, 144.0, scene, None);
        let (a, b) = (slow.made(), fast.made());
        let near =
            |x: usize, y: usize, by: f32| (x as f32 - y as f32).abs() <= by * x.max(y) as f32;
        assert!(near(a.0, b.0, 0.1), "spray {a:?} {b:?}");
        assert!(near(a.1, b.1, 0.05), "breath {a:?} {b:?}");
        assert!(a.2.abs_diff(b.2) <= 2, "wakes {a:?} {b:?}");
    }

    /// The worst a crowd asks of it: 128 figures within reach, half of them struggling in the
    /// sea, all breathing hard. Run with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn crowd_fx_bench() {
        let crowd: Vec<Vec<Body>> = (0..240)
            .map(|frame| {
                let t = frame as f32 / 60.0;
                (0..128)
                    .map(|seat| {
                        let mut body = if seat % 2 == 0 {
                            swimmer(seat, 2.0 * t, 2.0, (t + seat as f32 * 0.37).fract())
                        } else {
                            stander(seat, 1.0, 1.0)
                        };
                        body.distance = 2.0 + seat as f32 * 0.1;
                        body.state.warmth = 0.1;
                        body
                    })
                    .collect()
            })
            .collect();
        let mut fx = PeopleFx::new(1);
        let mut sprites = Vec::new();
        let started = std::time::Instant::now();
        for bodies in &crowd {
            fx.step(bodies, None, 1.0 / 60.0, 1.0 / 60.0);
            sprites.clear();
            fx.sprites(&mut sprites);
        }
        let per = started.elapsed().as_secs_f64() * 1e3 / crowd.len() as f64;
        println!("people fx: {per:.3} ms/frame, {} sprites", sprites.len());
    }

    #[test]
    fn the_same_every_time() {
        let run = || {
            let (fx, _) = play(8.0, 60.0, swim(2.0), None);
            let mut sprites = Vec::new();
            fx.sprites(&mut sprites);
            (sprites, fx.made())
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn the_eyes_own_breath_shows_standing_still_in_the_cold() {
        let own = |speed: f32, inside: bool, warmth: f32| Own {
            eye: Vec3::new(0.0, 1.6, 0.0),
            looking: Vec3::X,
            inside,
            state: State {
                speed,
                warmth,
                ..State::resting()
            },
        };
        let (still, most) = play(20.0, 60.0, |_| Vec::new(), Some(own(0.0, false, 1.0)));
        assert!(still.made().1 >= 12 && most.2 <= OWN_BREATH_MOST);
        let mut sprites = Vec::new();
        still.sprites(&mut sprites);
        for sprite in &sprites {
            // Low in the view, before the eye, faint.
            assert!(
                sprite.at.y < 1.6 - 0.1 && sprite.at.x > 0.2,
                "{:?}",
                sprite.at
            );
            assert!(sprite.colour.w * sprite.fade <= OWN_OPACITY);
        }
        let (going, _) = play(20.0, 60.0, |_| Vec::new(), Some(own(3.0, false, 1.0)));
        assert_eq!(going.made().1, 0);
        let (warm_inside, _) = play(20.0, 60.0, |_| Vec::new(), Some(own(0.0, true, 1.0)));
        assert_eq!(warm_inside.made().1, 0);
        let (chilled_inside, _) = play(20.0, 60.0, |_| Vec::new(), Some(own(0.0, true, 0.1)));
        assert!(chilled_inside.made().1 > 0);
    }

    #[test]
    fn a_stroke_falls_where_the_hand_goes_into_the_sea() {
        // Up over the waterline for the first half, down under it for the second.
        let heights: Vec<f32> = (0..32)
            .map(|i| (i as f32 / 32.0 * std::f32::consts::TAU).sin())
            .collect();
        let at = beat(&heights);
        assert!((at - 0.5).abs() < 0.02, "{at}");

        // Never out: where it sinks fastest.
        let under: Vec<f32> = heights.iter().map(|h| h - 2.0).collect();
        let at = beat(&under);
        assert!((at - 0.5).abs() < 0.04, "{at}");
        assert_eq!(beat(&[0.3; 8]), 0.0);
    }

    #[test]
    fn a_beat_is_passed_once_round_the_clip() {
        assert!(crossed(0.2, 0.3, 0.25));
        assert!(crossed(0.2, 0.25, 0.25));
        assert!(!crossed(0.25, 0.3, 0.25));
        assert!(crossed(0.95, 0.05, 0.0));
        assert!(!crossed(0.1, 0.1, 0.1));
        assert!(!crossed(0.1, 0.9, 0.5), "more than half a clip is a jump");
    }

    #[test]
    fn the_mouth_is_before_the_head_as_it_turns() {
        let (at, way) = mouth(Vec3::Y, Quat::IDENTITY);
        assert!((at - Vec3::new(0.0, 1.0 + MOUTH_UP, MOUTH_AHEAD)).length() < 1e-6);
        assert_eq!(way, Vec3::Z);
        let (_, way) = mouth(Vec3::Y, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        assert!((way - Vec3::X).length() < 1e-6);
    }

    #[test]
    fn a_seats_state_is_read_off_its_entry() {
        let mut rules = BrawlRules {
            cold_meter: 8.0,
            stamina_max: 100.0,
            walk_speed: 5.0,
            ..BrawlRules::default()
        };
        let mut player = sim::player_state::PlayerState::new(3);
        player.body = PlayerBody::Swimming;
        player.cold = 2.0;
        player.stamina = 100.0;
        player.vel = sim::Vec3::new(1.1, 0.0, 0.0);
        let state = State::of(&player.to_dict(), &rules);
        assert!(state.swimming);
        assert!((state.warmth - 0.25).abs() < 1e-6);
        assert!((state.hard - 0.675).abs() < 1e-4, "{}", state.hard);
        rules.cold_meter = 0.0;
        assert_eq!(State::of(&player.to_dict(), &rules).warmth, 1.0);
    }
}
