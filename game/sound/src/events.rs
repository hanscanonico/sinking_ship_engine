//! What the match does that is heard, for callers without the sim, and the cues it makes.

use glam::Vec3;

use crate::kit::{CueKind, Ground};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub seat: usize,
    pub at: Vec3,
}

/// The Unity game's AudioCue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub kind: CueKind,
    /// `None` for the ship and the match.
    pub seat: Option<usize>,
    pub at: Vec3,
    /// False for the listener's own body and the match's stings: those sound in the head.
    pub positional: bool,
    /// Linear, 0…1, on top of the kind's own level.
    pub gain: f32,
    pub on: Ground,
    /// A fully charged shove's whoosh and impact, and the like: lower and louder.
    pub heavy: bool,
}

impl Cue {
    fn placed(kind: CueKind, at: Vec3) -> Cue {
        Cue {
            kind,
            seat: None,
            at,
            positional: true,
            gain: 1.0,
            on: Ground::Wood,
            heavy: false,
        }
    }

    fn gain(mut self, gain: f32) -> Cue {
        self.gain = gain;
        self
    }

    fn heavy(mut self) -> Cue {
        self.heavy = true;
        self
    }

    fn on(mut self, on: Ground) -> Cue {
        self.on = on;
        self
    }
}

/// CuePlanner's constants that shape a cue's gain.
pub mod tuning {
    /// The quietest footfall, at a stroll; a full run is 1.
    pub const STEP_SOFT: f32 = 0.45;
    /// Metres a swimmer covers between strokes.
    pub const SWIM_STROKE: f32 = 1.1;
    pub const COLLAPSING_GAIN: f32 = 0.6;
    /// Feet this close above the water they are in step wet, metres.
    pub const WET_ABOVE: f32 = 0.3;
    /// A step as deep as wade depth lands this much louder, and this much further apart.
    pub const WADE_LOUD: f32 = 1.4;
    pub const WADE_STRIDE: f32 = 1.3;
    /// A landing that costs no stagger still thuds this loud…
    pub const LANDING_SOFT: f32 = 0.35;
    /// …and one that costs this many ticks or more lands at full.
    pub const LANDING_LOUD_TICKS: u32 = 12;
    pub const CLIMB_OUT_SPLASH: f32 = 0.3;
    /// A jump's effort is the shove's grunt, this much quieter.
    pub const JUMP_EFFORT: f32 = 0.5;
    /// Hull strain per metre she settles (on top of degrees of trim and heel).
    pub const SINK_STRAIN: f64 = 4.0;
    pub const CREAK_STRAIN: f64 = 1.0;
    pub const GROAN_STRAIN: f64 = 5.0;
    /// Strain a live ship builds every tick even holding still.
    pub const SETTLE_STRAIN: f64 = 0.004;
    /// Metres.
    pub const CREAK_SPREAD: f32 = 6.0;
    /// Metres a crate slides between two scrapes, and the speed it scrapes loudest at.
    pub const SCRAPE_STRIDE: f32 = 0.4;
    pub const SCRAPE_LOUD: f32 = 3.0;
    pub const CARGO_SOFT: f32 = 0.4;
    /// Speed a crate loses in a tick heard as a thud, and the loss heard loudest.
    pub const THUD_DROP: f32 = 2.0;
    pub const THUD_LOUD: f32 = 4.0;
    /// A crate the water lifts off the deck splashes this soft.
    pub const AFLOAT_GAIN: f32 = 0.45;
}

/// The sim's `SimEvent.EventKind` of the same name, then what CuePlanner reads off snapshots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SoundEvent {
    ShoveLanded {
        target: Body,
        /// The shover's charge was full.
        heavy: bool,
    },
    Vaulted(Body),
    Fell(Body),
    Landed {
        body: Body,
        stagger_ticks: u32,
        /// CuePlanner.GroundOf.
        ground: Ground,
    },
    EnteredWater(Body),
    ClimbedOut(Body),
    PropHit(Body),
    /// By a sliding crate.
    Bowled(Body),
    PropGrabbed(Body),
    PropLetGo(Body),
    KnockedLoose(Body),
    BonusTaken(Body),
    DoubleLifeSpent(Body),
    RailingBroke {
        /// `ShipLayout.RailingMiddle(railing, RailingHeight / 2)`.
        at: Vec3,
    },
    KnockedBackIn(Body),
    /// The bell, in the head; the knell unless the local seat won.
    MatchEnded {
        winner: Option<usize>,
    },
    ShipLurching {
        at: Vec3,
    },
    Holed {
        /// The middle of the damage's trace.
        gash: Vec3,
        /// `(gash.x, keel, gash.z / 2)`.
        keel: Vec3,
    },
    FunnelStraining {
        top: Vec3,
    },
    FunnelFalling {
        top: Vec3,
    },
    OpeningGaveWay {
        at: Vec3,
    },
    KnockedDown(Body),
    PlatformCollapsing {
        at: Vec3,
    },
    PlatformCollapsed {
        at: Vec3,
    },
    HullStressed {
        /// Under the cut, at her keel.
        under: Vec3,
    },
    HullHinging {
        under: Vec3,
    },
    HullParted {
        under: Vec3,
        deck: Vec3,
    },
    Grounded {
        low_end: Vec3,
    },
    PlungeBegan {
        low_end: Vec3,
    },

    ShoveWindup(Body),
    ShoveThrown {
        body: Body,
        heavy: bool,
    },
    Jumped(Body),
    Footfall {
        body: Body,
        /// [`footfall_gain`].
        gain: f32,
        ground: Ground,
    },
    Stroke(Body),
    CrateScraped {
        at: Vec3,
        /// `lerp(CARGO_SOFT, 1, speed / SCRAPE_LOUD)`.
        gain: f32,
    },
    CrateThudded {
        at: Vec3,
        /// `lerp(CARGO_SOFT, 1, max(lost, fall speed) / THUD_LOUD)`.
        gain: f32,
    },
    /// Into the sea (gain 1), or lifted off the deck by the water (`AFLOAT_GAIN`).
    CrateSplashed {
        at: Vec3,
        gain: f32,
    },
    HullCreak {
        /// [`round_the_listener`].
        at: Vec3,
    },
    HullGroan {
        /// Her most strained piece's low end.
        at: Vec3,
    },
    /// A cell's water rose `Shows` over its floor's lowest corner, or the sea crossed a deck.
    Flooding {
        at: Vec3,
    },
    Pouring {
        at: Vec3,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ears {
    /// Its own body sounds in the head; `None` for an observer.
    pub listener_seat: Option<usize>,
    /// The match won by it rings the bell, lost the knell.
    pub local_seat: Option<usize>,
}

/// CuePlanner.FromEvent and the snapshot passes.
pub fn cues_of(event: &SoundEvent, ears: Ears, cues: &mut Vec<Cue>) {
    let at_seat = |kind: CueKind, body: &Body| Cue {
        kind,
        seat: Some(body.seat),
        at: body.at,
        positional: Some(body.seat) != ears.listener_seat,
        gain: 1.0,
        on: Ground::Wood,
        heavy: false,
    };
    use tuning::*;
    use SoundEvent as E;
    match event {
        E::ShoveLanded { target, heavy } => {
            let mut cue = at_seat(CueKind::Impact, target);
            cue.heavy = *heavy;
            cues.push(cue);
        }
        E::Vaulted(b) => cues.push(at_seat(CueKind::Vault, b)),
        E::Fell(b) => cues.push(at_seat(CueKind::Fall, b)),
        E::Landed {
            body,
            stagger_ticks,
            ground,
        } => {
            cues.push(
                at_seat(CueKind::Landing, body)
                    .gain(landing_gain(*stagger_ticks))
                    .on(*ground),
            );
        }
        E::EnteredWater(b) => cues.push(at_seat(CueKind::Splash, b)),
        E::ClimbedOut(b) => {
            cues.push(
                at_seat(CueKind::Landing, b)
                    .gain(LANDING_SOFT)
                    .on(Ground::Wet),
            );
            cues.push(at_seat(CueKind::Splash, b).gain(CLIMB_OUT_SPLASH));
        }
        E::PropHit(b) => cues.push(at_seat(CueKind::Thud, b).heavy()),
        E::Bowled(b) => cues.push(at_seat(CueKind::Impact, b)),
        E::PropGrabbed(b) | E::PropLetGo(b) | E::KnockedLoose(b) => {
            cues.push(at_seat(CueKind::Grab, b));
        }
        E::BonusTaken(b) => cues.push(at_seat(CueKind::BonusTaken, b)),
        E::DoubleLifeSpent(b) => cues.push(at_seat(CueKind::DoubleLifeSpent, b)),
        E::RailingBroke { at } => cues.push(Cue::placed(CueKind::Crack, *at)),
        E::KnockedBackIn(b) => cues.push(at_seat(CueKind::Splash, b).heavy()),
        E::MatchEnded { winner } => {
            let won = winner.is_some() && *winner == ears.local_seat;
            let kind = if won {
                CueKind::WinSting
            } else {
                CueKind::LossSting
            };
            cues.push(Cue {
                positional: false,
                ..Cue::placed(kind, Vec3::ZERO)
            });
        }
        E::ShipLurching { at } => cues.push(Cue::placed(CueKind::Horn, *at)),
        E::Holed { gash, keel } => {
            cues.push(Cue::placed(CueKind::Holed, *gash));
            cues.push(Cue::placed(CueKind::Groan, *keel));
        }
        E::FunnelStraining { top } => cues.push(Cue::placed(CueKind::Creak, *top)),
        E::FunnelFalling { top } => cues.push(Cue::placed(CueKind::Groan, *top).heavy()),
        E::OpeningGaveWay { at } => cues.push(Cue::placed(CueKind::Crack, *at).heavy()),
        E::KnockedDown(b) => cues.push(at_seat(CueKind::Impact, b).heavy()),
        E::PlatformCollapsing { at } => {
            cues.push(Cue::placed(CueKind::Collapse, *at).gain(COLLAPSING_GAIN));
        }
        E::PlatformCollapsed { at } => cues.push(Cue::placed(CueKind::Collapse, *at)),
        E::HullStressed { under } => cues.push(Cue::placed(CueKind::Creak, *under)),
        E::HullHinging { under } => cues.push(Cue::placed(CueKind::Groan, *under).heavy()),
        E::HullParted { under, deck } => {
            cues.push(Cue::placed(CueKind::Collapse, *deck));
            cues.push(Cue::placed(CueKind::Groan, *under).heavy());
        }
        E::Grounded { low_end } | E::PlungeBegan { low_end } => {
            cues.push(Cue::placed(CueKind::Groan, *low_end).heavy());
        }
        E::ShoveWindup(b) => cues.push(at_seat(CueKind::Grunt, b)),
        E::ShoveThrown { body, heavy } => {
            let mut cue = at_seat(CueKind::Whoosh, body);
            cue.heavy = *heavy;
            cues.push(cue);
        }
        E::Jumped(b) => cues.push(at_seat(CueKind::Grunt, b).gain(JUMP_EFFORT)),
        E::Footfall { body, gain, ground } => {
            cues.push(at_seat(CueKind::Footstep, body).gain(*gain).on(*ground));
        }
        E::Stroke(b) => cues.push(at_seat(CueKind::Stroke, b)),
        E::CrateScraped { at, gain } => cues.push(Cue::placed(CueKind::Scrape, *at).gain(*gain)),
        E::CrateThudded { at, gain } => cues.push(Cue::placed(CueKind::Thud, *at).gain(*gain)),
        E::CrateSplashed { at, gain } => cues.push(Cue::placed(CueKind::Splash, *at).gain(*gain)),
        E::HullCreak { at } => cues.push(Cue::placed(CueKind::Creak, *at)),
        E::HullGroan { at } => cues.push(Cue::placed(CueKind::Groan, *at)),
        E::Flooding { at } => cues.push(Cue::placed(CueKind::Flood, *at)),
        E::Pouring { at } => cues.push(Cue::placed(CueKind::Pour, *at)),
    }
}

pub fn plan(events: &[SoundEvent], ears: Ears) -> Vec<Cue> {
    let mut cues = Vec::with_capacity(events.len() + 2);
    for event in events {
        cues_of(event, ears, &mut cues);
    }
    cues
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn landing_gain(stagger_ticks: u32) -> f32 {
    lerp(
        tuning::LANDING_SOFT,
        1.0,
        (stagger_ticks as f32 / tuning::LANDING_LOUD_TICKS as f32).min(1.0),
    )
}

/// `STEP_SOFT` at a stroll, full at walk speed, louder wading.
pub fn footfall_gain(speed: f32, walk_speed: f32, wading: f32) -> f32 {
    lerp(tuning::STEP_SOFT, 1.0, (speed / walk_speed).min(1.0))
        * lerp(1.0, tuning::WADE_LOUD, wading)
}

/// Walked round the ears by the tick (golden angle and ratio): no two creaks from one spot.
pub fn round_the_listener(ears: Vec3, tick: u32) -> Vec3 {
    let turn = tick as f64 * 2.39996;
    let reach = tuning::CREAK_SPREAD as f64 * ((tick as f64 * 0.618034) % 1.0);
    ears + Vec3::new(
        (turn.cos() * reach) as f32,
        0.0,
        (turn.sin() * reach) as f32,
    )
}

/// CuePlanner.Footstep: each seat's progress through its stride.
#[derive(Clone, Debug, Default)]
pub struct Strides {
    phase: Vec<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gait {
    /// Standing, airborne or out: the stride resets.
    Still,
    /// The stride neither moves nor resets.
    HitStop,
    Walking {
        /// Half SeatFigure's walk/run stride (× `WADE_STRIDE` wading), metres per footfall.
        stride: f32,
    },
    Swimming,
}

impl Strides {
    /// True when a footfall (walking) or a stroke (swimming) falls.
    pub fn step(&mut self, seat: usize, gait: Gait, speed: f32, dt: f32) -> bool {
        if self.phase.len() <= seat {
            self.phase.resize(seat + 1, 0.5);
        }
        let stride = match gait {
            Gait::HitStop => return false,
            Gait::Still => {
                self.phase[seat] = 0.5;
                return false;
            }
            Gait::Walking { stride } => stride,
            Gait::Swimming => tuning::SWIM_STROKE,
        };
        let phase = &mut self.phase[seat];
        *phase += speed * dt / stride;
        if *phase < 1.0 {
            return false;
        }
        *phase -= phase.floor();
        true
    }
}

/// CuePlanner.HullStrain: says when a creak and a groan are due.
#[derive(Clone, Debug, Default)]
pub struct HullStrain {
    creak: f64,
    groan: f64,
}

impl HullStrain {
    /// Trim and heel in degrees, sink in metres.
    pub fn strain(trim_change_deg: f64, heel_change_deg: f64, sink_change_m: f64) -> f64 {
        trim_change_deg.abs()
            + heel_change_deg.abs()
            + sink_change_m.abs() * tuning::SINK_STRAIN
            + tuning::SETTLE_STRAIN
    }

    /// Returns (creak due, groan due).
    pub fn add(&mut self, strain: f64) -> (bool, bool) {
        self.creak += strain;
        self.groan += strain;
        let creak = self.creak >= tuning::CREAK_STRAIN;
        if creak {
            self.creak %= tuning::CREAK_STRAIN;
        }
        let groan = self.groan >= tuning::GROAN_STRAIN;
        if groan {
            self.groan %= tuning::GROAN_STRAIN;
        }
        (creak, groan)
    }
}
