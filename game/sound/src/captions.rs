//! Sounds told in words for a player who cannot hear them (ADR 0187): what, and from where.

use crate::CueKind;
use glam::{Vec2, Vec3};

/// Seconds a line stays after its sound was last heard, the last of them going.
pub const STAYS: f64 = 2.5;
const GOES: f64 = 0.6;
pub const MOST: usize = 4;
/// Metres within which a sound is on the listener, with no side to it.
const HERE: f32 = 1.5;
/// Seconds the nearest of a kind keeps its line's place from one further off.
const HOLDS: f64 = 0.5;
/// Rise over run past which a sound is above or below rather than to a side.
const STEEP: f32 = 1.5;
/// Metres up or down within which it is on the listener's own deck: a neighbour's feet are.
const OWN_DECK: f32 = 2.0;

/// English, the key of its translation; `None` for a sound that says nothing worth reading.
pub fn words(kind: CueKind) -> Option<&'static str> {
    Some(match kind {
        CueKind::Footstep => "Footsteps",
        CueKind::Whoosh => "A shove swung",
        CueKind::Fall => "Someone falls",
        CueKind::Splash => "A splash",
        CueKind::Stroke => "Someone swimming",
        CueKind::Groan => "Her hull groans",
        CueKind::Flood => "Water rushes in",
        CueKind::Pour => "Water pours in",
        CueKind::Horn => "Her horn: a lurch is coming",
        CueKind::Collapse => "A deck collapses",
        CueKind::Crack => "She cracks",
        CueKind::Holed => "Her hull is holed",
        CueKind::Scrape => "Wreckage scrapes",
        CueKind::Thud => "Something heavy lands",
        CueKind::Glass => "Glass breaks",
        CueKind::Strain => "Her plates strain",
        CueKind::Burst => "A room bursts",
        CueKind::PowerDown => "Her lights fail",
        CueKind::PowerUp => "Her lights come back",
        CueKind::Quench => "A furnace is drowned",
        CueKind::DoubleLifeSpent => "A second life is spent",
        CueKind::Seek => "The finder pings",
        CueKind::Grunt
        | CueKind::Hurt
        | CueKind::Gull
        | CueKind::Impact
        | CueKind::BonusTaken
        | CueKind::Creak
        | CueKind::Vault
        | CueKind::Landing
        | CueKind::WinSting
        | CueKind::LossSting
        | CueKind::Grab
        | CueKind::Gate
        | CueKind::Hum => return None,
    })
}

/// Metres it is told from in the open; her own great sounds from anywhere.
fn reach(kind: CueKind) -> f32 {
    match kind {
        CueKind::Footstep => 4.0,
        CueKind::Whoosh => 6.0,
        CueKind::Stroke => 8.0,
        CueKind::Fall => 10.0,
        CueKind::Pour => 20.0,
        CueKind::Splash | CueKind::Flood | CueKind::Thud | CueKind::Strain => 25.0,
        CueKind::Scrape | CueKind::Glass | CueKind::Quench | CueKind::DoubleLifeSpent => 30.0,
        _ => f32::INFINITY,
    }
}

/// What the eyes tell as well once it is in view: told only from out of sight.
fn seen_says_it(kind: CueKind) -> bool {
    matches!(
        kind,
        CueKind::Footstep
            | CueKind::Whoosh
            | CueKind::Fall
            | CueKind::Stroke
            | CueKind::DoubleLifeSpent
    )
}

/// Radians from straight ahead within which a sound's maker is in view.
const IN_VIEW: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Here,
    Above,
    Below,
    /// Radians from straight ahead, to the right positive.
    Around(f32),
}

pub fn side(ears: Vec3, forward: Vec3, at: Vec3) -> Side {
    let to = at - ears;
    if to.length() < HERE {
        return Side::Here;
    }
    let flat = Vec2::new(to.x, to.z);
    if to.y.abs() > OWN_DECK && to.y.abs() > flat.length() * STEEP {
        return if to.y > 0.0 { Side::Above } else { Side::Below };
    }
    let ahead = Vec2::new(forward.x, forward.z).normalize_or(Vec2::NEG_Y);
    let right = Vec2::new(-ahead.y, ahead.x);
    Side::Around(flat.dot(right).atan2(flat.dot(ahead)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caption {
    pub words: &'static str,
    pub side: Side,
    /// 1 while fresh, down to 0 as it goes.
    pub shows: f32,
}

struct Line {
    kind: CueKind,
    at: Vec3,
    far: f32,
    heard: f64,
    placed: f64,
}

#[derive(Default)]
pub struct Captions {
    lines: Vec<Line>,
    clock: f64,
}

impl Captions {
    pub fn pass(&mut self, dt: f32) {
        self.clock += f64::from(dt);
        let now = self.clock;
        self.lines.retain(|line| now - line.heard < STAYS);
    }

    /// `carried`: the share of it its way to the ears left, 1 in the open.
    pub fn hear(&mut self, kind: CueKind, at: Vec3, ears: Vec3, carried: f32) {
        if words(kind).is_none() {
            return;
        }
        let far = at.distance(ears);
        if far > reach(kind) * carried.clamp(0.0, 1.0).sqrt() {
            return;
        }
        let now = self.clock;
        if let Some(line) = self.lines.iter_mut().find(|line| line.kind == kind) {
            if far <= line.far || now - line.placed > HOLDS {
                (line.at, line.far, line.placed) = (at, far, now);
            }
            line.heard = now;
            return;
        }
        if self.lines.len() == MOST {
            let stalest = (0..MOST)
                .min_by(|a, b| self.lines[*a].heard.total_cmp(&self.lines[*b].heard))
                .unwrap_or(0);
            self.lines.remove(stalest);
        }
        self.lines.push(Line {
            kind,
            at,
            far,
            heard: now,
            placed: now,
        });
    }

    /// In the order first heard, each side as the listener stands and faces now.
    pub fn shown(&self, ears: Vec3, forward: Vec3) -> Vec<Caption> {
        self.lines
            .iter()
            .filter_map(|line| {
                let left = STAYS - (self.clock - line.heard);
                let side = side(ears, forward, line.at);
                let in_view = matches!(side, Side::Around(angle) if angle.abs() < IN_VIEW);
                if in_view && seen_says_it(line.kind) {
                    return None;
                }
                Some(Caption {
                    words: words(line.kind)?,
                    side,
                    shows: (left / GOES).clamp(0.0, 1.0) as f32,
                })
            })
            .collect()
    }
}
