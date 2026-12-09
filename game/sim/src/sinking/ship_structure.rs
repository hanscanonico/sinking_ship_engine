//! The physics' view of a ship (§5b.2, D6): the same hull as its ShipLayout, in the same
//! ship-local metres — the outline of everything enclosed, cut across in sections; the cells
//! water and air fill; the watertight walls; every opening between two cells or a cell and the
//! outside; her mass and where it sits; and her fittings. Generated with the layout (the Godot
//! game's tools/gen_NAME.py). The sinking physics reads it (SinkStepper, D13); the Godot game's
//! `make ship-check` proves she floats on it, level, where she is said to, and founders on her
//! sure hit.
//!
//! Ported from the C# `Sinking/ShipStructure.cs`.

use crate::sim_math::SimMath;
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
use std::sync::Mutex;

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
        sections: &[HullSection],
        sorted: bool,
        aft: Vec<f64>,
        fore: Vec<f64>,
        held: Vec<HullSection>,
        middles: Vec<f64>,
    ) -> Self {
        Ends {
            sorted,
            aft,
            fore,
            held,
            middles,
            xs: sections
                .iter()
                .map(|section| section.x.to_bits() as i64)
                .collect(),
            lengths: sections
                .iter()
                .map(|section| section.length.to_bits() as i64)
                .collect(),
            sections: sections.to_vec(),
        }
    }

    /// Whether these are still the sections, each where and as long as it was.
    pub fn stands(&self, sections: &[HullSection]) -> bool {
        // C# holds her sections by reference; here a section stands while its numbers and
        // outline are the same.
        if sections.len() != self.sections.len() {
            return false;
        }

        for (index, section) in sections.iter().enumerate() {
            if section.x.to_bits() as i64 != self.xs[index]
                || section.length.to_bits() as i64 != self.lengths[index]
                || section.outline != self.sections[index].outline
            {
                return false;
            }
        }

        true
    }
}

/// The physics' view of a ship (§5b.2, D6): the same hull as its ShipLayout, in the same ship-local metres — the outline of everything enclosed, cut across in sections; the cells water and air fill; the watertight walls; every opening between two cells or a cell and the outside; her mass and where it sits; and her fittings. Generated with the layout (the Godot game's tools/gen_NAME.py). The sinking physics reads it (SinkStepper, D13); the Godot game's `make ship-check` proves she floats on it, level, where she is said to, and founders on her sure hit.
#[derive(Debug)]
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
    ends: Mutex<Option<Arc<Ends>>>,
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

impl Clone for ShipStructure {
    /// Every field cloned but the index over her sections, which the clone makes again.
    fn clone(&self) -> Self {
        ShipStructure {
            waterline_y: self.waterline_y,
            keel_y: self.keel_y,
            sections: self.sections.clone(),
            section_tolerance: self.section_tolerance,
            cells: self.cells.clone(),
            walls: self.walls.clone(),
            openings: self.openings.clone(),
            mass: self.mass.clone(),
            roll_radius: self.roll_radius,
            pitch_radius: self.pitch_radius,
            added_mass: self.added_mass,
            heave_damping: self.heave_damping,
            roll_damping: self.roll_damping,
            pitch_damping: self.pitch_damping,
            fittings: self.fittings.clone(),
            strength: self.strength.clone(),
            hit_zone_x: self.hit_zone_x,
            hit_zone_y: self.hit_zone_y,
            sure_hit: self.sure_hit.clone(),
            ends: Default::default(),
        }
    }
}

impl ShipStructure {
    /// How far inside a body's radius of her shell OffHull() leaves a climber be.
    pub const HULL_SLACK: f64 = 0.001;

    /// The index of the cell of a name, or -1.
    pub fn cell_named(&self, cell_name: &str) -> i32 {
        self.cells
            .iter()
            .position(|cell| cell.name == cell_name)
            .map_or(-1, |index| index as i32)
    }

    /// The section standing for the hull at an x, or null past her ends: the first in order whose stretch, its after end in and its fore end out, holds x.
    pub fn section_at(&self, x: f64) -> Option<HullSection> {
        match self.section_ends() {
            None => self.section_at_by_scan(x),
            Some(ends) => held(&ends, x),
        }
    }

    /// SectionAt()'s answers for as long as nothing changes her sections: its index taken once, and not held to her sections again at each call as SectionAt() holds it — a walk over every one of them, most of what finding the cell a point of a Titanic is in cost her drawing, which asks it of millions of points of a structure nothing changes while it reads (CellMap, #312).
    pub fn sections_as_they_stand(&self) -> Arc<dyn Fn(f64) -> Option<HullSection> + Send + Sync> {
        match self.section_ends() {
            None => {
                let sections = self.sections.clone();
                Arc::new(move |x| by_scan(&sections, x))
            }
            Some(ends) => Arc::new(move |x| held(&ends, x)),
        }
    }

    /// Her sections as they stand now, to be read by reference: SectionAt()'s answers for as
    /// long as nothing changes them, with no lock taken and no section copied at each call. A
    /// CellMap, holding her behind an `Arc` nobody can change her through, reads her cells'
    /// points with it — millions of them, from as many threads as bots think on (#312).
    pub fn standing_sections(&self) -> StandingSections {
        StandingSections {
            ends: self.section_ends(),
            sections: self.sections.clone(),
        }
    }

    /// SectionAt() by walking every section in order: its answer, for any x and any sections.
    pub fn section_at_by_scan(&self, x: f64) -> Option<HullSection> {
        by_scan(&self.sections, x)
    }

    /// Her length overall, in metres: from her first section's after end to her last's fore end; 0 for a hull with no sections.
    pub fn length(&self) -> f64 {
        let count = self.sections.len();
        if count == 0 {
            return 0.0;
        }

        let last = &self.sections[count - 1];
        last.x + (last.length * 0.5) - (self.sections[0].x - (self.sections[0].length * 0.5))
    }

    /// Her shell's half breadth at (x, y) on the side a way points to — 1 for starboard, -1 for port: the shell between the two sections whose middles stand either side of x, closing onto her stem past her last section's middle; 0 past her ends or where her shell does not reach y. The dressed art lofts the same shell (SectionHull).
    pub fn half_breadth(&self, x: f64, y: f64, way: i32) -> f64 {
        let count = self.sections.len();
        if count == 0 {
            return 0.0;
        }

        let aft_end = self.sections[0].x - (self.sections[0].length * 0.5);
        let last = &self.sections[count - 1];
        if x < aft_end || x > last.x + (last.length * 0.5) {
            return 0.0;
        }

        let index = self.first_not_aft_of(x);
        if index == -1 {
            return self.half_breadth_by_scan(x, y, way);
        }

        self.breadth_at(index as usize, x, y, way)
    }

    /// HalfBreadth() by walking her sections in order to the first whose middle is not aft of x: its answer, for any x and any sections.
    pub fn half_breadth_by_scan(&self, x: f64, y: f64, way: i32) -> f64 {
        let count = self.sections.len();
        if count == 0 {
            return 0.0;
        }

        let last = &self.sections[count - 1];
        if x < self.sections[0].x - (self.sections[0].length * 0.5)
            || x > last.x + (last.length * 0.5)
        {
            return 0.0;
        }

        for index in 0..count {
            if x > self.sections[index].x && index < count - 1 {
                continue;
            }

            return self.breadth_at(index, x, y, way);
        }

        0.0
    }

    /// Where a climber up her side has moved its feet to from where they were, kept a body's radius outboard of her shell at its height (HalfBreadth()), so it hangs outside her flare as it climbs, never inside her plating. One whose feet stood inside her shell before — in a pocket, climbing onto a dry face in her — keeps where it moved to as it is; so does one set against her side by a sum that rounds, HullSlack in.
    pub fn off_hull(&self, before: Vec3, after: Vec3, radius: f64) -> Vec3 {
        let way = if after.z >= 0.0 { 1 } else { -1 };
        if SimMath::abs(before.z) < self.half_breadth(before.x, before.y, way) {
            return after;
        }

        let shell = self.half_breadth(after.x, after.y, way);
        if shell > 0.0 && SimMath::abs(after.z) < shell + radius - Self::HULL_SLACK {
            return after.with_z((shell + radius) * f64::from(way));
        }

        after
    }

    /// Her whole weight, in kilograms.
    pub fn total_mass(&self) -> f64 {
        let mut total = 0.0;
        for item in &self.mass {
            total += item.mass;
        }

        total
    }

    /// Her centre of mass: x, y, z.
    pub fn mass_centre(&self) -> Vec<f64> {
        let mut moment = vec![0.0; 3];
        for item in &self.mass {
            for (axis, sum) in moment.iter_mut().enumerate() {
                *sum += item.mass * item.centre[axis];
            }
        }

        let total = self.total_mass();
        for sum in &mut moment {
            *sum /= total;
        }

        moment
    }

    /// Every reason this structure cannot be read; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.keel_y >= self.waterline_y {
            found.push("structure: the keel must stand under the waterline".to_string());
        }

        if self.sections.is_empty() || self.cells.is_empty() || self.mass.is_empty() {
            found.push("structure: sections, cells and mass are all needed".to_string());
        }

        let mut aft = f64::NEG_INFINITY;
        for section in &self.sections {
            found.extend(section.problems());
            if section.x - (section.length * 0.5) < aft - 0.001 {
                found.push(
                    "structure: sections must run aft to fore without overlapping".to_string(),
                );
            }

            aft = section.x + (section.length * 0.5);
        }

        let mut names: Vec<String> =
            vec![ShipOpening::SEA.to_string(), ShipOpening::SKY.to_string()];
        for cell in &self.cells {
            found.extend(cell.problems());
            if names.contains(&cell.name) {
                found.push(format!("structure: two cells are called {}", cell.name));
            }

            names.push(cell.name.clone());
        }

        for wall in &self.walls {
            found.extend(wall.problems());
            for cell_name in &wall.cells {
                if self.cell_named(cell_name) == -1 {
                    found.push(format!(
                        "structure: wall {} parts no cell called {cell_name}",
                        wall.name
                    ));
                }
            }
        }

        for opening in &self.openings {
            found.extend(opening.problems());
            for place in &opening.joins {
                if !names.contains(place) {
                    found.push(format!(
                        "structure: opening {} joins no {place}",
                        opening.name
                    ));
                }
            }
        }

        for item in &self.mass {
            found.extend(item.problems());
        }

        for fitting in &self.fittings {
            found.extend(fitting.problems());
            let mut named = vec![fitting.cell.clone()];
            named.extend(fitting.emergency_cells.iter().cloned());
            for name in &named {
                if !name.is_empty() && self.cell_named(name) == -1 {
                    found.push(format!(
                        "structure: fitting {} names no cell {name}",
                        fitting.name
                    ));
                }
            }
        }

        if let Some(strength) = &self.strength {
            found.extend(strength.problems());
        }

        if self.roll_radius <= 0.0 || self.pitch_radius <= 0.0 || self.added_mass < 0.0 {
            found.push(
                "structure: radii of gyration must be positive, added mass not negative"
                    .to_string(),
            );
        }

        if self.heave_damping < 0.0 || self.roll_damping < 0.0 || self.pitch_damping < 0.0 {
            found.push("structure: damping must not be negative".to_string());
        }

        if self.hit_zone_x.y <= self.hit_zone_x.x || self.hit_zone_y.y <= self.hit_zone_y.x {
            found.push("structure: the hit zone must run from its least to its most".to_string());
        }

        match &self.sure_hit {
            Some(hit) if hit.length > 0.0 && hit.width > 0.0 => {}
            _ => found.push("structure: she needs a sure hit that opens something".to_string()),
        }

        found
    }

    /// Her sections' ends, worked out again whenever her sections have changed; none where
    /// they do not run aft to fore.
    fn section_ends(&self) -> Option<Arc<Ends>> {
        let mut kept = self.ends.lock().unwrap();
        let ends = match kept.as_ref() {
            Some(ends) if ends.stands(&self.sections) => ends.clone(),
            _ => {
                let made = Arc::new(self.index_ends());
                *kept = Some(made.clone());
                made
            }
        };
        drop(kept);
        if ends.sorted {
            Some(ends)
        } else {
            None
        }
    }

    fn index_ends(&self) -> Ends {
        let mut aft: Vec<f64> = Vec::new();
        let mut fore: Vec<f64> = Vec::new();
        let mut held = Vec::new();
        let mut middles: Vec<f64> = Vec::new();
        let mut sorted = true;
        let mut bisected = true;
        for section in &self.sections {
            if section.x.is_nan() || middles.last().is_some_and(|&last| section.x < last) {
                bisected = false;
            }

            middles.push(section.x);
            let half = section.length * 0.5;
            let after_end = section.x - half;
            let fore_end = section.x + half;
            if after_end.is_nan() || fore_end.is_nan() {
                sorted = false;
            } else if let (Some(&last_aft), Some(&last_fore)) = (aft.last(), fore.last()) {
                if after_end < last_aft || fore_end < last_fore {
                    sorted = false;
                }
            }

            aft.push(after_end);
            fore.push(fore_end);
            held.push(section.clone());
        }

        if !bisected {
            middles.clear();
        }

        Ends::new(&self.sections, sorted, aft, fore, held, middles)
    }

    fn breadth_at(&self, index: usize, x: f64, y: f64, way: i32) -> f64 {
        let count = self.sections.len();
        let last = &self.sections[count - 1];
        let section = &self.sections[index];
        let here = reach(section, y, way);
        if index == 0 && x <= section.x {
            return here;
        }

        if x > section.x {
            return here * (1.0 - ((x - section.x) / (last.length * 0.5)));
        }

        let before = &self.sections[index - 1];
        let t = (x - before.x) / (section.x - before.x);
        SimMath::lerp(reach(before, y, way), here, t)
    }

    fn first_not_aft_of(&self, x: f64) -> i32 {
        let Some(ends) = self.section_ends() else {
            return -1;
        };
        let middles = &ends.middles;
        if middles.is_empty() {
            return -1;
        }

        let mut low = 0;
        let mut high = middles.len();
        while low < high {
            let middle = (low + high) >> 1;
            if x > middles[middle] {
                low = middle + 1;
            } else {
                high = middle;
            }
        }

        SimMath::min_i32(low as i32, middles.len() as i32 - 1)
    }
}

/// A structure's sections as they stood when taken (ShipStructure::standing_sections).
#[derive(Debug, Clone)]
pub struct StandingSections {
    ends: Option<Arc<Ends>>,
    sections: Vec<HullSection>,
}

impl StandingSections {
    /// The section standing for the hull at an x, or none past her ends: SectionAt()'s answer.
    pub fn at(&self, x: f64) -> Option<&HullSection> {
        match &self.ends {
            Some(ends) => held_ref(ends, x),
            None => self.sections.iter().find(|section| {
                let half = section.length * 0.5;
                x >= section.x - half && x < section.x + half
            }),
        }
    }
}

/// The section that holds x by her ends: both run aft to fore, so the sections whose fore end
/// is past x are a tail of them, and its first is the only one that can hold x before any
/// other does.
fn held(ends: &Ends, x: f64) -> Option<HullSection> {
    held_ref(ends, x).cloned()
}

/// Held(), the section itself rather than a copy of it.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn held_ref(ends: &Ends, x: f64) -> Option<&HullSection> {
    let fore = &ends.fore;
    let mut low = 0;
    let mut high = fore.len();
    while low < high {
        let middle = (low + high) >> 1;
        if fore[middle] > x {
            high = middle;
        } else {
            low = middle + 1;
        }
    }

    if low == fore.len() || !(ends.aft[low] <= x) {
        return None;
    }

    Some(&ends.held[low])
}

fn by_scan(sections: &[HullSection], x: f64) -> Option<HullSection> {
    for section in sections {
        let half = section.length * 0.5;
        if x >= section.x - half && x < section.x + half {
            return Some(section.clone());
        }
    }

    None
}

fn reach(section: &HullSection, y: f64, way: i32) -> f64 {
    let z = section.shell_at(y, way);
    if z.is_nan() {
        0.0
    } else {
        SimMath::abs(z)
    }
}

// Its data hash's walk (MatchConfig.Describe), here where its cache can be named.
crate::match_config::describe_fields!(crate::sinking::ship_structure::ShipStructure {
    "AddedMass=" => added_mass,
    ",Cells=" => cells,
    ",Fittings=" => fittings,
    ",HeaveDamping=" => heave_damping,
    ",HitZoneX=" => hit_zone_x,
    ",HitZoneY=" => hit_zone_y,
    ",KeelY=" => keel_y,
    ",Mass=" => mass,
    ",Openings=" => openings,
    ",PitchDamping=" => pitch_damping,
    ",PitchRadius=" => pitch_radius,
    ",RollDamping=" => roll_damping,
    ",RollRadius=" => roll_radius,
    ",SectionTolerance=" => section_tolerance,
    ",Sections=" => sections,
    ",Strength=" => strength,
    ",SureHit=" => sure_hit,
    ",Walls=" => walls,
    ",WaterlineY=" => waterline_y,
} unhashed: ends);
