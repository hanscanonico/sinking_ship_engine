//! Heave, pitch and roll (never yaw or drift). Forces as sea volumes; only f64 +, −, ×, ÷, √.

#![expect(
    clippy::needless_range_loop,
    reason = "C#'s loops over parallel arrays, kept as written"
)]

use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::seabed::{Pressed, Seabed};
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::tilted_box::TiltedBox;
use crate::vec2::Vec2;
use std::cmp::Ordering;

/// LiftUnder's answer, by place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Lift {
    #[default]
    Volume = 0,
    X = 1,
    Y = 2,
    Z = 3,
    Highest = 4,
    Area = 5,
    Ahead = 6,
    Abeam = 7,
    AheadAhead = 8,
    AheadAbeam = 9,
    AbeamAbeam = 10,
}

impl Lift {
    pub const COUNT: i32 = 11;

    pub fn from_i32(value: i32) -> Option<Lift> {
        match value {
            0 => Some(Lift::Volume),
            1 => Some(Lift::X),
            2 => Some(Lift::Y),
            3 => Some(Lift::Z),
            4 => Some(Lift::Highest),
            5 => Some(Lift::Area),
            6 => Some(Lift::Ahead),
            7 => Some(Lift::Abeam),
            8 => Some(Lift::AheadAhead),
            9 => Some(Lift::AheadAbeam),
            10 => Some(Lift::AbeamAbeam),
            _ => None,
        }
    }
}

/// One implicit step under lift, weight and her water's free surface: a long step settles.
#[derive(Clone, Debug)]
pub struct ShipMotion {
    g: f64,
    x: Vec<f64>,
    length: Vec<f64>,
    /// Each section's first point in `points` (z then y) and how many.
    first: Vec<i32>,
    count: Vec<i32>,
    points: Vec<f64>,
    /// Shoelace sums per section: twice its area, its moments in z and y times six.
    whole: Vec<f64>,
    /// Convex corners: the highest or lowest point along any up is one of these.
    corner_first: Vec<i32>,
    corner_count: Vec<i32>,
    corners: Vec<f64>,
    /// Three per point: the shoelace terms of its edge from the point before, for Lifted.
    edges: Vec<f64>,
    /// A z-then-y box per STRETCH points: Lifted takes a stretch wholly over or under whole.
    stretch_first: Vec<i32>,
    stretches: Vec<f64>,
    /// A z-then-y box per section: lets Lifted skip a section's corners.
    outline_boxes: Vec<f64>,
    /// A z-then-y box per CORNER_RUN corners: tells a section the sea's line cuts (Across).
    corner_run_first: Vec<i32>,
    corner_runs: Vec<f64>,
    centre: Vec<f64>,
    /// Her weight as a volume of sea.
    own: f64,
    pitch_inertia: f64,
    roll_inertia: f64,
    /// The share of inertia the water moving with her adds.
    added: f64,
    /// A share of critical.
    damping: Vec<f64>,
    resting: Vec<f64>,
    drag: f64,
    plan: f64,
    /// Along the line, then z and y; more than two only where it crosses a deckhouse too.
    crossings: Vec<f64>,
    crossed: i32,
    /// The last two LiftUnder() answers by their asked bits: the bake asks each state again.
    lift_asked: Vec<i64>,
    lift_made: Vec<f64>,
    lift_shares: Vec<f64>,
    lift_asked_before: Vec<i64>,
    lift_made_before: Vec<f64>,
    lift_shares_before: Vec<f64>,
    asking: Vec<i64>,
    plane: Vec<f64>,
    middle: Vec<f64>,
    /// None where the sea is too deep for her to reach it.
    seabed: Option<Seabed>,
}

impl ShipMotion {
    /// Radians she is turned to learn how her water's push changes.
    pub const NUDGE: f64 = 1e-3;

    pub const EPSILON: f64 = 1e-12;

    pub const LIFT_COUNT: i32 = 11;

    const LIFT_VOLUME: i32 = (Lift::Volume as i32);

    const LIFT_X: i32 = (Lift::X as i32);

    const LIFT_Y: i32 = (Lift::Y as i32);

    const LIFT_Z: i32 = (Lift::Z as i32);

    const LIFT_HIGHEST: i32 = (Lift::Highest as i32);

    const LIFT_AREA: i32 = (Lift::Area as i32);

    const LIFT_AHEAD: i32 = (Lift::Ahead as i32);

    const LIFT_ABEAM: i32 = (Lift::Abeam as i32);

    const LIFT_AHEAD_AHEAD: i32 = (Lift::AheadAhead as i32);

    const LIFT_AHEAD_ABEAM: i32 = (Lift::AheadAbeam as i32);

    const LIFT_ABEAM_ABEAM: i32 = (Lift::AbeamAbeam as i32);

    const STRETCH: i32 = 8;

    const CORNER_RUN: i32 = 4;

    /// Resting intact and level with the sea rest up her; depth infinite for no reachable bottom.
    pub fn new(structure: &ShipStructure, sea: &SeaPhysics, rest: f64, depth: f64) -> Self {
        let g = sea.gravity;
        let mut xs: Vec<f64> = Vec::new();
        let mut lengths: Vec<f64> = Vec::new();
        let mut first: Vec<i32> = Vec::new();
        let mut count: Vec<i32> = Vec::new();
        let mut points: Vec<f64> = Vec::new();
        let mut whole: Vec<f64> = Vec::new();
        let mut corner_first: Vec<i32> = Vec::new();
        let mut corner_count: Vec<i32> = Vec::new();
        let mut all_corners: Vec<f64> = Vec::new();
        for section in &structure.sections {
            xs.push(section.x);
            lengths.push(section.length);
            first.push(points.len() as i32);
            count.push(section.outline.len() as i32);
            for point in &section.outline {
                points.push(point.x);
                points.push(point.y);
            }

            shoelace(&section.outline, &mut whole);
            corner_first.push(all_corners.len() as i32);
            let corners = convex(&section.outline);
            corner_count.push((corners.len() / 2) as i32);
            all_corners.extend_from_slice(&corners);
        }

        let mut edges = vec![0.0; points.len() / 2 * 3];
        for section in 0..first.len() {
            let from = first[section] as usize;
            let outline = count[section] as usize;
            if outline == 0 {
                continue;
            }

            let mut z0 = points[from + ((outline - 1) * 2)];
            let mut y0 = points[from + ((outline - 1) * 2) + 1];
            for index in 0..outline {
                let z1 = points[from + (index * 2)];
                let y1 = points[from + (index * 2) + 1];
                let cross = (z0 * y1) - (z1 * y0);
                let at = ((from / 2) + index) * 3;
                edges[at] = cross;
                edges[at + 1] = (z0 + z1) * cross;
                edges[at + 2] = (y0 + y1) * cross;
                z0 = z1;
                y0 = y1;
            }
        }

        let stretch = Self::STRETCH as usize;
        let mut stretch_first = vec![0; first.len()];
        let mut outline_boxes = vec![0.0; first.len() * 4];
        let mut stretches: Vec<f64> = Vec::new();
        for section in 0..first.len() {
            outline_boxes[section * 4] = f64::INFINITY;
            outline_boxes[(section * 4) + 1] = f64::NEG_INFINITY;
            outline_boxes[(section * 4) + 2] = f64::INFINITY;
            outline_boxes[(section * 4) + 3] = f64::NEG_INFINITY;
            stretch_first[section] = stretches.len() as i32;
            let from = first[section] as usize;
            let outline = count[section] as usize;
            let mut start = 0;
            while start < outline {
                let mut z_low = f64::INFINITY;
                let mut z_high = f64::NEG_INFINITY;
                let mut y_low = f64::INFINITY;
                let mut y_high = f64::NEG_INFINITY;
                let end = (start + stretch).min(outline);
                for index in start..end {
                    let z = points[from + (index * 2)];
                    let y = points[from + (index * 2) + 1];
                    z_low = SimMath::min(z_low, z);
                    z_high = SimMath::max(z_high, z);
                    y_low = SimMath::min(y_low, y);
                    y_high = SimMath::max(y_high, y);
                }

                outline_boxes[section * 4] = SimMath::min(outline_boxes[section * 4], z_low);
                outline_boxes[(section * 4) + 1] =
                    SimMath::max(outline_boxes[(section * 4) + 1], z_high);
                outline_boxes[(section * 4) + 2] =
                    SimMath::min(outline_boxes[(section * 4) + 2], y_low);
                outline_boxes[(section * 4) + 3] =
                    SimMath::max(outline_boxes[(section * 4) + 3], y_high);
                stretches.push(z_low);
                stretches.push(z_high);
                stretches.push(y_low);
                stretches.push(y_high);
                start += stretch;
            }
        }

        let corner_run = Self::CORNER_RUN as usize;
        let mut corner_run_first = vec![0; first.len()];
        let mut corner_runs: Vec<f64> = Vec::new();
        for section in 0..first.len() {
            corner_run_first[section] = corner_runs.len() as i32;
            let from = corner_first[section] as usize;
            let corners = corner_count[section] as usize;
            let mut start = 0;
            while start < corners {
                let mut z_low = f64::INFINITY;
                let mut z_high = f64::NEG_INFINITY;
                let mut y_low = f64::INFINITY;
                let mut y_high = f64::NEG_INFINITY;
                let end = (start + corner_run).min(corners);
                for index in start..end {
                    let z = all_corners[from + (index * 2)];
                    let y = all_corners[from + (index * 2) + 1];
                    z_low = SimMath::min(z_low, z);
                    z_high = SimMath::max(z_high, z);
                    y_low = SimMath::min(y_low, y);
                    y_high = SimMath::max(y_high, y);
                }

                corner_runs.push(z_low);
                corner_runs.push(z_high);
                corner_runs.push(y_low);
                corner_runs.push(y_high);
                start += corner_run;
            }
        }

        let mut most = 0;
        for &outline in &count {
            most = SimMath::max_i32(most, outline);
        }

        let crossings = vec![0.0; (most * 3) as usize];
        let centre = structure.mass_centre();
        let own = structure.total_mass() / sea.sea_density;
        let added = structure.added_mass;
        let pitch_inertia = own * structure.pitch_radius * structure.pitch_radius;
        let roll_inertia = own * structure.roll_radius * structure.roll_radius;
        let damping = vec![
            structure.heave_damping,
            structure.pitch_damping,
            structure.roll_damping,
        ];
        let drag = sea.sink_drag;
        let mut made = ShipMotion {
            g,
            x: xs,
            length: lengths,
            first,
            count,
            points,
            whole,
            corner_first,
            corner_count,
            corners: all_corners,
            edges,
            stretch_first,
            stretches,
            outline_boxes,
            corner_run_first,
            corner_runs,
            centre,
            own,
            pitch_inertia,
            roll_inertia,
            added,
            damping,
            resting: Vec::new(),
            drag,
            plan: 0.0,
            crossings,
            crossed: 0,
            lift_asked: Vec::new(),
            lift_made: Vec::new(),
            lift_shares: Vec::new(),
            lift_asked_before: Vec::new(),
            lift_made_before: Vec::new(),
            lift_shares_before: Vec::new(),
            asking: Vec::new(),
            plane: vec![0.0; 6],
            middle: vec![0.0; 3],
            seabed: None,
        };
        let resting = made.lift_under(&Attitude::level(), rest, None);
        made.plan = resting[Self::LIFT_AREA as usize];
        let stiffness = made.stiffness(&Attitude::level(), &resting);
        made.resting = vec![0.0; 3];
        for axis in 0..3 {
            made.resting[axis] = SimMath::abs(stiffness[axis * 4]);
        }

        if depth < f64::INFINITY {
            let mut contacts: Vec<f64> = Vec::new();
            for section in 0..made.x.len() {
                let from = made.corner_first[section] as usize;
                for index in 0..made.corner_count[section] as usize {
                    contacts.push(made.x[section]);
                    contacts.push(made.corners[from + (index * 2) + 1]);
                    contacts.push(made.corners[from + (index * 2)]);
                }
            }

            made.seabed = Some(Seabed::new(depth, made.own, sea, &contacts, &made.centre));
        }

        made
    }

    pub fn centre(&self) -> &[f64] {
        &self.centre
    }

    pub fn grounded(&self, rotation: &[f64], sea: f64) -> bool {
        match &self.seabed {
            Some(seabed) => seabed.touches(rotation, self.sea_at(rotation, 0.0) - sea),
            None => false,
        }
    }

    /// Her outline's highest point over the sea along the world's up; negative under it.
    pub fn highest(&self, rotation: &[f64], sea: f64) -> f64 {
        let ux = rotation[3];
        let uy = rotation[4];
        let uz = rotation[5];
        let mut most = f64::NEG_INFINITY;
        for section in 0..self.x.len() {
            let along = (ux * self.x[section]) - sea;
            let from = self.corner_first[section] as usize;
            for index in 0..self.corner_count[section] as usize {
                let height = along
                    + (uz * self.corners[from + (index * 2)])
                    + (uy * self.corners[from + (index * 2) + 1]);
                if height > most {
                    most = height;
                }
            }
        }

        most
    }

    /// Along the world's up from her origin, her centre of mass rise over the sea.
    pub fn sea_at(&self, rotation: &[f64], rise: f64) -> f64 {
        (rotation[3] * self.centre[0])
            + (rotation[4] * self.centre[1])
            + (rotation[5] * self.centre[2])
            - rise
    }

    /// next's water already moved; the boxes are left turned to her new attitude.
    pub fn move_(
        &mut self,
        state: &FloodState,
        next: &mut FloodState,
        boxes: &mut [TiltedBox],
        seconds: f64,
    ) {
        const PUSH: usize = Pressed::Push as usize;
        const GROUND_STIFFNESS: usize = Pressed::Stiffness as usize;
        const GROUND_DAMPING: usize = Pressed::Damping as usize;
        let rotation: &[f64] = &state.rotation;
        let rise = self.sea_at(rotation, 0.0) - state.sea;
        let water: &[f64] = &next.water;
        let lift = self.lift_kept(rotation, state.sea, None);
        let loaded = self.loaded(rotation, water, boxes);
        let mut stiffness = self.stiffness(rotation, &lift);
        let held = self.held(rotation, &loaded);

        // Her water's part: its push as she pitches and rolls a little and it runs in its cells.
        for column in 1..=2 {
            let nudged = if column == 1 {
                Attitude::pitched(rotation, Self::NUDGE)
            } else {
                Attitude::rolled(rotation, Self::NUDGE)
            };
            let nudged_load = self.loaded(&nudged, water, boxes);
            let moved = self.held(&nudged, &nudged_load);
            for row in 0..3 {
                stiffness[(row * 3) + column] -= self.g * (moved[row] - held[row]) / Self::NUDGE;
            }
        }

        let mut push = self.pushed(rotation, &lift, &held);
        let mut total = 0.0;
        for &volume in water {
            total += volume;
        }

        let inertia = [
            (self.own + total) * (1.0 + self.added),
            self.pitch_inertia * (1.0 + self.added),
            self.roll_inertia * (1.0 + self.added),
        ];
        let rates = [state.heave_rate, state.pitch_rate, state.roll_rate];
        let mut ground = vec![0.0; Pressed::Size as usize];
        if let Some(seabed) = &self.seabed {
            ground = seabed.press(rotation, rise, &rates, self.g);
        }

        for index in 0..3 {
            push[index] += ground[PUSH + index];
        }

        for index in 0..9 {
            stiffness[index] += ground[GROUND_STIFFNESS + index];
        }

        // (inertia + dt·damping + dt²·stiffness)·after = inertia·before + dt·push: implicit.
        let mut system = [0.0; 9];
        let mut given = [0.0; 3];
        for row in 0..3 {
            for column in 0..3 {
                system[(row * 3) + column] = (seconds * seconds * stiffness[(row * 3) + column])
                    + (seconds * ground[GROUND_DAMPING + (row * 3) + column]);
            }

            let mut damping =
                2.0 * self.damping[row] * SimMath::sqrt(self.resting[row] * inertia[row]);
            let held_by = ground[GROUND_STIFFNESS + (row * 4)];
            damping += 2.0 * Seabed::DAMPING * SimMath::sqrt(held_by * inertia[row]);
            if row == 0 {
                damping += 0.5 * self.drag * self.plan * SimMath::abs(rates[0]);
            }

            system[row * 4] += inertia[row] + (seconds * damping);
            given[row] = (inertia[row] * rates[row]) + (seconds * self.g * push[row]);
        }

        let after = solved(&system, &given);
        next.heave_rate = after[0];
        next.pitch_rate = after[1];
        next.roll_rate = after[2];
        next.roll_stiffness = stiffness[8];
        let turned = Attitude::pitched(rotation, after[1] * seconds);
        next.rotation = Attitude::squared(&Attitude::rolled(&turned, after[2] * seconds));
        next.sea = self.sea_at(&next.rotation, rise + (after[0] * seconds));
        let up = Attitude::up(&next.rotation);
        for one in boxes.iter_mut() {
            one.turn(up[0], up[1], up[2]);
        }
    }

    /// Rise, pitch and roll to rest, dry, to first order: her push solved against her stiffness.
    pub fn rest_turn(&self, rotation: &[f64], lift: &[f64]) -> Vec<f64> {
        let mut push = self.pushed(rotation, lift, &[0.0, 0.0, 0.0]);
        for row in 0..3 {
            push[row] *= self.g;
        }

        solved(&self.stiffness(rotation, lift), &push).to_vec()
    }

    /// Seconds before lost stability runs away within a step; infinite while she is stable.
    pub fn steady_step(&self, state: &FloodState) -> f64 {
        if state.roll_stiffness >= 0.0 {
            return f64::INFINITY;
        }

        SimMath::sqrt(0.5 * self.roll_inertia * (1.0 + self.added) / -state.roll_stiffness)
    }

    /// Volume, then moments about her origin x, y, z; each box turned to the rotation here.
    fn loaded(&mut self, rotation: &[f64], water: &[f64], boxes: &mut [TiltedBox]) -> [f64; 4] {
        let up = Attitude::up(rotation);
        let mut loaded = [0.0, 0.0, 0.0, 0.0];
        for cell in 0..water.len() {
            let volume = water[cell];
            if volume <= 0.0 {
                continue;
            }

            let one = &mut boxes[cell];

            // Full, it turns with her as a solid: its middle wherever she points.
            if volume < one.capacity() {
                one.turn(up[0], up[1], up[2]);
            }

            let height = one.height(volume);
            one.centre_into(height, &mut self.middle);
            loaded[0] += volume;
            for axis in 0..3 {
                loaded[axis + 1] += volume * self.middle[axis];
            }
        }

        loaded
    }

    /// Weight down, then moments about her centre: pitch bow up, roll starboard down.
    fn held(&self, rotation: &[f64], loaded: &[f64]) -> [f64; 3] {
        let weight = loaded[0];
        let wx = loaded[1] - (weight * self.centre[0]);
        let wy = loaded[2] - (weight * self.centre[1]);
        let wz = loaded[3] - (weight * self.centre[2]);
        let ahead = Attitude::ahead(rotation, wx, wy, wz);
        let abeam = Attitude::abeam(rotation, wx, wy, wz);
        [
            -weight,
            -ahead,
            (rotation[0] * abeam) - (rotation[6] * ahead),
        ]
    }

    /// Lift up, her weight down and the lift's moments, plus her water's push (held).
    fn pushed(&self, rotation: &[f64], lift: &[f64], held: &[f64]) -> [f64; 3] {
        let volume = lift[Self::LIFT_VOLUME as usize];
        let bx = lift[Self::LIFT_X as usize] - self.centre[0];
        let by = lift[Self::LIFT_Y as usize] - self.centre[1];
        let bz = lift[Self::LIFT_Z as usize] - self.centre[2];

        // Lift ahead of her centre raises her bow; abeam to starboard, her starboard side.
        let pitching = volume * Attitude::ahead(rotation, bx, by, bz);
        let heeling = -volume * Attitude::abeam(rotation, bx, by, bz);
        [
            volume - self.own + held[0],
            pitching + held[1],
            (rotation[0] * heeling) + (rotation[6] * pitching) + held[2],
        ]
    }

    /// Three by three, times g, negated: her lift's push change per rise, pitch and roll.
    fn stiffness(&self, rotation: &[f64], lift: &[f64]) -> [f64; 9] {
        let volume = lift[Self::LIFT_VOLUME as usize];
        let bx = lift[Self::LIFT_X as usize] - self.centre[0];
        let by = lift[Self::LIFT_Y as usize] - self.centre[1];
        let bz = lift[Self::LIFT_Z as usize] - self.centre[2];
        let ahead = Attitude::ahead(rotation, bx, by, bz);
        let abeam = Attitude::abeam(rotation, bx, by, bz);
        let high = (rotation[3] * bx) + (rotation[4] * by) + (rotation[5] * bz);
        let area = lift[Self::LIFT_AREA as usize];
        let s_ahead = lift[Self::LIFT_AHEAD as usize];
        let s_abeam = lift[Self::LIFT_ABEAM as usize];
        let i_ahead = lift[Self::LIFT_AHEAD_AHEAD as usize];
        let i_both = lift[Self::LIFT_AHEAD_ABEAM as usize];
        let i_abeam = lift[Self::LIFT_ABEAM_ABEAM as usize];

        // Her length in the world: forward (aX) and up (aY); she never yaws.
        let a_x = rotation[0];
        let a_y = rotation[3];
        let mut changes = [
            -area,
            -s_ahead,
            a_x * s_abeam,
            -s_ahead,
            (-volume * high) - i_ahead,
            (a_y * volume * abeam) + (a_x * i_both),
            a_x * s_abeam,
            (a_x * i_both) + (a_y * volume * abeam),
            -a_x * ((a_x * volume * high) - (a_y * volume * ahead) + (a_x * i_abeam)),
        ];
        for index in 0..9 {
            changes[index] *= -self.g;
        }

        changes
    }

    /// By Lift's places; each section's share of the volume into `by_section` (HullGirder).
    pub fn lift_under(
        &mut self,
        rotation: &[f64],
        sea: f64,
        by_section: Option<&mut [f64]>,
    ) -> Vec<f64> {
        self.lift_kept(rotation, sea, by_section)
    }

    /// Memoised on the last two asked (Move, HullGirder.Measure); the answer is a copy.
    pub fn lift_kept(
        &mut self,
        rotation: &[f64],
        sea: f64,
        by_section: Option<&mut [f64]>,
    ) -> Vec<f64> {
        if self.asking.len() != rotation.len() + 1 {
            self.asking = vec![0; rotation.len() + 1];
        }

        for index in 0..rotation.len() {
            self.asking[index] = rotation[index].to_bits() as i64;
        }

        self.asking[rotation.len()] = sea.to_bits() as i64;
        let sections = self.x.len();
        let by_section = by_section.filter(|by| by.len() == sections);
        if !same_bits(&self.asking, &self.lift_asked)
            && same_bits(&self.asking, &self.lift_asked_before)
        {
            // The one before the last, asked again: swap the two.
            std::mem::swap(&mut self.lift_asked, &mut self.lift_asked_before);
            std::mem::swap(&mut self.lift_made, &mut self.lift_made_before);
            std::mem::swap(&mut self.lift_shares, &mut self.lift_shares_before);
        }

        if same_bits(&self.asking, &self.lift_asked) {
            if let Some(by) = by_section {
                by[..sections].copy_from_slice(&self.lift_shares[..sections]);
            }

            return self.lift_made.clone();
        }

        // Shares kept whether asked for or not, in the arrays of the one before the last.
        let asked_count = self.asking.len();
        let lift_count = Self::LIFT_COUNT as usize;
        let mut kept_asked = if self.lift_asked_before.len() == asked_count {
            std::mem::take(&mut self.lift_asked_before)
        } else {
            vec![0; asked_count]
        };
        let mut kept_made = if self.lift_made_before.len() == lift_count {
            std::mem::take(&mut self.lift_made_before)
        } else {
            vec![0.0; lift_count]
        };
        let mut kept_shares = if self.lift_shares_before.len() == sections {
            std::mem::take(&mut self.lift_shares_before)
        } else {
            vec![0.0; sections]
        };
        match by_section {
            Some(by) => {
                self.lifted(rotation, sea, by, &mut kept_made);
                kept_shares[..sections].copy_from_slice(&by[..sections]);
            }
            None => self.lifted(rotation, sea, &mut kept_shares, &mut kept_made),
        }

        kept_asked.copy_from_slice(&self.asking);
        self.lift_asked_before = std::mem::take(&mut self.lift_asked);
        self.lift_made_before = std::mem::take(&mut self.lift_made);
        self.lift_shares_before = std::mem::take(&mut self.lift_shares);
        self.lift_asked = kept_asked;
        self.lift_made = kept_made;
        self.lift_shares = kept_shares;
        self.lift_made.clone()
    }

    /// Past the memo, overwriting made and by_section.
    #[expect(
        clippy::needless_late_init,
        reason = "`wholly` set in each branch, as the C# sets it"
    )]
    fn lifted(&mut self, rotation: &[f64], sea: f64, by_section: &mut [f64], made: &mut [f64]) {
        // Hot: every state the bake keeps, every point of every outline.
        let ShipMotion {
            x: xs,
            length: lengths,
            whole: wholes,
            first: firsts,
            count: counts,
            points,
            corner_first: corner_firsts,
            corner_count: corner_counts,
            corners,
            crossings,
            crossed: crossed_kept,
            edges,
            stretch_first: stretch_firsts,
            stretches,
            outline_boxes: boxes,
            corner_run_first,
            corner_runs,
            centre,
            plane,
            ..
        } = self;
        let stretch_size = Self::STRETCH as usize;
        let ux = rotation[3];
        let uy = rotation[4];
        let uz = rotation[5];
        let across = (uy * uy) + (uz * uz);
        let mut volume = 0.0;
        let mut mx = 0.0;
        let mut my = 0.0;
        let mut mz = 0.0;
        let mut highest = f64::NEG_INFINITY;
        plane.fill(0.0);
        for section in 0..xs.len() {
            let x = xs[section];
            let level = sea - (ux * x);

            // Trust the box only below an earlier section's height: its corners then agree.
            let bx = section * 4;
            let box_under = (uz * (if uz >= 0.0 { boxes[bx] } else { boxes[bx + 1] }))
                + (uy
                    * (if uy >= 0.0 {
                        boxes[bx + 2]
                    } else {
                        boxes[bx + 3]
                    }));
            let box_over = (uz * (if uz >= 0.0 { boxes[bx + 1] } else { boxes[bx] }))
                + (uy
                    * (if uy >= 0.0 {
                        boxes[bx + 3]
                    } else {
                        boxes[bx + 2]
                    }));
            let wholly;
            if box_over - level < highest && (box_under > level || box_over <= level) {
                by_section[section] = 0.0;
                if box_under > level {
                    continue;
                }

                wholly = true;
            } else if box_over - level < highest
                && across_line(
                    corner_runs,
                    corner_run_first[section],
                    corner_counts[section],
                    uz,
                    uy,
                    level,
                )
            {
                // Corner runs both wholly over and wholly under: the line cuts it.
                by_section[section] = 0.0;
                wholly = false;
            } else {
                // Wholly over the sea's line, or wholly under it: nothing to cut.
                let mut low = f64::INFINITY;
                let mut high = f64::NEG_INFINITY;
                let corner = corner_firsts[section] as usize;
                let corner_count = corner_counts[section] as usize;
                for at in 0..corner_count {
                    let off =
                        (uz * corners[corner + (at * 2)]) + (uy * corners[corner + (at * 2) + 1]);
                    low = SimMath::min(low, off);
                    high = SimMath::max(high, off);
                }

                highest = SimMath::max(highest, high - level);
                by_section[section] = 0.0;
                if low > level {
                    continue;
                }

                wholly = high <= level;
            }

            if wholly {
                let whole = wholes[section * 3];
                let piece = whole * 0.5 * lengths[section];
                by_section[section] = piece;
                volume += piece;
                mx += piece * x;
                mz += piece * wholes[(section * 3) + 1] / (3.0 * whole);
                my += piece * wholes[(section * 3) + 2] / (3.0 * whole);
                continue;
            }

            let from = firsts[section] as usize;
            let count = counts[section] as usize;
            let edge = from / 2 * 3;

            // The shoelace over the part under the line, walked round once.
            let mut twice = 0.0;
            let mut sum_z = 0.0;
            let mut sum_y = 0.0;
            let mut first_z = 0.0;
            let mut first_y = 0.0;
            let mut last_z = 0.0;
            let mut last_y = 0.0;
            let mut started = false;
            let mut crossed: usize = 0;
            let mut z0 = points[from + ((count - 1) * 2)];
            let mut y0 = points[from + ((count - 1) * 2) + 1];
            let mut f0 = (uz * z0) + (uy * y0) - level;
            let mut stretch = stretch_firsts[section] as usize;
            let mut ends: usize = 0;
            let mut lies: i32 = 0;
            let mut index: usize = 0;
            while index < count {
                if index == ends {
                    // A stretch begins: wholly over (1), under (-1) or across (0), by its box.
                    ends = (index + stretch_size).min(count);
                    let z_low = stretches[stretch];
                    let z_high = stretches[stretch + 1];
                    let y_low = stretches[stretch + 2];
                    let y_high = stretches[stretch + 3];
                    stretch += 4;
                    let under = (uz * (if uz >= 0.0 { z_low } else { z_high }))
                        + (uy * (if uy >= 0.0 { y_low } else { y_high }))
                        - level;
                    let over = (uz * (if uz >= 0.0 { z_high } else { z_low }))
                        + (uy * (if uy >= 0.0 { y_high } else { y_low }))
                        - level;
                    lies = if under > 0.0 {
                        1
                    } else if over <= 0.0 {
                        -1
                    } else {
                        0
                    };
                } else if lies != 0 {
                    // Wholly over, no edge is kept; wholly under, every edge whole (edges).
                    if lies < 0 {
                        while index < ends {
                            let whole = edge + (index * 3);
                            twice += edges[whole];
                            sum_z += edges[whole + 1];
                            sum_y += edges[whole + 2];
                            index += 1;
                        }
                    }

                    index = ends;
                    z0 = points[from + ((index - 1) * 2)];
                    y0 = points[from + ((index - 1) * 2) + 1];
                    f0 = (uz * z0) + (uy * y0) - level;
                    if lies < 0 {
                        last_z = z0;
                        last_y = y0;
                    }

                    continue;
                }

                let z1 = points[from + (index * 2)];
                let y1 = points[from + (index * 2) + 1];
                let f1 = (uz * z1) + (uy * y1) - level;
                if f0 <= 0.0 && f1 <= 0.0 && started {
                    // Wholly under from the point kept last: its precomputed terms (edges).
                    let at = edge + (index * 3);
                    twice += edges[at];
                    sum_z += edges[at + 1];
                    sum_y += edges[at + 2];
                    last_z = z1;
                    last_y = y1;
                    z0 = z1;
                    y0 = y1;
                    f0 = f1;
                    index += 1;
                    continue;
                }

                if (f0 <= 0.0) != (f1 <= 0.0) {
                    let t = f0 / (f0 - f1);
                    let cz = z0 + ((z1 - z0) * t);
                    let cy = y0 + ((y1 - y0) * t);
                    crossings[crossed] = (uy * cz) - (uz * cy);
                    crossings[crossed + 1] = cz;
                    crossings[crossed + 2] = cy;
                    crossed += 3;
                    if started {
                        let cross = (last_z * cy) - (cz * last_y);
                        twice += cross;
                        sum_z += (last_z + cz) * cross;
                        sum_y += (last_y + cy) * cross;
                    } else {
                        first_z = cz;
                        first_y = cy;
                        started = true;
                    }

                    last_z = cz;
                    last_y = cy;
                }

                if f1 <= 0.0 {
                    if started {
                        let cross = (last_z * y1) - (z1 * last_y);
                        twice += cross;
                        sum_z += (last_z + z1) * cross;
                        sum_y += (last_y + y1) * cross;
                    } else {
                        first_z = z1;
                        first_y = y1;
                        started = true;
                    }

                    last_z = z1;
                    last_y = y1;
                }

                z0 = z1;
                y0 = y1;
                f0 = f1;
                index += 1;
            }

            if !started {
                continue;
            }

            let closing = (last_z * first_y) - (first_z * last_y);
            twice += closing;
            sum_z += (last_z + first_z) * closing;
            sum_y += (last_y + first_y) * closing;
            if twice > Self::EPSILON {
                let part = twice * 0.5 * lengths[section];
                by_section[section] = part;
                volume += part;
                mx += part * x;
                mz += part * sum_z / (3.0 * twice);
                my += part * sum_y / (3.0 * twice);
            }

            if crossed >= 6 && across > Self::EPSILON {
                *crossed_kept = crossed as i32;
                strips(
                    rotation,
                    xs[section],
                    lengths[section],
                    centre,
                    crossings,
                    crossed,
                    across,
                    plane,
                );
            }
        }

        let lift_count = Self::LIFT_COUNT as usize;
        made[..lift_count].fill(0.0);
        made[Self::LIFT_HIGHEST as usize] = highest;
        for index in 0..6 {
            made[Self::LIFT_AREA as usize + index] = plane[index];
        }

        if volume > Self::EPSILON {
            made[Self::LIFT_VOLUME as usize] = volume;
            made[Self::LIFT_X as usize] = mx / volume;
            made[Self::LIFT_Y as usize] = my / volume;
            made[Self::LIFT_Z as usize] = mz / volume;
        }
    }
}

/// One corner run wholly over the line and another wholly under: the line cuts the section.
fn across_line(
    runs: &[f64],
    run_first: i32,
    corner_count: i32,
    uz: f64,
    uy: f64,
    level: f64,
) -> bool {
    let corner_run = ShipMotion::CORNER_RUN;
    let mut run = run_first as usize;
    let end = run + ((corner_count + corner_run - 1) / corner_run * 4) as usize;
    let mut over = false;
    let mut under = false;
    while run < end {
        let lowest = (uz * (if uz >= 0.0 { runs[run] } else { runs[run + 1] }))
            + (uy
                * (if uy >= 0.0 {
                    runs[run + 2]
                } else {
                    runs[run + 3]
                }));
        let topmost = (uz * (if uz >= 0.0 { runs[run + 1] } else { runs[run] }))
            + (uy
                * (if uy >= 0.0 {
                    runs[run + 3]
                } else {
                    runs[run + 2]
                }));
        over = over || lowest > level;
        under = under || topmost <= level;
        if over && under {
            return true;
        }

        run += 4;
    }

    false
}

/// Area, first and second moments about her centre into `plane`; `across`, up's square reach.
#[expect(
    clippy::too_many_arguments,
    reason = "free of ShipMotion so its buffers borrow apart; a hot kernel"
)]
fn strips(
    rotation: &[f64],
    section_x: f64,
    length: f64,
    centre: &[f64],
    crossings: &mut [f64],
    crossed: usize,
    across: f64,
    plane: &mut [f64],
) {
    let pairs = crossed / 3;
    if pairs > 2 {
        sort_crossings(crossings, crossed);
    }

    let x = section_x - centre[0];

    // Along her by the section's length, staying on the sea.
    let sweep = -rotation[3] * length / across;
    let sweep_y = sweep * rotation[4];
    let sweep_z = sweep * rotation[5];
    let s_ahead = Attitude::ahead(rotation, length, sweep_y, sweep_z);
    let s_abeam = Attitude::abeam(rotation, length, sweep_y, sweep_z);
    for pair in 0..pairs / 2 {
        let y1 = crossings[(pair * 6) + 2] - centre[1];
        let z1 = crossings[(pair * 6) + 1] - centre[2];
        let y2 = crossings[(pair * 6) + 5] - centre[1];
        let z2 = crossings[(pair * 6) + 4] - centre[2];
        let c_ahead = Attitude::ahead(rotation, 0.0, y2 - y1, z2 - z1);
        let c_abeam = Attitude::abeam(rotation, 0.0, y2 - y1, z2 - z1);
        let area = SimMath::abs((c_ahead * s_abeam) - (c_abeam * s_ahead));
        let m_ahead = Attitude::ahead(rotation, x, (y1 + y2) * 0.5, (z1 + z2) * 0.5);
        let m_abeam = Attitude::abeam(rotation, x, (y1 + y2) * 0.5, (z1 + z2) * 0.5);
        plane[0] += area;
        plane[1] += area * m_ahead;
        plane[2] += area * m_abeam;
        plane[3] +=
            area * ((m_ahead * m_ahead) + (((c_ahead * c_ahead) + (s_ahead * s_ahead)) / 12.0));
        plane[4] +=
            area * ((m_ahead * m_abeam) + (((c_ahead * c_abeam) + (s_ahead * s_abeam)) / 12.0));
        plane[5] +=
            area * ((m_abeam * m_abeam) + (((c_abeam * c_abeam) + (s_abeam * s_abeam)) / 12.0));
    }
}

/// Along the sea's line so chords pair off in turn; insertion sort, the crossings few.
fn sort_crossings(crossings: &mut [f64], crossed: usize) {
    let count = crossed / 3;
    for index in 1..count {
        let mut at = index;
        while at > 0 && crossings[(at - 1) * 3] > crossings[at * 3] {
            for field in 0..3 {
                crossings.swap((at * 3) + field, ((at - 1) * 3) + field);
            }

            at -= 1;
        }
    }
}

/// Twice its area, and its moments in z and y times six.
fn shoelace(outline: &[Vec2], whole: &mut Vec<f64>) {
    let mut twice = 0.0;
    let mut sum_z = 0.0;
    let mut sum_y = 0.0;
    for index in 0..outline.len() {
        let a = outline[index];
        let b = outline[(index + 1) % outline.len()];
        let cross = (a.x * b.y) - (b.x * a.y);
        twice += cross;
        sum_z += (a.x + b.x) * cross;
        sum_y += (a.y + b.y) * cross;
    }

    whole.push(twice);
    whole.push(sum_z);
    whole.push(sum_y);
}

/// Convex hull corners, z then y: a monotone chain, by cross products alone.
fn convex(outline: &[Vec2]) -> Vec<f64> {
    let mut points: Vec<Vec2> = outline.to_vec();
    points.sort_by(|a, b| compare_points(*a, *b));
    let mut chain: Vec<Vec2> = Vec::new();
    for _round_trip in 0..2 {
        let start = chain.len();
        for &point in &points {
            while chain.len() >= start + 2 {
                let o = chain[chain.len() - 2];
                let a = chain[chain.len() - 1];
                let turn = ((a.x - o.x) * (point.y - o.y)) - ((a.y - o.y) * (point.x - o.x));
                if turn > 0.0 {
                    break;
                }

                chain.pop();
            }

            chain.push(point);
        }

        // C#'s RemoveAt(Count - 1): an empty chain throws.
        let last = chain.len() - 1;
        chain.remove(last);
        points.reverse();
    }

    let mut corners = vec![0.0; chain.len() * 2];
    for index in 0..chain.len() {
        corners[index * 2] = chain[index].x;
        corners[(index * 2) + 1] = chain[index].y;
    }

    corners
}

/// A total order: equal means the same point, so the sort's ties cannot tell.
fn compare_points(a: Vec2, b: Vec2) -> Ordering {
    if a.x < b.x || (a.x == b.x && a.y < b.y) {
        return Ordering::Less;
    }

    if b.x < a.x || (b.x == a.x && b.y < a.y) {
        return Ordering::Greater;
    }

    Ordering::Equal
}

/// Three by three, row by row: Gaussian elimination in a fixed order.
fn solved(system: &[f64], given: &[f64]) -> [f64; 3] {
    let mut a = [0.0; 9];
    a.copy_from_slice(&system[..9]);
    let mut b = [0.0; 3];
    b.copy_from_slice(&given[..3]);
    for pivot in 0..3 {
        let at = a[pivot * 4];
        if SimMath::abs(at) <= ShipMotion::EPSILON {
            continue;
        }

        for row in pivot + 1..3 {
            let factor = a[(row * 3) + pivot] / at;
            for column in pivot..3 {
                a[(row * 3) + column] -= factor * a[(pivot * 3) + column];
            }

            b[row] -= factor * b[pivot];
        }
    }

    let mut found = [0.0, 0.0, 0.0];
    for row in (0..3).rev() {
        let mut sum = b[row];
        for column in row + 1..3 {
            sum -= a[(row * 3) + column] * found[column];
        }

        let at = a[row * 4];
        found[row] = if SimMath::abs(at) > ShipMotion::EPSILON {
            sum / at
        } else {
            0.0
        };
    }

    found
}

fn same_bits(a: &[i64], b: &[i64]) -> bool {
    if a.len() != b.len() {
        return false;
    }

    for index in 0..a.len() {
        if a[index] != b[index] {
            return false;
        }
    }

    true
}
