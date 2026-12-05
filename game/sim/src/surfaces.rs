//! The only door to spatial questions about the ship (D6, D13): what a body stands on within a
//! step, how high a surface is under a point, where a falling body lands, what holds a body
//! back in the deck plane, whether a shove's line is blocked, whether one body's eyes see
//! another's, whether a walk ends in a drop, whether a point or a floor is wet, and where a
//! swimmer climbs out of the sea. Surfaces are numbered platforms first, then ramps, then
//! blocker tops, each in layout order. A blocker's top is stood on and landed on like a
//! platform's; a wall is a blocker and its doorways are the gaps between walls. Nothing here
//! assumes a size or a deck count, and nothing reads the layout's rooms. What still stands is
//! the pose's to say (D7): a collapsed platform, its ladders and a failed railing are gone from
//! every answer once Honour() has been handed a pose that says so. The match's own state comes
//! in the same way (SH10): the railings it has broken are gone like failed ones, and its crates
//! stand where it says — each an upright circle that holds a body back as a round blocker does,
//! and whose lid, surface Count() + its index, is stood on and landed on like a blocker's top.
//! Every query looks only at the surfaces whose areas and heights reach the cells and bands of
//! its grid (SpatialIndex, SH18) that its own do. The Godot game's Surfaces asks the game's
//! extension where it is loaded (its `native` mirror); the GDScript it is held to is the one
//! path here. What ObstacleContacts, RailContacts and ShapeStock read of it — its own lists,
//! private there by their underscore — is internal here.
//!
//! Ported from the C# `Surfaces.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::brawl_rules::BrawlRules;
use crate::door_leaves::DoorLeaves;
use crate::fallen_funnels::FallenFunnels;
use crate::index_rules::IndexRules;
use crate::prop_stands::PropStands;
use crate::prop_state::PropState;
use crate::rect2::Rect2;
use crate::shared::Shared;
use crate::ship_blocker::ShipBlocker;
use crate::ship_layout::ShipLayout;
use crate::ship_platform::ShipPlatform;
use crate::ship_pose::ShipPose;
use crate::ship_railing::ShipRailing;
use crate::ship_ramp::ShipRamp;
use crate::spatial_index::SpatialIndex;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A body's circle overlapping something that holds it back.
#[derive(Clone, Debug)]
pub struct Contact {
    /// Unit vector in the ship plane (x, z), from what was touched toward the body.
    pub normal: Vec2,
    /// How far the circle reaches into it.
    pub depth: f64,
    /// The layout's railing it is, by index, or -1 for anything else.
    pub railing: i32,
    /// The layout's crate it is, by index — one moves when met hard (Hazards) — or -1.
    pub prop: i32,
}

impl Contact {
    /// C# defaults: span = -1.
    pub fn new(outward: Vec2, overlap: f64, span: i32) -> Self {
        todo!()
    }
}

/// A way out of the sea: where the climb puts a swimmer's feet, standing, on which surface, and where a swimmer swims for to take it — past its hold on a ladder in under a deck that flares out over it, else where it stands (ClimbOut()).
#[derive(Clone, Debug)]
pub struct Climb {
    pub stand: Vec3,
    pub surface: i32,
    pub aim: Vec3,
}

impl Climb {
    pub fn new(feet: Vec3, onto: i32) -> Self {
        todo!()
    }
}

/// The only door to spatial questions about the ship (D6, D13): what a body stands on within a step, how high a surface is under a point, where a falling body lands, what holds a body back in the deck plane, whether a shove's line is blocked, whether one body's eyes see another's, whether a walk ends in a drop, whether a point or a floor is wet, and where a swimmer climbs out of the sea. Surfaces are numbered platforms first, then ramps, then blocker tops, each in layout order. A blocker's top is stood on and landed on like a platform's; a wall is a blocker and its doorways are the gaps between walls. Nothing here assumes a size or a deck count, and nothing reads the layout's rooms. What still stands is the pose's to say (D7): a collapsed platform, its ladders and a failed railing are gone from every answer once Honour() has been handed a pose that says so. The match's own state comes in the same way (SH10): the railings it has broken are gone like failed ones, and its crates stand where it says — each an upright circle that holds a body back as a round blocker does, and whose lid, surface Count() + its index, is stood on and landed on like a blocker's top. Every query looks only at the surfaces whose areas and heights reach the cells and bands of its grid (SpatialIndex, SH18) that its own do. The Godot game's Surfaces asks the game's extension where it is loaded (its `native` mirror); the GDScript it is held to is the one path here. What ObstacleContacts, RailContacts and ShapeStock read of it — its own lists, private there by their underscore — is internal here.
pub struct Surfaces {
    pub(crate) platforms: Arc<Vec<ShipPlatform>>,
    pub(crate) ramps: Arc<Vec<ShipRamp>>,
    pub(crate) blockers: Arc<Vec<ShipBlocker>>,
    pub(crate) railings: Arc<Vec<ShipRailing>>,
    /// Per railing, the unit normal pointing onto its platform.
    pub(crate) rail_normals: Arc<Vec<Vec2>>,
    /// Per platform, its railings in layout order: a body on a deck meets no other.
    pub(crate) platform_rails: Arc<Vec<Vec<i32>>>,
    /// The layout: her ladders, and where they hang (ShipLayout.LadderAt).
    pub(crate) layout: Arc<ShipLayout>,
    /// The grid's cells this was built on: what a frame built from it is built on too (Faces).
    pub(crate) rules: Arc<IndexRules>,
    /// Where her solid props stand as Honour() was last told (PropKind, #273), on their own grid: Hazards tells it of each crate as it moves.
    pub stands: PropStands,
    /// How many times a pose honoured has changed her for what stands on her: a funnel come down, a deck or a railing gone. A crate at rest is still at rest only while this does not change (Hazards) — and while no door's leaf has slid by it (Doors).
    pub shapes: i32,
    /// The watertight doors, as far shut as the last pose honoured has them.
    pub doors: Shared<DoorLeaves>,
    /// The numbers of the first ramp, the first blocker top and the first crate's lid: every surface before the lids is the ship's own.
    pub(crate) first_ramp: i32,
    pub(crate) first_top: i32,
    pub(crate) first_lid: i32,
    /// Per ladder, the unit normal pointing onto its platform.
    pub(crate) ladder_normals: Arc<Vec<Vec2>>,
    /// The grid of the surfaces, by number, over the layout's bounds; and of the rails, by index.
    pub(crate) grid: SpatialIndex,
    pub(crate) rail_grid: SpatialIndex,
    /// Per surface, 1 while it is gone: a collapsed platform, and the tops of the blockers standing flush under it — the roof's edge goes with the roof. A crate's lid is gone while its stand is (PropStands.Gone).
    pub(crate) gone: Vec<u8>,
    /// Per railing, 1 while it has failed, or its platform is gone.
    pub(crate) rail_gone: Vec<u8>,
    /// What the last pose honoured said, so an unchanged one costs nothing.
    honoured_collapsed: Vec<String>,
    honoured_broken: Vec<i32>,
    /// The last pose Honour() was handed, and the railings the match had broken with it.
    honoured_pose: Option<Arc<ShipPose>>,
    honoured_by_match: Vec<i32>,
    /// Lists the questions a bot asks at every step it probes work in, made once and emptied as each is asked, so asking makes nothing: the crates over a point (Under), what ObstacleContacts.Any gathers, and what a long line passes over (SpatialIndex.AlongInto) for Railed, Blocked and LineOfSight. No question asked while one of these is read uses it.
    under_props: Vec<i32>,
    pub(crate) any_props: Vec<i32>,
    pub(crate) any_flats: Vec<Rect2>,
    pub(crate) any_corners: Vec<Vec2>,
    pub(crate) any_corners_of: Vec<i32>,
    railed_along: Vec<i32>,
    blocked_along: Vec<i32>,
    sight_along: Vec<i32>,
    /// Per surface, its area, and how low its sides reach and how high it stands — what holds a body back and hides what is behind it: a blocker from its bottom to its top, a ramp from its base to its high end, a deck at its height — a deck over a lower one is a slab, and a deck over none the top of the hull, solid all the way down.
    pub(crate) areas: Arc<Vec<Rect2>>,
    pub(crate) bottoms: Arc<Vec<f64>>,
    pub(crate) tops: Vec<f64>,
    /// 1 for a level rectangle — a platform, a box's top — whose area and top are all there is to standing on it.
    pub(crate) level_rects: Arc<Vec<u8>>,
    /// Per cell of the index: its platforms, and for each the nearest the height of any other surface of the cell comes to it — a body on it with a step short of that stands on it and nothing else there, but for a crate.
    pub(crate) floors: Arc<Vec<Vec<i32>>>,
    pub(crate) floor_clearances: Vec<Vec<f64>>,
    /// Her funnels, lying where the last pose honoured has them fallen.
    pub(crate) fallen: FallenFunnels,
}

impl Surfaces {
    pub const NONE: i32 = -1;

    /// How much of a floor's clearance Under() leaves unused: a ramp's height between its ends may round past them.
    pub const CLEARANCE_SLACK: f64 = 0.000001;

    /// ObstacleContacts' stair under the feet before it has been looked for.
    pub const UNASKED: i32 = -2;

    /// A layout's surfaces, on a grid of the rules' cells — or, given another Surfaces built over that layout, its built shape shared (ShapeStock). The Godot game reads the data's grid where none is given; here whoever makes one gives it, or the one to share.
    /// C# defaults: like = null.
    pub fn new(
        layout: Arc<ShipLayout>,
        grid: Option<Arc<IndexRules>>,
        like: Option<Shared<Surfaces>>,
    ) -> Self {
        todo!()
    }

    /// Takes a pose's collapsed platforms, failed railings and shut watertight doors as the ship's until the next pose, with the railings broken by the match and its crates where the props have them: whoever asks about a tick hands its pose here first. Holds nothing it is not handed, so a match resumed from a snapshot stands on the same ship. Stood: the props are only the crates changed since it last stood them all, each stood alone; the rest stand as they stood.
    /// C# defaults: broken = null, props = null, stood = false.
    pub fn honour(
        &mut self,
        pose: &Arc<ShipPose>,
        broken: Option<&[i32]>,
        props: Option<&[PropState]>,
        stood: bool,
    ) {
        todo!()
    }

    /// How many surfaces there are, platforms, ramps and blocker tops together; the crates' lids are numbered after them.
    pub fn count(&self) -> i32 {
        todo!()
    }

    pub fn platform_count(&self) -> i32 {
        todo!()
    }

    pub fn is_ramp(&self, surface: i32) -> bool {
        todo!()
    }

    pub fn is_blocker_top(&self, surface: i32) -> bool {
        todo!()
    }

    /// The surface number of the layout's ramp at an index.
    pub fn ramp_surface(&self, ramp: i32) -> i32 {
        todo!()
    }

    /// How high a surface stands under a point's x/z.
    pub fn height_at(&self, surface: i32, ship_point: Vec3) -> f64 {
        todo!()
    }

    /// The surface a body with its feet at a point stands on: the highest one under it whose height there is within a step of the feet, up or down — never the lid of the crate excepted. None when every surface under it is farther below than that — it falls — or there is none at all.
    /// C# defaults: exceptProp = None.
    pub fn under(&mut self, ship_point: Vec3, step: f64, except_prop: i32) -> i32 {
        todo!()
    }

    /// Where a body falling straight down from a point lands: the highest surface under it at or below its height — never the lid of the crate excepted — or None when nothing is: the sea.
    /// C# defaults: exceptProp = None.
    pub fn landing(&mut self, ship_point: Vec3, except_prop: i32) -> i32 {
        todo!()
    }

    /// How high a head rising from a point may go: the lowest underside over it — a deck's, a ramp's, a blocker's, one still standing — more than a clearance above the feet, or infinity when nothing is. Anything nearer the feet than that is underfoot.
    pub fn ceiling(&mut self, ship_point: Vec3, clearance: f64) -> f64 {
        todo!()
    }

    /// The platform or ramp a body on a surface walks on: a blocker top's is the highest of them under its middle at or below that top, past every blocker top — the deck a wall's top stands flush with, over it across its width there, which a body steps onto it from and walks on as that deck (#558), but not a floor whose edge a step's riser stands half under; else where a body stepping off its middle comes down — or None when that is the sea; any other surface is its own. Its top is read as the layout has it, never as a point's float32: a floor at a height that rounds under it is not passed.
    pub fn footing(&mut self, surface: i32) -> i32 {
        todo!()
    }

    /// The platforms a ramp joins: at its start end, then at its end end — the platform at that end's height under the middle of that end's edge, or None, and None too when either corner of the edge stands over no platform at that height. A deck may be several platforms that touch, so an edge may run from one onto the next.
    pub fn joins(&self, ramp_surface_id: i32) -> Vec<i32> {
        todo!()
    }

    /// What holds back a body so tall with its feet at a point, a circle of a radius: every blocker and crate — but the crate excepted — its height overlaps, and every surface's edge too high above its feet to step onto but not clear overhead — a deck over another is a slab, a deck over none the top of a solid hull, a ramp a solid wedge. A body that can crawl crawlHeight tall ducks under any of those whose underside is that high over its feet or higher where it has a floor to crawl on under it, its middle crawlReach in under the edge — the circle's radius when that is negative (ObstacleContacts): a deck edge over a stair, with none, still holds it. On a stair, each is measured from the stair carried on to it, not from the feet: the deck at its head and a wall's top flush with that deck are where it goes, not a step too high, and the stair going on down under a deck edge is a floor to crawl on. The flat pieces that hold it — decks and box blockers — hold it as one: where one piece's corner lies on another's face, carried on toward the body, or inside it, that corner is a seam and holds nothing back (#566). Asked of a body that is there already, to move it out of what it is in, rather than of a place it might stand: a deck over another, a slab, is all edge, and holds a body there only while its circle is over an edge of it — wholly in under its area the body is through the deck, under it or sunk into it, and at no edge of it however far off the nearest one is. One contact per direction, the deepest; a crate's names it (Contact.Prop). ObstacleContacts works it. Made in into when it is given — a list of the asker's, emptied first, what an asker at every step of every crate hands in — else in a list of its own.
    /// C# defaults: exceptProp = None, crawlHeight = double.PositiveInfinity, crawlReach = -1.0, there = false, into = null.
    pub fn obstacle_contacts(
        &self,
        ship_point: Vec3,
        radius: f64,
        body_height: f64,
        step: f64,
        except_prop: i32,
        crawl_height: f64,
        crawl_reach: f64,
        there: bool,
        into: Option<&[Contact]>,
    ) -> Vec<Contact> {
        todo!()
    }

    /// Whether anything holds that body back at all: ObstacleContacts(...).Count != 0, to the last case, asked with nothing made — what a bot probing the floor asks.
    /// C# defaults: exceptProp = None, crawlHeight = double.PositiveInfinity, crawlReach = -1.0, there = false.
    pub fn any_obstacle(
        &self,
        ship_point: Vec3,
        radius: f64,
        body_height: f64,
        step: f64,
        except_prop: i32,
        crawl_height: f64,
        crawl_reach: f64,
        there: bool,
    ) -> bool {
        todo!()
    }

    /// Whether any railing holds back a circle of a radius standing on a surface at a point: RailContacts(...).Count != 0 with no cameFrom, asked with nothing made.
    pub fn any_rail(
        &self,
        ship_point: Vec3,
        radius: f64,
        surface: i32,
        step: f64,
        railing_height: f64,
    ) -> bool {
        todo!()
    }

    /// Every railing that holds back a circle of a radius on its feet on a surface, centred on a point, one per direction. On a platform, the platform's own railings, which keep it on its deck. On a stair, every railing whose deck the feet could step up onto, or whose top stands over them — the floor's railing along the stair's side near its head or foot, across the way off it there (#552) — each held to from the stair's side of its line. A railing holds only along its span: a centre level with a gap is touching nothing. A body that has walked there this tick from cameFrom (x/z) meets those of the surface it stands over too, and any railing it crossed, on the side it came from (RailContacts.Walked, #592). No cameFrom is a Vec2.Inf. Made in into when it is given, as ObstacleContacts is.
    /// C# defaults: cameFrom = null, into = null.
    pub fn rail_contacts(
        &self,
        ship_point: Vec3,
        radius: f64,
        surface: i32,
        step: f64,
        railing_height: f64,
        came_from: Option<Vec2>,
        into: Option<&[Contact]>,
    ) -> Vec<Contact> {
        todo!()
    }

    /// Every railing that holds back a body in the air so tall with its feet at a point, a circle of a radius whose centre stood at cameFrom (x/z) before it moved: one standing railingHeight on a deck the body overlaps in height — feet below the rail's top, head above its deck — whose span the circle overlaps, met from its platform's side, where the body came from. One per direction. Made in into when it is given, as ObstacleContacts is.
    /// C# defaults: into = null.
    pub fn airborne_rail_contacts(
        &mut self,
        ship_point: Vec3,
        came_from: Vec2,
        radius: f64,
        body_height: f64,
        railing_height: f64,
        into: Option<&[Contact]>,
    ) -> Vec<Contact> {
        todo!()
    }

    /// Whether a railing holds back a body on its feet walking the straight path from a point, on a surface, to another (x/z), its feet from the one's height to the other's: a span of the surface's own it crosses; on a stair, one along its side that holds a body there (RailContacts), crossed going away from the stair; and one along the edge of a floor the walk crosses onto at its feet's height, crossed going off that floor (#553) — a railing holds a body on its own floor.
    pub fn railed(
        &mut self,
        from_point: Vec3,
        to_point: Vec3,
        surface: i32,
        rules: &Arc<BrawlRules>,
    ) -> bool {
        todo!()
    }

    /// Whether a blocker stands across the straight line from a point to another (x/z) at the height of bodies so tall with their feet at either end — what a shove cannot pass through. A blocker stands between them only where it rises into both, so one a body stands on top of never shields it.
    pub fn blocked(
        &mut self,
        from_point: Vec3,
        to_point: Vec3,
        body_height: f64,
        step: f64,
    ) -> bool {
        todo!()
    }

    /// The stretches of the straight line from a point to another (x/z) that no blocker stands across at the height of a body so tall with its feet at the first's height — the gaps between walls: each a (start, end) in metres from the first point, in order.
    pub fn clear_stretches(
        &mut self,
        from_point: Vec3,
        to_point: Vec3,
        body_height: f64,
        step: f64,
    ) -> Vec<Vec2> {
        todo!()
    }

    /// Whether nothing stands between the eyes at a point and another (ship space) to hide one from the other under a pose: no blocker — a wall, a funnel — no deck or stair still standing, and not the hull, a deck over none being solid all the way down. The gaps between walls and the openings a deck leaves over a stair hide nothing, so doorways and companionways are seen through; nor does a crate or a railing, as neither stops a shove's line. The one answer to who sees whom (D13): the bots' view and the first-person HUD's marks both ask it.
    pub fn line_of_sight(
        &mut self,
        from_point: Vec3,
        to_point: Vec3,
        pose: &Arc<ShipPose>,
    ) -> bool {
        todo!()
    }

    /// Whether walking straight from a point (the feet) toward another's x/z, stepping up or down at most a step at a time, walks off an edge before a wall stops it.
    pub fn drops(&mut self, from_point: Vec3, to_point: Vec3, step: f64) -> bool {
        todo!()
    }

    /// Flooded is geometry (D7): below the water a point is in under the schedule's pose — its cell's, found by the pose's CellMap, or the sea's outside her. A cell holding no more than CellMap.Dry over its floor there is dry: a dry cell's water stands at its floor, and a point on it is not wet by its height's last bit.
    pub fn wet(&self, ship_point: Vec3, pose: &Arc<ShipPose>) -> bool {
        todo!()
    }

    /// Whether a surface is under the water at its middle.
    pub fn flooded(&self, surface: i32, pose: &Arc<ShipPose>) -> bool {
        todo!()
    }

    /// Whether water stands anywhere on the floor over an area (x/z) at a height under a pose: on its lowest corner in the world, its first to go under, by the water of the cell its middle lies in — or the sea's, outside her. A room's floor lies in one cell of hers (FloodCell), its area drawn out to its walls' middles, where the cells past them begin: its corners are read in its middle's cell, never in those.
    pub fn floor_wet(&self, area: Rect2, height: f64, pose: &Arc<ShipPose>) -> bool {
        todo!()
    }

    /// How high the middle of a surface stands in the world under a pose.
    pub fn world_height(&self, surface: i32, pose: &Arc<ShipPose>) -> f64 {
        todo!()
    }

    /// The platform still standing whose middle stands highest in the world under a pose; ties go to the lower number.
    pub fn highest_platform(&self, pose: &Arc<ShipPose>) -> i32 {
        todo!()
    }

    /// Whether every surface still standing is more than a depth under the sea under a pose, all over: the ship is gone.
    pub fn sunk(&self, pose: &Arc<ShipPose>, depth: f64) -> bool {
        todo!()
    }

    /// Where a swimmer with its feet at a point gets out of the sea under a pose pressing along toward (a unit vector, x/z), a body as the rules size it, climbing as high as climbReach over the water — its own (SeatRules): up a standing ladder it is at that reach of (ShipLayout.LadderAt), however high; else onto the surface past an edge within a radius of its circle that holds it back and stands no more than that above the water it swims in — a railing never stops it, a deck over its head too low to stand up under does: in a pocket it climbs onto a dry face inside it (Q22), never up through the ceiling or out over a wall under it. Either way the climb ends with the circle on a surface a radius past that edge — a deck, a stair or a box's top, never a round blocker's — under less than stand_depth of the sea, clear of everything that would hold it back, with no wall across the way at that height. Null when there is no way out there.
    pub fn climb_out(
        &mut self,
        feet: Vec3,
        toward: Vec2,
        pose: &Arc<ShipPose>,
        rules: &Arc<BrawlRules>,
        climb_reach: f64,
    ) -> Option<Climb> {
        todo!()
    }

    /// The way out of the sea nearest a swimmer with its feet at a point, within a distance across the water and with no wall across the swim, climbing as high as climbReach over the water (ClimbOut): a ladder where ClimbOut takes hold of it, or the point of a surface nearest the swimmer — a ramp's, moved along it to the waterline — when that point stands within that reach above the sea and no deeper than stand_depth under it, and ClimbOut finds a way up there. A surface whose nearest point is out of reach is passed over, even where another part of it is not. Null when there is none. Tried, a distance this question was asked within before, from these feet and under this pose, and came to nothing: every way out nearer than that is known to fail, and is not looked at again (BotSwim asks again further out).
    /// C# defaults: tried = 0.0.
    pub fn nearest_climb(
        &mut self,
        feet: Vec3,
        pose: &Arc<ShipPose>,
        rules: &Arc<BrawlRules>,
        within: f64,
        climb_reach: f64,
        tried: f64,
    ) -> Option<Climb> {
        todo!()
    }

    /// The highest of the first so many surfaces — crates' lids last, but the one excepted's — under a point at or below its height; ties go to the lower number. The lids are numbered after every other surface and come after them: a question stopping short of them looks for none.
    /// C# defaults: exceptProp = None.
    pub fn highest_at_or_below(
        &mut self,
        ship_point: Vec3,
        surfaces: i32,
        except_prop: i32,
    ) -> i32 {
        todo!()
    }

    /// The layout's railing at an index holding back a circle of a radius at a point onto its platform's side, or off it when off, or null when the circle is clear of it or level with no part of its span.
    /// C# defaults: off = false.
    pub fn rail_contact(&self, index: i32, point: Vec2, radius: f64, off: bool) -> Option<Contact> {
        todo!()
    }

    /// Whether a surface is the top of a round blocker — a funnel, a mast: nothing a swimmer climbs onto.
    pub fn is_round_top(&self, surface: i32) -> bool {
        todo!()
    }

    pub fn blocker_of(&self, surface: i32) -> ShipBlocker {
        todo!()
    }
}
