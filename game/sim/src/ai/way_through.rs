//! Where the walk graph's portals stand, so that a route goes where a body could get through
//! (§7, #501). Along a flight, no other flight over it takes a body off it, no solid stands in
//! its run, and it has the headroom to crawl at least. Through a doorway one way, somewhere
//! across its width a body BotFloorWay.Snug of its radius round stands on its floor a body's
//! depth inside, clear of everything the sim holds a body back by, and walks straight out as
//! deep past its line with nothing pushing it back the way it came. It stands on the side it
//! comes from, not first past the line: a stair run on under a doorway, down in its well under
//! the floor, is no way out of the room whose floor its railings fence off (#551). WalkDoors
//! asks too that it stands in the zone the way leads out of, and comes to stand in the one it
//! leads into: on a stair a body is in the zone of the end it is nearer, so a stair run on
//! through a doorway is no way into the room past it either (#575). Standing on the line it
//! stands a hair on the room's side: a stair's head or another room's floor that begins there
//! is not the room's (#561). The sim holds a body on a stair by the railings along its sides by
//! its head (#552), and so is it held here. Where neither is true, a route through walks a bot
//! into it for good: there is no way round to find, so the graph leaves it out. Two flights
//! stacked in one well, the lower one under the upper's wedge: a body walking down the upper
//! one walks on along the lower one's head. A flight under a deck too low to crawl under, or
//! with a solid standing in its run (the layout lint holds every ship to none of either,
//! EveryFlightIsWalkedEndToEnd, #541). A railing holds a body on the side it came from,
//! whatever floor it stepped from (#592), so a doorway across a railed hole's edge lets no body
//! across it either way. A stair's high end in a doorway, machinery or furniture against it, a
//! railing in a doorway between two rooms. The layout lint holds every ship's rooms to a way
//! out and back in that a body takes (#514), so none is sealed off the graph by what it leaves
//! out (NoSealedRoom). Asked of Surfaces once, as the graph is built, before any crate or
//! broken railing is honoured.
//!
//! Ported from the C# `Ai/WayThrough.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::brawl_rules::BrawlRules;
use crate::ship_layout::ShipLayout;
use crate::ship_room;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Where the walk graph's portals stand, so that a route goes where a body could get through (§7, #501). Along a flight, no other flight over it takes a body off it, no solid stands in its run, and it has the headroom to crawl at least. Through a doorway one way, somewhere across its width a body BotFloorWay.Snug of its radius round stands on its floor a body's depth inside, clear of everything the sim holds a body back by, and walks straight out as deep past its line with nothing pushing it back the way it came. It stands on the side it comes from, not first past the line: a stair run on under a doorway, down in its well under the floor, is no way out of the room whose floor its railings fence off (#551). WalkDoors asks too that it stands in the zone the way leads out of, and comes to stand in the one it leads into: on a stair a body is in the zone of the end it is nearer, so a stair run on through a doorway is no way into the room past it either (#575). Standing on the line it stands a hair on the room's side: a stair's head or another room's floor that begins there is not the room's (#561). The sim holds a body on a stair by the railings along its sides by its head (#552), and so is it held here. Where neither is true, a route through walks a bot into it for good: there is no way round to find, so the graph leaves it out. Two flights stacked in one well, the lower one under the upper's wedge: a body walking down the upper one walks on along the lower one's head. A flight under a deck too low to crawl under, or with a solid standing in its run (the layout lint holds every ship to none of either, EveryFlightIsWalkedEndToEnd, #541). A railing holds a body on the side it came from, whatever floor it stepped from (#592), so a doorway across a railed hole's edge lets no body across it either way. A stair's high end in a doorway, machinery or furniture against it, a railing in a doorway between two rooms. The layout lint holds every ship's rooms to a way out and back in that a body takes (#514), so none is sealed off the graph by what it leaves out (NoSealedRoom). Asked of Surfaces once, as the graph is built, before any crate or broken railing is honoured.
pub struct WayThrough;

impl WayThrough {
    /// How far apart along a flight's middle, and across a doorway, a body is tried, in metres.
    pub const STRIDE: f64 = 0.125;

    /// How far apart across a doorway a body is tried again where no body got through it every Stride: a way through can lie between them (No. 1 hold's join on the orlop, #514).
    pub const FINE: f64 = 0.03125;

    /// How much higher than the flight another flight must stand over a point of it to take a body off it there: two flights meeting end to end at one height do not.
    pub const OVER: f64 = 0.01;

    /// How far a contact's normal may turn against a body's way through a doorway, as a cosine, before it pushes the body back: a jamb's, square across the way, does not.
    pub const BACK: f64 = 0.5;

    /// How much of a body's radius round its feet a flight's middle is looked at by for a solid standing in its run (SolidIn), as BotFooting.Walled looks: the sides of a ladder's well a body's width wide stand clear of it.
    pub const INSIDE: f64 = 0.1;

    /// How far on the room's side of a doorway's line a body standing on it is read: the floor there is the room's, not one that begins at the line.
    pub const HAIR: f64 = 0.001;

    /// Whether a body could walk a layout's ramp from end to end along its middle (FlightFault), its feet standing in nothing anywhere along it (SolidIn).
    pub fn flight(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        layout: &Arc<ShipLayout>,
        index: i32,
    ) -> bool {
        todo!()
    }

    /// The first point along a layout's ramp's middle, every Stride, where a body's feet would stand inside something that holds it back (Surfaces.ObstacleContacts, as BotFooting.Walled asks it): a solid standing in the flight's run, its top more than a step over the flight there — a body walking down it walks into its face, and up it into its other one; Vec3.Inf where nothing does.
    pub fn solid_in(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        layout: &Arc<ShipLayout>,
        index: i32,
    ) -> Vec3 {
        todo!()
    }

    /// Why no body could walk a layout's ramp from end to end along its middle, or "" when one could: taken off it onto a higher flight between its ends (Surfaces.Under), else, somewhere along it, too little headroom over it even to crawl.
    pub fn flight_fault(
        surfaces: &mut Surfaces,
        rules: &Arc<BrawlRules>,
        layout: &Arc<ShipLayout>,
        index: i32,
    ) -> String {
        todo!()
    }

    /// Where the walk graph's portals through a door, out of its room's floor at a height and back in, stand: as offsets from its middle toward its To end (Doorway), tried every Stride across it, then, where no body got through, every Fine; only offsets from low to high — the lane of a wide doorway that gives onto the floor past it, not onto a stair beside it (WalkDoors); NaN for a way no body goes, which the graph leaves out. Only the way out where ways is 1. Each way begins only where begins lets it (Crosses).
    /// C# defaults: low = double.NegativeInfinity, high = double.PositiveInfinity, ways = 2, begins = null.
    pub fn crossings(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        door: &ship_room::Door,
        floor_height: f64,
        low: f64,
        high: f64,
        ways: i32,
        begins: Option<Begins>,
    ) -> Vec<f64> {
        todo!()
    }

    /// Where along a door a body could go out through it from its room's floor at a height the way outward (its outward, or back in): how far from its middle toward its To end, tried at the middle, then every stride out from it either way, as far as a body's radius in from each jamb (Crosses), and only from low to high, held back by railings too unless rails is false, and beginning only where begins lets it (Crosses); NaN where nowhere. A stride finer than Stride skips the points Stride apart, which Crossings has tried already.
    /// C# defaults: rails = true, stride = Stride, low = double.NegativeInfinity, high = double.PositiveInfinity, begins = null.
    pub fn doorway(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        door: &ship_room::Door,
        floor_height: f64,
        outward: Vec2,
        rails: bool,
        stride: f64,
        low: f64,
        high: f64,
        begins: Option<Begins>,
    ) -> f64 {
        todo!()
    }

    /// The point on a door's line off from its middle toward its To end, at a floor's height.
    pub fn across(door: &ship_room::Door, off: f64, floor_height: f64) -> Vec3 {
        todo!()
    }
}

/// Whether a way may begin where a body stands with its feet at a point on a surface, the way out (WalkDoors.Begins).
pub type Begins = Arc<dyn Fn(Vec3, i32, Vec2) -> bool + Send + Sync>;
