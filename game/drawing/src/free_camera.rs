//! The free camera (Unity's `FreeCamera`, the Godot game's FreeCamera): the one detached view
//! (D14) — a local seat's once it is out, and a watcher's — in place of a seat's eyes: turned by
//! the mouse and the right stick as the first-person look is, flown level along where it looks
//! by the move, up by the jump and down by the brace, frame by frame. Following, it trails the
//! seat watched at the offset it stood from it as it locked on, until flown by hand or let go.
//! It never touches the ship, and keeps inside a box round her decks, from under the sea to its
//! ceiling: it dives under her keel and follows her down, its floor under the deepest her hull
//! goes (`reach_of`), or over a shallower sea's bottom. Presentation only. Its state is in the
//! world, on the sim's axes, its yaw from her bow toward starboard and its pitch above the
//! horizon, as a seat's look is.

use crate::observer_camera;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::sink_scenario::SinkScenario;
use sim::sinking::sea_physics::SeaPhysics;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::f64::consts::PI;

/// How fast it flies level and climbs, in metres per second.
pub(crate) const SPEED: f64 = 8.0;
pub(crate) const CLIMB_SPEED: f64 = 6.0;

/// How far it may look up or down, short of straight.
pub(crate) const PITCH_LIMIT_DEG: f64 = 80.0;

/// How far past the decks' edges, and under the deepest her hull goes, it may fly; how high
/// over the sea; and how far over a sea's bottom it keeps, in metres.
pub(crate) const MARGIN: f64 = 20.0;
pub(crate) const CEILING: f64 = 40.0;
pub(crate) const BED_CLEARANCE: f64 = 1.0;

/// How far over the sea it opens (start), whatever the seat it opens at.
pub(crate) const SEA_CLEARANCE: f64 = 1.0;

/// Where it starts: this far behind and over the seat it was watching, looking at it.
pub(crate) const START_BACK: f64 = 6.0;
pub(crate) const START_RISE: f64 = 4.0;

/// How it frames the whole ship (frame_ship), as the observer camera does.
pub(crate) const FRAME_PITCH_DEG: f64 = 50.0;
pub(crate) const FRAME_DISTANCE: f64 = 24.0;

/// How quickly following closes on where it trails the seat, per second.
pub(crate) const FOLLOW_RATE: f64 = 6.0;

const EPSILON: f64 = 1e-5;

/// C#'s `Math.IEEERemainder`.
pub(crate) fn ieee_remainder(x: f64, y: f64) -> f64 {
    x - (y * (x / y).round_ties_even())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeCamera {
    /// Whether the view is the free camera rather than a seat's eyes.
    pub active: bool,

    /// Whether it trails the seat watched (toggle_follow).
    pub following: bool,

    /// Where it is in the world, on the sim's axes, and its yaw and pitch, in radians.
    pub position: Vec3,
    pub yaw: f64,
    pub pitch: f64,

    /// The world box it keeps inside: over the sea and nowhere else until set_bounds.
    pub low: Vec3,
    pub high: Vec3,

    /// Where it stands from the seat it follows, in the world.
    offset: Vec3,
}

impl Default for FreeCamera {
    fn default() -> Self {
        FreeCamera {
            active: false,
            following: false,
            position: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            low: Vec3::new(-1e6, SEA_CLEARANCE, -1e6),
            high: Vec3::new(1e6, 1e6, 1e6),
            offset: Vec3::ZERO,
        }
    }
}

impl FreeCamera {
    /// Switches between the free camera and a seat's eyes while it may fly; never otherwise.
    pub fn toggle(&mut self, can_fly: bool) {
        self.active = can_fly && !self.active;
        self.following = self.following && self.active;
    }

    /// Back to a seat's eyes once it may no longer fly.
    pub fn keep(&mut self, can_fly: bool) {
        self.active = self.active && can_fly;
        self.following = self.following && self.active;
    }

    /// Back to a seat's eyes, the view cycled to another seat — unless it follows, when it goes
    /// on to trail the seat cycled to.
    pub(crate) fn leave(&mut self) {
        self.active = self.following;
    }

    /// Keeps it within MARGIN of a deck — every platform's area in the ship plane, x along her
    /// and y across, taken as the world's x and z — between a floor in the world (floor_of) and
    /// the ceiling.
    pub(crate) fn set_bounds(&mut self, deck: Rect2, bottom: f64) {
        let area = deck.grow(MARGIN);
        let end = area.end();
        self.low = Vec3::new(area.position.x, bottom, area.position.y);
        self.high = Vec3::new(end.x, CEILING, end.y);
    }

    /// Its floor in the world round a ship sinking in a scenario's sea.
    pub fn floor_of(ship: &ShipLayout, sea: &SeaPhysics, scenario: Option<&SinkScenario>) -> f64 {
        let reach = Self::reach_of(ship.structure.as_deref(), sea.gone_depth);
        Self::floor_under(reach, scenario.map_or(0.0, |scenario| scenario.sea_depth))
    }

    /// How low it may go, in the world, round a hull that goes so many metres under the sea
    /// where the sea is so deep: MARGIN under the deepest she goes, or BED_CLEARANCE over a
    /// shallower bottom — never over the surface. A depth of 0 or less is no bottom.
    pub(crate) fn floor_under(reach: f64, sea_depth: f64) -> f64 {
        let deepest = -(reach + MARGIN);
        if sea_depth <= 0.0 || sea_depth.is_nan() {
            return deepest;
        }

        deepest.max(BED_CLEARANCE - sea_depth).min(0.0)
    }

    /// How far under the sea the lowest point of a structure's hull can stand while the physics
    /// follows her sinking: the depth her highest point is let go at and, under it, no more
    /// than the diagonal of the box her sections fill. 0 for a ship without a structure.
    pub(crate) fn reach_of(structure: Option<&ShipStructure>, gone_depth: f64) -> f64 {
        let Some(structure) = structure.filter(|structure| !structure.sections.is_empty()) else {
            return 0.0;
        };

        let mut low = Vec3::INF;
        let mut high = -Vec3::INF;
        for section in &structure.sections {
            low.x = low.x.min(section.x - (section.length * 0.5));
            high.x = high.x.max(section.x + (section.length * 0.5));
            for point in &section.outline {
                low.y = low.y.min(point.y);
                low.z = low.z.min(point.x);
                high.y = high.y.max(point.y);
                high.z = high.z.max(point.x);
            }
        }

        gone_depth + (high - low).length()
    }

    /// Stands it behind and over a target — whose view looks along a direction in the world —
    /// looking at it; at least SEA_CLEARANCE over the sea, however deep the seat went down.
    pub fn start(&mut self, target: Vec3, ahead: Vec3) {
        let level = Vec3::new(ahead.x, 0.0, ahead.z);
        let level = if level.length() < EPSILON {
            Vec3::new(0.0, 0.0, -1.0)
        } else {
            level.normalized()
        };
        let at = target - (level * START_BACK) + Vec3::new(0.0, START_RISE, 0.0);
        let at = Vec3::new(at.x, at.y.max(SEA_CLEARANCE), at.z);
        self.position = clamped(at, self.low, self.high);
        let to = target - self.position;
        if to.length() >= EPSILON {
            self.yaw = to.z.atan2(to.x);
            self.pitch = limit(to.y.atan2(((to.x * to.x) + (to.z * to.z)).sqrt()));
        }
    }

    /// Stands it over the sea off her starboard side, looking down at the middle of a deck from
    /// far enough off to frame her whole, its box grown to hold it there: where a watcher's free
    /// camera opens.
    pub(crate) fn frame_ship(&mut self, deck: Rect2) {
        let long_hull = deck.size.x > FRAME_DISTANCE * observer_camera::LONG_HULL;
        let distance = if long_hull {
            deck.size.x * observer_camera::LONG_HULL_DISTANCE
        } else {
            FRAME_DISTANCE
        };
        let down = FRAME_PITCH_DEG * PI / 180.0;
        let middle = deck.get_center();
        self.position = Vec3::new(
            middle.x,
            down.sin() * distance,
            middle.y + (down.cos() * distance),
        );
        self.low = self.low.min(self.position);
        self.high = self.high.max(self.position);
        self.yaw = -PI * 0.5;
        self.pitch = -down;
        self.following = false;
    }

    /// Starts trailing a target at the offset it stands from it now; or, following already,
    /// lets go. Only the free camera follows.
    pub(crate) fn toggle_follow(&mut self, target: Vec3) {
        self.following = self.active && !self.following;
        self.offset = self.position - target;
    }

    /// Drawn toward where it keeps its offset from a target while it follows.
    pub fn trail(&mut self, target: Vec3, delta: f64) {
        if self.following {
            let weight = (FOLLOW_RATE * delta).clamp(0.0, 1.0);
            self.position = clamped(
                self.position.lerp(target + self.offset, weight),
                self.low,
                self.high,
            );
        }
    }

    /// Turns it by so many radians right — toward starboard looking at her bow — and up.
    pub fn turn(&mut self, right: f64, up: f64) {
        self.yaw = ieee_remainder(self.yaw + right, 2.0 * PI);
        self.pitch = limit(self.pitch + up);
    }

    /// Flies it by a move — right and back positive, as a stick — and a rise, up positive, held
    /// for so many seconds: flown at all, it lets go of the seat it follows.
    pub fn fly(&mut self, fly_move: Vec2, rise: f64, delta: f64) {
        if fly_move.length() >= EPSILON || rise.abs() >= EPSILON {
            self.following = false;
        }

        self.position = clamped(
            self.position + step(self.yaw, fly_move, rise, delta),
            self.low,
            self.high,
        );
    }
}

/// How far a move and a rise carry it in so many seconds looking along a yaw: level whatever
/// its pitch, so looking down never dives.
pub fn step(yaw: f64, fly_move: Vec2, rise: f64, delta: f64) -> Vec3 {
    let held = fly_move.limit_length(1.0);
    let ahead = crate::axes::ahead(yaw);
    let right = Vec3::new(-ahead.z, 0.0, ahead.x);
    let level = (right * held.x) - (ahead * held.y);
    ((level * SPEED) + Vec3::new(0.0, rise.clamp(-1.0, 1.0) * CLIMB_SPEED, 0.0)) * delta
}

/// A point held inside a box.
pub(crate) fn clamped(at: Vec3, low: Vec3, high: Vec3) -> Vec3 {
    at.max(low).min(high)
}

fn limit(angle: f64) -> f64 {
    let limit = PITCH_LIMIT_DEG * PI / 180.0;
    angle.clamp(-limit, limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observer_camera::tests::{deck, CLOSE};
    use sim::sinking::hull_section::HullSection;

    #[test]
    fn the_free_camera_flies_level_along_its_look_and_climbs_by_the_rise() {
        // Looking at her bow: forward is +x, right is starboard, +z.
        let ahead = step(0.0, Vec2::new(0.0, -1.0), 0.0, 0.5);
        assert!((ahead.x - SPEED * 0.5).abs() < CLOSE);
        assert!(ahead.z.abs() < CLOSE);
        let right = step(0.0, Vec2::new(1.0, 0.0), 0.0, 1.0);
        assert!((right.z - SPEED).abs() < CLOSE, "right is to starboard");
        let back = step(PI * 0.5, Vec2::new(1.0, 1.0), 0.0, 1.0);
        assert!((Vec3::new(back.x, 0.0, back.z).length() - SPEED).abs() < 1e-9);
        assert!(back.z < 0.0);
        let up = step(0.0, Vec2::new(0.0, 0.0), 3.0, 1.0);
        assert_eq!(up, Vec3::new(0.0, CLIMB_SPEED, 0.0), "the rise held to one");
    }

    #[test]
    fn the_free_camera_keeps_inside_its_box_round_her_decks() {
        let mut free = FreeCamera::default();
        free.set_bounds(deck(), -30.0);
        assert_eq!(free.low, Vec3::new(-40.0, -30.0, -25.0));
        assert_eq!(free.high, Vec3::new(40.0, CEILING, 25.0));
        free.position = Vec3::ZERO;
        free.fly(Vec2::new(0.0, 0.0), -1.0, 100.0);
        assert_eq!(free.position.y, -30.0, "down to its floor and no lower");
    }

    #[test]
    fn the_free_camera_turns_and_holds_its_pitch_short_of_straight() {
        let mut free = FreeCamera::default();
        free.turn(0.25, 0.1);
        assert!((free.yaw - 0.25).abs() < CLOSE);
        assert!((free.pitch - 0.1).abs() < CLOSE);
        free.turn(PI * 2.0, 10.0);
        assert!((free.yaw - 0.25).abs() < 1e-9, "wrapped round");
        assert!((free.pitch - PITCH_LIMIT_DEG.to_radians()).abs() < CLOSE);
    }

    #[test]
    fn the_free_camera_starts_behind_and_over_the_seat_looking_at_it() {
        let mut free = FreeCamera::default();
        free.start(Vec3::new(5.0, 3.0, 1.0), Vec3::new(1.0, -0.4, 0.0));
        assert!((free.position.x - (5.0 - START_BACK)).abs() < CLOSE);
        assert!((free.position.y - (3.0 + START_RISE)).abs() < CLOSE);
        assert!(free.yaw.abs() < CLOSE, "looking the way it looked");
        assert!(free.pitch < 0.0, "down at it");
        free.start(Vec3::new(0.0, -10.0, 0.0), Vec3::new(0.0, 0.0, 1.0));
        assert_eq!(
            free.position.y, SEA_CLEARANCE,
            "over the sea whatever the seat"
        );
    }

    #[test]
    fn the_free_camera_toggles_only_while_it_may_fly_and_follows_until_flown() {
        let mut free = FreeCamera::default();
        free.toggle(false);
        assert!(!free.active, "never while the local seat plays");
        free.toggle(true);
        assert!(free.active);
        free.position = Vec3::new(0.0, 5.0, 0.0);
        free.toggle_follow(Vec3::new(0.0, 2.0, 3.0));
        assert!(free.following);
        free.trail(Vec3::new(10.0, 2.0, 3.0), 1.0);
        assert_eq!(
            free.position,
            Vec3::new(10.0, 5.0, 0.0),
            "kept at its offset"
        );
        free.turn(0.3, 0.0);
        assert!(free.following, "turning never lets go");
        free.leave();
        assert!(free.active, "following, it goes on to the seat cycled to");
        free.fly(Vec2::new(1.0, 0.0), 0.0, 0.1);
        assert!(!free.following, "flown, it lets go");
        free.leave();
        assert!(
            !free.active,
            "not following, a switch of seat is back to the eyes"
        );
        free.toggle(true);
        free.keep(false);
        assert!(!free.active, "the match over, back to the eyes");
    }

    #[test]
    fn a_watchers_free_camera_opens_framing_the_whole_ship_from_her_starboard_side() {
        let mut free = FreeCamera::default();
        free.frame_ship(deck());
        let down = FRAME_PITCH_DEG.to_radians();
        assert!(free.position.x.abs() < CLOSE);
        assert!((free.position.y - down.sin() * FRAME_DISTANCE).abs() < CLOSE);
        assert!((free.position.z - down.cos() * FRAME_DISTANCE).abs() < CLOSE);
        assert_eq!(free.yaw, -PI * 0.5, "looking to port");
        assert!((free.pitch + down).abs() < CLOSE);
    }

    #[test]
    fn the_free_cameras_floor_is_under_her_deepest_or_over_the_bottom() {
        assert_eq!(FreeCamera::floor_under(50.0, 0.0), -70.0);
        assert_eq!(FreeCamera::floor_under(50.0, 30.0), -29.0);
        assert_eq!(FreeCamera::floor_under(50.0, 4000.0), -70.0);
        assert_eq!(
            FreeCamera::floor_under(0.0, 0.5),
            0.0,
            "never over the surface"
        );
        assert_eq!(FreeCamera::reach_of(None, 10.0), 0.0);
        let mut ship = ShipStructure::default();
        ship.sections.push(HullSection {
            x: 0.0,
            length: 30.0,
            outline: vec![Vec2::new(-4.0, -6.0), Vec2::new(4.0, 6.0)],
        });
        let reach = 10.0 + ((30.0f64 * 30.0) + (12.0 * 12.0) + (8.0 * 8.0)).sqrt();
        assert!((FreeCamera::reach_of(Some(&ship), 10.0) - reach).abs() < CLOSE);
    }
}
