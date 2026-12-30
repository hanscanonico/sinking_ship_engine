//! A particle cue in her ship space, played on the piece `fx_pieces::of` names.

use sim::ship_pose::ShipPose;
use sim::sim_event::SimEvent;
use sim::sinking::ship_fitting::ShipFitting;
use sim::vec3::Vec3;

/// Godot's kinds not yet played here (Vent, Smoke, Sift, Well) carry nothing; lengths in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Spray {
        rise: f64,
    },
    Wash,
    /// `seat` -1 for something not a body.
    Splash {
        seat: i32,
        rise: f64,
    },
    Vent,
    Steam {
        seconds: f64,
    },
    Bubbles {
        seconds: f64,
    },
    Dust {
        seat: i32,
    },
    Splinters,
    /// Falls `radius` to the floor beneath; `end` is its half-extent.
    Chunks,
    /// Thrown off her from `position` to `end`; `risen`, it comes up out of the sea at `end`.
    Flotsam {
        wreck: Piece,
        risen: bool,
    },
    Smoke,
    Belch,
    Cloud,
    Sift,
    Debris,
    /// Slides `toward`; `end` is its half-extent.
    Slide,
    Rain,
    Strike {
        rise: f64,
    },
    Mist {
        rise: f64,
    },
    /// Drifts `toward`.
    Froth {
        seconds: f64,
    },
    Spurt {
        rise: f64,
    },
    /// A sheet along the gash stretch `source`, `rise` across the room; `radius` its thickness.
    Jet {
        rise: f64,
        drop: f64,
        source: i32,
    },
    Boil {
        source: i32,
    },
    /// `GashRents`; blown open by what lay behind it, not cut by the ice.
    Rent {
        blown: bool,
    },
    Well,
    /// Rains on the open decks within `radius` (`DeckDebris`).
    Planks,
}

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
            What::Rent { .. } => Kind::Rent,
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
    /// Ship-local; for a line or a sheet, one end, `end` the other (itself for a burst).
    pub position: Vec3,
    pub end: Vec3,
    pub toward: Vec3,
    /// 0…1; Dust, Splinters: the ticks of stagger the landing cost.
    pub strength: f64,
    pub radius: f64,
    pub on_sea: bool,
    /// Her piece once parted (`fx_pieces::of`); -1 for its seat's, or the one its point lies along.
    pub on: i32,
    /// Lit by her own lamps alone, so dark in a room gone dark.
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

/// Unity's `MachineryPlanner` (C2).
pub trait MachineryCues {
    /// Her funnel's top, ship space.
    fn funnel(&self) -> Option<Vec3>;
    /// The funnel whose falling it coughs for already.
    fn funnel_fitting(&self) -> Option<&ShipFitting>;
    fn standing(&self, pose: &ShipPose, tick: i32) -> bool;
    fn plan(&mut self, from_tick: i32, tick: i32, events: &[SimEvent], cues: &mut Vec<FxCue>);
}
