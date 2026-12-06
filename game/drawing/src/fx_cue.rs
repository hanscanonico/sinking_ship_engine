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

/// Spray: white water thrown up where the sea meets a deck's edge. Wash: the white water along
/// the line where the sea crosses a deck, for this step. Splash: someone going into the sea.
/// Strike: the sheet of white water the iceberg throws up out of a stretch of its gash as it
/// strikes. Mist: spray mist billowing up off a stretch of the gash and drifting off. Froth:
/// foam lying on the sea along a stretch of the gash for a while, thinning out. Spurt: white
/// water spurting up out of the gash after it struck. Jet: the sea jetting in through a
/// stretch of the gash, in a sheet along it, across the room it opens; `rise` how far,
/// `radius` how thick. Boil: the sea boiling up on a room's water over the gash it comes in by,
/// along it. Bubbles: air boiling up through the sea for a while, over a flooding deck or a
/// deep gash. Planks: a deck giving way throwing its planks up to rain on the open decks within
/// `radius` round it (`DeckDebris`); Debris is the splinters a funnel's landing throws, as a
/// burst. Chunks: a deck's wreckage falling `radius` to the floor beneath it, `end` its
/// half-extent. Slide: loose gear sliding `toward` down the deck at `position`, `end` its
/// half-extent, where the eye stands on it. Rent: a tear of the gash laid in her plating
/// (`GashRents`). The rest are the Godot game's, not yet played.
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
    /// Flotsam: which piece of wreckage it is.
    pub wreck: Piece,
    pub what: Kind,
    pub tick: i32,
    /// Ship-local: where it happens; for a line or a sheet, one end of it.
    pub position: Vec3,
    /// Ship-local: a line's or a sheet's other end, or its position again for a burst.
    pub end: Vec3,
    /// Ship-local and unit: the way it is thrown; Froth: the way it drifts off.
    pub toward: Vec3,
    /// 0…1; Dust, Splinters: as hard as a landing that cost so many ticks of stagger.
    pub strength: f64,
    /// Metres it spreads over round its position.
    pub radius: f64,
    /// Strike, Mist, Spurt: how high over the sea its white water may climb, in metres.
    pub rise: f64,
    /// Jet: how far its water falls on its way across, to the room's floor or water, in metres.
    pub drop: f64,
    /// Jet, Boil: what it keeps coming out of, numbered by its planner.
    pub source: i32,
    /// Bubbles: seconds it keeps going at full. Froth: seconds it lies, thinning.
    pub seconds: f64,
    /// Splash: the seat that went in, or -1.
    pub seat: i32,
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
    pub fn new(what: Kind, tick: i32, at: Vec3) -> FxCue {
        FxCue {
            wreck: Piece::Plank,
            what,
            tick,
            position: at,
            end: at,
            toward: Vec3::UP,
            strength: 1.0,
            radius: 0.0,
            rise: 0.0,
            drop: 0.0,
            source: -1,
            seconds: 0.0,
            seat: -1,
            on_sea: false,
            on: -1,
            inside: false,
        }
    }

    pub fn describe(&self) -> String {
        let mut line = format!(
            "tick {} {} at {}",
            self.tick,
            self.what.upper(),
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
