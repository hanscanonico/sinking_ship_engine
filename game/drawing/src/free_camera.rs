//! A detached view (an out seat's, a watcher's); world space, sim axes, yaw bow to starboard.

use crate::observer_camera;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::sink_scenario::SinkScenario;
use sim::sinking::sea_physics::SeaPhysics;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::f64::consts::PI;

/// Metres per second.
pub(crate) const SPEED: f64 = 8.0;
pub(crate) const CLIMB_SPEED: f64 = 6.0;

pub(crate) const PITCH_LIMIT_DEG: f64 = 80.0;

/// Metres: past the decks' edges and under her deepest; over the sea; over a sea's bottom.
pub(crate) const MARGIN: f64 = 20.0;
pub(crate) const CEILING: f64 = 40.0;
pub(crate) const BED_CLEARANCE: f64 = 1.0;

/// Whatever the seat it opens at, however deep it went down.
pub(crate) const SEA_CLEARANCE: f64 = 1.0;

pub(crate) const START_BACK: f64 = 6.0;
pub(crate) const START_RISE: f64 = 4.0;

/// As the observer camera frames her.
pub(crate) const FRAME_PITCH_DEG: f64 = 50.0;
pub(crate) const FRAME_DISTANCE: f64 = 24.0;

/// Per second.
pub(crate) const FOLLOW_RATE: f64 = 6.0;

const EPSILON: f64 = 1e-5;

/// C#'s `Math.IEEERemainder`.
pub(crate) fn ieee_remainder(x: f64, y: f64) -> f64 {
    x - (y * (x / y).round_ties_even())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeCamera {
    pub active: bool,

    pub following: bool,

    /// Yaw and pitch in radians.
    pub position: Vec3,
    pub yaw: f64,
    pub pitch: f64,

    /// Over the sea and nowhere else until set_bounds.
    pub low: Vec3,
    pub high: Vec3,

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
    pub fn toggle(&mut self, can_fly: bool) {
        self.active = can_fly && !self.active;
        self.following = self.following && self.active;
    }

    pub fn keep(&mut self, can_fly: bool) {
        self.active = self.active && can_fly;
        self.following = self.following && self.active;
    }

    /// Following, it goes on to trail the seat cycled to.
    pub(crate) fn leave(&mut self) {
        self.active = self.following;
    }

    /// The deck's ship-plane x along her and y across taken as the world's x and z.
    pub(crate) fn set_bounds(&mut self, deck: Rect2, bottom: f64) {
        let area = deck.grow(MARGIN);
        let end = area.end();
        self.low = Vec3::new(area.position.x, bottom, area.position.y);
        self.high = Vec3::new(end.x, CEILING, end.y);
    }

    pub fn floor_of(ship: &ShipLayout, sea: &SeaPhysics, scenario: Option<&SinkScenario>) -> f64 {
        let reach = Self::reach_of(ship.structure.as_deref(), sea.gone_depth);
        Self::floor_under(reach, scenario.map_or(0.0, |scenario| scenario.sea_depth))
    }

    /// Never over the surface; a depth of 0 or less is no bottom.
    pub(crate) fn floor_under(reach: f64, sea_depth: f64) -> f64 {
        let deepest = -(reach + MARGIN);
        if sea_depth <= 0.0 || sea_depth.is_nan() {
            return deepest;
        }

        deepest.max(BED_CLEARANCE - sea_depth).min(0.0)
    }

    /// The depth her highest point is let go at plus her sections' box diagonal, at most.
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

    /// Where a watcher's free camera opens, its box grown to hold it there.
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

    pub(crate) fn toggle_follow(&mut self, target: Vec3) {
        self.following = self.active && !self.following;
        self.offset = self.position - target;
    }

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

    /// Radians; right is toward starboard looking at her bow.
    pub fn turn(&mut self, right: f64, up: f64) {
        self.yaw = ieee_remainder(self.yaw + right, 2.0 * PI);
        self.pitch = limit(self.pitch + up);
    }

    /// `fly_move` right and back positive, as a stick; flown at all, it lets go of the seat.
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

/// Level whatever its pitch, so looking down never dives.
pub fn step(yaw: f64, fly_move: Vec2, rise: f64, delta: f64) -> Vec3 {
    let held = fly_move.limit_length(1.0);
    let ahead = crate::axes::ahead(yaw);
    let right = Vec3::new(-ahead.z, 0.0, ahead.x);
    let level = (right * held.x) - (ahead * held.y);
    ((level * SPEED) + Vec3::new(0.0, rise.clamp(-1.0, 1.0) * CLIMB_SPEED, 0.0)) * delta
}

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
