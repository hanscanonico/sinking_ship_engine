//! Breaking: an overloaded weak spot hinges, then if still overloaded parts the piece in two.

use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::bake_piece::BakePiece;
use crate::sinking::flood_state::FloodState;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::hull_girder::HullGirder;
use crate::sinking::piece_structure::PieceStructure;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_power::Power;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_failures::SinkFailures;
use crate::sinking::sink_stepper::SinkStepper;
use crate::sinking::sink_timeline::{self, EventKind};
use crate::sinking::tilted_box::TiltedBox;
use crate::sinking::weak_spot::WeakSpot;
use crate::vec2::Vec2;
use indexmap::IndexMap;
use std::sync::Arc;

/// Thresholds are gaps the bake lands on, never draws.
#[derive(Clone, Debug)]
pub struct HullBreak {
    structure: Arc<ShipStructure>,
    damage: Arc<HitDamage>,
    sea: Arc<SeaPhysics>,
    spots: Vec<WeakSpot>,
    /// Metres, as is `shortest`.
    ends: Vec2,
    shortest: f64,
}

impl HullBreak {
    /// A share or second this close has reached it: the bake's millimetre (SinkBake.Reached).
    pub const REACHED: f64 = 1e-3;

    /// None with the stage off, no weak spot, or nothing measuring her bending.
    pub fn of(
        structure: &Arc<ShipStructure>,
        damage: &Arc<HitDamage>,
        sea: &Arc<SeaPhysics>,
    ) -> Option<HullBreak> {
        let measured = sea.attitude && sea.failures && sea.bending && structure.strength.is_some();
        if !sea.breaking
            || !measured
            || structure
                .strength
                .as_ref()
                .is_some_and(|strength| strength.weak.is_empty())
        {
            return None;
        }

        Some(HullBreak::new(
            Arc::clone(structure),
            Arc::clone(damage),
            Arc::clone(sea),
        ))
    }

    pub fn new(
        structure: Arc<ShipStructure>,
        damage: Arc<HitDamage>,
        sea: Arc<SeaPhysics>,
    ) -> Self {
        let spots = structure
            .strength
            .as_ref()
            .expect("her strength")
            .weak
            .clone();
        let ends = PieceStructure::span_of(&structure);
        let shortest = sea.shortest_piece * (ends.y - ends.x);
        HullBreak {
            structure,
            damage,
            sea,
            spots,
            ends,
            shortest,
        }
    }

    pub fn ends(&self) -> Vec2 {
        self.ends
    }

    pub fn at(&self, spot: i32) -> f64 {
        self.spots[spot as usize].x
    }

    /// Gaps after each piece's own (BakePiece.GapsOf): one a weak spot, the hinge's time, its hold.
    pub fn count(&self) -> i32 {
        self.spots.len() as i32 + 2
    }

    /// Per spot bending to strength, then hinge seconds left, then bending to hinge hold; ∞ for none.
    pub fn gaps(&self, piece: &BakePiece, span: Vec2, at: &FloodState, pieces: i32) -> Vec<f64> {
        let failures = piece
            .stepper
            .borrow()
            .failures()
            .expect("what gives way in her");
        // Measure writes into its state, which the bake measures again (BakePiece.Follow): a copy.
        failures.borrow_mut().measure(&mut at.clone());
        let failing = failures.borrow();
        let girder = failing.girder().expect("her hull as a girder");
        let count = self.spots.len();
        let mut found = vec![0.0; count + 2];
        for spot in 0..count {
            if piece.hinge == -1 && self.parts(span, spot as i32, pieces) {
                found[spot] =
                    1.0 - SimMath::abs(girder.share_at(self.spots[spot].x, self.spots[spot].share));
            } else {
                found[spot] = f64::INFINITY;
            }
        }

        if piece.hinge == -1 || !self.parts(span, piece.hinge, pieces) {
            found[count] = f64::INFINITY;
            found[count + 1] = f64::INFINITY;
            return found;
        }

        let left = self.sea.hinge_seconds - (at.seconds - piece.hinged_at);
        found[count] = left;
        found[count + 1] = if left > Self::REACHED {
            f64::INFINITY
        } else {
            1.0 - self.hinge_share(girder, piece.hinge)
        };
        found
    }

    /// Starts a hinge at the worst overload, or gives the spot it parts at once run; -1 while it holds.
    pub fn follow(&self, piece: &mut BakePiece, span: Vec2, pieces: i32) -> i32 {
        let seconds = piece.state.seconds;
        let failures = piece
            .stepper
            .borrow()
            .failures()
            .expect("what gives way in her");
        let failing = failures.borrow();
        let girder = failing.girder().expect("her hull as a girder");
        if piece.hinge == -1 {
            let mut worst = 0.0;
            for spot in 0..self.spots.len() {
                if !self.parts(span, spot as i32, pieces) {
                    continue;
                }

                let share = girder.share_at(self.spots[spot].x, self.spots[spot].share);
                if 1.0 - SimMath::abs(share) <= Self::REACHED
                    && SimMath::abs(share) > SimMath::abs(worst)
                {
                    worst = share;
                    piece.hinge = spot as i32;
                }
            }

            if piece.hinge != -1 {
                piece.hinged_at = seconds;
                let mut hinging = sink_timeline::Event::new(
                    seconds,
                    EventKind::Hinging,
                    &self.spots[piece.hinge as usize].name,
                    worst,
                    0.0,
                );
                hinging.lasts = self.sea.hinge_seconds;
                piece.add(&mut hinging);
            }

            return -1;
        }

        if !self.parts(span, piece.hinge, pieces) {
            return -1;
        }

        if self.sea.hinge_seconds - (seconds - piece.hinged_at) > Self::REACHED {
            return -1;
        }

        if 1.0 - self.hinge_share(girder, piece.hinge) <= Self::REACHED {
            piece.hinge
        } else {
            -1
        }
    }

    /// Aft piece then fore; PARTED to the parent, each wrecked wall's GAVE_WAY to the piece with it.
    pub fn split(&self, piece: &mut BakePiece, span: Vec2, aft_id: i32) -> Vec<BakePiece> {
        let spot = &self.spots[piece.hinge as usize];
        let share = {
            let failures = piece
                .stepper
                .borrow()
                .failures()
                .expect("what gives way in her");
            let failing = failures.borrow();
            self.hinge_share(failing.girder().expect("her hull as a girder"), piece.hinge)
        };
        let mut parted = sink_timeline::Event::new(
            piece.state.seconds,
            EventKind::Parted,
            &spot.name,
            share,
            0.0,
        );
        piece.add(&mut parted);
        let watch = piece.stepper.borrow().watch();
        let mut made = Vec::new();
        for side in 0..2 {
            let from = if side == 0 { span.x } else { spot.x };
            let to = if side == 0 { spot.x } else { span.y };
            let structure = PieceStructure::cut(&self.structure, from, to);
            let damaged = PieceStructure::damaged(&self.damage, &structure, from, to);
            let mut own = SinkStepper::new(Arc::clone(&structure), damaged, Arc::clone(&self.sea));
            if let Some(watch) = &watch {
                own.set_watch(watch.clone());
            }

            let stepper = Shared::new(own);
            let mut state = self.carried(piece, &structure, &stepper);
            let mut wrecked = Vec::new();
            for index in Self::wrecked(&structure, &stepper.borrow(), &spot.wrecks) {
                if state.opened[index as usize] < SinkFailures::GAVE_WAY {
                    state.opened[index as usize] = SinkFailures::GAVE_WAY;
                    wrecked.push(index);
                }
            }

            let more = vec![f64::INFINITY; self.count() as usize];
            let mut child = BakePiece::new(
                stepper.clone(),
                Arc::clone(&self.sea),
                &state,
                aft_id + side,
                Some(&more),
            );
            child.carry_news(piece);
            let names = stepper.borrow().opening_names().to_vec();
            for index in wrecked {
                let mut gave_way = sink_timeline::Event::new(
                    state.seconds,
                    EventKind::GaveWay,
                    &names[index as usize],
                    0.0,
                    0.0,
                );
                child.add(&mut gave_way);
            }

            made.push(child);
        }

        made
    }

    /// Under most_pieces, and only where both pieces left are at least the shortest.
    fn parts(&self, span: Vec2, spot: i32, pieces: i32) -> bool {
        let x = self.spots[spot as usize].x;
        pieces < self.sea.most_pieces && x - span.x >= self.shortest && span.y - x >= self.shortest
    }

    /// Bending there as a share of what the hinge still keeps.
    fn hinge_share(&self, girder: &HullGirder, spot: i32) -> f64 {
        let at = &self.spots[spot as usize];
        SimMath::abs(girder.share_at(at.x, at.share * self.sea.hinge_keeps))
    }

    /// Water and air shared by box under the same head; power the parent's if the generator is aboard.
    fn carried(
        &self,
        parent: &BakePiece,
        structure: &Arc<ShipStructure>,
        stepper: &Shared<SinkStepper>,
    ) -> FloodState {
        let before = &parent.state;
        let parent_stepper = parent.stepper.borrow();
        let mut state = FloodState {
            seconds: before.seconds,
            steps: before.steps,
            sea: before.sea,
            rotation: before.rotation.clone(),
            heave_rate: before.heave_rate,
            pitch_rate: before.pitch_rate,
            roll_rate: before.roll_rate,
            roll_stiffness: before.roll_stiffness,
            next_step: before.next_step,
            ..Default::default()
        };
        let mut cells: IndexMap<String, usize> = IndexMap::new();
        for cell in 0..before.water.len() {
            cells.insert(parent_stepper.cell_name(cell as i32), cell);
        }

        let up = Attitude::up(&before.rotation);
        let count = structure.cells.len();
        state.water = vec![0.0; count];
        state.heads = vec![0.0; count];
        state.air = vec![0.0; count];
        state.shorted = vec![0; count];
        state.lit = vec![0; count];
        for index in 0..count {
            let cell = &structure.cells[index];
            let from = cells[&cell.name];
            let head = before.heads[from];
            let whole = parent_stepper.volume_at(from as i32, head);
            let mut box_ = TiltedBox::of(cell, &self.sea);
            let capacity = box_.capacity();
            box_.turn(up[0], up[1], up[2]);
            let water = if whole > 0.0 {
                before.water[from] * box_.volume(head) / whole
            } else {
                0.0
            };
            state.water[index] = water;
            state.heads[index] = head;
            let room = parent_stepper.capacity_of(from as i32) - before.water[from];
            let air = before.air[from];
            state.air[index] = if air < 0.0 || room <= 0.0 {
                air
            } else {
                air * (capacity - water) / room
            };
            state.shorted[index] = before.shorted[from];
            state.lit[index] = before.lit[from];
            state.sea_given += water;
        }

        let names = parent_stepper.opening_names();
        let mut own = stepper.borrow_mut();
        let own_names = own.opening_names().to_vec();
        state.opened = vec![0.0; own_names.len()];
        for (opening, name) in own_names.iter().enumerate() {
            state.opened[opening] = match names.iter().position(|named| named == name) {
                Some(index) => before.opened[index],
                None => 0.0,
            };
        }

        state.moved = vec![0.0; state.opened.len()];
        let mut funnels = Vec::new();
        let parent_failures = parent_stepper.failures().expect("what gives way in her");
        for funnel in parent_failures.borrow().funnels().borrow().fittings() {
            funnels.push(funnel.name.clone());
        }

        let own_failures = own.failures().expect("what gives way in the piece");
        let standing: Vec<String> = own_failures
            .borrow()
            .funnels()
            .borrow()
            .fittings()
            .iter()
            .map(|fitting| fitting.name.clone())
            .collect();
        state.fallen = vec![0; standing.len()];
        for (funnel, name) in standing.iter().enumerate() {
            let at = funnels
                .iter()
                .position(|named| named == name)
                .expect("a funnel of the parent's");
            state.fallen[funnel] = before.fallen[at];
        }

        let powered = own_failures.borrow().power().borrow().generator().is_some();
        state.power = if powered {
            before.power
        } else {
            Power::Dark as i32
        };
        state.drowned = if powered { before.drowned } else { false };
        state.battery = if powered { before.battery } else { -1.0 };
        own.pressures(&state);
        for cell in 0..state.water.len() {
            state.heads[cell] = own.head(cell as i32, state.water[cell]);
        }

        state.above = own.above(&state);
        state
    }

    /// Stepper indices of openings and panels in any of the walls.
    fn wrecked(structure: &ShipStructure, stepper: &SinkStepper, walls: &[String]) -> Vec<i32> {
        let mut found = Vec::new();
        if walls.is_empty() {
            return found;
        }

        let mut openings = structure.openings.clone();
        openings.extend(SinkFailures::panels(structure));
        let mut named: IndexMap<&str, &ShipOpening> = IndexMap::new();
        for opening in &openings {
            named.insert(&opening.name, opening);
        }

        let names = stepper.opening_names();
        for (index, name) in names.iter().enumerate() {
            let Some(opening) = named.get(name.as_str()) else {
                continue;
            };

            for wall in &structure.walls {
                if walls.contains(&wall.name) && SinkFailures::in_wall(wall, opening) {
                    found.push(index as i32);
                    break;
                }
            }
        }

        found
    }
}
