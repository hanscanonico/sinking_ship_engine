//! One sound the match asks for on a tick; the client maps it to `game/sound` by name.

use sim::vec3::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CueKind {
    Footstep,
    Grunt,
    Whoosh,
    Impact,
    Vault,
    Fall,
    Landing,
    Splash,
    WinSting,
    LossSting,
    Creak,
    Groan,
    Flood,
    /// A lurch's telegraph, a second ahead of the swing.
    Horn,
    Collapse,
    Stroke,
    Scrape,
    Thud,
    Crack,
    Holed,
    Pour,
    Grab,
    BonusTaken,
    DoubleLifeSpent,
    /// Kept up for as long as the bonus lies aboard (`CuePlanner::hums`).
    Hum,
    /// BonusSeeker's ping toward the bonus nearest the listener.
    Seek,
    /// A pane of hers going.
    Glass,
    /// Her dynamos running down as her lights go.
    PowerDown,
    PowerUp,
    /// Water reaching a furnace's grate.
    Quench,
    /// The client's own, from where one flies (`gulls::Wheel::cries`).
    Gull,
    /// A room under pressure, before it bursts.
    Strain,
    Burst,
    /// A lift's gate starting open or shut, on metal; its doors of oak, on wood.
    Gate,
}

impl CueKind {
    /// As C#'s `ToString()` has it, and `game/sound`'s `CueKind` too.
    pub fn name(self) -> &'static str {
        match self {
            CueKind::Footstep => "Footstep",
            CueKind::Grunt => "Grunt",
            CueKind::Whoosh => "Whoosh",
            CueKind::Impact => "Impact",
            CueKind::Vault => "Vault",
            CueKind::Fall => "Fall",
            CueKind::Landing => "Landing",
            CueKind::Splash => "Splash",
            CueKind::WinSting => "WinSting",
            CueKind::LossSting => "LossSting",
            CueKind::Creak => "Creak",
            CueKind::Groan => "Groan",
            CueKind::Flood => "Flood",
            CueKind::Horn => "Horn",
            CueKind::Collapse => "Collapse",
            CueKind::Stroke => "Stroke",
            CueKind::Scrape => "Scrape",
            CueKind::Thud => "Thud",
            CueKind::Crack => "Crack",
            CueKind::Holed => "Holed",
            CueKind::Pour => "Pour",
            CueKind::Grab => "Grab",
            CueKind::BonusTaken => "BonusTaken",
            CueKind::DoubleLifeSpent => "DoubleLifeSpent",
            CueKind::Hum => "Hum",
            CueKind::Seek => "Seek",
            CueKind::Glass => "Glass",
            CueKind::PowerDown => "PowerDown",
            CueKind::PowerUp => "PowerUp",
            CueKind::Quench => "Quench",
            CueKind::Gull => "Gull",
            CueKind::Strain => "Strain",
            CueKind::Burst => "Burst",
            CueKind::Gate => "Gate",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Ground {
    #[default]
    Wood,
    Metal,
    Wet,
}

impl Ground {
    pub fn name(self) -> &'static str {
        match self {
            Ground::Wood => "Wood",
            Ground::Metal => "Metal",
            Ground::Wet => "Wet",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SoundCue {
    pub kind: CueKind,
    pub tick: i32,
    /// -1 for the ship and the match.
    pub seat: i32,
    /// In the space of `piece`, set by that piece's pose.
    pub position: Vec3,
    /// 0 for her whole or her first.
    pub piece: i32,
    /// False for the listener's own body and the match's stings: those sound in the head.
    pub positional: bool,
    /// Linear, 0…1, on top of the kind's own level.
    pub gain: f64,
    pub on: Ground,
    /// A fully charged shove's whoosh and impact: lower and louder than a tap's.
    pub heavy: bool,
}

impl SoundCue {
    pub fn new(kind: CueKind, tick: i32, seat: i32) -> SoundCue {
        SoundCue {
            kind,
            tick,
            seat,
            position: Vec3::ZERO,
            piece: 0,
            positional: false,
            gain: 1.0,
            on: Ground::Wood,
            heavy: false,
        }
    }

    /// As `game/sound` and `shoal_audio`'s bank know it.
    pub fn sound(&self) -> &'static str {
        self.kind.name()
    }

    pub fn describe(&self) -> String {
        let mut line = format!("tick {} {}", self.tick, self.kind.name());
        if self.seat >= 0 {
            line += &format!(" seat {}", self.seat);
        }

        if self.kind == CueKind::Footstep || self.kind == CueKind::Landing {
            line += &format!(" on {}", self.on.name());
        }

        if self.heavy {
            line += " heavy";
        }

        line += if self.positional {
            " positional"
        } else {
            " in the head"
        };
        line + &format!(" gain {:.2}", self.gain)
    }
}
