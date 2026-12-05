//! The ship as data, in ship-local metres (D6): x toward the bow, z to starboard, y up, origin
//! on the main deck amidships. Collision never comes from a mesh; the greybox is generated from
//! this. Nothing here assumes a size or a deck count.
//!
//! Ported from the C# `ShipLayout.cs`.

use crate::geometry2d::Geometry2D;
use crate::ship_blocker::{BlockerShape, ShipBlocker};
use crate::ship_bonus_spot::ShipBonusSpot;
use crate::ship_ladder::ShipLadder;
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

/// The ship as data, in ship-local metres (D6): x toward the bow, z to starboard, y up, origin on the main deck amidships. Collision never comes from a mesh; the greybox is generated from this. Nothing here assumes a size or a deck count.
#[derive(Clone, Debug)]
pub struct ShipLayout {
    /// The file she was loaded from, by its name without its ending: what the Godot game reads off her resource_path (Fleet.NameOf). Empty for one made in code.
    pub resource_name: String,
    /// Height of the main deck above the sea when the ship is level and unsunk.
    pub freeboard: f64,
    /// How far under its top a deck's underside stands: the floor of a ship upside down (§5b.3, SH32).
    pub deck_thickness: f64,
    pub platforms: Vec<ShipPlatform>,
    /// The stairs between platforms; which platforms a ramp joins is where its ends lie.
    pub ramps: Vec<ShipRamp>,
    pub blockers: Vec<ShipBlocker>,
    /// Railing spans along platform edges; an edge with no span is open.
    pub railings: Vec<ShipRailing>,
    /// Boarding ladders: where a swimmer climbs up the side from the sea.
    pub ladders: Vec<ShipLadder>,
    /// Where seats start, ship-local; the match stream shuffles who gets which.
    pub spawns: Vec<Vec3>,
    /// The seats a match on her takes, fewest to most: the menu offers these (SH30, the start of SH21's bounds).
    pub min_seats: i32,
    pub max_seats: i32,
    /// The loose cargo (SH10), where each crate starts; the match moves them.
    pub props: Vec<ShipProp>,
    /// Rooms by name, for the lint, the walk graph, the HUD and the greybox; one rule reads a room's floor: a bonus comes to its spot only while that is dry (SH37, #311).
    pub rooms: Vec<ShipRoom>,
    /// Where bonuses can come aboard (#307): a point on a floor in each room below her main deck, naming its room — the spots the bonus plan brings them to (BonusPlan).
    pub bonus_spots: Vec<ShipBonusSpot>,
    /// Whether the dressed art (ShipArt) lofts her hull as ShipHull does: her generator cut her sections from that loft, and the art lint holds the two together. A ship lofted any other way is dressed all the same, her hull the shell her sections enclose (SectionHull, SH23). No rule reads it.
    pub dressed: bool,
    /// Where her shell's paint turns from her hull's to her superstructure's white, in metres up ship space: over it wherever her shell stands a deck higher still (SectionHull) — the Titanic's B deck. Infinity, the default, paints her shell hull to its top. No rule reads it.
    pub white_above: f64,
    /// The physics' view of the same hull (§5b.2): sections, cells, walls, openings and mass; null on a ship the physics does not float. No rule reads it yet (D13).
    pub structure: Option<Arc<ShipStructure>>,
}

impl Default for ShipLayout {
    /// The C# field initializers; C#'s own default where there is none.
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
            dressed: true,
            white_above: f64::INFINITY,
            structure: Default::default(),
        }
    }
}

impl ShipLayout {
    /// A ladder whose outward normal stands this near square to her centreline faces her side (LadderAt).
    pub const SIDE_FACING: f64 = 0.999;

    /// The index of the first room holding feet at a point (ShipRoom.Holds), or -1 when it stands in none.
    pub fn room_at(&self, ship_point: Vec3, step: f64) -> i32 {
        for (index, room) in self.rooms.iter().enumerate() {
            if room.holds(ship_point, step) {
                return index as i32;
            }
        }

        -1
    }

    /// The heights, ship space, over which an opening — a stretch of a gash — opens a place people can be: its part between the lowest floor of the rooms in its cell along it and the cell's top. A part of it wholly under every such floor opens none. An empty span (x past y) where it opens none. The breach drawn inside her and the hits report both read it (#148).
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

    /// Whether an opening, a stretch of a gash, opens a place people can be (OpenedPlace).
    pub fn opens_place(&self, opening: &ShipOpening) -> bool {
        let span = self.opened_place(opening);
        span.x < span.y
    }

    /// The middle of a railing, so far above its deck.
    pub fn railing_middle(&self, railing: i32, above: f64) -> Vec3 {
        let span = &self.railings[railing as usize];
        let middle = (span.from + span.to) * 0.5;
        Vec3::new(
            middle.x,
            self.platforms[span.platform as usize].height + above,
            middle.y,
        )
    }

    /// The unit normal, x/z, of a railing's span pointing off its platform: the way a lifebuoy hung on it faces (#273).
    pub fn railing_outward(&self, railing: i32) -> Vec2 {
        let span = &self.railings[railing as usize];
        self.outward(span.platform, span.from, span.to)
    }

    /// The unit normal of an edge's stretch from a point to another pointing off a platform.
    fn outward(&self, platform: i32, from: Vec2, to: Vec2) -> Vec2 {
        let mut outward = (to - from).normalized().orthogonal();
        if (self.platforms[platform as usize].area.get_center() - from).dot(outward) > 0.0 {
            outward = -outward;
        }

        outward
    }

    /// The unit normal, x/z, of a ladder's stretch of edge pointing off its platform: the way it hangs outboard.
    pub fn ladder_outward(&self, ladder: &ShipLadder) -> Vec2 {
        self.outward(ladder.platform, ladder.from, ladder.to)
    }

    /// Where a ladder hangs at a height (D6): its two ends, x/z — from, then to. A ladder down her side lies on her shell's side there, her structure's half breadth at each end's x (ShipStructure.HalfBreadth), so it follows her flare and her bilge from its deck down into the sea, never through her plating; on its deck's edge where her shell does not reach that height, on a ship with no structure, and for a ladder not down her side.
    ///
    /// The half breadth is ShipStructure's by its scan, which answers as HalfBreadth does for
    /// any x, and asks nothing of the shared structure's cache.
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

    /// The point of a ladder nearest a point, x/z, where it hangs at a height (LadderAt): where a swimmer there takes hold of it.
    pub fn ladder_hold(&self, ladder: &ShipLadder, point: Vec2, height: f64) -> Vec2 {
        let hangs = self.ladder_at(ladder, height);
        Geometry2D::get_closest_point_to_segment(point, hangs[0], hangs[1])
    }

    /// Where a swimmer taking hold of a ladder at a hold (LadderHold) swims for to climb it and stand at a point: there — on the way it passes the hold — unless that lies short of the hold, her deck flaring out over the ladder's foot; then a reach past the hold, in toward her, at the stand's height.
    pub fn ladder_aim(&self, ladder: &ShipLadder, hold: Vec2, stand: Vec3, reach: f64) -> Vec3 {
        let inward = -self.ladder_outward(ladder);
        let edge = Geometry2D::get_closest_point_to_segment(hold, ladder.from, ladder.to);
        if (edge - hold).dot(inward) >= -reach {
            return stand;
        }

        let past = hold + (inward * reach);
        Vec3::new(past.x, stand.y, past.y)
    }

    /// That many seats when she takes that many, else the nearest count she does.
    pub fn seats_near(&self, seats: i32) -> i32 {
        SimMath::clamp_i32(seats, self.min_seats, self.max_seats)
    }

    /// Every reason this layout cannot host so many seats; empty when it can.
    ///
    /// C#'s checks for a missing (null) part have no counterpart: a Vec holds no nulls.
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

        for blocker in &self.blockers {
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
