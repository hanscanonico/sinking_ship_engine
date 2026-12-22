//! What is asked of a seat each tick, for `watch::Watcher` and the tools (ADR 0020, 0054, 0140).

use sim::eye_clearance::{self, Clip, EyeRooms};
use sim::faces::{Faces, Up};
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::player_state::{PlayerBody, PlayerState};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::Arc;

/// On end: a shove or a step may leave feet a tick or two off, the next grounding settles them.
pub const OFF_FLOOR_TICKS: i32 = 15;

/// In x/z: her decks, ramps and shell merged: on her side, a seat stands on her shell.
pub fn hull_of(layout: &ShipLayout) -> Rect2 {
    let mut hull: Option<Rect2> = None;
    let sections = layout.structure.iter().flat_map(|s| &s.sections);
    let shell = sections.map(|s| {
        let beam = s.outline.iter().map(|p| p.x.abs()).fold(0.0, f64::max);
        Rect2::new(
            Vec2::new(s.x - s.length * 0.5, -beam),
            Vec2::new(s.length, 2.0 * beam),
        )
    });
    let areas = layout
        .platforms
        .iter()
        .map(|p| p.area)
        .chain(layout.ramps.iter().map(|r| r.area))
        .chain(shell);
    for area in areas {
        hull = Some(hull.map_or(area, |h| h.merge(area)));
    }
    hull.unwrap_or_default()
}

/// In x/z, 0 inside.
pub fn outside(hull: Rect2, pos: Vec3) -> f64 {
    let end = hull.end();
    let dx = (hull.position.x - pos.x).max(pos.x - end.x).max(0.0);
    let dz = (hull.position.y - pos.z).max(pos.z - end.y).max(0.0);
    dx.max(dz)
}

pub fn room(config: &MatchConfig, p: &PlayerState) -> String {
    let room = config.ship.room_at(p.pos, 0.5);
    if room >= 0 {
        config.ship.rooms[room as usize].name.clone()
    } else {
        "-".to_owned()
    }
}

pub fn place(config: &MatchConfig, p: &PlayerState) -> String {
    format!(
        "pos=({:.2},{:.2},{:.2}) piece={} surface={} room={}",
        p.pos.x,
        p.pos.y,
        p.pos.z,
        p.piece,
        p.surface,
        room(config, p)
    )
}

/// Metres a tick's move lies beyond `way` cut short or turned along a wall (ADR 0324).
pub fn beyond_its_way(moved: Vec2, way: Vec2) -> f64 {
    (moved.distance_to(way * 0.5) - way.length() * 0.5).max(0.0)
}

/// `MM:SS.t`.
pub fn clock(tick: i32) -> String {
    let s = tick / Ticks::RATE;
    let tenths = (tick % Ticks::RATE) * 10 / Ticks::RATE;
    format!("{:02}:{:02}.{tenths}", s / 60, s % 60)
}

pub fn off_floor(sim: &MatchSim, p: &PlayerState) -> Option<String> {
    let up = *sim.state.up.get(p.piece as usize)?;
    let faces = sim.pieces.borrow_mut().faces(p.piece);
    let surfaces = faces.borrow_mut().surfaces(up, None);
    let surfaces: &Surfaces = &surfaces.borrow();
    let mut framed = p.clone();
    if up != Up::Deck as i32 {
        Faces::into(&mut framed, up);
    }
    let feet = framed.pos;
    // Past `count()` are the crates' lids, which `height_at` reads too.
    if p.surface < 0 {
        return Some(format!("on no surface ({})", p.surface));
    }
    let height = surfaces.height_at(p.surface, feet);
    if (height - feet.y).abs() > 0.5 {
        return Some(format!(
            "feet {:.2} m off its surface {} (at {:.2}, up {up})",
            feet.y - height,
            p.surface,
            height
        ));
    }
    if surfaces.under(feet, 0.5, -1) == Surfaces::NONE {
        return Some(format!(
            "nothing under its feet (surface {}, up {up})",
            p.surface
        ));
    }
    None
}

/// A seat's eye in her solids.
#[derive(Clone, Debug)]
pub struct EyeHit {
    /// To group by: `up=N ramp 20 -> platform 46 "lower deck" (crawling)`.
    pub place: String,
    pub clip: Clip,
    /// In the frame's space.
    pub eye: Vec3,
    pub crawling: bool,
}

impl EyeHit {
    pub fn depth(&self) -> String {
        if self.clip.over_underside >= 0.0 {
            format!("{:.2} m through its underside", self.clip.over_underside)
        } else {
            format!(
                "{:.2} m under its underside, within the near plane",
                -self.clip.over_underside
            )
        }
    }
}

/// Each eye as high as the view may put it (`EyeRoom::eye_height`, ADR 0079), and on its way.
#[derive(Default)]
pub struct EyeCheck {
    rooms: EyeRooms,
    /// Per seat, the tick before: piece, frame, feet, and the eye's rise over them.
    last: BTreeMap<i32, (i32, i32, Vec3, f64)>,
}

/// Metres an eye is followed between ticks: more is a jump (carried, a fall), not a way drawn.
const FOLLOWED: f64 = 1.0;

impl EyeCheck {
    pub fn new() -> Self {
        EyeCheck::default()
    }

    /// Ask it of every seat every tick, so that it knows where each eye was.
    pub fn check(&mut self, sim: &MatchSim, p: &PlayerState) -> Option<EyeHit> {
        if p.is_out() || p.body != PlayerBody::Grounded || p.is_climbing() {
            self.last.remove(&p.seat);
            return None;
        }
        let up = sim.state.up.get(p.piece.max(0) as usize).copied()?.max(0);
        let faces = sim.pieces.borrow_mut().faces(p.piece);
        let layout = faces.borrow_mut().layout(up);
        let room = self.rooms.of(p.piece, up, &layout);
        let to_frame = Faces::to_frame(up);
        let pose = sim.pose().of_piece(p.piece);
        // The world's up in her piece's ship space, then in the seat's frame.
        let world_up = to_frame * (pose.transform.basis.transposed() * Vec3::UP);
        let feet = to_frame * p.pos;
        let rules = &sim.config.rules;
        // Her blockers as the sim stands them now: a fallen funnel's only to where it broke off.
        let surfaces = faces.borrow_mut().surfaces(up, None);
        let (eye, clip) = {
            let held = surfaces.borrow();
            let same = Arc::ptr_eq(held.layout(), &layout);
            let top_of = |blocker: usize, top: f64| {
                if same {
                    held.blocker_top(blocker)
                } else {
                    top
                }
            };
            // The highest the view puts it: its ease, and a crawler's eye, only ever lower.
            let height = room.eye_height_with(feet, rules.step_height, &top_of);
            let rise = eye_clearance::rise(world_up.y, height);
            let over = |feet: Vec3, rise: f64| Vec3::new(feet.x, feet.y + rise, feet.z);
            let now = over(feet, rise);
            let was = self.last.insert(p.seat, (p.piece, up, feet, rise));
            // From the tick before's, NEAR apart at most, at the lower of their two heights.
            let mut ways = vec![now];
            if let Some((piece, frame, stood, rose)) = was {
                let way = now.distance_to(over(stood, rose));
                if piece == p.piece && frame == up && way <= FOLLOWED {
                    let steps = (way / eye_clearance::NEAR).ceil() as usize;
                    let low = rise.min(rose);
                    ways = (1..=steps)
                        .map(|i| over(stood.lerp(feet, i as f64 / steps as f64), low))
                        .collect();
                    ways.push(now);
                }
            }
            ways.iter()
                .find_map(|&eye| room.clipped_with(eye, &top_of).map(|clip| (eye, clip)))?
        };
        let crawling = rules.height_at(&surfaces.borrow(), feet) < rules.body_height;
        let frame = if up == Up::Deck as i32 {
            String::new()
        } else {
            format!("up={up} ")
        };
        let place = format!(
            "{frame}{} -> {}{}",
            eye_clearance::surface_name(&layout, p.surface),
            clip.solid.name(&layout),
            if crawling { " (crawling)" } else { "" }
        );
        Some(EyeHit {
            place,
            clip,
            eye,
            crawling,
        })
    }
}
