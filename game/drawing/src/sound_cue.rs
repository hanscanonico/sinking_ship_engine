//! One sound the match asks for on a tick (Unity's `AudioCue`, the Godot game's AudioCue):
//! what, whose, where in ship space, and how loud. `CuePlanner` makes them from snapshots,
//! events and her pose; the client plays them. A cue is presentation only (D12): nothing reads
//! it back.
//!
//! **Client glue.** Plain data for `shoal_audio`: `game/sound`'s `CueKind` and `Ground` carry
//! the same names (`CueKind::name`, `Ground::name`), so the client maps one onto the other by
//! name. A positional cue's `position` is in the space of the piece of her it is on (`piece`,
//! 0 for her whole or her first): set it in the world by that piece's pose
//! (`ShipPose::of_piece`) before handing it to the mixer; one not positional sounds in the
//! head.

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
    /// A lurch's telegraph: the horn, a second ahead of the swing.
    Horn,
    /// A deck giving way: as its collapse is telegraphed, and as it goes.
    Collapse,
    /// A swimmer's stroke through the water, where a walker's footfall would be.
    Stroke,
    /// A crate dragged along the deck as it slides, every so far it goes.
    Scrape,
    /// A crate coming down, or stopped short, or running into a brawler.
    Thud,
    /// A railing span breaking.
    Crack,
    /// The iceberg striking the hull: a boom through her plates, from the gash.
    Holed,
    /// Water starting to pour through an opening into a lower side.
    Pour,
    /// A prop taken in the hands, let go of, or knocked out of them.
    Grab,
    /// A bonus taken.
    BonusTaken,
    /// A Double life spent: a swimmer's cold meter filling again as it ran out.
    DoubleLifeSpent,
    /// A bonus aboard humming, kept up for as long as it lies there (`CuePlanner::hums`).
    Hum,
    /// The finder's ping toward the bonus aboard nearest the listener (BonusSeeker).
    Seek,
}

impl CueKind {
    /// The name as C#'s `ToString()` has it, and `game/sound`'s `CueKind` too.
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
        }
    }
}

/// What a footfall or a landing comes down on.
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
    /// The seat it comes from, or -1 for the ship and the match.
    pub seat: i32,
    /// Where a positional cue sounds from, in the space of the piece of her it is on (`piece`).
    pub position: Vec3,
    /// The piece of her the position is in the space of; 0 for her whole or her first.
    pub piece: i32,
    /// False for the listener's own body and for the match's stings: those sound in the head.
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

    /// The sound's name: its kind's, as `game/sound` and `shoal_audio`'s bank know it.
    pub fn sound(&self) -> &'static str {
        self.kind.name()
    }

    /// Where it sounds from, none for one in the head.
    pub fn at(&self) -> Option<Vec3> {
        self.positional.then_some(self.position)
    }

    /// One line for a log: tick, kind, seat, where it sounds and how loud.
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
