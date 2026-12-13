//! The first-person HUD's marks that move with the eye; none shows through a wall.

use crate::figure_look;
use crate::pose_parts;
use glam::{Vec2, Vec3, Vec4};
use sim::brawl_rules::BrawlRules;
use sim::faces::Up;
use sim::grab_reach::{GrabReach, Pressed};
use sim::hang_holds::HangHolds;
use sim::match_config::MatchConfig;
use sim::match_state::MatchState;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::seat_rules::SeatRules;
use sim::ship_pose::ShipPose;
use sim::sim_math::SimMath;
use sim::snapshot_field::{field, Snapshot};
use sim::surfaces::Surfaces;
use sim::vec2::Vec2 as SimVec2;
use sim::vec3::Vec3 as SimVec3;
use std::f32::consts::PI;
use std::sync::Arc;

/// Metres.
pub const CHEVRON_RANGE: f64 = 15.0;
pub const CHEVRON_LIFT: f32 = 0.5;

/// Size at the range's end; fades out past FADE_FROM of the range.
pub const FAR_SCALE: f32 = 0.65;
pub const FADE_FROM: f32 = 0.8;

/// Pixels from the top, so its name clears the clock.
pub const CHEVRON_TOP: f32 = 90.0;
pub const RING_RADIUS: f32 = 13.0;
pub const RING_WIDTH: f32 = 3.0;

/// Pixels.
pub(crate) const WEDGE_DEEP: f32 = 90.0;
pub(crate) const WEDGE_WIDE: f32 = 120.0;

/// Share of the cold meter under which the ring is freezing's colour (MatchHud.ColdLow).
pub const COLD_LOW: f64 = 0.35;

pub const INK: Vec4 = Vec4::new(0.06, 0.09, 0.13, 0.9);
pub const STAMINA: Vec4 = Vec4::new(0.55, 0.9, 0.45, 1.0);
pub const EXHAUSTED: Vec4 = Vec4::new(0.95, 0.3, 0.25, 1.0);
pub const WARM: Vec4 = Vec4::new(1.0, 0.77, 0.48, 1.0);
pub const FREEZING: Vec4 = Vec4::new(0.62, 0.85, 1.0, 1.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: Vec2,
    pub shrink: f32,
    pub alpha: f32,
    pub colour: Vec4,
    pub share: f32,
    pub fill: Vec4,
    pub seat: i32,
    pub distance: f64,
}

impl Mark {
    pub fn chevron(&self) -> [Vec2; 3] {
        [
            self.at + (Vec2::new(-9.0, -6.0) * self.shrink),
            self.at + (Vec2::new(9.0, -6.0) * self.shrink),
            self.at + (Vec2::new(0.0, 5.0) * self.shrink),
        ]
    }

    /// Its filled arc runs from the top (-90°) clockwise round `share` of it.
    pub fn radius(&self) -> f32 {
        RING_RADIUS * self.shrink
    }

    /// Where its name's middle stands, and its font size.
    pub fn name_at(&self) -> (Vec2, f32) {
        (
            Vec2::new(self.at.x, self.at.y - self.radius() - 30.0),
            18.0 * self.shrink,
        )
    }
}

pub fn colour_of(seat: i32) -> Vec4 {
    let count = figure_look::COLOURS.len() as i32;
    figure_look::COLOURS[seat.rem_euclid(count) as usize]
}

/// A shove coming from outside the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wedge {
    /// Radians from the look, toward starboard positive.
    pub bearing: f32,
    pub colour: Vec4,
}

impl Wedge {
    /// Its corners and the edge it stands on: a side while beside, the bottom once behind.
    pub fn shape(&self, screen: Vec2) -> ([Vec2; 3], [Vec2; 2]) {
        let side = self.bearing.abs();
        let middle = screen * 0.5;
        let (root, outward) = if side < PI * 0.75 {
            let right = self.bearing > 0.0;
            let along = crate::seat_figure::inverse_lerp(PI * 0.25, PI * 0.75, side);
            let y = middle.y + ((screen.y - (WEDGE_WIDE * 0.5)) - middle.y) * along;
            if right {
                (Vec2::new(screen.x, y), Vec2::X)
            } else {
                (Vec2::new(0.0, y), -Vec2::X)
            }
        } else {
            let behind = crate::seat_figure::inverse_lerp(PI * 0.75, PI, side);
            let x = middle.x + (self.bearing.signum() * (1.0 - behind) * screen.x * 0.3);
            (Vec2::new(x, screen.y), Vec2::Y)
        };

        let across = Vec2::new(-outward.y, outward.x) * (WEDGE_WIDE * 0.5);
        let edge = [root + across, root - across];
        ([edge[0], edge[1], root - (outward * WEDGE_DEEP)], edge)
    }
}

/// Under the crosshair; the hands' prompts are ADR 0106's.
#[derive(Clone, Debug)]
pub enum Prompt {
    None,
    Climb,
    /// For the client's words (HudText.Grab).
    Grab(Pressed),
    Scramble,
    Catch,
    LetGo,
}

/// Nearest last so it draws over; sight is asked of `surfaces` only while she is whole.
pub fn chevrons(
    seats: &[Arc<Snapshot>],
    eyes: i32,
    pose: &Arc<ShipPose>,
    surfaces: &Surfaces,
    rules: &BrawlRules,
    screen: Vec2,
    project: impl Fn(Vec3) -> Option<Vec2>,
) -> Vec<Mark> {
    let me = &seats[eyes as usize];
    let mine = field(me, "pos").as_vec3();
    let eye = SimVec3::new(0.0, crate::eye::EYE_HEIGHT as f64, 0.0);
    let whole = pose_parts::whole(pose);
    let mut shown = Vec::new();
    for entry in seats {
        let seat = field(entry, "seat").as_i32();
        if seat == eyes || field(entry, "out").as_bool() {
            continue;
        }

        let theirs = field(entry, "pos").as_vec3();
        let distance = mine.distance_to(theirs);
        if distance > CHEVRON_RANGE
            || (whole && !surfaces.line_of_sight(mine + eye, theirs + eye, pose))
        {
            continue;
        }

        let piece = pose.of_piece(field(entry, "piece").as_i32());
        let head = piece.transform * (theirs + SimVec3::new(0.0, rules.body_height, 0.0));
        let over = crate::axes::point(head) + (Vec3::Y * CHEVRON_LIFT);
        let Some(at) = project(over) else {
            continue;
        };

        if at.x < -40.0 || at.x > screen.x + 40.0 || at.y > screen.y {
            continue;
        }

        let far = (distance / CHEVRON_RANGE) as f32;
        let swimming =
            PlayerBody::from_i32(field(entry, "state").as_i32()) == Some(PlayerBody::Swimming);
        let share = if swimming {
            field(entry, "cold").as_f64() / rules.cold_meter
        } else {
            field(entry, "stamina").as_f64() / rules.stamina_max
        };
        let fill = if swimming {
            if share < COLD_LOW {
                FREEZING
            } else {
                WARM
            }
        } else if field(entry, "exhausted").as_bool() {
            EXHAUSTED
        } else {
            STAMINA
        };
        let fade = crate::seat_figure::inverse_lerp(FADE_FROM, 1.0, far);
        shown.push(Mark {
            at: Vec2::new(at.x, at.y.max(CHEVRON_TOP)),
            shrink: 1.0 + (FAR_SCALE - 1.0) * far.clamp(0.0, 1.0),
            alpha: 1.0 - (fade * fade * (3.0 - 2.0 * fade)),
            colour: colour_of(seat),
            share: share.clamp(0.0, 1.0) as f32,
            fill,
            seat,
            distance,
        });
    }

    shown.sort_by(|a, b| b.distance.total_cmp(&a.distance));
    shown
}

/// Each shove out of view that could land before its active window ends, on the same level.
pub fn wedges(
    rules: &BrawlRules,
    seats: &[Arc<Snapshot>],
    eyes: i32,
    yaw: f64,
    fov_deg: f64,
) -> Vec<Wedge> {
    let reach = rules.shove_reach + (rules.walk_speed * (rules.shove_windup + rules.shove_active));
    let half_view = fov_deg * 0.5 * std::f64::consts::PI / 180.0;
    let mine = field(&seats[eyes as usize], "pos").as_vec3();
    let mut wedges = Vec::new();
    for entry in seats {
        let seat = field(entry, "seat").as_i32();
        let action = PlayerAction::from_i32(field(entry, "action").as_i32());
        if seat == eyes
            || field(entry, "out").as_bool()
            || matches!(
                action,
                Some(PlayerAction::Idle) | Some(PlayerAction::Recovery)
            )
        {
            continue;
        }

        let theirs = field(entry, "pos").as_vec3();
        let dx = theirs.x - mine.x;
        let dz = theirs.z - mine.z;
        if ((dx * dx) + (dz * dz)).sqrt() - (rules.body_radius * 2.0) > reach
            || (theirs.y - mine.y).abs() >= rules.body_height
        {
            continue;
        }

        let bearing = SimMath::angle_difference(yaw, SimMath::atan2(dz, dx));
        if bearing.abs() <= half_view {
            continue;
        }

        wedges.push(Wedge {
            bearing: bearing as f32,
            colour: colour_of(seat),
        });
    }

    wedges
}

/// `reach` is made once and kept.
pub fn prompt(
    config: &MatchConfig,
    snapshot: &Snapshot,
    me: &Snapshot,
    pose: &Arc<ShipPose>,
    yaw: f64,
    surfaces: &Surfaces,
    reach: &mut Option<GrabReach>,
) -> Prompt {
    if !pose_parts::whole(pose)
        || field(me, "piece").as_i32() != 0
        || field(me, "stagger").as_i32() > 0
    {
        return Prompt::None;
    }

    let seat = field(me, "seat").as_i32();
    if PlayerBody::from_i32(field(me, "state").as_i32()) == Some(PlayerBody::Swimming) {
        if field(me, "climb").as_i32() > 0 {
            return Prompt::None;
        }

        let rules = SeatRules::in_snapshot(
            snapshot,
            seat,
            &config.ship,
            &config.rules,
            config.bonus_rules.as_ref(),
            None,
        );
        let toward = SimVec2::new(yaw.cos(), yaw.sin());
        let climb = surfaces.climb_out(
            field(me, "pos").as_vec3(),
            toward,
            pose,
            &config.rules,
            rules.climb_reach,
        );
        return if climb.is_some() {
            Prompt::Climb
        } else {
            Prompt::None
        };
    }

    if let Some(hands) = hands(config, snapshot, me, pose, surfaces) {
        return hands;
    }

    let reach = reach.get_or_insert_with(|| {
        GrabReach::new(
            Arc::clone(&config.ship),
            Arc::clone(&config.rules),
            config.bonus_rules.clone(),
        )
    });
    Prompt::Grab(reach.would_press(snapshot, seat, surfaces))
}

/// As the sim has it (ADR 0106).
fn hands(
    config: &MatchConfig,
    snapshot: &Snapshot,
    me: &Snapshot,
    pose: &Arc<ShipPose>,
    surfaces: &Surfaces,
) -> Option<Prompt> {
    let rules = &config.rules;
    if !rules.scramble_and_hang || MatchState::up_of(snapshot, me) != Up::Deck as i32 {
        return None;
    }

    if field(me, "hang").as_i32() != 0 {
        return Some(Prompt::LetGo);
    }

    let seat = field(me, "seat").as_i32();
    let seat_rules = SeatRules::in_snapshot(
        snapshot,
        seat,
        &config.ship,
        rules,
        config.bonus_rules.as_ref(),
        None,
    );
    let pos = field(me, "pos").as_vec3();
    let vel = field(me, "vel").as_vec3();
    let body = PlayerBody::from_i32(field(me, "state").as_i32());
    let surface = field(me, "surface").as_i32();
    let depth = if surface != Surfaces::NONE && surfaces.wet(pos, pose) {
        pose.water_height(pos) - surfaces.height_at(surface, pos)
    } else {
        0.0
    };
    let slope = pose.slope_deg();
    let band = body == Some(PlayerBody::Grounded)
        && slope > rules.wet_angle(seat_rules.stand_limit_deg, depth)
        && slope <= rules.wet_angle(rules.brace_holds_to, depth);
    let aloft =
        body == Some(PlayerBody::Airborne) && !(field(me, "jumped").as_bool() && vel.y > 0.0);
    if field(me, "exhausted").as_bool() {
        return None;
    }

    let sliding = band && SimVec2::new(vel.x, vel.z).length() >= rules.hang_slide;
    if (aloft || sliding)
        && HangHolds::find(surfaces, rules, pos, rules.height_at(surfaces, pos), aloft) != 0
    {
        return Some(Prompt::Catch);
    }

    if band {
        return Some(Prompt::Scramble);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::player_state::PlayerState;

    fn seated(seat: i32, pos: SimVec3, action: PlayerAction) -> Arc<Snapshot> {
        let mut player = PlayerState::new(seat);
        player.pos = pos;
        player.action = action;
        Arc::new(player.to_dict())
    }

    #[test]
    fn a_shove_coming_from_beside_or_behind_gets_a_wedge_on_its_side() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
        let rules = BrawlRules::load_default(root).expect("the rules");
        let seats = vec![
            seated(0, SimVec3::ZERO, PlayerAction::Idle),
            seated(1, SimVec3::new(0.0, 0.0, 1.0), PlayerAction::Windup),
            seated(2, SimVec3::new(-1.0, 0.0, 0.0), PlayerAction::Charge),
            seated(3, SimVec3::new(1.0, 0.0, 0.0), PlayerAction::Windup),
            seated(4, SimVec3::new(0.0, 0.0, -1.0), PlayerAction::Recovery),
            seated(5, SimVec3::new(0.0, 0.0, 40.0), PlayerAction::Windup),
        ];
        let wedges = wedges(&rules, &seats, 0, 0.0, 90.0);
        assert_eq!(
            wedges.len(),
            2,
            "beside and behind; not ahead, not done, not far"
        );
        assert!((wedges[0].bearing - PI * 0.5).abs() < 1e-5, "to starboard");
        assert_eq!(wedges[0].colour, colour_of(1));
        let screen = Vec2::new(1600.0, 900.0);
        let (corners, edge) = wedges[0].shape(screen);
        assert!(
            edge.iter().all(|point| point.x == screen.x),
            "on the right edge"
        );
        assert!(corners[2].x < screen.x, "its point inward");
        let (corners, edge) = wedges[1].shape(screen);
        assert!(
            edge.iter().all(|point| point.y == screen.y),
            "behind: on the bottom"
        );
        assert!(corners[2].y < screen.y);
    }

    #[test]
    fn a_far_chevron_is_smaller_and_fades() {
        let near = Mark {
            at: Vec2::ZERO,
            shrink: 1.0,
            alpha: 1.0,
            colour: colour_of(0),
            share: 1.0,
            fill: STAMINA,
            seat: 0,
            distance: 1.0,
        };
        assert_eq!(near.radius(), RING_RADIUS);
        assert_eq!(near.chevron()[2], Vec2::new(0.0, 5.0));
        assert_eq!(
            colour_of(-1),
            figure_look::COLOURS[figure_look::COLOURS.len() - 1]
        );
    }
}
