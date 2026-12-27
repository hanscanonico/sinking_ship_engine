//! One sound the match asks for on a tick, played by `game/sound`.

use sim::vec3::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CueKind {
    Footstep,
    /// A shove winding up, and a jump's effort.
    Grunt,
    /// What a blow knocks out of the seat it lands on: `game/sound`'s own, made from its impact.
    Hurt,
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
    /// A crate coming down or stopped short, or a prop striking a brawler.
    Thud,
    Crack,
    /// The iceberg striking the hull.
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
    pub const ALL: [CueKind; 35] = [
        CueKind::Footstep,
        CueKind::Grunt,
        CueKind::Hurt,
        CueKind::Whoosh,
        CueKind::Impact,
        CueKind::Vault,
        CueKind::Fall,
        CueKind::Landing,
        CueKind::Splash,
        CueKind::WinSting,
        CueKind::LossSting,
        CueKind::Creak,
        CueKind::Groan,
        CueKind::Flood,
        CueKind::Horn,
        CueKind::Collapse,
        CueKind::Stroke,
        CueKind::Scrape,
        CueKind::Thud,
        CueKind::Crack,
        CueKind::Holed,
        CueKind::Pour,
        CueKind::Grab,
        CueKind::BonusTaken,
        CueKind::DoubleLifeSpent,
        CueKind::Hum,
        CueKind::Seek,
        CueKind::Glass,
        CueKind::PowerDown,
        CueKind::PowerUp,
        CueKind::Quench,
        CueKind::Gull,
        CueKind::Strain,
        CueKind::Burst,
        CueKind::Gate,
    ];

    /// As `soundkit.json` names it.
    pub fn key(self) -> &'static str {
        match self {
            CueKind::Footstep => "footstep",
            CueKind::Grunt => "grunt",
            CueKind::Hurt => "hurt",
            CueKind::Whoosh => "whoosh",
            CueKind::Impact => "impact",
            CueKind::Vault => "vault",
            CueKind::Fall => "fall",
            CueKind::Landing => "landing",
            CueKind::Splash => "splash",
            CueKind::WinSting => "win_sting",
            CueKind::LossSting => "loss_sting",
            CueKind::Creak => "creak",
            CueKind::Groan => "groan",
            CueKind::Flood => "flood",
            CueKind::Horn => "horn",
            CueKind::Collapse => "collapse",
            CueKind::Stroke => "stroke",
            CueKind::Scrape => "scrape",
            CueKind::Thud => "thud",
            CueKind::Crack => "crack",
            CueKind::Holed => "holed",
            CueKind::Pour => "pour",
            CueKind::Grab => "grab",
            CueKind::BonusTaken => "bonus_taken",
            CueKind::DoubleLifeSpent => "double_life_spent",
            CueKind::Hum => "hum",
            CueKind::Seek => "seek",
            CueKind::Glass => "glass",
            CueKind::PowerDown => "power_down",
            CueKind::PowerUp => "power_up",
            CueKind::Quench => "quench",
            CueKind::Gull => "gull",
            CueKind::Strain => "strain",
            CueKind::Burst => "burst",
            CueKind::Gate => "gate",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub enum Ground {
    /// Planks: the platforms.
    #[default]
    Wood,
    /// Every other surface: a stair, a crate's lid.
    Metal,
    /// Feet within `WET_ABOVE` of the water.
    Wet,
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

    pub fn describe(&self) -> String {
        let mut line = format!("tick {} {:?}", self.tick, self.kind);
        if self.seat >= 0 {
            line += &format!(" seat {}", self.seat);
        }

        if self.kind == CueKind::Footstep || self.kind == CueKind::Landing {
            line += &format!(" on {:?}", self.on);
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
