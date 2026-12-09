//! One thing the sinking shows (Unity's `FxCue`), as an audio cue is one thing the match
//! sounds: what, where in her ship space (the sim's axes), which way and how hard. Its
//! planners (`GashPlanner`, `SeaPlanner`, `CollapsePlanner`, `FailurePlanner`, C2's
//! `MachineryPlanner`) make it from the snapshots and the schedule; nothing here reaches the
//! sim. The Godot game's FxCue, every kind of it.
//!
//! **Client glue.** Unity's `GashFx` played a cue as VFX Graph bursts and HDRP decals; the
//! client plays each `FxCue` as its own particles at `position` (to `end` for a line or a
//! sheet), on the piece of her `fx_pieces::of` names, `on_sea` ones on the sea plane under
//! their point, `inside` ones lit by her lamps alone (no glow of the open sky).

use sim::vec3::Vec3;

/// What a cue shows, with what only that kind carries. The Godot game's kinds not yet played
/// here (Vent, Smoke, Sift, Well) carry nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// White water thrown up where the sea meets a deck's edge, `rise` metres at most.
    Spray {
        rise: f64,
    },
    /// The white water along the line where the sea crosses a deck, for this step.
    Wash,
    /// Someone (`seat`, or -1) or something going into the sea, thrown `rise` metres up.
    Splash {
        seat: i32,
        rise: f64,
    },
    Vent,
    /// Steam off a vent or a dying fire, for so many seconds.
    Steam {
        seconds: f64,
    },
    /// Air boiling up through the sea for so many seconds at full, over a flooding deck or a
    /// deep gash.
    Bubbles {
        seconds: f64,
    },
    /// A puff where a falling body (`seat`) comes down: as hard as the ticks of stagger it cost.
    Dust {
        seat: i32,
    },
    Splinters,
    /// A deck's wreckage falling `radius` to the floor beneath it, `end` its half-extent.
    Chunks,
    /// A piece of wreckage thrown onto the sea.
    Flotsam {
        wreck: Piece,
    },
    Smoke,
    Belch,
    Cloud,
    Sift,
    /// The splinters a funnel's landing throws, as a burst.
    Debris,
    /// Loose gear sliding `toward` down the deck at `position`, `end` its half-extent, where
    /// the eye stands on it.
    Slide,
    Rain,
    /// The sheet of white water the iceberg throws up out of a stretch of its gash as it
    /// strikes, climbing `rise` metres over the sea at most.
    Strike {
        rise: f64,
    },
    /// Spray mist billowing up off a stretch of the gash, `rise` metres, and drifting off.
    Mist {
        rise: f64,
    },
    /// Foam lying on the sea along a stretch of the gash for so many seconds, thinning out,
    /// drifting `toward`.
    Froth {
        seconds: f64,
    },
    /// White water spurting up out of the gash after it struck, `rise` metres at most.
    Spurt {
        rise: f64,
    },
    /// The sea jetting in through a stretch of the gash numbered `source`, in a sheet along it,
    /// `rise` metres across the room it opens, falling `drop` on its way; `radius` how thick.
    Jet {
        rise: f64,
        drop: f64,
        source: i32,
    },
    /// The sea boiling up on a room's water over the stretch of the gash numbered `source`.
    Boil {
        source: i32,
    },
    /// A tear of the gash laid in her plating (`GashRents`).
    Rent,
    Well,
    /// A deck giving way throwing its planks up to rain on the open decks within `radius` round
    /// it (`DeckDebris`).
    Planks,
}

/// Which kind a cue is, with nothing it carries: what a cue's kind is matched against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Spray,
    Wash,
    Splash,
    Vent,
    Steam,
    Bubbles,
    Dust,
    Splinters,
    Chunks,
    Flotsam,
    Smoke,
    Belch,
    Cloud,
    Sift,
    Debris,
    Slide,
    Rain,
    Strike,
    Mist,
    Froth,
    Spurt,
    Jet,
    Boil,
    Rent,
    Well,
    Planks,
}

impl Kind {
    /// The name as C#'s `ToString().ToUpperInvariant()` has it.
    pub fn upper(self) -> String {
        format!("{self:?}").to_uppercase()
    }
}

impl What {
    pub fn kind(self) -> Kind {
        match self {
            What::Spray { .. } => Kind::Spray,
            What::Wash => Kind::Wash,
            What::Splash { .. } => Kind::Splash,
            What::Vent => Kind::Vent,
            What::Steam { .. } => Kind::Steam,
            What::Bubbles { .. } => Kind::Bubbles,
            What::Dust { .. } => Kind::Dust,
            What::Splinters => Kind::Splinters,
            What::Chunks => Kind::Chunks,
            What::Flotsam { .. } => Kind::Flotsam,
            What::Smoke => Kind::Smoke,
            What::Belch => Kind::Belch,
            What::Cloud => Kind::Cloud,
            What::Sift => Kind::Sift,
            What::Debris => Kind::Debris,
            What::Slide => Kind::Slide,
            What::Rain => Kind::Rain,
            What::Strike { .. } => Kind::Strike,
            What::Mist { .. } => Kind::Mist,
            What::Froth { .. } => Kind::Froth,
            What::Spurt { .. } => Kind::Spurt,
            What::Jet { .. } => Kind::Jet,
            What::Boil { .. } => Kind::Boil,
            What::Rent => Kind::Rent,
            What::Well => Kind::Well,
            What::Planks => Kind::Planks,
        }
    }
}

impl PartialEq<Kind> for What {
    fn eq(&self, kind: &Kind) -> bool {
        self.kind() == *kind
    }
}

/// Flotsam: a plank, a crate, a deck chair or a lifebelt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Piece {
    #[default]
    Plank,
    Crate,
    Chair,
    Lifebelt,
}

impl Piece {
    /// C#'s `(FxCue.Piece)(index % 4)`.
    pub fn of(index: i32) -> Piece {
        match index.rem_euclid(4) {
            0 => Piece::Plank,
            1 => Piece::Crate,
            2 => Piece::Chair,
            _ => Piece::Lifebelt,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FxCue {
    pub what: What,
    pub tick: i32,
    /// Ship-local: where it happens; for a line or a sheet, one end of it.
    pub position: Vec3,
    /// Ship-local: a line's or a sheet's other end, or its position again for a burst.
    pub end: Vec3,
    /// Ship-local and unit: the way it is thrown.
    pub toward: Vec3,
    /// 0…1; Dust, Splinters: as hard as a landing that cost so many ticks of stagger.
    pub strength: f64,
    /// Metres it spreads over round its position.
    pub radius: f64,
    /// Whether it happens on the sea: drawn on the world's sea plane under its position.
    pub on_sea: bool,
    /// The piece of her it plays on once she has parted (`fx_pieces::of`); -1 for its seat's,
    /// or else the one its point lies along.
    pub on: i32,
    /// Thrown inside her: lit by her own lamps alone, with none of the glow spray out under the
    /// sky keeps, so in a room gone dark it is dark too.
    pub inside: bool,
}

impl FxCue {
    pub fn new(what: What, tick: i32, at: Vec3) -> FxCue {
        FxCue {
            what,
            tick,
            position: at,
            end: at,
            toward: Vec3::UP,
            strength: 1.0,
            radius: 0.0,
            on_sea: false,
            on: -1,
            inside: false,
        }
    }

    pub fn kind(&self) -> Kind {
        self.what.kind()
    }

    /// The seat it happened to (a splash, a landing's dust), or -1.
    pub fn seat(&self) -> i32 {
        match self.what {
            What::Splash { seat, .. } | What::Dust { seat } => seat,
            _ => -1,
        }
    }

    pub fn describe(&self) -> String {
        let mut line = format!(
            "tick {} {} at {}",
            self.tick,
            self.kind().upper(),
            point(self.position)
        );
        if self.end != self.position {
            line += &format!(" to {}", point(self.end));
        }

        line + &format!(" strength {:.2}", self.strength)
    }
}

fn point(point: Vec3) -> String {
    format!("({:.2}, {:.2}, {:.2})", point.x, point.y, point.z)
}
