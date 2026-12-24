//! Her hanging lamps, each a pendulum about its mount pulled by what is felt there.

use crate::axes;
use crate::grand_stair::Flame;
use crate::hall_suites::HallLamp;
use crate::lamp_places::GLOBE_DROP;
use crate::lamp_swing::LampSwing;
use crate::public_fittings::CHANDELIER;
use crate::rig_fittings;
use crate::ship_lamps::Lamp;
use glam::{Mat4, Quat, Vec3};

/// Degrees off plumb to her deckhead.
pub(crate) const MOST_SWING: f32 = 60.0;

/// Under its mount: a chandelier's light, among its bulbs, and its weight's middle.
pub const CHANDELIER_LIGHT: f32 = 0.2;
pub(crate) const CHANDELIER_WEIGHT: f32 = 0.25;

/// The part is made LINE_MADE thick.
pub(crate) const CORD: f32 = 0.012;
pub const CORD_PART: &str = rig_fittings::WIRE;

/// Shorter is none: the gallery is screwed to the deckhead.
pub(crate) const LEAST_CORD: f32 = 0.01;

/// Metres between a chandelier's mount and the lamp it is the fitting of.
pub(crate) const SAME_MOUNT: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fitting {
    /// Its mounting face at the foot of its cord.
    Globe,
    Chandelier(Mat4),
    /// On a wall or flat to a deckhead: it does not swing.
    Caged(Mat4),
    /// A part that burns on a grand staircase's pier or close under a hall's deckhead: nor does it.
    Burning(&'static str, Mat4),
}

/// In her ship space as it hangs plumb to her deckhead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pendant {
    /// Its index among ShipLamps'.
    pub lamp: Option<usize>,
    pub fitting: Fitting,
    pub pivot: Vec3,
    pub light: Vec3,
    /// From the pivot down to its gallery: 0 for none.
    pub cord: f32,
    /// Under the pivot to its weight's middle: the pendulum's length.
    pub length: f32,
}

pub fn globe(index: usize, lamp: &Lamp) -> Option<Pendant> {
    let hung = &lamp.hung;
    if !hung.globe || !hung.fitted || hung.out.y > -0.9 {
        return None;
    }
    let pivot = axes::point(hung.mount);
    let gallery = pivot.y - GLOBE_DROP as f32;
    let mut light = Vec3::new(pivot.x, (lamp.place.y as f32).min(gallery), pivot.z);
    let mut cord = gallery - light.y;
    if cord < LEAST_CORD {
        cord = 0.0;
        light.y = gallery;
    }
    Some(Pendant {
        lamp: Some(index),
        fitting: Fitting::Globe,
        pivot,
        light,
        cord,
        length: pivot.y - light.y,
    })
}

/// Drawn with the hanging lamps so its bulb glows as its lamp is lit; it never swings.
pub fn caged(index: usize, lamp: &Lamp) -> Option<Pendant> {
    let hung = &lamp.hung;
    if hung.globe || !hung.fitted {
        return None;
    }
    let place = crate::lamp_fittings::caged_place(hung);
    let light = axes::point(lamp.place);
    Some(Pendant {
        lamp: Some(index),
        fitting: Fitting::Caged(place),
        pivot: place.w_axis.truncate(),
        light,
        cord: 0.0,
        length: 0.0,
    })
}

/// Lit as the lamp planned in it is.
pub fn burning(lamps: &[Lamp], flame: &Flame) -> Pendant {
    let light = axes::point(flame.light);
    let lit = |lamp: &Lamp| axes::point(lamp.hung.light).distance(light) < SAME_MOUNT;
    Pendant {
        lamp: lamps.iter().position(lit),
        fitting: Fitting::Burning(flame.part, flame.place),
        pivot: flame.place.w_axis.truncate(),
        light,
        cord: 0.0,
        length: 0.0,
    }
}

pub fn chandelier(place: Mat4, lamp: Option<usize>) -> Pendant {
    let pivot = place.w_axis.truncate();
    Pendant {
        lamp,
        fitting: Fitting::Chandelier(place),
        pivot,
        light: pivot - Vec3::Y * CHANDELIER_LIGHT,
        cord: 0.0,
        length: CHANDELIER_WEIGHT,
    }
}

/// A hall's lamp (`hall_suites`): its chandelier swings, what is close under its deckhead does not.
fn of_a_hall(kind: &HallLamp, place: Mat4, lamp: Option<usize>) -> Pendant {
    let hung = chandelier(place, lamp);
    if kind.part == CHANDELIER {
        return hung;
    }
    Pendant {
        fitting: Fitting::Burning(kind.part, place),
        light: hung.pivot - Vec3::Y * kind.light as f32,
        length: 0.0,
        ..hung
    }
}

/// Her halls' lamps, each with the first lamp planned at its mount, then the other globes.
pub fn pendants(lamps: &[Lamp], halls: &[(&'static HallLamp, Mat4)]) -> Vec<Pendant> {
    let mut taken = vec![false; lamps.len()];
    let mut out = Vec::new();
    for &(kind, place) in halls {
        let at = place.w_axis.truncate();
        let lamp = lamps.iter().enumerate().position(|(index, lamp)| {
            !taken[index]
                && lamp.hung.fitted
                && axes::point(lamp.hung.mount).distance(at) < SAME_MOUNT
        });
        if let Some(index) = lamp {
            taken[index] = true;
        }
        out.push(of_a_hall(kind, place, lamp));
    }
    for (index, lamp) in lamps.iter().enumerate() {
        if !taken[index] {
            out.extend(globe(index, lamp));
        }
    }
    out
}

/// Off plumb to her deckhead toward `hang` (her ship space), no further than MOST_SWING.
pub fn turn(hang: Vec3) -> Quat {
    let hang = hang.normalize_or_zero();
    if hang == Vec3::ZERO {
        return Quat::IDENTITY;
    }
    let angle = Vec3::NEG_Y.angle_between(hang);
    let most = MOST_SWING.to_radians();
    if angle <= most {
        return Quat::from_rotation_arc(Vec3::NEG_Y, hang);
    }
    let axis = Vec3::NEG_Y.cross(hang);
    let axis = if axis.length() < 1e-6 {
        Vec3::X
    } else {
        axis.normalize()
    };
    Quat::from_axis_angle(axis, most)
}

impl Pendant {
    pub fn swings(&self) -> bool {
        !matches!(self.fitting, Fitting::Caged(_) | Fitting::Burning(..))
    }

    pub fn swing(&self) -> LampSwing {
        LampSwing::on_cord(self.length)
    }

    /// Felt in m/s², her ship space.
    pub fn hang_still(&self, swing: &mut LampSwing, felt: Vec3) {
        swing.reset();
        swing.step_felt(felt, 0.0);
    }

    /// About its pivot, to set down in her ship space as it swings.
    pub fn turned(&self, turn: Quat) -> Mat4 {
        Mat4::from_translation(self.pivot)
            * Mat4::from_quat(turn)
            * Mat4::from_translation(-self.pivot)
    }

    pub fn light_at(&self, turn: Quat) -> Vec3 {
        self.pivot + turn * (self.light - self.pivot)
    }

    /// Hanging plumb to her deckhead.
    pub fn fitting(&self) -> Mat4 {
        match self.fitting {
            Fitting::Globe => Mat4::from_translation(self.light + Vec3::Y * GLOBE_DROP as f32),
            Fitting::Chandelier(place) | Fitting::Caged(place) | Fitting::Burning(_, place) => {
                place
            }
        }
    }

    /// For CORD_PART, made along +X and LINE_MADE thick.
    pub fn cord(&self) -> Option<Mat4> {
        if self.cord <= 0.0 {
            return None;
        }
        let thick = CORD / rig_fittings::LINE_MADE as f32;
        Some(Mat4::from_cols(
            (Vec3::NEG_Y * self.cord).extend(0.0),
            (Vec3::X * thick).extend(0.0),
            (Vec3::Z * thick).extend(0.0),
            self.pivot.extend(1.0),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hall_suites;
    use crate::lamp_places::Hung;
    use crate::maths::GRAVITY;
    use crate::ship_lamps::RoomBox;
    use sim::rect2::Rect2;
    use sim::vec2::Vec2;

    fn cabin(deckhead: f64) -> Lamp {
        let mount = sim::Vec3::new(4.0, deckhead, 1.0);
        Lamp {
            room: 0,
            place: sim::Vec3::new(4.0, crate::ship_lamps::HEIGHT, 1.0),
            hung: Hung::new(
                mount + (sim::Vec3::DOWN * GLOBE_DROP),
                mount,
                sim::Vec3::DOWN,
                true,
                true,
            ),
            range: 6.0,
            width: 0.12,
            radius: 0.06,
            bulbs: 1,
            has_down: false,
            swings: false,
            room_box: RoomBox {
                area: Rect2::new(Vec2::new(2.0, -1.0), Vec2::new(4.0, 4.0)),
                floor: 0.0,
                top: deckhead,
            },
        }
    }

    fn listed(degrees: f32) -> Quat {
        Quat::from_rotation_x(degrees.to_radians())
    }

    #[test]
    fn a_globe_hangs_on_its_cord_where_its_lamp_is_lit() {
        let lamp = cabin(2.7);
        let pendant = globe(3, &lamp).expect("a globe");
        assert_eq!(pendant.lamp, Some(3));
        assert_eq!(pendant.pivot, Vec3::new(4.0, 2.7, 1.0));
        assert!((pendant.light - Vec3::new(4.0, 2.12, 1.0)).length() < 1e-5);
        assert!((pendant.cord - (2.7 - 2.12 - GLOBE_DROP as f32)).abs() < 1e-5);
        assert!((pendant.length - 0.58).abs() < 1e-5);
        let face = pendant.fitting().transform_point3(Vec3::ZERO);
        assert!((face.y - (2.12 + GLOBE_DROP as f32)).abs() < 1e-5);
        let cord = pendant.cord().expect("a cord");
        assert!((cord.transform_point3(Vec3::X) - face).length() < 1e-5);
        assert!(cord.determinant() > 0.0, "drawn as modelled, not mirrored");
    }

    #[test]
    fn under_a_low_deckhead_a_globe_hangs_from_its_gallery_alone() {
        let pendant = globe(0, &cabin(2.2)).expect("a globe");
        assert_eq!(pendant.cord, 0.0);
        assert!(pendant.cord().is_none());
        assert!((pendant.light.y - (2.2 - GLOBE_DROP as f32)).abs() < 1e-5);
    }

    #[test]
    fn a_caged_fitting_or_a_lamp_on_a_wall_does_not_hang() {
        let mut lamp = cabin(2.7);
        lamp.hung.globe = false;
        assert!(globe(0, &lamp).is_none());
        let mut lamp = cabin(2.7);
        lamp.hung.out = sim::Vec3::new(1.0, 0.0, 0.0);
        assert!(globe(0, &lamp).is_none());
    }

    #[test]
    fn a_chandelier_is_the_fitting_of_the_lamp_at_its_mount() {
        let lamps = [cabin(2.7), cabin(3.0)];
        let place = Mat4::from_translation(Vec3::new(4.0, 3.0, 1.0));
        let hung = pendants(&lamps, &[(&hall_suites::ELECTROLIER, place)]);
        assert_eq!(hung.len(), 2, "the chandelier and the other globe");
        assert_eq!(hung[0].lamp, Some(1));
        assert_eq!(hung[0].fitting, Fitting::Chandelier(place));
        assert!((hung[0].light - Vec3::new(4.0, 2.8, 1.0)).length() < 1e-5);
        assert_eq!(hung[1].lamp, Some(0));
        assert_eq!(hung[1].fitting, Fitting::Globe);
    }

    #[test]
    fn a_bowl_close_under_its_deckhead_is_lit_there_and_never_swings() {
        let lamps = [cabin(3.0)];
        let place = Mat4::from_translation(Vec3::new(4.0, 3.0, 1.0));
        let hung = pendants(&lamps, &[(&hall_suites::BOWL, place)]);
        assert_eq!(hung.len(), 1);
        assert_eq!(hung[0].lamp, Some(0));
        assert!(!hung[0].swings() && hung[0].cord().is_none());
        let under = hung[0].pivot.y - hung[0].light.y;
        assert!((under - hall_suites::BOWL.light as f32).abs() < 1e-5);
    }

    #[test]
    fn its_light_follows_its_bulb_as_it_swings() {
        let pendant = globe(0, &cabin(2.9)).expect("a globe");
        let swung = turn(listed(20.0) * Vec3::NEG_Y);
        let bulb = pendant
            .fitting()
            .transform_point3(Vec3::NEG_Y * GLOBE_DROP as f32);
        let drawn = pendant.turned(swung).transform_point3(bulb);
        assert!((drawn - pendant.light_at(swung)).length() < 1e-5);
        let off = pendant.light_at(swung) - pendant.pivot;
        assert!((off.length() - pendant.length).abs() < 1e-5);
        assert!((off.normalize() - listed(20.0) * Vec3::NEG_Y).length() < 1e-4);
    }

    #[test]
    fn at_rest_it_hangs_plumb_to_her_heel() {
        let pendant = globe(0, &cabin(2.9)).expect("a globe");
        let heel = listed(12.0);
        let felt = heel.inverse() * Vec3::NEG_Y * GRAVITY;
        let mut swing = pendant.swing();
        pendant.hang_still(&mut swing, felt);
        let light = heel * pendant.light_at(turn(swing.hang()));
        let pivot = heel * pendant.pivot;
        let off = light - pivot;
        assert!(off.x.abs() < 1e-4 && off.z.abs() < 1e-4, "plumb: {off}");
        assert!(off.y < 0.0);
        for _ in 0..240 {
            swing.step_felt(felt, crate::lamp_swing::STEP);
        }
        let light = heel * pendant.light_at(turn(swing.hang()));
        assert!(((light - pivot) - off).length() < 1e-4);
    }

    #[test]
    fn a_longer_cord_swings_slower() {
        let short = globe(0, &cabin(2.4)).expect("a globe");
        let long = globe(0, &cabin(3.2)).expect("a globe");
        let first_back = |pendant: &Pendant| {
            let mut swing = pendant.swing();
            swing.step_felt(Vec3::NEG_Y * GRAVITY, 0.0);
            let shoved = Vec3::new(0.0, -GRAVITY, -2.0);
            let mut steps = 0;
            let mut was = 0.0;
            loop {
                swing.step_felt(shoved, crate::lamp_swing::STEP);
                steps += 1;
                let out = -swing.hang().z;
                if out < was {
                    return steps;
                }
                was = out;
            }
        };
        assert!(first_back(&long) > first_back(&short));
    }

    #[test]
    fn it_is_drawn_no_further_off_plumb_than_most_swing() {
        let swung = turn(listed(80.0) * Vec3::NEG_Y);
        let angle = (swung * Vec3::NEG_Y)
            .angle_between(Vec3::NEG_Y)
            .to_degrees();
        assert!((angle - MOST_SWING).abs() < 1e-3, "{angle}");
        assert_eq!(turn(Vec3::NEG_Y), Quat::IDENTITY);
    }
}
