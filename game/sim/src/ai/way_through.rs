//! Where a body gets through, so the walk graph routes no bot into a wall; asked once, at build.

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

pub struct WayThrough;

impl WayThrough {
    /// Metres between tries along a flight and across a doorway.
    pub const STRIDE: f64 = 0.125;

    /// Retried where no Stride got through: a way can lie between (No. 1 hold on the orlop, #514).
    pub const FINE: f64 = 0.03125;

    /// So two flights meeting end to end at one height do not take a body off each other.
    pub const OVER: f64 = 0.01;

    /// Cosine past which a contact pushes back; a jamb, square across the way, does not.
    pub const BACK: f64 = 0.5;

    /// Of a body's radius, as BotFooting.Walled: a ladder's well a body wide stands clear.
    pub const INSIDE: f64 = 0.1;

    /// Read on the room's side of the line: the floor there is the room's, not the next one's.
    pub const HAIR: f64 = 0.001;

    pub fn flight(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        layout: &Arc<ShipLayout>,
        index: i32,
    ) -> bool {
        Self::flight_fault(surfaces, rules, layout, index).is_empty()
            && Self::solid_in(surfaces, rules, layout, index) == Vec3::INF
    }

    /// The first point along her middle where feet stand in something; Vec3::INF where none.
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

    /// Why no body could walk the ramp end to end, or "" when one could.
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

    /// Every Stride along the middle, its ends left out.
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

    /// Offsets toward To of the ways out and back in, Stride then Fine; NaN where no body goes.
    pub fn crossings(doorway: &Doorway<'_>, low: f64, high: f64, ways: i32) -> Vec<f64> {
        let door = doorway.door;
        let mut offs = vec![0.0; ways as usize];
        let outs = [door.outward, -door.outward];
        for (way, off_way) in offs.iter_mut().enumerate() {
            let outward = outs[way];
            let mut off = Self::doorway(doorway, outward, true, Self::STRIDE, low, high);
            if off.is_nan() {
                off = Self::doorway(doorway, outward, true, Self::FINE, low, high);
            }

            *off_way = off;
        }

        offs
    }

    /// Middle out, either way within the jambs; NaN where nowhere. A finer stride skips Stride's.
    pub fn doorway(
        doorway: &Doorway<'_>,
        outward: Vec2,
        rails: bool,
        stride: f64,
        low: f64,
        high: f64,
    ) -> f64 {
        let Doorway {
            surfaces,
            rules,
            door,
            floor_height,
            begins,
        } = *doorway;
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

    pub fn across(door: &ship_room::Door, off: f64, floor_height: f64) -> Vec3 {
        let at = door.middle() + ((door.to - door.from).normalized() * off);
        Vec3::new(at.x, floor_height, at.y)
    }

    /// A snug body a body's depth back walks straight out as deep past the line, a step up or down.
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

        // The railings hold it as the sim holds a body walking from the stride before (#592).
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
                                near: rules.rail_near,
                                bevel: rules.end_bevel,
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

#[derive(Clone, Copy)]
pub struct Doorway<'a> {
    /// Borrowed per question: `begins` asks it too.
    pub surfaces: &'a Shared<Surfaces>,
    pub rules: &'a Arc<BrawlRules>,
    pub door: &'a ship_room::Door,
    pub floor_height: f64,
    /// None: anywhere.
    pub begins: Option<Begins<'a>>,
}

/// WalkDoors.Begins; called with Surfaces unborrowed, so it may ask it itself.
pub type Begins<'a> = &'a dyn Fn(Vec3, i32, Vec2) -> bool;
