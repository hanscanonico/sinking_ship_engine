//! Her rudder, stern frame, bossings and screws as her builders drew them (ADR 0385).

use crate::axes;
use crate::fittings::{stand_scaled, Fittings};
use crate::hull_drawing::BOOT_ABOVE;
use crate::hull_shape::HullShape;
use crate::mesh_builder::{MeshBuilder, Ring};
use crate::paint::ShipPaint;
use crate::ship_looks;
use crate::stern_gear::{self, by_height};
use glam::{Vec2, Vec3};
use sim::ship_layout::ShipLayout;
use std::f64::consts::PI;

pub const WING_PROPELLER: &str = "wing_propeller";
pub const MIDDLE_PROPELLER: &str = "middle_propeller";

/// Metres, in her data's axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameLooks {
    /// Its after edge (x, y), heel to head.
    pub rudder: &'static [[f64; 2]],
    /// The heights of its cast arms, and of its hinges on her sternpost.
    pub arms: &'static [f64],
    pub hinges: &'static [f64],
    /// Her sternpost's after face, and its fore one, where the screw's aperture starts.
    pub post: [f64; 2],
    /// The aperture's fore end, its foot and its head.
    pub aperture: [f64; 3],
    pub screws: &'static [Screw],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screw {
    /// The middle of its boss (x, y, z).
    pub at: [f64; 3],
    /// Out to its blades' tips.
    pub reach: f64,
}

/// How far down the aperture's head is rounded into its sides.
const ARCH_ROUND: f64 = 1.7;

const POST_HALF: f64 = 0.27;
const SOLE_DEPTH: f64 = 0.4;

/// Clear of her sternpost, for its hinges.
const RUDDER_GAP: f64 = 0.3;
const RUDDER_HALF: f64 = 0.2;
const RUDDER_EDGE: f64 = 0.04;
const RUDDER_ROWS: usize = 30;
const RUDDER_SHARES: [f64; 7] = [0.0, 0.04, 0.2, 0.45, 0.7, 0.9, 1.0];

const ARM_HALF: f64 = 0.24;
const ARM_PROUD: f64 = 0.15;
/// Short of the rudder's after edge.
const ARM_SHORT: f64 = 0.4;

const HINGE_RADIUS: f64 = 0.36;
const HINGE_HIGH: f64 = 0.5;
const HINGE_SIDES: usize = 14;

/// Her bossing's radius where it leaves her side, and at its after end.
const BOSS_FROM: f64 = 0.5;
const BOSS_TO: f64 = 0.78;
/// How far over and under her shaft it springs from her side.
const BOSS_OVER: f64 = 2.1;
const BOSS_UNDER: f64 = 1.3;
/// How far forward of its screw it ends.
const BOSS_SHORT: f64 = 1.0;
const BOSS_STEP: f64 = 0.8;
const BOSS_LONGEST: f64 = 40.0;
const BOSS_ROUND: usize = 14;
const BOSS_WEB: usize = 6;
/// Past straight up and down, the arc of her boss that stands out of its web.
const BOSS_ARC: f64 = 0.62;

const SHAFT_RADIUS: f64 = 0.33;

/// Her propeller models' radius over their boss, which a screw is scaled by.
const MODEL_REACH: f64 = stern_gear::BLADE_REACH + stern_gear::HUB;

impl FrameLooks {
    /// How high her shell is cut up for her middle screw; none clear of its aperture.
    pub fn arch(&self, x: f64) -> Option<f64> {
        let (aft, [fore, foot, head]) = (self.post[1], self.aperture);
        if x <= aft || x >= fore {
            return None;
        }
        let aside = ((x - aft) / (fore - aft) * 2.0 - 1.0).abs();
        let down = ARCH_ROUND * (1.0 - (1.0 - aside.powi(3)).sqrt());
        Some((head - down).max(foot))
    }

    /// Where her shell takes a station for the aperture, aft to fore, its ends whole.
    pub(crate) fn arch_stations(&self) -> impl Iterator<Item = f64> {
        const SHARES: [f64; 13] = [
            0.0, 0.01, 0.04, 0.1, 0.2, 0.35, 0.5, 0.65, 0.8, 0.9, 0.96, 0.99, 1.0,
        ];
        let (aft, fore) = (self.post[1], self.aperture[0]);
        SHARES
            .into_iter()
            .map(move |share| aft + (fore - aft) * share)
    }
}

pub struct SternFrame<'s> {
    looks: &'static FrameLooks,
    shape: &'s HullShape,
    keel: f64,
    boot: f64,
}

impl<'s> SternFrame<'s> {
    /// None for a ship whose frame is not drawn, and for a piece torn at her stern.
    pub fn of(layout: &ShipLayout, shape: Option<&'s HullShape>) -> Option<SternFrame<'s>> {
        let looks = ship_looks::of(&layout.resource_name).stern_frame.as_ref()?;
        let structure = layout.structure.as_ref()?;
        let shape = shape.filter(|shape| !shape.torn_aft)?;
        Some(SternFrame {
            looks,
            shape,
            keel: structure.keel_y,
            boot: structure.waterline_y + BOOT_ABOVE,
        })
    }

    pub fn draw(&self, mesh: &mut MeshBuilder) {
        self.post(mesh);
        self.rudder(mesh);
        self.arms(mesh);
        self.hinges(mesh);
        for screw in self.looks.screws {
            let [x, y, z] = screw.at;
            let from = if z == 0.0 {
                self.looks.aperture[0] + 0.3
            } else {
                self.bossing(mesh, screw);
                x + BOSS_SHORT + 0.2
            };
            mesh.rod(
                ShipPaint::Steel.index(),
                axes::point_of(x, y, z),
                axes::point_of(from, y, z),
                (SHAFT_RADIUS * 2.0) as f32,
                HINGE_SIDES,
            );
        }
    }

    pub fn dress(&self, fittings: &mut Fittings) {
        for screw in self.looks.screws {
            let [x, y, z] = screw.at;
            let part = if z == 0.0 {
                MIDDLE_PROPELLER
            } else {
                WING_PROPELLER
            };
            if !fittings.kit().has(part) {
                continue;
            }
            let size = (screw.reach / MODEL_REACH) as f32;
            // Her wing screws turn outward over the top, so one is the other's mirror.
            let hand = if z < 0.0 { -1.0 } else { 1.0 };
            fittings.add(
                part,
                stand_scaled(
                    axes::point_of(x, y, z),
                    axes::STARBOARD,
                    -axes::BOW,
                    Vec3::Y,
                    Vec3::new(size * hand, size, size),
                ),
                false,
            );
        }
    }

    /// Her sternpost up into her counter, and the sole piece under her middle screw.
    fn post(&self, mesh: &mut MeshBuilder) {
        let [aft, fore] = self.looks.post;
        let [front, foot, _] = self.looks.aperture;
        let head = self.shape.keel(aft).max(self.shape.keel(fore)) + 0.4;
        let head = if head.is_nan() { self.boot } else { head };
        self.upright(mesh, [aft, fore], [self.keel - 0.05, head], POST_HALF);
        self.upright(
            mesh,
            [fore, front + 0.4],
            [foot - SOLE_DEPTH, foot],
            POST_HALF,
        );
    }

    /// A box on her centre line, painted by height as her shell is.
    fn upright(&self, mesh: &mut MeshBuilder, x: [f64; 2], y: [f64; 2], half: f64) {
        let corner = |x: f64, y: f64, z: f64| axes::point_of(x, y, z);
        for way in [1.0, -1.0] {
            let z = half * way;
            let out = axes::STARBOARD * way as f32;
            let side = [
                corner(x[0], y[0], z),
                corner(x[1], y[0], z),
                corner(x[1], y[1], z),
                corner(x[0], y[1], z),
            ];
            self.face(mesh, &side.map(|p| (p, out)));
            let end = if way > 0.0 { x[1] } else { x[0] };
            let ends = [
                corner(end, y[0], -half),
                corner(end, y[0], half),
                corner(end, y[1], half),
                corner(end, y[1], -half),
            ];
            self.face(mesh, &ends.map(|p| (p, axes::BOW * way as f32)));
            let level = if way > 0.0 { y[1] } else { y[0] };
            let flat = [
                corner(x[0], level, -half),
                corner(x[1], level, -half),
                corner(x[1], level, half),
                corner(x[0], level, half),
            ];
            self.face(mesh, &flat.map(|p| (p, Vec3::Y * way as f32)));
        }
    }

    fn face(&self, mesh: &mut MeshBuilder, corners: &[(Vec3, Vec3)]) {
        by_height(mesh, self.boot, corners);
    }

    fn fore_edge(&self) -> f64 {
        self.looks.post[0] - RUDDER_GAP
    }

    /// The rudder's half thickness at x, for its after edge there.
    fn blade_half(&self, x: f64, aft: f64) -> f64 {
        let share = ((self.fore_edge() - x) / (self.fore_edge() - aft)).clamp(0.0, 1.0);
        let round = (share / 0.04).min(1.0);
        (RUDDER_HALF + (RUDDER_EDGE - RUDDER_HALF) * share) * (0.6 + 0.4 * round)
    }

    fn rudder(&self, mesh: &mut MeshBuilder) {
        let edge = self.looks.rudder;
        let (heel, head) = (edge[0][1], edge[edge.len() - 1][1]);
        let fore = self.fore_edge();
        let rows: Vec<(f64, f64)> = (0..=RUDDER_ROWS)
            .map(|row| {
                let y = heel + (head - heel) * row as f64 / RUDDER_ROWS as f64;
                (y, along(edge, y))
            })
            .collect();
        let at = |(y, aft): (f64, f64), share: f64, way: f64| {
            let x = fore + (aft - fore) * share;
            let z = self.blade_half(x, aft) * way;
            let lean = (RUDDER_HALF - RUDDER_EDGE) / (fore - aft).max(0.3);
            let normal = Vec3::new(-lean as f32, 0.0, way as f32).normalize();
            (axes::point_of(x, y, z), normal)
        };
        for pair in rows.windows(2) {
            for way in [1.0, -1.0] {
                for shares in RUDDER_SHARES.windows(2) {
                    self.face(
                        mesh,
                        &[
                            at(pair[0], shares[0], way),
                            at(pair[0], shares[1], way),
                            at(pair[1], shares[1], way),
                            at(pair[1], shares[0], way),
                        ],
                    );
                }
            }
            for (share, out) in [(0.0, axes::BOW), (1.0, -axes::BOW)] {
                let [a, b, c, d] = [
                    at(pair[0], share, 1.0),
                    at(pair[0], share, -1.0),
                    at(pair[1], share, -1.0),
                    at(pair[1], share, 1.0),
                ]
                .map(|(p, _)| (p, out));
                self.face(mesh, &[a, b, c, d]);
            }
        }
        for (row, out) in [(rows[0], -Vec3::Y), (rows[RUDDER_ROWS], Vec3::Y)] {
            for shares in RUDDER_SHARES.windows(2) {
                let corners = [
                    at(row, shares[0], 1.0),
                    at(row, shares[1], 1.0),
                    at(row, shares[1], -1.0),
                    at(row, shares[0], -1.0),
                ];
                self.face(mesh, &corners.map(|(p, _)| (p, out)));
            }
        }
    }

    /// The ribs cast across its blade from its hinges aft, drawn out to nothing.
    fn arms(&self, mesh: &mut MeshBuilder) {
        let fore = self.fore_edge();
        for &y in self.looks.arms {
            let blade = along(self.looks.rudder, y);
            let aft = blade + ARM_SHORT;
            // (up, out) round the rib, from under it to over it.
            let round = [
                (-1.0, 0.0),
                (-0.72, 0.8),
                (0.0, 1.0),
                (0.72, 0.8),
                (1.0, 0.0),
            ];
            let ring = |x: f64, share: f64, way: f64| {
                round.map(|(up, out)| {
                    let z = self.blade_half(x, blade) - 0.01 + ARM_PROUD * share * out;
                    let normal = Vec3::new(0.0, up as f32, (0.35 + out * way.abs()) as f32);
                    let normal = Vec3::new(0.0, normal.y, normal.z * way as f32).normalize();
                    (
                        axes::point_of(x, y + ARM_HALF * share * up, z * way),
                        normal,
                    )
                })
            };
            let stations = [
                (fore, 1.0),
                ((fore + aft) * 0.5, 0.86),
                (aft + 0.12, 0.66),
                (aft, 0.3),
            ];
            for way in [1.0, -1.0] {
                let rings = stations.map(|(x, share)| ring(x, share, way));
                for pair in rings.windows(2) {
                    for k in 0..round.len() - 1 {
                        self.face(
                            mesh,
                            &[pair[0][k], pair[1][k], pair[1][k + 1], pair[0][k + 1]],
                        );
                    }
                }
                let last = rings[stations.len() - 1].map(|(p, _)| (p, -axes::BOW));
                self.face(mesh, &last);
            }
        }
    }

    /// A lug on her post over one on the rudder, about the pin she turns on.
    fn hinges(&self, mesh: &mut MeshBuilder) {
        let x = self.looks.post[0] - RUDDER_GAP * 0.5;
        for &y in self.looks.hinges {
            for low in [y + 0.02, y - HINGE_HIGH - 0.02] {
                let high = low + HINGE_HIGH;
                let paint = if low >= self.boot {
                    ShipPaint::Hull
                } else {
                    ShipPaint::HullBottom
                }
                .index();
                let ring = |y: f64, radius: f64| Ring {
                    middle: axes::point_of(x, y, 0.0),
                    long: axes::BOW * radius as f32,
                    wide: axes::STARBOARD * radius as f32,
                };
                let (inner, bevel) = (HINGE_RADIUS * 0.86, 0.05);
                mesh.skin(
                    paint,
                    ring(low, inner),
                    ring(low + bevel, HINGE_RADIUS),
                    HINGE_SIDES,
                );
                mesh.skin(
                    paint,
                    ring(low + bevel, HINGE_RADIUS),
                    ring(high - bevel, HINGE_RADIUS),
                    HINGE_SIDES,
                );
                mesh.skin(
                    paint,
                    ring(high - bevel, HINGE_RADIUS),
                    ring(high, inner),
                    HINGE_SIDES,
                );
                for end in [low, high] {
                    let out = if end == high { Vec3::Y } else { -Vec3::Y };
                    let rim = ring(end, inner);
                    for step in 0..HINGE_SIDES {
                        let corner = |step: usize| {
                            let angle = step as f32 * std::f32::consts::TAU / HINGE_SIDES as f32;
                            rim.middle + rim.long * angle.cos() + rim.wide * angle.sin()
                        };
                        mesh.triangle(paint, rim.middle, corner(step), corner(step + 1), out);
                    }
                }
            }
        }
    }

    /// Her side carried out round a wing shaft to its screw, web and boss in one.
    fn bossing(&self, mesh: &mut MeshBuilder, screw: &Screw) {
        let [aft, y, z] = screw.at;
        let (aft, out, way) = (aft + BOSS_SHORT, z.abs(), z.signum());
        let side = |x: f64, y: f64| {
            let reach = self.shape.breadth(x, y, way as i32);
            if reach.is_nan() {
                0.0
            } else {
                reach
            }
        };
        let mut stations = vec![aft];
        while stations[stations.len() - 1] - aft < BOSS_LONGEST {
            let x = stations[stations.len() - 1];
            if side(x, y) >= out + BOSS_FROM && side(x, y - BOSS_FROM) >= out {
                break;
            }
            stations.push(x + BOSS_STEP);
        }
        let run = (stations[stations.len() - 1] - aft).max(BOSS_STEP);
        let rings: Vec<Vec<Vec2>> = stations
            .iter()
            .map(|&x| {
                let radius = BOSS_TO + (BOSS_FROM - BOSS_TO) * ((x - aft) / run);
                let spring = |up: f64| {
                    let up = y + up;
                    Vec2::new((side(x, up).min(out) - 0.12) as f32, up as f32)
                };
                let (over, under) = (spring(BOSS_OVER), spring(-BOSS_UNDER));
                let boss = |angle: f64| {
                    let (sin, cos) = angle.sin_cos();
                    let at = Vec2::new((out + radius * cos) as f32, (y + radius * sin) as f32);
                    (at, Vec2::new(sin as f32, -cos as f32))
                };
                let end = PI * BOSS_ARC;
                let (top, on) = boss(end);
                let (foot, off) = boss(-end);
                let mut ring = Vec::new();
                for step in 0..BOSS_WEB {
                    let t = step as f32 / BOSS_WEB as f32;
                    ring.push(web(over, Vec2::new(0.9, -0.45), top, on, t));
                }
                for step in 0..=BOSS_ROUND {
                    ring.push(boss(end - 2.0 * end * step as f64 / BOSS_ROUND as f64).0);
                }
                for step in 1..=BOSS_WEB {
                    let t = step as f32 / BOSS_WEB as f32;
                    ring.push(web(foot, off, under, Vec2::new(-1.0, -0.15), t));
                }
                ring
            })
            .collect();
        let at = |station: usize, k: usize| {
            let p = rings[station][k];
            axes::point_of(stations[station], p.y as f64, p.x as f64 * way)
        };
        let (last, points) = (stations.len() - 1, rings[0].len());
        let normal = |station: usize, k: usize| {
            let along = at((station + 1).min(last), k) - at(station.saturating_sub(1), k);
            let round = at(station, (k + 1).min(points - 1)) - at(station, k.saturating_sub(1));
            let normal = along.cross(round).normalize_or_zero();
            normal * -way as f32
        };
        for station in 0..last {
            for k in 0..points - 1 {
                let corner = |s: usize, k: usize| (at(s, k), normal(s, k));
                self.face(
                    mesh,
                    &[
                        corner(station, k),
                        corner(station + 1, k),
                        corner(station + 1, k + 1),
                        corner(station, k + 1),
                    ],
                );
            }
        }
        let middle = axes::point_of(aft, y, z);
        for k in 0..points - 1 {
            let corners = [middle, at(0, k), at(0, k + 1)].map(|p| (p, -axes::BOW));
            self.face(mesh, &corners);
        }
    }
}

/// From one point to another, leaving and arriving along the ways given.
fn web(from: Vec2, leave: Vec2, to: Vec2, arrive: Vec2, t: f32) -> Vec2 {
    let long = from.distance(to);
    let (leave, arrive) = (
        leave.normalize_or_zero() * long,
        arrive.normalize_or_zero() * long,
    );
    let (t2, t3) = (t * t, t * t * t);
    from * (2.0 * t3 - 3.0 * t2 + 1.0)
        + leave * (t3 - 2.0 * t2 + t)
        + to * (3.0 * t2 - 2.0 * t3)
        + arrive * (t3 - t2)
}

/// Where a line up her (x, y) stands at a height, curved smoothly through its points.
fn along(line: &[[f64; 2]], y: f64) -> f64 {
    let last = line.len() - 1;
    let at = (1..last).find(|&k| y <= line[k][1]).unwrap_or(last);
    let slope = |k: usize| {
        let (a, b) = (line[k.saturating_sub(1)], line[(k + 1).min(last)]);
        (b[0] - a[0]) / (b[1] - a[1])
    };
    let (a, b) = (line[at - 1], line[at]);
    let run = b[1] - a[1];
    let t = ((y - a[1]) / run).clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    a[0] * (2.0 * t3 - 3.0 * t2 + 1.0)
        + slope(at - 1) * run * (t3 - 2.0 * t2 + t)
        + b[0] * (3.0 * t2 - 2.0 * t3)
        + slope(at) * run * (t3 - t2)
}
