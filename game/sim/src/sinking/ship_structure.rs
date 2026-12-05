//! The physics' view of a ship (§5b.2, D6): the same hull as its ShipLayout, in the same
//! ship-local metres — the outline of everything enclosed, cut across in sections; the cells
//! water and air fill; the watertight walls; every opening between two cells or a cell and the
//! outside; her mass and where it sits; and her fittings. Generated with the layout (the Godot
//! game's tools/gen_NAME.py). The sinking physics reads it (SinkStepper, D13); the Godot game's
//! `make ship-check` proves she floats on it, level, where she is said to, and founders on her
//! sure hit.
//!
//! Ported from the C# `Sinking/ShipStructure.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::flood_cell::FloodCell;
use crate::sinking::girder_strength::GirderStrength;
use crate::sinking::hull_section::HullSection;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::sinking::mass_item::MassItem;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_wall::ShipWall;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// What SectionEnds() keeps: the index, and the sections, x and length it was built from. Never changed once built, so a reader on another thread sees a whole one.
#[derive(Clone, Debug)]
struct Ends {
    pub sorted: bool,
    pub aft: Vec<f64>,
    pub fore: Vec<f64>,
    pub held: Vec<HullSection>,
    pub middles: Vec<f64>,
    sections: Vec<HullSection>,
    xs: Vec<i64>,
    lengths: Vec<i64>,
}

impl Ends {
    pub fn new(
        sections: Vec<HullSection>,
        sorted: bool,
        aft: &[f64],
        fore: &[f64],
        held: &[HullSection],
        middles: &[f64],
    ) -> Self {
        todo!()
    }

    /// Whether these are still the sections, each where and as long as it was.
    pub fn stands(&self, sections: &[HullSection]) -> bool {
        todo!()
    }
}

/// The physics' view of a ship (§5b.2, D6): the same hull as its ShipLayout, in the same ship-local metres — the outline of everything enclosed, cut across in sections; the cells water and air fill; the watertight walls; every opening between two cells or a cell and the outside; her mass and where it sits; and her fittings. Generated with the layout (the Godot game's tools/gen_NAME.py). The sinking physics reads it (SinkStepper, D13); the Godot game's `make ship-check` proves she floats on it, level, where she is said to, and founders on her sure hit.
#[derive(Clone, Debug)]
pub struct ShipStructure {
    /// Where the intact ship floats, level, and the bottom of her hull.
    pub waterline_y: f64,
    pub keel_y: f64,
    /// Aft to fore, each standing for its own stretch of the hull.
    pub sections: Vec<HullSection>,
    /// How far a section's shell, taken at its middle and held all along it, may stand off her lines anywhere along it: her generator cuts them finer where she tapers until each keeps to it (#318). 0 for a hull not cut to one.
    pub section_tolerance: f64,
    pub cells: Vec<FloodCell>,
    pub walls: Vec<ShipWall>,
    pub openings: Vec<ShipOpening>,
    pub mass: Vec<MassItem>,
    /// How her mass is spread for turning: radii of gyration about her length (a roll) and across her (a pitch), in metres.
    pub roll_radius: f64,
    pub pitch_radius: f64,
    /// The water that moves with her, as a share of her mass, adding to her inertia.
    pub added_mass: f64,
    /// How fast a heave, a roll and a pitch die away, as shares of critical damping.
    pub heave_damping: f64,
    pub roll_damping: f64,
    pub pitch_damping: f64,
    /// What she carries that the sinking acts on: her lifeboats (SH27), her funnels, her generator and her pumps (SH31).
    pub fittings: Vec<ShipFitting>,
    /// How much bending her hull carries (SH31); null for a hull nobody measures.
    pub strength: Option<Arc<GirderStrength>>,
    /// Where along her (x) and up her shell (y) an iceberg's gash can be at all.
    pub hit_zone_x: Vec2,
    pub hit_zone_y: Vec2,
    /// The must-sink rule's last rung (§5b.1): a hit, with every watertight door and porthole shut, that the Godot game's `make ship-check` proves sinks her within the bake's cap.
    pub sure_hit: Option<Arc<IcebergHit>>,
    /// SectionAt()'s index over her sections (SectionEnds()); null until first asked.
    ends: Option<Ends>,
}

impl Default for ShipStructure {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        ShipStructure {
            waterline_y: 0.0,
            keel_y: 0.0,
            sections: Default::default(),
            section_tolerance: 0.0,
            cells: Default::default(),
            walls: Default::default(),
            openings: Default::default(),
            mass: Default::default(),
            roll_radius: 0.0,
            pitch_radius: 0.0,
            added_mass: 0.0,
            heave_damping: 0.0,
            roll_damping: 0.0,
            pitch_damping: 0.0,
            fittings: Default::default(),
            strength: Default::default(),
            hit_zone_x: Default::default(),
            hit_zone_y: Default::default(),
            sure_hit: Default::default(),
            ends: Default::default(),
        }
    }
}

impl ShipStructure {
    /// How far inside a body's radius of her shell OffHull() leaves a climber be.
    pub const HULL_SLACK: f64 = 0.001;

    /// The index of the cell of a name, or -1.
    pub fn cell_named(&self, cell_name: &str) -> i32 {
        todo!()
    }

    /// The section standing for the hull at an x, or null past her ends: the first in order whose stretch, its after end in and its fore end out, holds x.
    pub fn section_at(&mut self, x: f64) -> Option<HullSection> {
        todo!()
    }

    /// SectionAt()'s answers for as long as nothing changes her sections: its index taken once, and not held to her sections again at each call as SectionAt() holds it — a walk over every one of them, most of what finding the cell a point of a Titanic is in cost her drawing, which asks it of millions of points of a structure nothing changes while it reads (CellMap, #312).
    pub fn sections_as_they_stand(
        &mut self,
    ) -> Arc<dyn Fn(f64) -> Option<HullSection> + Send + Sync> {
        todo!()
    }

    /// SectionAt() by walking every section in order: its answer, for any x and any sections.
    pub fn section_at_by_scan(&self, x: f64) -> Option<HullSection> {
        todo!()
    }

    /// Her length overall, in metres: from her first section's after end to her last's fore end; 0 for a hull with no sections.
    pub fn length(&self) -> f64 {
        todo!()
    }

    /// Her shell's half breadth at (x, y) on the side a way points to — 1 for starboard, -1 for port: the shell between the two sections whose middles stand either side of x, closing onto her stem past her last section's middle; 0 past her ends or where her shell does not reach y. The dressed art lofts the same shell (SectionHull).
    pub fn half_breadth(&mut self, x: f64, y: f64, way: i32) -> f64 {
        todo!()
    }

    /// HalfBreadth() by walking her sections in order to the first whose middle is not aft of x: its answer, for any x and any sections.
    pub fn half_breadth_by_scan(&self, x: f64, y: f64, way: i32) -> f64 {
        todo!()
    }

    /// Where a climber up her side has moved its feet to from where they were, kept a body's radius outboard of her shell at its height (HalfBreadth()), so it hangs outside her flare as it climbs, never inside her plating. One whose feet stood inside her shell before — in a pocket, climbing onto a dry face in her — keeps where it moved to as it is; so does one set against her side by a sum that rounds, HullSlack in.
    pub fn off_hull(&mut self, before: Vec3, after: Vec3, radius: f64) -> Vec3 {
        todo!()
    }

    /// Her whole weight, in kilograms.
    pub fn total_mass(&self) -> f64 {
        todo!()
    }

    /// Her centre of mass: x, y, z.
    pub fn mass_centre(&self) -> Vec<f64> {
        todo!()
    }

    /// Every reason this structure cannot be read; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        todo!()
    }
}
