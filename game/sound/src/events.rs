//! What the match does that is heard, and the cues it makes (the Unity game's AudioCue and
//! CuePlanner).
//!
//! The sim is still being ported, so the match reaches this module as [`SoundEvent`]s: one
//! variant for each `SimEvent` kind CuePlanner.FromEvent turns into sound, and one for each
//! thing CuePlanner reads off two snapshots (a stride completed, a shove's action changing,
//! a crate sliding, the hull's strain building, the water coming in). Each variant names the
//! sim event or snapshot reading it stands for. Positions are world positions (the client
//! resolves a seat's or a point's piece of her before it makes the event); when the sim
//! lands, a small adapter turns its `SimEvent`s and snapshots into these.

use glam::Vec3;

use crate::kit::{CueKind, Ground};

/// A brawler an event happens to: its seat and where its feet are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Its seat.
    pub seat: usize,
    /// Where it is, world space.
    pub at: Vec3,
}

/// One sound the match asks for (the Unity game's AudioCue): what, whose, where, how loud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    /// What it is.
    pub kind: CueKind,
    /// The seat it comes from; `None` for the ship and the match.
    pub seat: Option<usize>,
    /// Where it sounds from, world space.
    pub at: Vec3,
    /// False for the listener's own body and the match's stings: those sound in the head.
    pub positional: bool,
    /// Linear, 0…1, on top of the kind's own level.
    pub gain: f32,
    /// What a footfall or a landing comes down on.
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
    /// A collapse's telegraph is the same wood giving way, quieter.
    pub const COLLAPSING_GAIN: f32 = 0.6;
    /// Feet this close above the water they are in step wet, metres.
    pub const WET_ABOVE: f32 = 0.3;
    /// A step as deep as wade depth lands this much louder, and this much further apart.
    pub const WADE_LOUD: f32 = 1.4;
    /// See [`WADE_LOUD`].
    pub const WADE_STRIDE: f32 = 1.3;
    /// A landing that costs no stagger still thuds this loud…
    pub const LANDING_SOFT: f32 = 0.35;
    /// …and one that costs this many ticks or more lands at full.
    pub const LANDING_LOUD_TICKS: u32 = 12;
    /// Climbing out of the water: the water running off.
    pub const CLIMB_OUT_SPLASH: f32 = 0.3;
    /// A jump's effort is the shove's grunt, this much quieter.
    pub const JUMP_EFFORT: f32 = 0.5;
    /// Hull strain per metre she settles (on top of degrees of trim and heel).
    pub const SINK_STRAIN: f64 = 4.0;
    /// A creak every so much strain…
    pub const CREAK_STRAIN: f64 = 1.0;
    /// …a groan every so much.
    pub const GROAN_STRAIN: f64 = 5.0;
    /// Strain a live ship builds every tick even holding still.
    pub const SETTLE_STRAIN: f64 = 0.004;
    /// How far round the listener a creak sounds from, metres.
    pub const CREAK_SPREAD: f32 = 6.0;
    /// Metres a crate slides between two scrapes, and the speed it scrapes loudest at.
    pub const SCRAPE_STRIDE: f32 = 0.4;
    /// See [`SCRAPE_STRIDE`].
    pub const SCRAPE_LOUD: f32 = 3.0;
    /// The quietest scrape and thud.
    pub const CARGO_SOFT: f32 = 0.4;
    /// Speed a crate loses in a tick heard as a thud, and the loss heard loudest.
    pub const THUD_DROP: f32 = 2.0;
    /// See [`THUD_DROP`].
    pub const THUD_LOUD: f32 = 4.0;
    /// A crate the water lifts off the deck splashes this soft.
    pub const AFLOAT_GAIN: f32 = 0.45;
}

/// Something the match did that is heard. Variants under "SimEvent" stand for the sim's
/// `SimEvent.EventKind` of the same name; those under "snapshots" for what CuePlanner reads
/// off two consecutive snapshots and the ship's pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SoundEvent {
    // ---- SimEvent ----
    /// `ShoveLanded`: an impact at the target, heavy when the shover's charge was full.
    ShoveLanded {
        /// The body struck.
        target: Body,
        /// The shover's charge was full.
        heavy: bool,
    },
    /// `Vaulted`: a vault.
    Vaulted(Body),
    /// `Fell`: a body going over an edge.
    Fell(Body),
    /// `Landed`: a landing on what the body came down on, louder the more stagger it costs.
    Landed {
        /// Who landed.
        body: Body,
        /// The event's `StaggerTicks`.
        stagger_ticks: u32,
        /// What `Surface` and the water make of where it landed (CuePlanner.GroundOf).
        ground: Ground,
    },
    /// `EnteredWater`: a splash.
    EnteredWater(Body),
    /// `ClimbedOut`: a soft wet landing and the water running off.
    ClimbedOut(Body),
    /// `PropHit`: a prop striking a brawler, a heavy thud.
    PropHit(Body),
    /// `Bowled`: a brawler bowled over by a sliding crate.
    Bowled(Body),
    /// `PropGrabbed`.
    PropGrabbed(Body),
    /// `PropLetGo`.
    PropLetGo(Body),
    /// `KnockedLoose`: a prop knocked out of the hands.
    KnockedLoose(Body),
    /// `BonusTaken`.
    BonusTaken(Body),
    /// `DoubleLifeSpent`.
    DoubleLifeSpent(Body),
    /// `RailingBroke`: from the railing's middle, at half its height.
    RailingBroke {
        /// `ShipLayout.RailingMiddle(railing, RailingHeight / 2)`.
        at: Vec3,
    },
    /// `KnockedBackIn`: thrown back into the sea, a heavy splash.
    KnockedBackIn(Body),
    /// `MatchEnded`: the bell, in the head; the knell unless the local seat won.
    MatchEnded {
        /// The event's seat: the winner, if any.
        winner: Option<usize>,
    },
    /// `ShipLurching`: the horn from her middle.
    ShipLurching {
        /// The hull's middle.
        at: Vec3,
    },
    /// `Holed`: the iceberg's boom from the gash, and a groan from her keel under it.
    Holed {
        /// The middle of the damage's trace.
        gash: Vec3,
        /// Her keel under the gash (`(gash.x, keel, gash.z / 2)`).
        keel: Vec3,
    },
    /// `FunnelStraining`: a creak from the funnel's top.
    FunnelStraining {
        /// The funnel's top.
        top: Vec3,
    },
    /// `FunnelFalling`: a heavy groan from the funnel's top.
    FunnelFalling {
        /// The funnel's top.
        top: Vec3,
    },
    /// `OpeningGaveWay`: a heavy crack where the opening stood.
    OpeningGaveWay {
        /// The opening's centre.
        at: Vec3,
    },
    /// `KnockedDown`: a heavy impact.
    KnockedDown(Body),
    /// `PlatformCollapsing`: the deck's telegraph, quieter.
    PlatformCollapsing {
        /// The platform's middle at its height.
        at: Vec3,
    },
    /// `PlatformCollapsed`: the deck going.
    PlatformCollapsed {
        /// The platform's middle at its height.
        at: Vec3,
    },
    /// `HullStressed`: a creak from under the weak spot.
    HullStressed {
        /// Under the cut, at her keel.
        under: Vec3,
    },
    /// `HullHinging`: a heavy groan from under the weak spot.
    HullHinging {
        /// Under the cut, at her keel.
        under: Vec3,
    },
    /// `HullParted`: the tearing (a deck giving way) over a heavy groan.
    HullParted {
        /// Under the cut, at her keel.
        under: Vec3,
        /// The deck over the cut.
        deck: Vec3,
    },
    /// `Grounded`: a heavy groan from her low end.
    Grounded {
        /// Her low end.
        low_end: Vec3,
    },
    /// `PlungeBegan`: a heavy groan from her low end.
    PlungeBegan {
        /// Her low end.
        low_end: Vec3,
    },

    // ---- snapshots ----
    /// A seat's `action` became `Windup`: a grunt.
    ShoveWindup(Body),
    /// A seat's `action` became `Active`: a whoosh, heavy at a full charge.
    ShoveThrown {
        /// The shover.
        body: Body,
        /// Its charge was full.
        heavy: bool,
    },
    /// A seat's `jumped` came on: a grunt, softer.
    Jumped(Body),
    /// A walker's stride completed ([`Strides`]): a footfall.
    Footfall {
        /// The walker.
        body: Body,
        /// [`footfall_gain`].
        gain: f32,
        /// What it stepped on.
        ground: Ground,
    },
    /// A swimmer's stroke completed ([`Strides`]).
    Stroke(Body),
    /// A crate slid another `SCRAPE_STRIDE`: a scrape.
    CrateScraped {
        /// The crate.
        at: Vec3,
        /// `lerp(CARGO_SOFT, 1, speed / SCRAPE_LOUD)`.
        gain: f32,
    },
    /// A crate came down or lost `THUD_DROP` of its speed in a tick: a thud.
    CrateThudded {
        /// The crate.
        at: Vec3,
        /// `lerp(CARGO_SOFT, 1, max(lost, fall speed) / THUD_LOUD)`.
        gain: f32,
    },
    /// A crate went into the sea (gain 1), or the water lifted it off the deck (`AFLOAT_GAIN`).
    CrateSplashed {
        /// The crate.
        at: Vec3,
        /// How loud.
        gain: f32,
    },
    /// The hull's strain passed another `CREAK_STRAIN` ([`HullStrain`]): a creak round the listener.
    HullCreak {
        /// [`round_the_listener`].
        at: Vec3,
    },
    /// The hull's strain passed another `GROAN_STRAIN`: a groan from her low end.
    HullGroan {
        /// Her (most strained piece's) low end.
        at: Vec3,
    },
    /// A cell's water rose `Shows` over its floor's lowest corner, or the sea crossed a deck: a flood.
    Flooding {
        /// The cell's floor's middle, or the deck's.
        at: Vec3,
    },
    /// Water started to pour through an opening.
    Pouring {
        /// The opening's centre.
        at: Vec3,
    },
}

/// Who is listening, for deciding what sounds in the head.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ears {
    /// The seat whose eyes the view is in: its own body sounds in the head. `None` for an observer.
    pub listener_seat: Option<usize>,
    /// The seat playing here: the match won by it rings the bell, lost the knell.
    pub local_seat: Option<usize>,
}

/// The cues one event makes (CuePlanner.FromEvent and the snapshot passes).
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
            cues.push(at_seat(CueKind::Grab, b))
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
            cues.push(Cue::placed(CueKind::Collapse, *at).gain(COLLAPSING_GAIN))
        }
        E::PlatformCollapsed { at } => cues.push(Cue::placed(CueKind::Collapse, *at)),
        E::HullStressed { under } => cues.push(Cue::placed(CueKind::Creak, *under)),
        E::HullHinging { under } => cues.push(Cue::placed(CueKind::Groan, *under).heavy()),
        E::HullParted { under, deck } => {
            cues.push(Cue::placed(CueKind::Collapse, *deck));
            cues.push(Cue::placed(CueKind::Groan, *under).heavy());
        }
        E::Grounded { low_end } | E::PlungeBegan { low_end } => {
            cues.push(Cue::placed(CueKind::Groan, *low_end).heavy())
        }
        E::ShoveWindup(b) => cues.push(at_seat(CueKind::Grunt, b)),
        E::ShoveThrown { body, heavy } => {
            let mut cue = at_seat(CueKind::Whoosh, body);
            cue.heavy = *heavy;
            cues.push(cue);
        }
        E::Jumped(b) => cues.push(at_seat(CueKind::Grunt, b).gain(JUMP_EFFORT)),
        E::Footfall { body, gain, ground } => {
            cues.push(at_seat(CueKind::Footstep, body).gain(*gain).on(*ground))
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

/// The cues of a tick's events, in order.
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

/// A landing's gain: `LANDING_SOFT` for no stagger, full from `LANDING_LOUD_TICKS`.
pub fn landing_gain(stagger_ticks: u32) -> f32 {
    lerp(
        tuning::LANDING_SOFT,
        1.0,
        (stagger_ticks as f32 / tuning::LANDING_LOUD_TICKS as f32).min(1.0),
    )
}

/// A footfall's gain: `STEP_SOFT` at a stroll, full at walk speed, louder wading.
pub fn footfall_gain(speed: f32, walk_speed: f32, wading: f32) -> f32 {
    lerp(tuning::STEP_SOFT, 1.0, (speed / walk_speed).min(1.0))
        * lerp(1.0, tuning::WADE_LOUD, wading)
}

/// Where a hull creak sounds: within `CREAK_SPREAD` of the ears, walked round by the tick
/// (golden angle and ratio) so creaks never come twice from one spot.
pub fn round_the_listener(ears: Vec3, tick: u32) -> Vec3 {
    let turn = tick as f64 * 2.39996;
    let reach = tuning::CREAK_SPREAD as f64 * ((tick as f64 * 0.618034) % 1.0);
    ears + Vec3::new(
        (turn.cos() * reach) as f32,
        0.0,
        (turn.sin() * reach) as f32,
    )
}

/// Each seat's progress through its stride (CuePlanner.Footstep): says when a footfall or a
/// stroke falls.
#[derive(Clone, Debug, Default)]
pub struct Strides {
    phase: Vec<f32>,
}

/// What a seat's body is doing this tick, for its strides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gait {
    /// Standing, airborne, out, or in a hit-stop: the stride resets (a hit-stop holds it).
    Still,
    /// Held in a hit-stop: the stride neither moves nor resets.
    HitStop,
    /// Walking or running on its feet, its stride this long (half of SeatFigure's walk/run stride, × `WADE_STRIDE` wading).
    Walking {
        /// Metres between two footfalls.
        stride: f32,
    },
    /// Swimming along.
    Swimming,
}

impl Strides {
    /// Moves a seat on by `speed` m/s for one tick of `dt` seconds; true when a footfall
    /// (walking) or a stroke (swimming) falls.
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

/// The hull's strain building as she lists and settles (CuePlanner.HullStrain): says when a
/// creak and a groan are due.
#[derive(Clone, Debug, Default)]
pub struct HullStrain {
    creak: f64,
    groan: f64,
}

impl HullStrain {
    /// Strain from one tick's change of trim and heel (degrees) and sink (metres).
    pub fn strain(trim_change_deg: f64, heel_change_deg: f64, sink_change_m: f64) -> f64 {
        trim_change_deg.abs()
            + heel_change_deg.abs()
            + sink_change_m.abs() * tuning::SINK_STRAIN
            + tuning::SETTLE_STRAIN
    }

    /// Adds a tick's strain while the match is live; returns (creak due, groan due).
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
