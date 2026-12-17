//! Her rooms as the mixer's spaces, and a sound as it comes through her to the ears (ADR 0176).

use drawing::room_sound::{Carried, RoomShape, Round};
use glam::Vec3;
use shoal_audio::{Space, REACH_MOST};

use crate::kit::CueKind;

/// Seconds from one room's answer to the next's.
pub const SPACE_RAMP: f32 = 0.35;

const SOUND_SPEED: f32 = 343.0;

/// Her deckhouses, and the sea, give a little back on deck.
pub const ON_DECK: Space = Space {
    level: 0.07,
    decay: 0.7,
    damping_hz: 4_500.0,
    reach: 0.09,
    size: 0.8,
};

/// Under water every way brings the sound back, dull.
pub const UNDER: Space = Space {
    level: 0.5,
    decay: 1.9,
    damping_hz: 900.0,
    reach: 0.03,
    size: 0.7,
};

/// A room's answer against the sound itself: a tiled closet's, and a saloon's under its carpet.
const LOUDEST: f32 = 0.6;
const QUIETEST: f32 = 0.16;
/// Square metres of open window at which a room answers at half its sound.
const HALF_AT: f32 = 5.0;
/// Cubic metres of a closet, and of a hall.
const CLOSET: f32 = 12.0;
const HALL: f32 = 1_500.0;

pub fn space_of(room: &RoomShape, water: f32) -> Space {
    let room = room.flooded(water);
    let volume = room.size.x * room.size.y * room.size.z;
    let hard = (1.0 - room.lining / 0.2).clamp(0.0, 1.0);
    Space {
        level: (0.5 * (HALF_AT / room.swallowed.max(0.1)).sqrt()).clamp(QUIETEST, LOUDEST),
        decay: room.decay().clamp(0.12, 5.0),
        damping_hz: 2_500.0 * (12_000.0f32 / 2_500.0).powf(hard),
        reach: (room.size.max_element() * 2.0 / SOUND_SPEED).min(REACH_MOST),
        size: ((volume / CLOSET).ln() / (HALL / CLOSET).ln()).clamp(0.0, 1.0),
    }
}

/// How much of the outside is kept out, 0 on deck to 1 deep in her, by the metres to the open air.
pub fn shelter(outside: Option<f32>) -> f32 {
    /// Just inside a door, and the metres at which the last of the outside is gone.
    const INSIDE: f32 = 0.5;
    const DEEP: f32 = 14.0;
    match outside {
        Some(far) if far <= 0.0 => 0.0,
        Some(far) => INSIDE + (1.0 - INSIDE) * (far / DEEP).min(1.0),
        None => 1.0,
    }
}

/// A sound where it seems to be, with what its way took from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrival {
    pub at: Vec3,
    /// Linear.
    pub gain: f32,
    pub hz: Option<f32>,
}

impl Arrival {
    pub fn straight(at: Vec3) -> Arrival {
        Arrival {
            at,
            gain: 1.0,
            hz: None,
        }
    }
}

/// What her plating lets through of a voice, and of her own frames working, which it carries.
const PLATING: (f32, f32) = (0.22, 380.0);
const FRAMES: (f32, f32) = (0.7, 1_800.0);
/// Each opening passed, a share; and the metres out of the straight that halve its band.
const OPENING: f32 = 0.85;
const BEND: f32 = 6.0;
const ROUND_A_CORNER_HZ: f32 = 14_000.0;
/// Metres from an opening within which the sound itself is placed more and more, not its opening.
const AT_THE_DOOR: f32 = 2.0;

/// Her own steel: heard through it, not round it.
fn structural(kind: CueKind) -> bool {
    matches!(
        kind,
        CueKind::Creak
            | CueKind::Groan
            | CueKind::Holed
            | CueKind::Collapse
            | CueKind::Crack
            | CueKind::Horn
    )
}

/// `world` takes a point of her space where it is drawn.
pub fn arrive(
    kind: CueKind,
    carried: Carried,
    ears: Vec3,
    source: Vec3,
    world: impl Fn(Vec3) -> Vec3,
) -> Arrival {
    let straight = ears.distance(source);
    let (gain, hz) = if structural(kind) { FRAMES } else { PLATING };
    let through = Arrival {
        at: source,
        gain,
        hz: Some(hz),
    };
    let Carried::Round(round) = carried else {
        return match carried {
            Carried::Straight => Arrival::straight(source),
            _ => through,
        };
    };
    let by = round_gain(&round);
    if by / round.far.max(1.0) < through.gain / straight.max(1.0) {
        return through;
    }
    let toward = world(round.toward) - ears;
    let share = (toward.length() / AT_THE_DOOR).min(1.0);
    let way = (source - ears)
        .normalize_or_zero()
        .lerp(toward.normalize_or_zero(), share)
        .normalize_or(Vec3::NEG_Z);
    let bend = (round.far - straight).max(0.0);
    let dulled = ROUND_A_CORNER_HZ * OPENING.powi(round.openings as i32 - 1) / (1.0 + bend / BEND);
    Arrival {
        at: ears + way * round.far,
        gain: by,
        hz: Some((dulled * (0.3 + 0.7 * round.open)).max(through.hz.unwrap_or(0.0))),
    }
}

fn round_gain(round: &Round) -> f32 {
    OPENING.powi(round.openings as i32) * (0.35 + 0.65 * round.open)
}
