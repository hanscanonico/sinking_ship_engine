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
//! Ported from the C# `Ai/WayThrough.cs`. `Begins` is a borrowed closure, and the doorway
//! questions take the graph's `Shared<Surfaces>` and borrow it a question at a time, since a
//! `Begins` asks the walk graph, which asks the same Surfaces.

use crate::ai::bot_floor_way::BotFloorWay;
use crate::brawl_rules::BrawlRules;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_ramp::{RampAxis, ShipRamp};
use crate::ship_room;
use crate::sim_math::SimMath;
use crate::sim_text::SimText;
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
        surfaces: &mut Surfaces,
        rules: &Arc<BrawlRules>,
        layout: &Arc<ShipLayout>,
        index: i32,
    ) -> bool {
        Self::flight_fault(surfaces, rules, layout, index).is_empty()
            && Self::solid_in(surfaces, rules, layout, index) == Vec3::INF
    }

    /// The first point along a layout's ramp's middle, every Stride, where a body's feet would stand inside something that holds it back (Surfaces.ObstacleContacts, as BotFooting.Walled asks it): a solid standing in the flight's run, its top more than a step over the flight there — a body walking down it walks into its face, and up it into its other one; Vec3.Inf where nothing does.
    pub fn solid_in(
        surfaces: &mut Surfaces,
        rules: &Arc<BrawlRules>,
        layout: &Arc<ShipLayout>,
        index: i32,
    ) -> Vec3 {
        for feet in Self::along(&layout.ramps[index as usize]) {
            let contacts = surfaces.obstacle_contacts(
                feet,
                rules.body_radius * Self::INSIDE,
                rules.body_height,
                rules.step_height,
                Surfaces::NONE,
                rules.crawl_height,
                rules.body_radius,
                false,
                None,
            );
            if !contacts.is_empty() {
                return feet;
            }
        }

        Vec3::INF
    }

    /// Why no body could walk a layout's ramp from end to end along its middle, or "" when one could: taken off it onto a higher flight between its ends (Surfaces.Under), else, somewhere along it, too little headroom over it even to crawl.
    pub fn flight_fault(
        surfaces: &mut Surfaces,
        rules: &Arc<BrawlRules>,
        layout: &Arc<ShipLayout>,
        index: i32,
    ) -> String {
        let surface = surfaces.ramp_surface(index);
        let points = Self::along(&layout.ramps[index as usize]);
        for &feet in &points {
            let on = surfaces.under(feet, rules.step_height, Surfaces::NONE);
            if on != surface
                && on != Surfaces::NONE
                && surfaces.is_ramp(on)
                && surfaces.height_at(on, feet) > feet.y + Self::OVER
            {
                return "stacked under another flight".to_string();
            }
        }

        for &feet in &points {
            let over = surfaces.ceiling(feet, rules.step_height) - feet.y;
            if over < rules.crawl_height {
                return format!(
                    "{} m over {}, too low to crawl",
                    SimText::fixed(over, 2),
                    feet
                );
            }
        }

        String::new()
    }

    /// The points along a ramp's middle every Stride, its ends left out, at its height there.
    fn along(ramp: &ShipRamp) -> Vec<Vec3> {
        let along_x = ramp.axis == RampAxis::X;
        let length = if along_x {
            ramp.area.size.x
        } else {
            ramp.area.size.y
        };
        let middle = ramp.area.get_center();
        let steps = SimMath::ceil_to_int(length / Self::STRIDE);
        let mut points = Vec::new();
        for step in 1..steps {
            let share = step as f64 / steps as f64;
            let x = if along_x {
                ramp.area.position.x + (ramp.area.size.x * share)
            } else {
                middle.x
            };
            let z = if along_x {
                middle.y
            } else {
                ramp.area.position.y + (ramp.area.size.y * share)
            };
            points.push(Vec3::new(x, ramp.height_at(x, z), z));
        }

        points
    }

    /// Where the walk graph's portals through a door, out of its room's floor at a height and back in, stand: as offsets from its middle toward its To end (Doorway), tried every Stride across it, then, where no body got through, every Fine; only offsets from low to high — the lane of a wide doorway that gives onto the floor past it, not onto a stair beside it (WalkDoors); NaN for a way no body goes, which the graph leaves out. Only the way out where ways is 1. Each way begins only where begins lets it (Crosses).
    /// C# defaults: low = double.NegativeInfinity, high = double.PositiveInfinity, ways = 2, begins = null.
    ///
    /// Surfaces is borrowed for each question alone: begins may ask it too (WalkDoors asks the graph).
    pub fn crossings(
        surfaces: &Shared<Surfaces>,
        rules: &Arc<BrawlRules>,
        door: &ship_room::Door,
        floor_height: f64,
        low: f64,
        high: f64,
        ways: i32,
        begins: Option<Begins<'_>>,
    ) -> Vec<f64> {
        let mut offs = vec![0.0; ways as usize];
        let outs = [door.outward, -door.outward];
        for (way, off_way) in offs.iter_mut().enumerate() {
            let outward = outs[way];
            let mut off = Self::doorway(
                surfaces,
                rules,
                door,
                floor_height,
                outward,
                true,
                Self::STRIDE,
                low,
                high,
                begins,
            );
            if off.is_nan() {
                off = Self::doorway(
                    surfaces,
                    rules,
                    door,
                    floor_height,
                    outward,
                    true,
                    Self::FINE,
                    low,
                    high,
                    begins,
                );
            }

            *off_way = off;
        }

        offs
    }

    /// Where along a door a body could go out through it from its room's floor at a height the way outward (its outward, or back in): how far from its middle toward its To end, tried at the middle, then every stride out from it either way, as far as a body's radius in from each jamb (Crosses), and only from low to high, held back by railings too unless rails is false, and beginning only where begins lets it (Crosses); NaN where nowhere. A stride finer than Stride skips the points Stride apart, which Crossings has tried already.
    /// C# defaults: rails = true, stride = Stride, low = double.NegativeInfinity, high = double.PositiveInfinity, begins = null.
    pub fn doorway(
        surfaces: &Shared<Surfaces>,
        rules: &Arc<BrawlRules>,
        door: &ship_room::Door,
        floor_height: f64,
        outward: Vec2,
        rails: bool,
        stride: f64,
        low: f64,
        high: f64,
        begins: Option<Begins<'_>>,
    ) -> f64 {
        let room = SimMath::max((door.width() * 0.5) - rules.body_radius, 0.0);
        let steps = SimMath::floor_to_int(room / stride);
        for index in 0..(steps * 2) + 1 {
            let off = stride
                * SimMath::ceil_to_int(index as f64 * 0.5) as f64
                * (if index % 2 == 1 { 1.0 } else { -1.0 });
            if off < low
                || off > high
                || (stride < Self::STRIDE
                    && SimMath::is_zero_approx(SimMath::fmod(off, Self::STRIDE)))
            {
                continue;
            }

            let at = Self::across(door, off, floor_height);
            if Self::crosses(
                surfaces,
                rules,
                Vec2::new(at.x, at.z),
                outward,
                floor_height,
                rails,
                begins,
            ) {
                return off;
            }
        }

        f64::NAN
    }

    /// The point on a door's line off from its middle toward its To end, at a floor's height.
    pub fn across(door: &ship_room::Door, off: f64, floor_height: f64) -> Vec3 {
        let at = door.middle() + ((door.to - door.from).normalized() * off);
        Vec3::new(at.x, floor_height, at.y)
    }

    /// Whether a body BotFloorWay.Snug of its radius round, standing on the floor at a point of a doorway's line a body's depth back from it, clear of everything that holds it back, walks straight out the way outward as deep past the line with nothing pushing it back: every Stride, its feet on what is under them a step up or down, the railings holding it as they hold a body walking there from the point before (#592); standing first where begins lets it, ending where it would begin the way back.
    fn crosses(
        surfaces: &Shared<Surfaces>,
        rules: &Arc<BrawlRules>,
        at: Vec2,
        outward: Vec2,
        floor_height: f64,
        rails: bool,
        begins: Option<Begins<'_>>,
    ) -> bool {
        let radius = rules.body_radius * BotFloorWay::SNUG;
        let depth = SimMath::ceil_to_int(rules.body_radius / Self::STRIDE);
        let mut feet = floor_height;
        let mut stood = false;

        // Where it stood the stride before, and on what, once it stands: the railings hold it as
        // the sim holds a body walking there from that point (#592).
        let mut came = Vec2::INF;
        let mut stood_on = Surfaces::NONE;
        for step in -depth..depth + 1 {
            let mut flat = at + (outward * (Self::STRIDE * step as f64));
            if step == 0 && !stood {
                flat = flat - (outward * Self::HAIR);
            }

            let mut point = Vec3::new(flat.x, feet, flat.y);
            let read = {
                let mut deck = surfaces.borrow_mut();
                let surface = deck.under(point, rules.step_height, Surfaces::NONE);
                if surface == Surfaces::NONE {
                    None
                } else {
                    point = point.with_y(deck.height_at(surface, point));
                    let mut held = deck.obstacle_contacts(
                        point,
                        radius,
                        rules.body_height,
                        rules.step_height,
                        Surfaces::NONE,
                        rules.crawl_height,
                        -1.0,
                        false,
                        None,
                    );
                    if rails {
                        held.extend(deck.rail_contacts(
                            point,
                            radius,
                            if stood { stood_on } else { surface },
                            rules.step_height,
                            rules.railing_height,
                            Some(came),
                            None,
                        ));
                    }

                    Some((surface, held))
                }
            };
            let Some((surface, held)) = read else {
                if stood || step >= 0 {
                    return false;
                }

                continue;
            };

            if stood
                && step > 0
                && held.is_empty()
                && begins.is_none_or(|begins| begins(point, surface, -outward))
            {
                return true;
            }

            if !stood {
                stood =
                    held.is_empty() && begins.is_none_or(|begins| begins(point, surface, outward));
                if !stood && step == 0 {
                    return false;
                }

                feet = if stood { point.y } else { feet };
                came = if stood { flat } else { came };
                stood_on = surface;
                continue;
            }

            feet = point.y;
            came = flat;
            stood_on = surface;
            for contact in &held {
                if contact.normal.dot(outward) < -Self::BACK {
                    return false;
                }
            }
        }

        false
    }
}

/// Whether a way may begin where a body stands with its feet at a point on a surface, the way out (WalkDoors.Begins). Called with Surfaces borrowed by nobody: it may ask it itself.
pub type Begins<'a> = &'a dyn Fn(Vec3, i32, Vec2) -> bool;
