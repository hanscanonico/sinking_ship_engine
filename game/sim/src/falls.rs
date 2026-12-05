//! Water falling and air going free hit the bodies under and beside them (#631, D12): one per
//! piece of her, beside its currents (Currents), read under that piece's pose, its points that
//! piece's ship space. Movement asks it of every body. A pour: water through a hole in a floor
//! (Currents.Pours) lands on the deck below under the hole — its footprint carried along the
//! world's down to the body's height. It lands at v = √(u0² + 2 g drop), the drop from the hole
//! to the body's surface or the water over it, and pushes a body under it with F = ρ Q v ×
//! share, the share of the footprint the body's circle covers (taken as the square of its
//! area). A grounded body pushed pour_topple or harder is knocked down; a swimmer under it is
//! dunked as if it had dived from the hole and thrown outward from the footprint's middle
//! (Movement). A blast: as a pocket's air goes free (SinkTimeline.EventKind.Vented) it bursts
//! out of the opening it leaves by (AirVents, InnerWater's burst's too). For blast_time from
//! then a swimmer within blast_reach of that opening, on its outer side, is pushed away from it
//! and up at blast_speed × (1 − r / blast_reach), scaled by the pocket's air at its last state
//! as a share of blast_full_air, at most 1. All of it is the timeline's and the point's:
//! nothing here is match state, so a snapshot and the digest hold none of it (D5), and it
//! replays and runs online alike (D4, D11).
//!
//! Ported from the C# `Falls.cs`.

use crate::air_vents::AirVents;
use crate::brawl_rules::BrawlRules;
use crate::currents::Currents;
use crate::match_config::MatchConfig;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_timeline::EventKind;
use crate::sinking::tilted_box::TiltedBox;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec3::Vec3;
use std::sync::Arc;

/// What a pour does to a body under it (PourOn).
#[derive(Clone, Debug)]
pub struct Hit {
    /// The push, in newtons; how fast its water lands, in m/s; the height it fell, in metres; and the way out of its footprint's middle the body stands, x/z, a unit long (none at the middle).
    pub force: f64,
    pub speed: f64,
    pub drop: f64,
    pub out: Vec2,
}

/// Water falling and air going free hit the bodies under and beside them (#631, D12): one per piece of her, beside its currents (Currents), read under that piece's pose, its points that piece's ship space. Movement asks it of every body. A pour: water through a hole in a floor (Currents.Pours) lands on the deck below under the hole — its footprint carried along the world's down to the body's height. It lands at v = √(u0² + 2 g drop), the drop from the hole to the body's surface or the water over it, and pushes a body under it with F = ρ Q v × share, the share of the footprint the body's circle covers (taken as the square of its area). A grounded body pushed pour_topple or harder is knocked down; a swimmer under it is dunked as if it had dived from the hole and thrown outward from the footprint's middle (Movement). A blast: as a pocket's air goes free (SinkTimeline.EventKind.Vented) it bursts out of the opening it leaves by (AirVents, InnerWater's burst's too). For blast_time from then a swimmer within blast_reach of that opening, on its outer side, is pushed away from it and up at blast_speed × (1 − r / blast_reach), scaled by the pocket's air at its last state as a share of blast_full_air, at most 1. All of it is the timeline's and the point's: nothing here is match state, so a snapshot and the digest hold none of it (D5), and it replays and runs online alike (D4, D11).
pub struct Falls {
    rules: Arc<BrawlRules>,
    currents: Shared<Currents>,
    sea: Arc<SeaPhysics>,
    schedule: Arc<SinkSchedule>,
    structure: Arc<ShipStructure>,
    piece: i32,
    vents: Option<AirVents>,
    /// The pockets of this piece that go free, each once: the tick, the cell, and — found the first time a tick of its blast asks — the opening it goes out by (-1 for none) and how hard it blows, 0…1.
    blast_ticks: Vec<i32>,
    blast_cells: Vec<i32>,
    blast_ways: Vec<i32>,
    blast_scales: Vec<f64>,
    blast_found: Vec<u8>,
    blast_lasts: i32,
    /// The pose the world's down was last found under, and that down in its ship space.
    downed: Option<Arc<ShipPose>>,
    down: Vec3,
}

impl Falls {
    /// How near flat a hole's water must fall for a footprint to be carried: past this the world's down runs too far along her decks for a hole to be over anything.
    pub const STEEPEST: f64 = 0.2;

    /// How far over a point its cell is looked for (Currents.Lift).
    pub const LIFT: f64 = 0.05;

    /// The falls of the piece whose structure is given, its holes' water as the currents find it, its pockets' air as the schedule's timeline has it go free — that piece's events — out by the schedule's passages and failing walls, under the rules and a sea.
    pub fn new(
        rules: Arc<BrawlRules>,
        currents: Shared<Currents>,
        structure: Arc<ShipStructure>,
        schedule: Arc<SinkSchedule>,
        piece: i32,
        sea: Arc<SeaPhysics>,
    ) -> Self {
        let blast_lasts = SimMath::max_i32(Ticks::from_seconds(rules.blast_time), 1);
        let mut falls = Falls {
            rules,
            currents,
            sea,
            schedule: schedule.clone(),
            structure: structure.clone(),
            piece,
            vents: None,
            blast_ticks: Vec::new(),
            blast_cells: Vec::new(),
            blast_ways: Vec::new(),
            blast_scales: Vec::new(),
            blast_found: Vec::new(),
            blast_lasts,
            downed: None,
            down: Vec3::DOWN,
        };
        let Some(timeline) = schedule.timeline() else {
            return falls;
        };

        // Its ways out as InnerWater's draw them: the whole ship's, or once she breaks, the
        // piece's own (ShipPieces).
        let mut passages = schedule.passages();
        let mut failing = schedule.failing().to_vec();
        if piece != 0 {
            passages = AirVents::kept(&passages, &structure, schedule.span_of(piece));
            failing = AirVents::kept(&failing, &structure, schedule.span_of(piece));
        }

        falls.vents = Some(AirVents::new(structure.clone(), passages, failing));
        for timeline_event in &timeline.events {
            if timeline_event.kind != EventKind::Vented || timeline_event.piece != piece {
                continue;
            }

            let cell = structure.cell_named(&timeline_event.name);
            if cell == -1 {
                continue;
            }

            falls
                .blast_ticks
                .push(schedule.physics_tick(timeline_event.seconds));
            falls.blast_cells.push(cell);
            falls.blast_ways.push(-1);
            falls.blast_scales.push(0.0);
            falls.blast_found.push(0);
        }

        falls
    }

    /// The falls of a piece of a config's match, under a schedule, its holes' water as the currents find it: null without currents.
    pub fn of_piece(
        config: &Arc<MatchConfig>,
        schedule: &Arc<SinkSchedule>,
        piece: i32,
        currents: Option<&Shared<Currents>>,
    ) -> Option<Falls> {
        let currents = currents?;
        let structure = if piece == 0 {
            config
                .ship
                .structure
                .clone()
                .expect("a ship with currents has a structure")
        } else {
            schedule.structure_of(piece)
        };
        Some(Falls::new(
            config.rules.clone(),
            currents.clone(),
            structure,
            schedule.clone(),
            piece,
            config.sea(),
        ))
    }

    /// What the water pouring through the holes over it does to a body with its feet at a point, in a circle body_radius round, under a pose: the hardest-hitting pour whose footprint it stands under, or null for none.
    pub fn pour_on(&mut self, pose: &Arc<ShipPose>, feet: Vec3) -> Option<Hit> {
        let pours = self.currents.borrow_mut().pours(pose);
        if pours.is_empty() {
            return None;
        }

        let down = self.down_of(pose);
        if -down.y < Self::STEEPEST {
            return None;
        }

        let cell = pose.cell_at(feet + (Vec3::UP * Self::LIFT));
        let mut surface = pose.world_height(feet);
        let water = pose.water_height(feet);
        if water > feet.y {
            surface = pose.world_height(Vec3::new(feet.x, water, feet.z));
        }

        let side = self.rules.body_radius * SimMath::sqrt(SimMath::PI) * 0.5;
        let mut found: Option<Hit> = None;
        for pour in &pours {
            let opening = &pour.opening;
            if pour.lower == -1 || cell != pour.lower || opening.centre.y <= feet.y {
                continue;
            }

            let middle = opening.centre + (down * ((opening.centre.y - feet.y) / -down.y));
            let half = Vec2::new(opening.size.x, opening.size.z) * 0.5;
            let across = SimMath::max(
                SimMath::min(middle.x + half.x, feet.x + side)
                    - SimMath::max(middle.x - half.x, feet.x - side),
                0.0,
            );
            let along = SimMath::max(
                SimMath::min(middle.z + half.y, feet.z + side)
                    - SimMath::max(middle.z - half.y, feet.z - side),
                0.0,
            );
            let share = across * along / (4.0 * half.x * half.y);
            let drop = pose.world_height(opening.centre) - surface;
            if share <= 0.0 || drop <= 0.0 {
                continue;
            }

            let speed = SimMath::sqrt((pour.speed * pour.speed) + (2.0 * self.sea.gravity * drop));
            let force = self.sea.sea_density * pour.flow * speed * share;
            if let Some(best) = &found {
                if force <= best.force {
                    continue;
                }
            }

            found = Some(Hit {
                force,
                speed,
                drop,
                out: Vec2::new(feet.x - middle.x, feet.z - middle.z).normalized(),
            });
        }

        found
    }

    /// The push, in m/s, the air going free blows a swimmer at a point with at a tick under a pose: away from the opening it goes out by and up, the sum of every blast under way; none outside them.
    pub fn blast_on(&mut self, pose: &Arc<ShipPose>, tick: i32, point: Vec3) -> Vec3 {
        let mut push = Vec3::ZERO;
        for blast in 0..self.blast_ticks.len() {
            let since = tick - self.blast_ticks[blast];
            if since < 0 || since >= self.blast_lasts {
                continue;
            }

            if self.blast_found[blast] == 0 {
                self.find(blast);
            }

            let way = self.blast_ways[blast];
            if way == -1 || self.blast_scales[blast] <= 0.0 {
                continue;
            }

            let cell = self.blast_cells[blast];
            if pose.cell_at(point + (Vec3::UP * Self::LIFT)) == cell {
                continue;
            }

            let vents = self.vents.as_ref().expect("a blast has its vents");
            let opening = &vents.openings()[way as usize];
            let half = opening.size * 0.5;
            let near = opening.centre + (point - opening.centre).clamp(-half, half);
            let r = point.distance_to(near);
            if r >= self.rules.blast_reach || !self.outside(opening, cell, point) {
                continue;
            }

            let speed = self.rules.blast_speed
                * (1.0 - (r / self.rules.blast_reach))
                * self.blast_scales[blast];
            let away = point - near;
            let up = -self.down_of(pose);
            let flat = away - (up * away.dot(up));
            let heading = if flat.length() <= Currents::AT_IT {
                up
            } else {
                (flat.normalized() + up).normalized()
            };
            push = push + (heading * speed);
        }

        push
    }

    /// How many times a pocket of the piece goes free, each a blast (BlastAt, WayOutOf).
    pub fn blasts(&self) -> i32 {
        self.blast_ticks.len() as i32
    }

    /// The tick a blast's pocket goes free at, and its cell.
    pub fn blast_at(&self, blast: i32) -> Vec2i {
        Vec2i::new(
            self.blast_ticks[blast as usize],
            self.blast_cells[blast as usize],
        )
    }

    /// The opening a blast's air goes out by (AirVents.WayOut), or null for none.
    pub fn way_out_of(&mut self, blast: i32) -> Option<ShipOpening> {
        if self.blast_found[blast as usize] == 0 {
            self.find(blast as usize);
        }

        let way = self.blast_ways[blast as usize];
        if way == -1 {
            None
        } else {
            Some(
                self.vents
                    .as_ref()
                    .expect("a blast has its vents")
                    .openings()[way as usize]
                    .clone(),
            )
        }
    }

    /// Whether a point lies on the side of an opening away from a cell.
    fn outside(&self, opening: &ShipOpening, cell: i32, point: Vec3) -> bool {
        let axis = opening.facing();
        if axis == -1 {
            return true;
        }

        let axis = axis as usize;
        let cell_box = &self.structure.cells[cell as usize];
        let inward = SimMath::sign(
            ((cell_box.low[axis] + cell_box.high[axis]) * 0.5) - opening.centre[axis],
        );
        (point[axis] - opening.centre[axis]) * inward < 0.0
    }

    /// Finds the way a blast's air goes out (AirVents.WayOut) as its pocket goes free, and how hard it blows: the pocket's air the tick before, as the m³ it would fill at the atmosphere's pressure, over blast_full_air.
    fn find(&mut self, blast: usize) {
        self.blast_found[blast] = 1;
        let tick = self.blast_ticks[blast];
        let cell = self.blast_cells[blast];
        let at = self.schedule.pose_at(tick).of_piece(self.piece);
        self.blast_ways[blast] = self
            .vents
            .as_ref()
            .expect("a blast has its vents")
            .way_out(cell, &at);
        let before = self
            .schedule
            .pose_at(SimMath::max_i32(tick - 1, 0))
            .of_piece(self.piece);
        if before.levels.len() as i32 <= cell {
            return;
        }

        let mut cell_box = TiltedBox::of(&self.structure.cells[cell as usize], &self.sea);
        let basis = before.transform.basis;
        cell_box.turn(basis.x().y, basis.y().y, basis.z().y);
        let room = cell_box.capacity()
            - cell_box.volume(before.levels[cell as usize] - before.transform.origin.y);
        let atmosphere = self.sea.air_pressure / (self.sea.sea_density * self.sea.gravity);
        let pressure = if before.pockets.len() as i32 > cell {
            before.pockets[cell as usize]
        } else {
            0.0
        };
        let air = SimMath::max(room, 0.0) * SimMath::max(pressure, atmosphere) / atmosphere;
        self.blast_scales[blast] = SimMath::min(air / self.rules.blast_full_air, 1.0);
    }

    /// The world's down in a pose's ship space.
    fn down_of(&mut self, pose: &Arc<ShipPose>) -> Vec3 {
        let same = match &self.downed {
            Some(downed) => Arc::ptr_eq(downed, pose),
            None => false,
        };
        if !same {
            self.downed = Some(pose.clone());
            let basis = pose.transform.basis;
            self.down = -Vec3::new(basis.x().y, basis.y().y, basis.z().y).normalized();
        }

        self.down
    }
}
