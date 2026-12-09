//! Where the walk graph's portals stand, so a route goes only where a body could get through: a
//! route through anywhere else walks a bot into it for good, so the graph leaves it out. Asked of
//! Surfaces once, as the graph is built, before any crate or broken railing is honoured.

use crate::ai::bot_floor_way::BotFloorWay;
use crate::brawl_rules::BrawlRules;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_ramp::{RampAxis, ShipRamp};
use crate::ship_room;
use crate::sim_math::SimMath;
use crate::sim_text::SimText;
use crate::surfaces::ObstacleBody;
use crate::surfaces::RailBody;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A doorway is crossed where a snug body stands on its floor a body's depth inside, on the side
/// it comes from, and walks straight out as deep past the line; a flight where nothing takes a
/// body off it, no solid stands in its run, and it has the headroom to crawl.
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
        Self::flight_fault(surfaces, rules, layout, index).is_empty()
            && Self::solid_in(surfaces, rules, layout, index) == Vec3::INF
    }

    /// The first point along a ramp's middle, every Stride, where a body's feet would stand inside
    /// something that holds it back (Surfaces.ObstacleContacts); Vec3.Inf where nothing does.
    pub fn solid_in(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        layout: &Arc<ShipLayout>,
        index: i32,
    ) -> Vec3 {
        for feet in Self::along(&layout.ramps[index as usize]) {
            let contacts = surfaces.obstacle_contacts(
                &ObstacleBody {
                    ship_point: feet,
                    radius: rules.body_radius * Self::INSIDE,
                    body_height: rules.body_height,
                    step: rules.step_height,
                    except_prop: Surfaces::NONE,
                    crawl_height: rules.crawl_height,
                    crawl_reach: rules.body_radius,
                    there: false,
                },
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
        surfaces: &Surfaces,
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

    /// Offsets from a door's middle toward its To end where the portals out of its room's floor
    /// and back in stand, low to high, tried every Stride then Fine; NaN for a way no body goes,
    /// only the way out where ways is 1. Surfaces is borrowed per question: begins asks it too.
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

    /// The offset from a door's middle toward its To end where a body could go out the way outward
    /// from its room's floor: at the middle, then every stride either way within the jambs, low to
    /// high (Crosses); NaN where nowhere. A stride finer than Stride skips what Stride has tried.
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

    /// Whether a snug body on the floor a body's depth back from a doorway's line walks straight
    /// out as deep past it, every Stride, feet a step up or down, held by railings as from the
    /// point before; it starts where begins lets it and ends where the way back would begin.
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
                let deck = surfaces.borrow();
                let surface = deck.under(point, rules.step_height, Surfaces::NONE);
                if surface == Surfaces::NONE {
                    None
                } else {
                    point = point.with_y(deck.height_at(surface, point));
                    let mut held = deck.obstacle_contacts(
                        &ObstacleBody {
                            ship_point: point,
                            radius,
                            body_height: rules.body_height,
                            step: rules.step_height,
                            except_prop: Surfaces::NONE,
                            crawl_height: rules.crawl_height,
                            crawl_reach: -1.0,
                            there: false,
                        },
                        None,
                    );
                    if rails {
                        held.extend(deck.rail_contacts(
                            &RailBody {
                                ship_point: point,
                                radius,
                                surface: if stood { stood_on } else { surface },
                                step: rules.step_height,
                                railing_height: rules.railing_height,
                            },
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
