//! Her lifts as drawn: where each stands, and its car, ropes, gates and hands in motion (ADR 0392).

use crate::axes;
use crate::sound_cue::Ground;
use crate::stands::{facing, stand_scaled};
use glam::{Mat4, Vec2, Vec3};
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_lift::ShipLift;
use sim::ship_pose::LiftPose;
use sim::vec2::Vec2 as Plan;

const POINTER: &str = "lift_pointer";
const CABLES: &str = "lift_cables";

/// Every part `moving` places, in the order the client keeps them.
pub const MOVING: [&str; 6] = [
    "lift_car",
    "lift_leaf",
    "second_lift_car",
    "second_lift_leaf",
    CABLES,
    POINTER,
];

/// A class of lift by tools/models/lifts.py's names and sizes, metres.
#[derive(Debug, PartialEq)]
pub struct Make {
    pub front: &'static str,
    pub leaf: &'static str,
    pub car: &'static str,
    /// The wall its front stands on, through.
    wall: f32,
    /// Half its gate, and how its two leaves clear it.
    half: f32,
    opens: Opens,
    pub dial: Dial,
    /// How light its car is lined, by area.
    pub albedo: f32,
    /// The share of light let through its gate, shut.
    pub lets: f32,
    /// What its gates are heard to be of.
    pub rings: Ground,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Opens {
    /// Into the wall on either side.
    Slides,
    /// Out on pins this far before the wall, the leaf's middle this far behind them.
    Swings { pin: f32, behind: f32 },
}

/// The dial on a front: its hand's line across, how proud, its lowest landing's height, the step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dial {
    pub across: f32,
    pub proud: f32,
    pub foot: f32,
    pub step: f32,
}

const FIRST: Make = Make {
    front: "lift_bay",
    leaf: "lift_leaf",
    car: "lift_car",
    wall: 0.21875,
    half: 0.53125,
    opens: Opens::Slides,
    dial: Dial {
        across: -0.725,
        proud: 0.0446,
        foot: 1.6,
        step: 0.0725,
    },
    albedo: 0.55,
    lets: 0.8,
    rings: Ground::Metal,
};

const SECOND: Make = Make {
    front: "second_lift_front",
    leaf: "second_lift_leaf",
    car: "second_lift_car",
    wall: 0.25,
    half: 0.488,
    opens: Opens::Swings {
        pin: 0.046,
        behind: 0.034,
    },
    dial: Dial {
        across: -0.6885,
        proud: 0.0186,
        foot: 1.52,
        step: 0.0525,
    },
    albedo: 0.3,
    lets: 0.08,
    rings: Ground::Wood,
};

/// A sliding leaf's length, and the wall kept past its end once it has run in.
const LEAF: f32 = 0.545;
const SPARE: f32 = 0.02;
const SWING_DEG: f32 = 95.0;
const GATE_HIGH: f32 = 2.1;
/// A car's roof hook over its floor.
const HOOK: f64 = 2.5;
/// Where its lamp hangs under its ceiling, over its floor.
pub const LAMP: f64 = 2.05;
/// No car goes higher over its top landing's floor.
const HEAD_ROOM: f64 = 2.2;
/// Past this a shaft has no head found, and is taken to end here.
const HEAD_MOST: f64 = 3.0;
/// Metres a face's own point may stand off the wall it is on.
const ON_WALL: f64 = 0.02;
/// Under a car's ceiling, over its floor.
pub const CEILING: f64 = 2.3;

/// A lift between two ticks.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub was: LiftPose,
    pub is: LiftPose,
    pub along: f64,
}

impl Moment {
    pub fn floor(&self) -> f64 {
        self.was.floor + (self.is.floor - self.was.floor) * self.along
    }

    fn gate_shut(&self, landing: usize) -> f32 {
        let (was, is) = (self.was.gate_shut(landing), self.is.gate_shut(landing));
        (was + (is - was) * self.along) as f32
    }
}

/// A lift where it stands in her.
#[derive(Clone, Debug)]
pub struct Shaft {
    pub make: &'static Make,
    pub landings: Vec<f64>,
    /// The middle of its gates' line.
    pub gate: Plan,
    /// From its car out through its gates.
    pub outward: Vec3,
    pub cell: Rect2,
    /// Its pit's floor and the underside of what is over it.
    pub foot: f64,
    pub head: f64,
    /// Wall for a leaf to run into at each landing, to the reader's right and left.
    pockets: Vec<[f32; 2]>,
}

/// One for each of her lifts, in their order; None where it has no car.
pub fn shafts(layout: &ShipLayout) -> Vec<Option<Shaft>> {
    let shaft = |lift| Shaft::of(layout, lift);
    layout.lifts.iter().map(shaft).collect()
}

/// A doorway of hers that is a lift's gate, its middle on its floor in her plan.
pub fn is_gate(layout: &ShipLayout, middle: Plan, floor: f64) -> bool {
    layout.lifts.iter().any(|lift| {
        let gate = (lift.from + lift.to) * 0.5;
        (gate - middle).length() < 0.3
            && (lift.landings.iter()).any(|landing| (landing - floor).abs() < 0.1)
    })
}

/// A place in a model's own metres, across, back and up as Blender has them, in its part's space.
fn made(across: f32, back: f32, up: f32) -> Vec3 {
    Vec3::new(across, up, -back)
}

impl Shaft {
    fn of(layout: &ShipLayout, lift: &ShipLift) -> Option<Shaft> {
        let car = &layout.blockers[layout.car_of(lift)?];
        let gate = (lift.from + lift.to) * 0.5;
        let off = gate - car.area.get_center();
        let outward = if lift.from.x == lift.to.x {
            Vec3::X * off.x.signum() as f32
        } else {
            Vec3::Z * off.y.signum() as f32
        };
        let make = if lift.name.starts_with("first") {
            &FIRST
        } else {
            &SECOND
        };
        let top = *lift.landings.last()?;
        let mut shaft = Shaft {
            make,
            landings: lift.landings.clone(),
            gate,
            outward,
            cell: car.area,
            foot: car.bottom,
            head: head_over(layout, car, top),
            pockets: Vec::new(),
        };
        if make.opens == Opens::Slides {
            let near: Vec<&ShipBlocker> = (layout.blockers.iter())
                .filter(|b| b.shape == BlockerShape::Box && b.name != lift.name)
                .filter(|b| b.area.grow(2.0).has_point(gate))
                .collect();
            let across = shaft.across();
            let way = Plan::new(across.x as f64, across.z as f64);
            let pocket = |floor: f64, side: f64| {
                let jamb = gate + way * (side * make.half as f64);
                run_of_wall(&near, jamb, way * side, floor + 1.0)
            };
            shaft.pockets = (lift.landings.iter())
                .map(|&floor| [pocket(floor, 1.0), pocket(floor, -1.0)])
                .collect();
        }
        Some(shaft)
    }

    /// A point of her plan's in it, or on the walls round it.
    pub fn holds(&self, at: sim::vec3::Vec3) -> bool {
        self.cell.grow(ON_WALL).has_point(Plan::new(at.x, at.z))
            && at.y > self.foot - ON_WALL
            && at.y < self.head + ON_WALL
    }

    /// Its corners in her ship space, lowest and highest, from one height to another.
    pub fn stretch(&self, from: f64, to: f64) -> (Vec3, Vec3) {
        let (a, b) = (self.cell.position, self.cell.end());
        let (a, b) = (axes::point_of(a.x, from, a.y), axes::point_of(b.x, to, b.y));
        (a.min(b), a.max(b))
    }

    /// The reader's right as they face its gates.
    pub fn across(&self) -> Vec3 {
        Vec3::Y.cross(self.outward)
    }

    pub fn centre(&self, height: f64) -> Vec3 {
        let middle = self.cell.get_center();
        axes::point_of(middle.x, height, middle.y)
    }

    /// Its front at a landing: on the wall's face, on the floor, at the middle of the gate.
    pub fn front(&self, landing: usize) -> Mat4 {
        let line = axes::point_of(self.gate.x, self.landings[landing], self.gate.y);
        facing(
            line + self.outward * (self.make.wall * 0.5),
            self.outward,
            Vec3::Y,
        )
    }

    /// A landing's gate: its corner on the floor, the way across it, the way up it.
    pub fn gateway(&self, landing: usize) -> [Vec3; 3] {
        let half = self.across() * self.make.half;
        let at = axes::point_of(self.gate.x, self.landings[landing], self.gate.y);
        [at - half, half * 2.0, Vec3::Y * GATE_HIGH]
    }

    /// How far up its dial a floor stands, in landings.
    fn level(&self, floor: f64) -> f32 {
        let under = self.landings.iter().rposition(|&landing| landing <= floor);
        let under = under.unwrap_or(0).min(self.landings.len() - 2);
        let (low, high) = (self.landings[under], self.landings[under + 1]);
        under as f32 + ((floor - low) / (high - low)) as f32
    }

    /// Its parts in motion in her ship space; `near` says which landings' gates are worth drawing.
    pub fn moving(
        &self,
        moment: &Moment,
        near: impl Fn(f64) -> bool,
        mut add: impl FnMut(&'static str, Mat4),
    ) {
        let floor = moment.floor();
        let across = self.across();
        add(
            self.make.car,
            facing(self.centre(floor), self.outward, Vec3::Y),
        );
        let ropes = (self.head - floor - HOOK) as f32;
        if ropes > 0.0 {
            add(
                CABLES,
                stand_scaled(
                    self.centre(floor + HOOK),
                    across,
                    self.outward,
                    Vec3::Y,
                    Vec3::new(1.0, 1.0, ropes),
                ),
            );
        }

        let dial = &self.make.dial;
        let hand = made(
            dial.across,
            -dial.proud,
            dial.foot + dial.step * self.level(floor),
        );
        for (landing, &at) in self.landings.iter().enumerate() {
            if !near(at) {
                continue;
            }
            let front = self.front(landing);
            add(POINTER, front * Mat4::from_translation(hand));
            for side in [1.0, -1.0] {
                let shut = moment.gate_shut(landing);
                add(self.make.leaf, front * self.leaf(landing, side, shut));
            }
        }
    }

    /// A leaf on its front, the same model either side turned half round.
    fn leaf(&self, landing: usize, side: f32, shut: f32) -> Mat4 {
        let half_round = if side > 0.0 {
            0.0
        } else {
            std::f32::consts::PI
        };
        match self.make.opens {
            Opens::Slides => {
                let open = 1.0 - shut;
                let pocket = self.pockets[landing][usize::from(side < 0.0)];
                let fits = ((pocket - SPARE) / LEAF).clamp(0.1, 1.0);
                let place = made(side * open * self.make.half, self.make.wall * 0.5, 0.0);
                Mat4::from_translation(place)
                    * Mat4::from_rotation_y(half_round)
                    * Mat4::from_scale(Vec3::new(1.0 + (fits - 1.0) * open, 1.0, 1.0))
            }
            Opens::Swings { pin, behind } => {
                let turn = side * (1.0 - shut) * SWING_DEG.to_radians();
                Mat4::from_translation(made(side * self.make.half, -pin, 0.0))
                    * Mat4::from_rotation_y(turn)
                    * Mat4::from_translation(made(0.0, behind, 0.0))
                    // Modelled running from its pin to the reader's right.
                    * Mat4::from_rotation_y(std::f32::consts::PI - half_round)
            }
        }
    }
}

/// The underside of the lowest deck or roof over a car at its highest.
fn head_over(layout: &ShipLayout, car: &ShipBlocker, top: f64) -> f64 {
    let middle = car.area.get_center();
    let over = top + HEAD_ROOM;
    let slabs = (layout.platforms.iter())
        .filter(|p| p.contains(middle.x, middle.y))
        .map(|p| p.height - layout.deck_thickness);
    let roofs = (layout.blockers.iter())
        .filter(|b| b.shape == BlockerShape::Box && b.area.has_point(middle))
        .map(|b| b.bottom);
    (slabs.chain(roofs))
        .filter(|&under| under > over)
        .fold(top + HEAD_MOST, f64::min)
}

/// Unbroken wall from a jamb on, at a height.
fn run_of_wall(walls: &[&ShipBlocker], jamb: Plan, way: Plan, height: f64) -> f32 {
    let mut reach = 0.0;
    while reach < 2.0 * LEAF as f64 {
        let at = jamb + way * (reach + 0.02);
        let on = |b: &&&ShipBlocker| b.bottom < height && b.top > height && b.area.has_point(at);
        let Some(wall) = walls.iter().find(on) else {
            break;
        };
        let (low, high) = (wall.area.position - jamb, wall.area.end() - jamb);
        let ends = [low, high].map(|end| end.x * way.x + end.y * way.y);
        reach = ends[0].max(ends[1]);
    }
    reach as f32
}

/// The three abreast: whether one stands between two of its own make.
pub fn between(shafts: &[Option<Shaft>], shaft: &Shaft) -> bool {
    let across = shaft.across();
    let side_of = |other: &Shaft| {
        let off = other.gate - shaft.gate;
        let off = Vec2::new(off.x as f32, off.y as f32);
        let along = off.x * across.x + off.y * across.z;
        (std::ptr::eq(other.make, shaft.make) && off.length() < 3.0).then_some(along)
    };
    let sides: Vec<f32> = shafts.iter().flatten().filter_map(side_of).collect();
    sides.iter().any(|&along| along > 0.5) && sides.iter().any(|&along| along < -0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shaft(make: &'static Make) -> Shaft {
        Shaft {
            make,
            landings: vec![-6.0, -3.0, 0.0],
            gate: Plan::new(10.0, 1.0),
            outward: Vec3::X,
            cell: Rect2::from_xywh(8.0, 0.0, 1.9, 2.0),
            foot: -6.1,
            head: 2.6,
            pockets: vec![[0.9, 0.4]; 3],
        }
    }

    fn still(landing: usize, floor: f64, shut: f64) -> Moment {
        let pose = LiftPose {
            floor,
            landing: Some(landing),
            shut,
        };
        Moment {
            was: pose,
            is: pose,
            along: 0.5,
        }
    }

    fn placed(shaft: &Shaft, moment: &Moment) -> Vec<(&'static str, Mat4)> {
        let mut found = Vec::new();
        shaft.moving(moment, |_| true, |part, place| found.push((part, place)));
        found
    }

    /// Both leaves' meeting edge and far end at a landing, across the front from its middle.
    fn spans(shaft: &Shaft, moment: &Moment, landing: usize, near: f32, far: f32) -> Vec<Vec2> {
        let front = shaft.front(landing).inverse();
        placed(shaft, moment)
            .into_iter()
            .filter(|(part, _)| *part == shaft.make.leaf)
            .skip(2 * landing)
            .take(2)
            .map(|(_, place)| {
                let end = |x: f32| (front * place).transform_point3(Vec3::X * x).x;
                Vec2::new(end(near), end(far))
            })
            .collect()
    }

    #[test]
    fn a_shut_gate_meets_midway_and_an_open_one_is_gone_into_its_walls() {
        let shaft = shaft(&FIRST);
        let shut = spans(&shaft, &still(1, -3.0, 1.0), 1, 0.004, 0.543);
        assert!((shut[0] - Vec2::new(0.004, 0.543)).length() < 1e-4);
        assert!((shut[1] + Vec2::new(0.004, 0.543)).length() < 1e-4);
        let open = spans(&shaft, &still(1, -3.0, 0.0), 1, 0.004, 0.543);
        assert!(open[0].x > 0.53, "{open:?} clear of the gate");
        assert!(
            open[1].x < -0.53 && open[1].y > -(0.53125 + 0.4),
            "{open:?}"
        );
        let other = spans(&shaft, &still(1, -3.0, 0.0), 0, 0.004, 0.543);
        assert!(other[0].x < 0.01, "another landing's gate stays shut");
    }

    #[test]
    fn a_swung_leaf_stands_out_before_its_jamb_and_shut_fills_its_half() {
        let shaft = shaft(&SECOND);
        let shut = spans(&shaft, &still(0, -6.0, 1.0), 0, 0.004, 0.484);
        assert!((shut[0] - Vec2::new(0.484, 0.004)).length() < 1e-3);
        assert!((shut[1] + Vec2::new(0.484, 0.004)).length() < 1e-3);
        let front = shaft.front(0).inverse();
        let moment = still(0, -6.0, 0.0);
        let leaves = placed(&shaft, &moment);
        let leaves = leaves.iter().filter(|(part, _)| *part == SECOND.leaf);
        for (_, place) in leaves.take(2) {
            let tip = (front * *place).transform_point3(Vec3::X * 0.484);
            assert!(tip.z > 0.45, "out from its front: {tip}");
            assert!((0.45..0.6).contains(&tip.x.abs()), "off the gate: {tip}");
        }
    }

    #[test]
    fn its_hand_and_its_ropes_go_with_its_car() {
        let shaft = shaft(&FIRST);
        assert_eq!(shaft.level(-6.0), 0.0);
        assert_eq!(shaft.level(-1.5), 1.5);
        assert_eq!(shaft.level(0.0), 2.0);
        let moment = Moment {
            was: LiftPose {
                floor: -2.0,
                landing: None,
                shut: 1.0,
            },
            is: LiftPose {
                floor: -1.0,
                landing: None,
                shut: 1.0,
            },
            along: 0.5,
        };
        let parts = placed(&shaft, &moment);
        let of = |name: &str| parts.iter().find(|(part, _)| *part == name).unwrap().1;
        let car = of(FIRST.car).w_axis;
        assert!((car.y + 1.5).abs() < 1e-5 && (car.x - 8.95).abs() < 1e-5);
        let ropes = of(CABLES);
        let top = ropes.transform_point3(Vec3::Y).y;
        assert!((top - 2.6).abs() < 1e-5, "to the head of the shaft: {top}");
        assert!(of(FIRST.car).determinant() > 0.0, "never mirrored");
    }

    #[test]
    fn the_one_in_the_middle_is_between_the_others() {
        let mut three = vec![shaft(&FIRST), shaft(&FIRST), shaft(&FIRST)];
        for (k, one) in three.iter_mut().enumerate() {
            one.gate.y = 1.875 * k as f64;
        }
        let three: Vec<_> = three.into_iter().map(Some).collect();
        let found: Vec<bool> = (three.iter().flatten())
            .map(|one| between(&three, one))
            .collect();
        assert_eq!(found, [false, true, false]);
    }
}
