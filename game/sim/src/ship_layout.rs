//! The ship as data, in ship-local metres (D6): x toward the bow, z to starboard, y up, origin
//! on the main deck amidships. Collision never comes from a mesh; the greybox is generated from
//! this. Nothing here assumes a size or a deck count.
//!
//! Ported from the C# `ShipLayout.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ship_blocker::ShipBlocker;
use crate::ship_bonus_spot::ShipBonusSpot;
use crate::ship_ladder::ShipLadder;
use crate::ship_platform::ShipPlatform;
use crate::ship_prop::ShipProp;
use crate::ship_railing::ShipRailing;
use crate::ship_ramp::ShipRamp;
use crate::ship_room::ShipRoom;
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
        todo!()
    }

    /// The heights, ship space, over which an opening — a stretch of a gash — opens a place people can be: its part between the lowest floor of the rooms in its cell along it and the cell's top. A part of it wholly under every such floor opens none. An empty span (x past y) where it opens none. The breach drawn inside her and the hits report both read it (#148).
    pub fn opened_place(&self, opening: &ShipOpening) -> Vec2 {
        todo!()
    }

    /// Whether an opening, a stretch of a gash, opens a place people can be (OpenedPlace).
    pub fn opens_place(&self, opening: &ShipOpening) -> bool {
        todo!()
    }

    /// The middle of a railing, so far above its deck.
    pub fn railing_middle(&self, railing: i32, above: f64) -> Vec3 {
        todo!()
    }

    /// The unit normal, x/z, of a railing's span pointing off its platform: the way a lifebuoy hung on it faces (#273).
    pub fn railing_outward(&self, railing: i32) -> Vec2 {
        todo!()
    }

    /// The unit normal, x/z, of a ladder's stretch of edge pointing off its platform: the way it hangs outboard.
    pub fn ladder_outward(&self, ladder: &ShipLadder) -> Vec2 {
        todo!()
    }

    /// Where a ladder hangs at a height (D6): its two ends, x/z — from, then to. A ladder down her side lies on her shell's side there, her structure's half breadth at each end's x (ShipStructure.HalfBreadth), so it follows her flare and her bilge from its deck down into the sea, never through her plating; on its deck's edge where her shell does not reach that height, on a ship with no structure, and for a ladder not down her side.
    pub fn ladder_at(&self, ladder: &ShipLadder, height: f64) -> Vec<Vec2> {
        todo!()
    }

    /// The point of a ladder nearest a point, x/z, where it hangs at a height (LadderAt): where a swimmer there takes hold of it.
    pub fn ladder_hold(&self, ladder: &ShipLadder, point: Vec2, height: f64) -> Vec2 {
        todo!()
    }

    /// Where a swimmer taking hold of a ladder at a hold (LadderHold) swims for to climb it and stand at a point: there — on the way it passes the hold — unless that lies short of the hold, her deck flaring out over the ladder's foot; then a reach past the hold, in toward her, at the stand's height.
    pub fn ladder_aim(&self, ladder: &ShipLadder, hold: Vec2, stand: Vec3, reach: f64) -> Vec3 {
        todo!()
    }

    /// That many seats when she takes that many, else the nearest count she does.
    pub fn seats_near(&self, seats: i32) -> i32 {
        todo!()
    }

    /// Every reason this layout cannot host so many seats; empty when it can.
    pub fn problems(&self, seats: i32) -> Vec<String> {
        todo!()
    }
}
