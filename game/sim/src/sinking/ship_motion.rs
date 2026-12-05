//! How the ship moves as a whole (§5b.1): her sinkage, trim and list together — heave, pitch
//! and roll; she never yaws or drifts. Her lift is the sea's weight her sections push aside,
//! cut by the sea at whatever attitude she has, acting at their centre; her weight is her own
//! at her centre of mass, and her water's at the centre of each cell's water, level with the
//! world — so water running to the low side of a wide cell takes its weight with it, the
//! free-surface effect. One implicit step moves her: the push on her and how it changes as she
//! moves — her stiffness: her lift's from her waterplane, her water's found by turning her a
//! little each way — with her inertia, the water moving with her and her damping
//! (ShipStructure), solved for where she is heading, so a long step settles her rather than
//! overshooting, and a capsize carries on from where she was. In shallow water the bottom
//! pushes back on her lowest points and drags on them as they slide (Seabed, SH32). Only +, −,
//! ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres, seconds;
//! forces as volumes of sea, moments as volumes times metres. The Godot game's NativeMotion,
//! the boxes handed to it and native_off are not here: this is the path they stood in for.
//!
//! Ported from the C# `Sinking/ShipMotion.cs`. Its private helpers that read only some of her
//! arrays (`Across`, `Strips`, `SortCrossings`) are free functions handed those arrays, so
//! `lifted` can hold them all at once; the arithmetic is the C#'s, line for line.

#![allow(clippy::needless_range_loop)]

use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::seabed::{Pressed, Seabed};
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::tilted_box::TiltedBox;
use crate::vec2::Vec2;
use std::cmp::Ordering;

/// What LiftUnder gives, by place.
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
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 11;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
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

/// How the ship moves as a whole (§5b.1): her sinkage, trim and list together — heave, pitch and roll; she never yaws or drifts. Her lift is the sea's weight her sections push aside, cut by the sea at whatever attitude she has, acting at their centre; her weight is her own at her centre of mass, and her water's at the centre of each cell's water, level with the world — so water running to the low side of a wide cell takes its weight with it, the free-surface effect. One implicit step moves her: the push on her and how it changes as she moves — her stiffness: her lift's from her waterplane, her water's found by turning her a little each way — with her inertia, the water moving with her and her damping (ShipStructure), solved for where she is heading, so a long step settles her rather than overshooting, and a capsize carries on from where she was. In shallow water the bottom pushes back on her lowest points and drags on them as they slide (Seabed, SH32). Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres, seconds; forces as volumes of sea, moments as volumes times metres. The Godot game's NativeMotion, the boxes handed to it and native_off are not here: this is the path they stood in for.
#[derive(Clone, Debug)]
pub struct ShipMotion {
    g: f64,
    /// Per section: where along her and how long; and its outline's points, z then y, from its first point's place in the run of all of them, so many.
    x: Vec<f64>,
    length: Vec<f64>,
    first: Vec<i32>,
    count: Vec<i32>,
    points: Vec<f64>,
    /// Per section: its whole outline's shoelace sums — twice its area, and its moments in z and y times six — and its outline's convex corners, z then y, from their first's place in the run of all of them, so many: whichever of its points stands highest or lowest along any up is one of these.
    whole: Vec<f64>,
    corner_first: Vec<i32>,
    corner_count: Vec<i32>,
    corners: Vec<f64>,
    /// Per point of every outline, three to a point in the run of all of them: the shoelace's terms for its edge from the point before it round its outline — twice the area it sweeps, and that times the two points' z and y added — as Lifted works them out where both stand under the sea.
    edges: Vec<f64>,
    /// Per section, its outline's points in stretches of Stretch from its first, the last shorter: the box about each stretch's points, its least and most z then y, four to a stretch from the first's place in the run of all of them. Lifted takes a stretch wholly over or under the sea's line whole.
    stretch_first: Vec<i32>,
    stretches: Vec<f64>,
    /// Per section, the box about its whole outline: its least and most z then y, four to a section. Lifted leaves a section's corners unasked where the box stands it wholly over or under the sea's line, no higher over it than a section before it stands.
    outline_boxes: Vec<f64>,
    /// Per section, its convex corners in runs of CornerRun from its first, the last shorter: the box about each run's corners, its least and most z then y, four to a run from the first's place in the run of all of them. Lifted tells a section the sea's line cuts by them (Across).
    corner_run_first: Vec<i32>,
    corner_runs: Vec<f64>,
    /// Her centre of mass, x, y, z; her own weight as a volume of sea; her inertia for pitch and roll as that volume times the radius of gyration squared, and the share of it the water moving with her adds; her damping, heave, pitch, roll: its share of critical as she rests intact, times her stiffness there; how hard a hull going down is dragged, and the waterplane it is dragged by.
    centre: Vec<f64>,
    own: f64,
    pitch_inertia: f64,
    roll_inertia: f64,
    added: f64,
    damping: Vec<f64>,
    resting: Vec<f64>,
    drag: f64,
    plan: f64,
    /// Where a section's outline crosses the sea's line, along the line then z and y, while it is cut — more than two only where the line crosses a deckhouse too — and how many numbers of it are in: never more than three for each of its points.
    crossings: Vec<f64>,
    crossed: i32,
    /// The last LiftUnder() worked out — the bake asks it again of each state it keeps, to move her on from it and to measure her bending: the bits of the rotation and the sea it was asked of, and its answer with each section's share; and the one worked out before it, asked again where a step is taken over from the state it left, once the state it came to is measured (SinkStepper.Advance's halvings, SinkBake's landings). The one let go has the next worked into its arrays, the bits asked are read into _asking, and the waterplane is summed in _plane: nothing is made as she is stepped.
    lift_asked: Vec<i64>,
    lift_made: Vec<f64>,
    lift_shares: Vec<f64>,
    lift_asked_before: Vec<i64>,
    lift_made_before: Vec<f64>,
    lift_shares_before: Vec<f64>,
    asking: Vec<i64>,
    plane: Vec<f64>,
    /// Where a cell's water has its centre, as Loaded reads each in turn.
    middle: Vec<f64>,
    /// The bottom under her, or null where the sea is too deep for her to reach it.
    seabed: Option<Seabed>,
}

impl ShipMotion {
    /// How far she is turned to learn how her water's push changes, in radians.
    pub const NUDGE: f64 = 1e-3;

    /// Below this a length, an area or a stiffness is none.
    pub const EPSILON: f64 = 1e-12;

    /// How many places LiftUnder gives.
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

    /// How many points of an outline make a stretch (_stretches).
    const STRETCH: i32 = 8;

    /// How many of a section's convex corners make a run of them (_cornerRuns).
    const CORNER_RUN: i32 = 4;

    /// The motion of a structure under the sea's constants, resting intact with the sea rest up her, level, over a bottom depth under the still sea.
    /// C# defaults: depth = double.PositiveInfinity.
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

    /// Her centre of mass, x, y, z.
    pub fn centre(&self) -> &[f64] {
        &self.centre
    }

    /// Whether her hull rests on the bottom with her rotation and the sea sea up her.
    pub fn grounded(&self, rotation: &[f64], sea: f64) -> bool {
        match &self.seabed {
            Some(seabed) => seabed.touches(rotation, self.sea_at(rotation, 0.0) - sea),
            None => false,
        }
    }

    /// How far the highest point of her outline stands over the sea standing sea up her under a rotation, along the world's up: under it when negative.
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

    /// The sea's height up her, along the world's up from her origin, with her rotation and her centre of mass rise over the sea.
    pub fn sea_at(&self, rotation: &[f64], rise: f64) -> f64 {
        (rotation[3] * self.centre[0])
            + (rotation[4] * self.centre[1])
            + (rotation[5] * self.centre[2])
            - rise
    }

    /// Moves next — state's water already moved over seconds — to where she is at the step's end: her rotation, the sea's height up her, her motion's rates and her roll stiffness. The boxes are her cells' water at any attitude, left turned to the new one.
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

        // Her water's part: how its push changes as she pitches and rolls a little and it
        // runs within its cells.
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

        // (inertia + step × damping + step² × stiffness) × rates after = inertia × rates
        // before + step × push: the implicit step.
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

    /// The rise, pitch and roll that would bring her to rest from a rotation with lift (LiftUnder) and no water of her own, to first order: her push solved against her stiffness.
    pub fn rest_turn(&self, rotation: &[f64], lift: &[f64]) -> Vec<f64> {
        let mut push = self.pushed(rotation, lift, &[0.0, 0.0, 0.0]);
        for row in 0..3 {
            push[row] *= self.g;
        }

        solved(&self.stiffness(rotation, lift), &push).to_vec()
    }

    /// The longest step a state can take without her lost stability running away within it, in seconds, from her roll stiffness: infinite while she is stable.
    pub fn steady_step(&self, state: &FloodState) -> f64 {
        if state.roll_stiffness >= 0.0 {
            return f64::INFINITY;
        }

        SimMath::sqrt(0.5 * self.roll_inertia * (1.0 + self.added) / -state.roll_stiffness)
    }

    /// Her water in boxes, each cell's water level with the world under a rotation (each box turned to it here): its volume and its moments about her origin, x, y, z, as volume times metres.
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

    /// The push of her water, loaded (Loaded), under a rotation: its weight down, as a volume of sea, and its moments about her centre of mass the way she pitches — bow up — and rolls — starboard down.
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

    /// The whole push on her under a rotation: lift (LiftUnder) up and her own weight down, as a volume of sea, and the lift's moments about her centre of mass the way she pitches and rolls; held, her water's (Held), added.
    fn pushed(&self, rotation: &[f64], lift: &[f64], held: &[f64]) -> [f64; 3] {
        let volume = lift[Self::LIFT_VOLUME as usize];
        let bx = lift[Self::LIFT_X as usize] - self.centre[0];
        let by = lift[Self::LIFT_Y as usize] - self.centre[1];
        let bz = lift[Self::LIFT_Z as usize] - self.centre[2];

        // A force up at a point ahead of her centre lifts her bow; abeam to starboard, it
        // lifts her starboard side.
        let pitching = volume * Attitude::ahead(rotation, bx, by, bz);
        let heeling = -volume * Attitude::abeam(rotation, bx, by, bz);
        [
            volume - self.own + held[0],
            pitching + held[1],
            (rotation[0] * heeling) + (rotation[6] * pitching) + held[2],
        ]
    }

    /// How her lift's push changes as she rises, pitches and rolls, three by three, times g, negated — her hull's stiffness — under a rotation with lift (LiftUnder): from the volume she pushes aside, its centre and her waterplane's area and its first and second moments about her centre of mass. As she turns, her waterplane gains or loses a wedge and the volume under it swings about her centre.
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

    /// Her sections under the sea standing sea up her, under a rotation (Lift's places): the volume they push aside and its centre, x, y, z; how far the highest point of her outline stands over the sea — under it when negative; and her waterplane — each section's chord along the sea swept along her as a strip — its area and, about her centre of mass along the world's forward and athwartships axes, its first moments and its second. Each section's own share of the volume goes into bySection when it has a place for each (HullGirder).
    /// C# defaults: bySection = null.
    pub fn lift_under(
        &mut self,
        rotation: &[f64],
        sea: f64,
        by_section: Option<&mut [f64]>,
    ) -> Vec<f64> {
        self.lift_kept(rotation, sea, by_section)
    }

    /// LiftUnder() as its memo keeps it, not copied: read at once and never written — it is worked into again once two others have been asked (Move, HullGirder.Measure).
    /// C# defaults: bySection = null.
    ///
    /// Here the answer is handed back as a copy of the memo's: the memo itself is kept, swapped
    /// and worked into as in C#.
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
            // The one worked out before the last, asked again: the last now, the last before it.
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

        // Each section's share, kept with the answer whether asked for or not: worked into the
        // arrays of the one before the last, which is let go.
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

    /// LiftUnder() worked out, past its memo, into made, whatever it held: each section's share of the volume into bySection.
    #[allow(clippy::needless_late_init)] // `wholly` set in each branch, as the C# sets it
    fn lifted(&mut self, rotation: &[f64], sea: f64, by_section: &mut [f64], made: &mut [f64]) {
        // Her arrays read once: this runs for every state the bake keeps, over every point
        // of every section's outline.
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

            // The box about its outline stands it wholly over the sea's line, or wholly under
            // it, and no higher over the line than a section before it stood: its corners,
            // each standing between the box's to the last bit as rounding keeps order, would
            // say the same and leave the highest as it is.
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
                // Corners of it wholly over the line and corners wholly under: the line cuts
                // it, as all its corners would say.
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

            // The outline's part under the sea's line, walked round once: its area and its
            // moments, by the shoelace over the points kept and where the line cuts it.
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
                    // A stretch of the outline begins: wholly over the sea's line (1), wholly
                    // under it (-1) or across it (0), by the corners of the box about its
                    // points — each point's height over the line, worked out as below, lies
                    // between theirs to the last bit, rounding keeping their order.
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
                    // Past its first point, taken as any: wholly over the line, no edge of it
                    // crosses the line nor is kept; wholly under, every edge of it is kept
                    // whole, from the point kept before it (_edges).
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
                    // An edge wholly under the sea from the point kept last: its own terms,
                    // as the shoelace below works them out (_edges).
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

/// Whether a run of a section's corners (_cornerRuns) stands wholly over the sea's line, level up her where the section stands, and another wholly under it, the world's up's z and y uz and uy: each corner standing between its run's box's corners to the last bit, as rounding keeps order, her highest corner then stands over the line and her lowest under it — the line cuts her, as Lifted would find asking every corner. (C#'s `Across`, handed the run's arrays it reads.)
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

/// Into plane, a section's strips of waterplane under a rotation — its chords along the sea, paired off where the sea's line crosses its outline (crossings, crossed numbers of it), each swept along her by the section's length — their area, and their first and second moments along the world's forward and athwartships axes about her centre of mass. across is the world's up's square reach in the section's plane. (C#'s `Strips`, handed the section's place and length and the arrays it reads.)
#[allow(clippy::too_many_arguments)]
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

    // Along her by the section's length, staying on the sea: its world forward and
    // athwartships reach.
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

/// Sorts crossings (crossed numbers of it) along the sea's line, so that each chord pairs off in turn: an insertion sort, the crossings few.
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

/// Keeps an outline's shoelace sums in whole: twice its area, and its moments in z and y times six.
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

/// The corners of an outline's convex hull, z then y: a monotone chain, by cross products alone.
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

/// Points by z, then by y: a total order, two that compare equal being the same point, so the sort's ties cannot tell.
fn compare_points(a: Vec2, b: Vec2) -> Ordering {
    if a.x < b.x || (a.x == b.x && a.y < b.y) {
        return Ordering::Less;
    }

    if b.x < a.x || (b.x == a.x && b.y < a.y) {
        return Ordering::Greater;
    }

    Ordering::Equal
}

/// A system (three by three, row by row) solved for given: Gaussian elimination in a fixed order.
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
