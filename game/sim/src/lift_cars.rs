//! Her lifts' cars as Surfaces has them: each floor the top of a blocker, moved by the pose.

use crate::rect2::Rect2;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::vec3::Vec3;

#[derive(Clone, Debug)]
struct Car {
    /// Numbered in ShipLayout.lifts and ShipLayout.blockers.
    lift: usize,
    blocker: i32,
    area: Rect2,
    top: f64,
    floor: f64,
    /// Its landings' heights and what each one's gate opens on.
    landings: Vec<(f64, Vec3)>,
}

#[derive(Clone, Debug, Default)]
pub struct LiftCars {
    cars: Vec<Car>,
}

impl LiftCars {
    /// Metres from a car's floor to its roof.
    pub const HEADROOM: f64 = 2.3;

    /// Metres past its gate a car's way out leads.
    const OUTSIDE: f64 = 0.75;

    pub fn new(layout: &ShipLayout) -> Self {
        let mut cars = Vec::new();
        for (index, lift) in layout.lifts.iter().enumerate() {
            let Some(at) = layout.car_of(lift) else {
                continue;
            };

            let blocker = &layout.blockers[at];
            let gate = (lift.from + lift.to) * 0.5;
            let inside = gate.clamp(blocker.area.position, blocker.area.end());
            let out = gate + ((gate - inside).normalized() * Self::OUTSIDE);
            cars.push(Car {
                lift: index,
                blocker: at as i32,
                area: blocker.area,
                top: blocker.top,
                floor: blocker.top,
                landings: lift
                    .landings
                    .iter()
                    .map(|&deck| (deck, Vec3::new(out.x, deck, out.y)))
                    .collect(),
            });
        }

        LiftCars { cars }
    }

    /// Whether any floor moved.
    pub fn honour(&mut self, pose: &ShipPose) -> bool {
        let mut moved = false;
        for car in &mut self.cars {
            let floor = pose.lifts.get(car.lift).map_or(car.top, |at| at.floor);
            moved |= car.floor != floor;
            car.floor = floor;
        }

        moved
    }

    /// Each car's blocker and its floor.
    pub fn floors(&self) -> impl Iterator<Item = (i32, f64)> + '_ {
        self.cars.iter().map(|car| (car.blocker, car.floor))
    }

    /// Its lift, numbered in ShipLayout.lifts.
    pub fn lift_of(&self, blocker: i32) -> Option<usize> {
        let car = self.cars.iter().find(|car| car.blocker == blocker)?;
        Some(car.lift)
    }

    /// Over a point in a car; infinity over any other.
    pub fn roof_over(&self, point: Vec3) -> f64 {
        self.cars
            .iter()
            .find(|car| {
                let end = car.area.end();
                point.x >= car.area.position.x
                    && point.x <= end.x
                    && point.z >= car.area.position.y
                    && point.z <= end.y
                    && point.y < car.floor + Self::HEADROOM
            })
            .map_or(f64::INFINITY, |car| car.floor + Self::HEADROOM)
    }

    /// Before its gate at the landing nearest its floor, on that deck.
    pub fn landing_of(&self, blocker: i32) -> Option<Vec3> {
        let car = self.cars.iter().find(|car| car.blocker == blocker)?;
        let off = |landing: &(f64, Vec3)| (landing.0 - car.floor).abs();
        car.landings
            .iter()
            .min_by(|a, b| off(a).total_cmp(&off(b)))
            .map(|&(_, before)| before)
    }
}
