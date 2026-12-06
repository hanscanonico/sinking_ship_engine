//! Her rudder and her propeller, fitted under her run as the Godot game's SectionHull fits them
//! (_fit_gear) (Unity's `SternGear`): her rudder hung from her keel up past her waterline, its
//! head up under her bottom wherever it hangs under her; her propeller just forward of it, as
//! large as her draft has it and no larger than her run leaves room for over her keel — or aft
//! of her sternpost under her counter, where that leaves it twice the room —, its shaft forward
//! to her shell. Unlike the Godot game's, they hang on a stern frame: her deadwood down from her
//! bottom to her keel line, from where her run comes down to it aft to her sternpost just
//! forward of the screw, and her sole piece aft from its foot under the screw to the rudder's
//! heel, so lifted clear of the sea they read as part of her. Drawn from her drawn shell
//! (HullShape), never read for the match: the rudder, deadwood and sole piece slabs of her
//! bottom's paint (`draw`), the propeller tools/models/propeller.py's bronze screw (`dress`). A
//! piece torn at her aft end has none.

use crate::axes;
use crate::fittings::{stand_scaled, Fittings};
use crate::hull_shape::HullShape;
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::sail_rig;
use glam::Vec3 as GVec3;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

pub const PROPELLER: &str = "propeller";

/// The draft the gear is drawn for; a deeper ship's is drawn to her draft over it.
pub const SCALE_DRAFT: f64 = 2.0;

/// At the steamer's scale: the rudder's chord, its gap to her stern, its thickness, how far its
/// head stands over her waterline and how far aft of her shell it hangs.
pub const RUDDER_CHORD: f64 = 1.1;
pub const RUDDER_GAP: f64 = 0.75;
pub const RUDDER_THICKNESS: f64 = 0.12;
pub const COUNTER_LIFT: f64 = 0.15;
pub const HANG: f64 = 0.05;

/// At the steamer's scale: how far a blade reaches past the boss, the boss's radius and a
/// blade's chord.
pub const BLADE_REACH: f64 = 0.75;
pub const HUB: f64 = 0.13;
pub const BLADE_CHORD: f64 = 0.34;

/// A propeller her run leaves room for at less than this scale is not drawn.
pub const SCREW_LEAST: f64 = 0.25;

/// How many times larger a propeller her counter leaves room for aft of her sternpost must be
/// than her run's for it to turn there.
pub const RUN_SHORT: f64 = 2.0;

const FIT_STEPS: usize = 24;

/// At the steamer's scale: how far her deadwood stands up into her past her bottom, how thick it
/// is, and how deep her sole piece is.
pub const INTO: f64 = 0.1;
pub const SKEG_THICKNESS: f64 = 0.2;
pub const SOLE_DEPTH: f64 = 0.12;

/// How much of the rudder's chord, from its fore edge, stands on her sole piece.
pub const SOLE_UNDER: f64 = 0.3;

#[derive(Clone, Debug)]
pub struct SternGear {
    /// Her drawn fittings' scale: her draft over SCALE_DRAFT, never under 1.
    pub scale: f64,

    /// The height of the rudder's foot, and its head aft to fore (x, y).
    pub rudder_foot: f64,
    pub rudder_head: Vec<Vec2>,

    /// The propeller's hub (x, y on her centreline), its scale — 0 for none — and how far
    /// forward its shaft runs to her shell.
    pub hub_at: Vec2,
    pub screw: f64,
    pub shaft_to: f64,

    /// Her deadwood's after edge — her sternpost — and where forward it meets her keel; its head
    /// aft to fore (x, y), up into her bottom, empty for none.
    pub skeg_aft: f64,
    pub skeg_fore: f64,
    pub skeg: Vec<Vec2>,

    /// Where her sole piece starts aft, under the rudder's heel; it runs forward to her
    /// sternpost, its top at the rudder's foot.
    pub sole_from: f64,

    bottoms: Vec<Vec2>,
    keel: f64,
}

/// Her bottom at each station: the lower of her two sides' keels (x, y).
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
        };
        let stern = gear.bottoms[0].x;
        let chord = RUDDER_CHORD * scale;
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
        gear.hang_rudder(fore, chord, head);
        gear.shaft_to = gear.clear_to(gear.hub_at.y + HUB * gear.screw * 0.5);

        // Her deadwood, from her keel aft to her sternpost just forward of the screw (or of the
        // rudder, with none), and her sole piece aft from its foot under the screw to the
        // rudder's heel: the stern frame the rudder hangs on and the shaft runs out of.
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

    /// Her gear where her shell is drawn whole at her stern; None for a piece torn there, or a
    /// ship with no sections to loft. A ship under sail (`sail_rig::under_sail`) turns no screw:
    /// her rudder hangs on her sternpost, her deadwood run aft to it.
    pub fn of(layout: &ShipLayout, shape: Option<&HullShape>) -> Option<SternGear> {
        let structure = layout.structure.as_ref()?;
        let shape = shape.filter(|shape| !shape.torn_aft)?;
        Some(SternGear::new(
            structure,
            shape,
            !sail_rig::under_sail(layout),
        ))
    }

    /// The rudder, a slab of her bottom's paint between its foot and its head, and the
    /// propeller's shaft.
    pub fn draw(&self, mesh: &mut MeshBuilder) {
        let paint = ShipPaint::HullBottom.index();
        slab(
            mesh,
            paint,
            self.rudder_foot,
            &self.rudder_head,
            (RUDDER_THICKNESS * self.scale * 0.5) as f32,
        );
        if self.skeg.len() > 1 {
            let thick = (SKEG_THICKNESS * self.scale * 0.5) as f32;
            slab(mesh, paint, self.rudder_foot, &self.skeg, thick);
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

    /// The propeller on its hub, its boss tapering aft, at its scale.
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

    /// Her rudder's head from fore aft over chord, at head or up under her bottom wherever that
    /// stands higher; level with her transom's foot aft of her.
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

    /// The largest scale up to `scale` that fits, found in FIT_STEPS halvings; 0 for none of
    /// SCREW_LEAST or more.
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

    /// Whether a propeller at screw times the steamer's, turning just forward of post, sweeps
    /// clear under her run over its boss's length.
    fn turns(&self, post: f64, screw: f64) -> bool {
        self.clear_to(self.sweep(screw)) >= post + HUB * 3.5 * screw
    }

    /// The hub of a propeller at screw times the steamer's turning aft of her sternpost, under
    /// her counter.
    fn aft_of_post(&self, screw: f64) -> Vec2 {
        Vec2::new(
            self.clear_to(self.sweep(screw)) - HUB * 3.5 * screw,
            self.keel + (0.1 + BLADE_REACH + HUB) * screw,
        )
    }

    /// Whether a propeller aft of her sternpost turns clear of her: its blades forward of her
    /// transom.
    fn under_counter(&self, screw: f64) -> bool {
        self.aft_of_post(screw).x - BLADE_CHORD * screw > self.bottoms[0].x
    }

    /// The top of the sweep of a propeller's blades at screw times the steamer's.
    fn sweep(&self, screw: f64) -> f64 {
        self.keel + (0.1 + 2.0 * (BLADE_REACH + HUB)) * screw
    }

    /// How far forward from her transom something under her standing up to top stays clear of
    /// her: where her bottom first comes down to that height.
    fn clear_to(&self, top: f64) -> f64 {
        clear_to(&self.bottoms, top, false)
    }

    /// Her bottom at x; aft of her transom, her transom's foot.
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

/// How far along her something under her standing up to top stays clear of her: walking
/// forward from her transom — or aft from her stem, from_stem — to where her bottom first comes
/// down to that height.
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

/// A plate on her centreline so thick either side, from a foot up to its head aft to fore
/// (x, y): its two sides and round its outline.
fn slab(mesh: &mut MeshBuilder, paint: usize, foot: f64, head: &[Vec2], half: f32) {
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
            mesh.quad(
                paint,
                low_a + way,
                low_b + way,
                high_b + way,
                high_a + way,
                way.normalize(),
            );
        }
    }

    // Round its outline from its foot's after end, up its fore edge and back along its head.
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
        mesh.quad(paint, a - side, b - side, b + side, a + side, outward);
    }
}
