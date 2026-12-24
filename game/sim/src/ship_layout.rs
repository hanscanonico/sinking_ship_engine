//! The ship as data: collision never comes from a mesh; nothing assumes a size or deck count.

use crate::geometry2d::Geometry2D;
use crate::prop_kinds::PropKinds;
use crate::ship_blocker::{BlockerShape, ShipBlocker};
use crate::ship_bonus_spot::ShipBonusSpot;
use crate::ship_ladder::ShipLadder;
use crate::ship_lift::ShipLift;
use crate::ship_platform::ShipPlatform;
use crate::ship_prop::ShipProp;
use crate::ship_railing::ShipRailing;
use crate::ship_ramp::ShipRamp;
use crate::ship_room::ShipRoom;
use crate::sim_math::SimMath;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Ship-local metres: x to the bow, z to starboard, y up, origin on the main deck amidships.
#[derive(Clone, Debug)]
pub struct ShipLayout {
    /// File name without ending, as Godot reads resource_path (Fleet.NameOf); empty if made in code.
    pub resource_name: String,
    /// Main deck over the sea, level and unsunk.
    pub freeboard: f64,
    /// A deck's underside under its top: the floor of a ship upside down.
    pub deck_thickness: f64,
    pub platforms: Vec<ShipPlatform>,
    /// Which platforms a ramp joins is where its ends lie.
    pub ramps: Vec<ShipRamp>,
    pub blockers: Vec<ShipBlocker>,
    /// An edge with no span is open.
    pub railings: Vec<ShipRailing>,
    pub ladders: Vec<ShipLadder>,
    /// The match stream shuffles who gets which.
    pub spawns: Vec<Vec3>,
    pub min_seats: i32,
    pub max_seats: i32,
    pub props: Vec<ShipProp>,
    /// One rule reads a room's floor: a bonus comes to its spot only while that is dry.
    pub rooms: Vec<ShipRoom>,
    /// One a room below her main deck (BonusPlan).
    pub bonus_spots: Vec<ShipBonusSpot>,
    pub lifts: Vec<ShipLift>,
    /// Her stowed goods, solid as blockers are; the art draws them by its own rules (ADR 0486).
    pub stows: Vec<ShipBlocker>,
    /// Whether ShipArt lofts her hull as ShipHull does; else her sections' shell. No rule reads it.
    pub dressed: bool,
    /// Metres where her paint turns white where a deck stands over (SectionHull). No rule reads it.
    pub white_above: f64,
    /// None on a ship the physics does not float. Its outline holds swimmers (HerSide).
    pub structure: Option<Arc<ShipStructure>>,
    /// Whether her after and her fore end are where she parted, open: a piece's only.
    pub torn: [bool; 2],
}

impl Default for ShipLayout {
    fn default() -> Self {
        ShipLayout {
            resource_name: String::new(),
            freeboard: 0.0,
            deck_thickness: 0.0,
            platforms: Default::default(),
            ramps: Default::default(),
            blockers: Default::default(),
            railings: Default::default(),
            ladders: Default::default(),
            spawns: Default::default(),
            min_seats: 0,
            max_seats: 0,
            props: Default::default(),
            rooms: Default::default(),
            bonus_spots: Default::default(),
            lifts: Default::default(),
            stows: Default::default(),
            dressed: true,
            white_above: f64::INFINITY,
            structure: Default::default(),
            torn: [false; 2],
        }
    }
}

impl ShipLayout {
    /// A ladder whose outward normal is this near square to her centreline faces her side.
    pub const SIDE_FACING: f64 = 0.999;

    /// The kind of prop a loose blocker becomes: data/props/furniture.json.
    pub const FURNITURE: &str = "furniture";

    /// Her blockers, then her stowed goods: as Surfaces numbers their tops.
    pub fn standing(&self) -> impl Iterator<Item = &ShipBlocker> {
        self.blockers.iter().chain(&self.stows)
    }

    /// The one numbered so in `standing`.
    pub fn stands(&self, index: usize) -> Option<&ShipBlocker> {
        let stow = index.checked_sub(self.blockers.len());
        stow.map_or_else(|| self.blockers.get(index), |stow| self.stows.get(stow))
    }

    /// A prop made for each loose box, the last of her props; nothing without the kind.
    pub fn loosen(&mut self, kinds: &Arc<PropKinds>) {
        let Some(kind) = kinds.named(Self::FURNITURE) else {
            return;
        };
        let made = kind.loosened;
        if made.density <= 0.0 {
            return;
        }

        for blocker in &mut self.blockers {
            if !blocker.loose || blocker.shape != BlockerShape::Box || blocker.prop >= 0 {
                continue;
            }

            let size = blocker.area.size;
            let height = blocker.top - blocker.bottom;
            let radius = SimMath::min(made.corner, SimMath::min(size.x, size.y) * 0.5);
            let middle = blocker.area.get_center();
            blocker.prop = self.props.len() as i32;
            self.props.push(ShipProp {
                kinds: Some(Arc::clone(kinds)),
                kind: Self::FURNITURE.to_string(),
                railing: -1,
                pos: Vec3::new(middle.x, blocker.bottom, middle.y).held(),
                facing_deg: 0.0,
                radius,
                half: (size * 0.5) - Vec2::new(radius, radius),
                height,
                mass: made.density * size.x * size.y * height,
                grip_angle_deg: made.grip_angle_deg,
                friction: made.friction,
            });
        }
    }

    /// The blocker a lift's car stands on; none on a piece of her without that lift.
    pub fn car_of(&self, lift: &ShipLift) -> Option<usize> {
        self.blockers
            .iter()
            .position(|blocker| blocker.name == lift.name)
    }

    /// Every lift's car, numbered in `blockers`: no solid from pit to top landing, as the rest are.
    pub fn cars(&self) -> Vec<usize> {
        self.lifts
            .iter()
            .filter_map(|lift| self.car_of(lift))
            .collect()
    }

    /// The lift whose car a surface is, as Surfaces numbers them.
    pub fn lift_under(&self, surface: i32) -> Option<&ShipLift> {
        let first_top = self.platforms.len() + self.ramps.len();
        let car = usize::try_from(surface).ok()?.checked_sub(first_top)?;
        let car = &self.blockers.get(car)?.name;
        self.lifts.iter().find(|lift| lift.name == *car)
    }

    /// The first room holding feet there (ShipRoom.Holds), or -1.
    pub fn room_at(&self, ship_point: Vec3, step: f64) -> i32 {
        for (index, room) in self.rooms.iter().enumerate() {
            if room.holds(ship_point, step) {
                return index as i32;
            }
        }

        -1
    }

    /// From the lowest room floor in its cell to the cell's top; x past y where it opens none.
    pub fn opened_place(&self, opening: &ShipOpening) -> Vec2 {
        let none = Vec2::new(f64::INFINITY, f64::NEG_INFINITY);
        let Some(structure) = &self.structure else {
            return none;
        };

        let cell = structure.cell_named(&opening.joins[0]);
        if cell < 0 {
            return none;
        }

        let cell_box = &structure.cells[cell as usize];
        let from_x = opening.centre.x - (opening.size.x * 0.5);
        let to_x = opening.centre.x + (opening.size.x * 0.5);
        let mut floor_y = f64::INFINITY;
        for room in &self.rooms {
            if cell_box.rooms.contains(&room.name)
                && room.area.position.x < to_x
                && room.area.end().x > from_x
            {
                floor_y = SimMath::min(floor_y, room.floor_height);
            }
        }

        let low = SimMath::max(opening.centre.y - (opening.size.y * 0.5), floor_y);
        let high = SimMath::min(opening.centre.y + (opening.size.y * 0.5), cell_box.high.y);
        if low < high {
            Vec2::new(low, high)
        } else {
            none
        }
    }

    pub fn opens_place(&self, opening: &ShipOpening) -> bool {
        let span = self.opened_place(opening);
        span.x < span.y
    }

    pub fn railing_middle(&self, railing: i32, above: f64) -> Vec3 {
        let span = &self.railings[railing as usize];
        let middle = (span.from + span.to) * 0.5;
        Vec3::new(
            middle.x,
            self.platforms[span.platform as usize].height + above,
            middle.y,
        )
    }

    /// The way a lifebuoy hung on it faces.
    pub fn railing_outward(&self, railing: i32) -> Vec2 {
        let span = &self.railings[railing as usize];
        self.outward(span.platform, span.from, span.to)
    }

    fn outward(&self, platform: i32, from: Vec2, to: Vec2) -> Vec2 {
        let mut outward = (to - from).normalized().orthogonal();
        if (self.platforms[platform as usize].area.get_center() - from).dot(outward) > 0.0 {
            outward = -outward;
        }

        outward
    }

    pub fn ladder_outward(&self, ladder: &ShipLadder) -> Vec2 {
        self.outward(ladder.platform, ladder.from, ladder.to)
    }

    /// Down her side it follows her shell's half breadth, never through her plating; else its edge.
    pub fn ladder_at(&self, ladder: &ShipLadder, height: f64) -> Vec<Vec2> {
        let mut ends = vec![ladder.from, ladder.to];
        let outward = self.ladder_outward(ladder);
        let Some(structure) = &self.structure else {
            return ends;
        };

        if SimMath::abs(outward.y) < Self::SIDE_FACING {
            return ends;
        }

        let way = if outward.y > 0.0 { 1 } else { -1 };
        for end in &mut ends {
            let shell = structure.half_breadth_by_scan(end.x, height, way);
            if shell > 0.0 {
                *end = Vec2::new(end.x, shell * way as f64);
            }
        }

        ends
    }

    pub fn ladder_hold(&self, ladder: &ShipLadder, point: Vec2, height: f64) -> Vec2 {
        let hangs = self.ladder_at(ladder, height);
        Geometry2D::get_closest_point_to_segment(point, hangs[0], hangs[1])
    }

    /// The stand, unless her deck flares out over the ladder's foot: then a reach in past the hold.
    pub fn ladder_aim(&self, ladder: &ShipLadder, hold: Vec2, stand: Vec3, reach: f64) -> Vec3 {
        let inward = -self.ladder_outward(ladder);
        let edge = Geometry2D::get_closest_point_to_segment(hold, ladder.from, ladder.to);
        if (edge - hold).dot(inward) >= -reach {
            return stand;
        }

        let past = hold + (inward * reach);
        Vec3::new(past.x, stand.y, past.y)
    }

    pub fn seats_near(&self, seats: i32) -> i32 {
        SimMath::clamp_i32(seats, self.min_seats, self.max_seats)
    }

    /// C#'s null checks have no counterpart: a Vec holds no nulls.
    pub fn problems(&self, seats: i32) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        fn add(found: &mut Vec<String>, problem: &str) {
            found.push(format!("ship: {problem}"));
        }

        if self.freeboard <= 0.0 {
            add(&mut found, "freeboard must be positive");
        }

        if self.platforms.is_empty() {
            add(&mut found, "no platforms");
        }

        for platform in &self.platforms {
            if platform.area.size.x <= 0.0 || platform.area.size.y <= 0.0 {
                add(&mut found, "a platform has no area");
            }
        }

        for ramp in &self.ramps {
            if ramp.area.size.x <= 0.0 || ramp.area.size.y <= 0.0 {
                add(&mut found, "a ramp has no area");
            } else if SimMath::is_equal_approx(ramp.start_height, ramp.end_height) {
                add(&mut found, "a ramp does not rise");
            }
        }

        for blocker in self.standing() {
            if blocker.top <= blocker.bottom {
                add(&mut found, "a blocker has no height");
            } else if blocker.shape == BlockerShape::Box
                && (blocker.area.size.x <= 0.0 || blocker.area.size.y <= 0.0)
            {
                add(&mut found, "a box blocker has no area");
            } else if blocker.shape == BlockerShape::Cylinder && blocker.radius <= 0.0 {
                add(&mut found, "a cylinder blocker has no radius");
            }
        }

        let platforms = self.platforms.len() as i32;
        for railing in &self.railings {
            if railing.from.is_equal_approx(railing.to) {
                add(&mut found, "a railing has no length");
            } else if railing.platform < 0 || railing.platform >= platforms {
                add(
                    &mut found,
                    &format!("a railing names platform {}", railing.platform),
                );
            } else if !self.platforms[railing.platform as usize]
                .edge_holds(railing.from, railing.to)
            {
                add(
                    &mut found,
                    "a railing does not run along its platform's edge",
                );
            }
        }

        for ladder in &self.ladders {
            if ladder.from.is_equal_approx(ladder.to) {
                add(&mut found, "a ladder has no width");
            } else if ladder.platform < 0 || ladder.platform >= platforms {
                add(
                    &mut found,
                    &format!("a ladder names platform {}", ladder.platform),
                );
            } else if !self.platforms[ladder.platform as usize].edge_holds(ladder.from, ladder.to) {
                add(
                    &mut found,
                    "a ladder does not run along its platform's edge",
                );
            }
        }

        for room in &self.rooms {
            if room.area.size.x <= 0.0 || room.area.size.y <= 0.0 {
                add(&mut found, "a room has no area");
            }
        }

        let railings = self.railings.len() as i32;
        for prop in &self.props {
            found.extend(prop.problems());

            if prop.railing < -1 || prop.railing >= railings {
                add(
                    &mut found,
                    &format!("a prop hangs on railing {}", prop.railing),
                );
            }
        }

        let rooms = self.rooms.len() as i32;
        for spot in &self.bonus_spots {
            if spot.room < 0 || spot.room >= rooms {
                add(
                    &mut found,
                    &format!("a bonus spot names room {}", spot.room),
                );
            }
        }

        for lift in &self.lifts {
            for problem in lift.problems() {
                add(&mut found, &problem);
            }

            let car = self.car_of(lift).map(|car| &self.blockers[car]);
            if car.is_none() || car.map(|car| car.top) != lift.landings.last().copied() {
                add(
                    &mut found,
                    &format!("no car rises to {}'s highest landing", lift.name),
                );
            }

            // What stood on it there would stay behind as the car goes.
            for platform in &self.platforms {
                let stops = lift.landings.contains(&platform.height);
                if stops && car.is_some_and(|car| car.area.intersects(platform.area, false)) {
                    add(
                        &mut found,
                        &format!(
                            "{}'s car stops level with {} in its shaft",
                            lift.name, platform.name
                        ),
                    );
                }
            }
        }

        if self.min_seats < 1 || self.max_seats < self.min_seats {
            add(
                &mut found,
                "min_seats must be at least 1 and at most max_seats",
            );
        } else if seats < self.min_seats || seats > self.max_seats {
            add(
                &mut found,
                &format!(
                    "{seats} seats, where she takes {} to {}",
                    self.min_seats, self.max_seats
                ),
            );
        }

        if (self.spawns.len() as i32) < seats {
            add(
                &mut found,
                &format!("{} spawns for {seats} seats", self.spawns.len()),
            );
        }

        if let Some(structure) = &self.structure {
            found.extend(structure.problems());
        }

        found
    }
}
