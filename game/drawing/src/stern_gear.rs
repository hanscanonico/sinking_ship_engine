//! Her rudder and propeller on a stern frame, drawn only, never read for the match (ADR 0041).

use crate::axes;
use crate::fittings::{stand_scaled, Fittings};
use crate::hull_shape::HullShape;
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::sail_rig;
use crate::ship_looks;
use glam::Vec3 as GVec3;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

pub const PROPELLER: &str = "propeller";

/// The draft the gear is drawn for; a deeper ship's is drawn to her draft over it.
pub(crate) const SCALE_DRAFT: f64 = 2.0;

/// These and the sizes below are at the steamer's scale (`SternGear::scale` 1).
pub(crate) const RUDDER_CHORD: f64 = 1.1;
/// Shares of it: how far its after edge may stand past her stern, and its least where cramped.
pub(crate) const RUDDER_PAST: f64 = 0.1;
pub(crate) const RUDDER_LEAST: f64 = 0.5;
/// From her boss's cone to a cramped rudder's fore edge, at the screw's scale.
pub(crate) const SCREW_CLEAR: f64 = 0.15;
pub(crate) const RUDDER_GAP: f64 = 0.75;
pub(crate) const RUDDER_THICKNESS: f64 = 0.12;
pub(crate) const COUNTER_LIFT: f64 = 0.15;
pub(crate) const HANG: f64 = 0.05;

/// Past the boss; `HUB` is the boss's radius.
pub const BLADE_REACH: f64 = 0.75;
pub const HUB: f64 = 0.13;
pub(crate) const BLADE_CHORD: f64 = 0.34;

/// A propeller her run leaves room for at less than this scale is not drawn.
pub(crate) const SCREW_LEAST: f64 = 0.25;

/// How many times her run's screw one aft of her sternpost must be to turn there instead.
pub(crate) const RUN_SHORT: f64 = 2.0;

const FIT_STEPS: usize = 24;

/// How far her deadwood stands up into her past her bottom.
pub(crate) const INTO: f64 = 0.1;
pub(crate) const SKEG_THICKNESS: f64 = 0.2;
pub(crate) const SOLE_DEPTH: f64 = 0.12;

/// Share of the rudder's chord, from its fore edge, standing on her sole piece.
pub(crate) const SOLE_UNDER: f64 = 0.3;

/// Over the top of her screw's sweep, at the screw's scale.
pub(crate) const APERTURE_CLEAR: f64 = 0.1;

/// Far off along her paint's `u`, so her ports, name and draft marks never fall on the gear.
pub(crate) const RUDDER_U: f32 = -4000.0;

const BLADE_STEPS: usize = 8;

/// Half thickness of `naca`'s section at its thickest.
const NACA_MOST: f64 = 0.1;

/// NACA four-digit half thickness (0.2 chord section) at share `c` from the fore edge, and slope.
fn naca(c: f64) -> (f64, f64) {
    let c = c.clamp(1e-4, 1.0);
    let root = c.sqrt();
    let t =
        0.2969 * root - 0.1260 * c - 0.3516 * c * c + 0.2843 * c * c * c - 0.1015 * c * c * c * c;
    let slope = 0.2969 * 0.5 / root - 0.1260 - 2.0 * 0.3516 * c + 3.0 * 0.2843 * c * c
        - 4.0 * 0.1015 * c * c * c;
    (t, slope)
}

#[derive(Clone, Debug)]
pub struct SternGear {
    /// Her draft over SCALE_DRAFT, never under 1.
    pub scale: f64,

    pub rudder_foot: f64,
    /// Aft to fore (x, y).
    pub rudder_head: Vec<Vec2>,

    pub hub_at: Vec2,
    /// The propeller's scale, 0 for none.
    pub screw: f64,
    pub shaft_to: f64,

    /// Her sternpost.
    pub skeg_aft: f64,
    pub skeg_fore: f64,
    /// Her deadwood's head aft to fore (x, y), empty for none.
    pub skeg: Vec<Vec2>,

    /// Under the rudder's heel; her sole piece runs forward from it to her sternpost.
    pub sole_from: f64,

    bottoms: Vec<Vec2>,
    keel: f64,
    /// Her bottom's paint's `v` is laid out up from it, as her shell's.
    boot: f64,
}

/// The lower of her two sides' keels at each station (x, y).
pub(crate) fn bottoms(shape: &HullShape) -> Vec<Vec2> {
    shape
        .stations
        .iter()
        .enumerate()
        .map(|(station, &x)| {
            Vec2::new(
                x,
                shape.lines[0][station][0]
                    .y
                    .min(shape.lines[1][station][0].y),
            )
        })
        .collect()
}

impl SternGear {
    pub fn new(structure: &ShipStructure, shape: &HullShape, screwed: bool) -> SternGear {
        let keel = structure.keel_y;
        let waterline = structure.waterline_y;
        let scale = 1.0f64.max((waterline - keel) / SCALE_DRAFT);
        let mut gear = SternGear {
            scale,
            rudder_foot: keel + 0.1 * scale,
            rudder_head: Vec::new(),
            hub_at: Vec2::ZERO,
            screw: 0.0,
            shaft_to: 0.0,
            skeg_aft: 0.0,
            skeg_fore: 0.0,
            skeg: Vec::new(),
            sole_from: 0.0,
            bottoms: bottoms(shape),
            keel,
            boot: waterline + crate::hull_drawing::BOOT_ABOVE,
        };
        let stern = gear.bottoms[0].x;
        let mut chord = RUDDER_CHORD * scale;
        let past = RUDDER_PAST * chord;
        let gap = RUDDER_GAP * scale * 0.3;
        let head = waterline + COUNTER_LIFT * scale;
        let mut fore = (stern + (RUDDER_GAP + RUDDER_CHORD) * scale - gap)
            .min(gear.clear_to(head) - HANG * scale);
        let post = fore + gap;
        gear.screw = if screwed {
            gear.largest(|g, screw| g.turns(post, screw))
        } else {
            0.0
        };
        gear.hub_at = Vec2::new(
            post + HUB * gear.screw * 2.0,
            keel + (0.1 + BLADE_REACH + HUB) * gear.screw,
        );
        let aft = if screwed {
            gear.largest(|g, screw| g.under_counter(screw))
        } else {
            0.0
        };
        if aft > gear.screw * RUN_SHORT {
            gear.screw = aft;
            gear.hub_at = gear.aft_of_post(aft);
            fore = gear.hub_at.x - HUB * aft * 2.0 - gap;
        }
        // Under her stern, not off behind it: a screw small enough to leave a narrower one room.
        if screwed && fore - chord < stern - past {
            let ahead = |g: &SternGear, screw: f64| {
                g.aft_of_post(screw).x - (HUB * 2.0 + SCREW_CLEAR) * screw
            };
            let room = stern - past + RUDDER_LEAST * chord;
            let under = gear.largest(|g, screw| ahead(g, screw) >= room);
            if under > 0.0 {
                gear.screw = under;
                gear.hub_at = gear.aft_of_post(under);
                fore = ahead(&gear, under);
            }
            chord = chord.min(fore - stern + past);
        }
        gear.hang_rudder(fore, chord, head);
        gear.shaft_to = gear.clear_to(gear.hub_at.y + HUB * gear.screw * 0.5);

        // The stern frame the rudder hangs on and the shaft runs out of.
        gear.skeg_fore = gear.clear_to(gear.rudder_foot);
        gear.skeg_aft = if gear.screw > 0.0 {
            gear.hub_at.x + HUB * 1.5 * gear.screw
        } else {
            fore
        };
        if gear.skeg_fore > gear.skeg_aft + 1e-3 {
            let into = INTO * scale;
            let (aft, fore) = (gear.skeg_aft, gear.skeg_fore);
            let mut skeg = vec![Vec2::new(aft, gear.bottom_at(aft) + into)];
            skeg.extend(
                gear.bottoms
                    .iter()
                    .filter(|point| point.x > aft && point.x < fore)
                    .map(|point| Vec2::new(point.x, point.y + into)),
            );
            skeg.push(Vec2::new(fore, gear.bottom_at(fore) + into));
            gear.skeg = skeg;
        }
        gear.sole_from = fore - chord * SOLE_UNDER;
        gear
    }

    /// None for a piece torn at her stern or a frame of her own; none turns a screw under sail.
    pub fn of(layout: &ShipLayout, shape: Option<&HullShape>) -> Option<SternGear> {
        if ship_looks::of(&layout.resource_name).stern_frame.is_some() {
            return None;
        }
        let structure = layout.structure.as_ref()?;
        let shape = shape.filter(|shape| !shape.torn_aft)?;
        Some(SternGear::new(
            structure,
            shape,
            !sail_rig::under_sail(layout),
        ))
    }

    pub fn draw(&self, mesh: &mut MeshBuilder) {
        let paint = ShipPaint::HullBottom.index();
        self.blade(mesh);
        // The arch over the screw's aperture, so the rudder hangs on her, not on nothing.
        if self.screw > 0.0 {
            let fore = self.rudder_head[self.rudder_head.len() - 1].x;
            let top = self.sweep_over(self.screw);
            let thick = (SKEG_THICKNESS * self.scale * 0.5) as f32;
            let mut head = vec![Vec2::new(fore, self.bottom_at(fore) + INTO * self.scale)];
            head.extend(
                self.bottoms
                    .iter()
                    .filter(|point| point.x > fore && point.x < self.skeg_aft)
                    .map(|point| Vec2::new(point.x, point.y + INTO * self.scale)),
            );
            head.push(Vec2::new(
                self.skeg_aft,
                self.bottom_at(self.skeg_aft) + INTO * self.scale,
            ));
            if self.skeg_aft > fore + 1e-3 && head.iter().all(|point| point.y > top + 1e-3) {
                slab(mesh, top, &head, thick, &mut |mesh, corners, normal| {
                    self.by_height(mesh, &corners.map(|corner| (corner, normal)));
                });
            }
        }
        if self.skeg.len() > 1 {
            let thick = (SKEG_THICKNESS * self.scale * 0.5) as f32;
            slab(
                mesh,
                self.rudder_foot,
                &self.skeg,
                thick,
                &mut |mesh, [a, b, c, d], normal| mesh.quad(paint, a, b, c, d, normal),
            );
            mesh.cuboid(
                paint,
                axes::point_of(
                    self.sole_from,
                    self.rudder_foot - SOLE_DEPTH * self.scale,
                    -thick as f64,
                ),
                axes::point_of(
                    self.skeg_aft + HUB * self.scale,
                    self.rudder_foot,
                    thick as f64,
                ),
            );
        }
        if self.screw > 0.0 {
            let hub = axes::point_of(self.hub_at.x, self.hub_at.y, 0.0);
            let shell = axes::point_of(self.shaft_to, self.hub_at.y, 0.0);
            mesh.rod(
                ShipPaint::Steel.index(),
                hub,
                shell,
                (HUB * self.screw) as f32,
                12,
            );
        }
    }

    pub fn dress(&self, fittings: &mut Fittings) {
        if self.screw <= 0.0 || !fittings.kit().has(PROPELLER) {
            return;
        }
        let aft = axes::point(Vec3::new(-1.0, 0.0, 0.0));
        let starboard = axes::point(Vec3::new(0.0, 0.0, 1.0));
        let hub = axes::point_of(self.hub_at.x, self.hub_at.y, 0.0);
        fittings.add(
            PROPELLER,
            stand_scaled(
                hub,
                starboard,
                aft,
                GVec3::Y,
                GVec3::ONE * self.screw as f32,
            ),
            false,
        );
    }

    /// Its head at `head` or up under her bottom, whichever stands higher.
    fn hang_rudder(&mut self, fore: f64, chord: f64, head: f64) {
        let mut under = vec![Vec2::new(fore - chord, self.bottom_at(fore - chord))];
        under.extend(
            self.bottoms
                .iter()
                .copied()
                .filter(|point| point.x > fore - chord && point.x < fore),
        );
        under.push(Vec2::new(fore, self.bottom_at(fore)));
        self.rudder_head = under
            .into_iter()
            .map(|point| Vec2::new(point.x, point.y.max(head)))
            .collect();
    }

    /// Bisected up to `scale`; 0 when under SCREW_LEAST.
    fn largest(&self, fits: impl Fn(&SternGear, f64) -> bool) -> f64 {
        if fits(self, self.scale) {
            return self.scale;
        }
        let (mut low, mut high) = (0.0, self.scale);
        for _ in 0..FIT_STEPS {
            let middle = (low + high) * 0.5;
            if fits(self, middle) {
                low = middle;
            } else {
                high = middle;
            }
        }
        if low >= SCREW_LEAST {
            low
        } else {
            0.0
        }
    }

    /// Whether it sweeps clear under her run, just forward of post, over its boss's length.
    fn turns(&self, post: f64, screw: f64) -> bool {
        self.clear_to(self.sweep(screw)) >= post + HUB * 3.5 * screw
    }

    fn aft_of_post(&self, screw: f64) -> Vec2 {
        Vec2::new(
            self.clear_to(self.sweep(screw)) - HUB * 3.5 * screw,
            self.keel + (0.1 + BLADE_REACH + HUB) * screw,
        )
    }

    /// Its blades forward of her transom.
    fn under_counter(&self, screw: f64) -> bool {
        self.aft_of_post(screw).x - BLADE_CHORD * screw > self.bottoms[0].x
    }

    fn sweep(&self, screw: f64) -> f64 {
        self.keel + (0.1 + 2.0 * (BLADE_REACH + HUB)) * screw
    }

    fn sweep_over(&self, screw: f64) -> f64 {
        self.sweep(screw) + APERTURE_CLEAR * screw
    }

    /// A NACA four-digit section, shaded as the curve it is, flat at foot and head.
    fn blade(&self, mesh: &mut MeshBuilder) {
        let head = &self.rudder_head;
        if head.len() < 2 {
            return;
        }
        let fore = head[head.len() - 1].x;
        let chord = fore - head[0].x;
        if chord <= 1e-3 {
            return;
        }
        let half = RUDDER_THICKNESS * self.scale * 0.5;
        let foot = self.rudder_foot;
        let top_at = |x: f64| -> f64 {
            for pair in head.windows(2) {
                if x <= pair[1].x + 1e-9 {
                    let span = pair[1].x - pair[0].x;
                    let t = if span > 1e-9 {
                        ((x - pair[0].x) / span).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    return pair[0].y + (pair[1].y - pair[0].y) * t;
                }
            }
            head[head.len() - 1].y
        };
        // (x, half thickness, its slope), closer at the fore edge where it turns fastest.
        let section: Vec<(f64, f64, f64)> = (0..=BLADE_STEPS)
            .map(|step| {
                let c =
                    1.0 - (std::f64::consts::FRAC_PI_2 * step as f64 / BLADE_STEPS as f64).cos();
                let (t, slope) = naca(c);
                (
                    fore - c * chord,
                    half * t / NACA_MOST,
                    half * slope / NACA_MOST / chord,
                )
            })
            .collect();
        mesh.with_outdoors(true, |mesh| {
            for way in [1.0, -1.0] {
                for pair in section.windows(2) {
                    let corners = [pair[0], pair[1]].map(|(x, h, slope)| {
                        let normal = axes::point(Vec3::new(slope, 0.0, way)).normalize();
                        let low = axes::point_of(x, foot, way * h);
                        let high = axes::point_of(x, top_at(x), way * h);
                        (low, high, normal)
                    });
                    let [(a, b, na), (c, d, nc)] = corners;
                    self.by_height(mesh, &[(a, na), (c, nc), (d, nc), (b, na)]);
                }
            }
            for pair in section.windows(2) {
                let [(x0, h0, _), (x1, h1, _)] = [pair[0], pair[1]];
                for (y0, y1, up) in [(foot, foot, -1.0), (top_at(x0), top_at(x1), 1.0)] {
                    let a = axes::point_of(x0, y0, h0);
                    let b = axes::point_of(x0, y0, -h0);
                    let c = axes::point_of(x1, y1, -h1);
                    let d = axes::point_of(x1, y1, h1);
                    let normal = GVec3::Y * up;
                    self.by_height(mesh, &[a, b, c, d].map(|p| (p, normal)));
                }
            }
            let (x, h, _) = section[section.len() - 1];
            if h > 1e-4 {
                let top = top_at(x);
                let normal = -GVec3::X;
                self.by_height(
                    mesh,
                    &[
                        axes::point_of(x, foot, h),
                        axes::point_of(x, foot, -h),
                        axes::point_of(x, top, -h),
                        axes::point_of(x, top, h),
                    ]
                    .map(|p| (p, normal)),
                );
            }
        });
    }

    fn by_height(&self, mesh: &mut MeshBuilder, corners: &[(GVec3, GVec3)]) {
        by_height(mesh, self.boot, corners);
    }

    fn clear_to(&self, top: f64) -> f64 {
        clear_to(&self.bottoms, top, false)
    }

    /// Aft of her transom, her transom's foot.
    fn bottom_at(&self, x: f64) -> f64 {
        for pair in self.bottoms.windows(2) {
            let (aft, fore) = (pair[0], pair[1]);
            if x <= fore.x && fore.x > aft.x {
                return aft.y + (fore.y - aft.y) * ((x - aft.x) / (fore.x - aft.x)).clamp(0.0, 1.0);
            }
        }
        self.bottoms[self.bottoms.len() - 1].y
    }
}

/// Painted by height as her shell is, cut at her boot line.
pub(crate) fn by_height(mesh: &mut MeshBuilder, boot: f64, corners: &[(GVec3, GVec3)]) {
    let boot = boot as f32;
    let place = |p: GVec3| glam::Vec2::new(p.x + RUDDER_U, p.y - boot);
    for (paint, under) in [(ShipPaint::HullBottom, true), (ShipPaint::Hull, false)] {
        let keeps = |p: GVec3| if under { p.y <= boot } else { p.y >= boot };
        let mut kept: Vec<(GVec3, GVec3)> = Vec::new();
        for index in 0..corners.len() {
            let (p, np) = corners[index];
            let (q, nq) = corners[(index + 1) % corners.len()];
            if keeps(p) {
                kept.push((p, np));
            }
            if keeps(p) != keeps(q) && (q.y - p.y).abs() > 1e-6 {
                let t = (boot - p.y) / (q.y - p.y);
                kept.push((p.lerp(q, t), np.lerp(nq, t).normalize()));
            }
        }
        for index in 1..kept.len().saturating_sub(1) {
            let [a, b, c] = [kept[0], kept[index], kept[index + 1]];
            mesh.curved(
                paint.index(),
                [a.0, b.0, c.0],
                [a.1, b.1, c.1],
                [place(a.0), place(b.0), place(c.0)],
            );
        }
    }
}

/// Where her bottom, walked from her transom (or her stem), first comes down to `top`.
pub(crate) fn clear_to(bottoms: &[Vec2], top: f64, from_stem: bool) -> f64 {
    let count = bottoms.len();
    for step in 1..count {
        let near = bottoms[if from_stem { count - step } else { step - 1 }];
        let far = bottoms[if from_stem { count - 1 - step } else { step }];
        if far.y >= top {
            continue;
        }
        if near.y <= top {
            return near.x;
        }
        return near.x + (far.x - near.x) * (near.y - top) / (near.y - far.y);
    }
    bottoms[if from_stem { 0 } else { count - 1 }].x
}

/// A plate on her centreline, `half` thick either side, from `foot` up to `head` (aft to fore).
fn slab(
    mesh: &mut MeshBuilder,
    foot: f64,
    head: &[Vec2],
    half: f32,
    face: &mut dyn FnMut(&mut MeshBuilder, [GVec3; 4], GVec3),
) {
    let side = axes::point(Vec3::new(0.0, 0.0, half as f64));
    for pair in head.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b.x - a.x <= 1e-4 {
            continue;
        }
        let low_a = axes::point_of(a.x, foot, 0.0);
        let low_b = axes::point_of(b.x, foot, 0.0);
        let high_a = axes::point_of(a.x, a.y, 0.0);
        let high_b = axes::point_of(b.x, b.y, 0.0);
        for way in [side, -side] {
            face(
                mesh,
                [low_a + way, low_b + way, high_b + way, high_a + way],
                way.normalize(),
            );
        }
    }

    let mut ring = vec![
        Vec2::new(head[0].x, foot),
        Vec2::new(head[head.len() - 1].x, foot),
    ];
    ring.extend(head.iter().rev().copied());
    for index in 0..ring.len() {
        let p = ring[index];
        let q = ring[(index + 1) % ring.len()];
        if (q - p).length() <= 1e-4 {
            continue;
        }
        let a = axes::point_of(p.x, p.y, 0.0);
        let b = axes::point_of(q.x, q.y, 0.0);
        let outward = axes::point(Vec3::new(q.y - p.y, p.x - q.x, 0.0)).normalize();
        face(mesh, [a - side, b - side, b + side, a + side], outward);
    }
}
