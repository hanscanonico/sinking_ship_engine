//! The bonuses lying in a match: brought, knocked loose, afloat, taken by the sea (ADR 0104, 0105).

use super::MatchSim;
use crate::bonus_plan::BonusPlan;
use crate::bonus_rules::BonusRules;
use crate::bonus_state::BonusState;
use crate::faces::{Faces, Up};
use crate::rect2::Rect2;
use crate::seed_streams::SeedStreams;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_event::{EventKind, SimEvent};
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Knocked out of a seat's hands, landing as the tick ends; `way` in her space.
#[derive(Clone, Debug)]
pub(super) struct Loosened {
    pub seat: i32,
    pub by: i32,
    pub kind: i32,
    pub way: Vec2,
}

struct Fall {
    from: Vec3,
    to: Vec3,
    kind: i32,
    /// Comes aboard anew (spilled).
    came: bool,
    /// The seat knocked from, and its shover.
    knocked: Option<(i32, i32)>,
}

impl Fall {
    fn of(from: Vec3, to: Vec3, kind: i32, came: bool) -> Fall {
        Fall {
            from,
            to,
            kind,
            came,
            knocked: None,
        }
    }
}

enum Place {
    Spot(i32),
    Deck(Vec3),
}

impl MatchSim {
    /// x along her, z across: every platform and room of her layout.
    pub(super) fn footprint_of(sim: &MatchSim) -> Rect2 {
        let layout = &sim.config.ship;
        let mut areas = layout
            .platforms
            .iter()
            .map(|platform| platform.area)
            .chain(layout.rooms.iter().map(|room| room.area));
        let Some(first) = areas.next() else {
            return Rect2::from_xywh(0.0, 0.0, 0.0, 0.0);
        };
        areas.fold(first, |all, area| all.merge(area))
    }

    pub(super) fn bonuses_kept(
        &mut self,
        pose_now: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        if self.state.bonuses.is_empty() {
            return;
        }

        let rules = self.config.bonus_rules.clone();
        let mut kept = Vec::new();
        let bonuses = std::mem::take(&mut self.state.bonuses);
        for mut bonus in bonuses {
            let stays = if bonus.spot >= 0 {
                self.kept_at_spot(&mut bonus, pose_now, tick)
            } else if !bonus.afloat {
                self.kept_on_deck(&mut bonus, pose_now, tick)
            } else {
                rules
                    .as_ref()
                    .is_some_and(|rules| self.kept_afloat(&mut bonus, rules, pose_now, tick))
            };
            if stays {
                kept.push(bonus);
            } else {
                events.push(SimEvent::bonus_lost(tick, bonus.kind, bonus.spot));
            }
        }

        self.state.bonuses = kept;
    }

    fn kept_at_spot(&self, bonus: &mut BonusState, pose_now: &Arc<ShipPose>, tick: i32) -> bool {
        let at = self.config.ship.bonus_spots[bonus.spot as usize].point;
        let piece = self.spot_piece(at, pose_now, tick);
        if piece == -1 || self.surfaces.borrow().wet(at, &pose_now.of_piece(piece)) {
            return false;
        }

        bonus.piece = piece;
        bonus.pos = at;
        true
    }

    /// Afloat once the water reaches it.
    fn kept_on_deck(&self, bonus: &mut BonusState, pose_now: &Arc<ShipPose>, tick: i32) -> bool {
        let piece = self.spot_piece(bonus.pos, pose_now, tick);
        if piece == -1 {
            return false;
        }

        bonus.piece = piece;
        let pose = pose_now.of_piece(piece);
        if self.surfaces.borrow().wet(bonus.pos, &pose) {
            bonus.afloat = true;
            bonus.pos.y = SimMath::max(pose.water_height(bonus.pos), bonus.pos.y);
        }

        true
    }

    /// Set down on a floor the water leaves; lost under a ceiling or far off.
    fn kept_afloat(
        &self,
        bonus: &mut BonusState,
        rules: &BonusRules,
        pose_now: &Arc<ShipPose>,
        tick: i32,
    ) -> bool {
        let piece = self.afloat_piece(bonus, pose_now, tick);
        if piece == -1 {
            return false;
        }

        bonus.piece = piece;
        let pose = pose_now.of_piece(piece);
        let kind = &rules.kinds[bonus.kind as usize];
        let deck = self.deck_of(piece);
        let flow = if pose.cell_at(bonus.pos) != CellMap::NONE {
            match self
                .hazards_of
                .get(&piece)
                .and_then(|hazards| hazards.borrow().currents())
            {
                Some(currents) => currents.borrow_mut().at(&pose, bonus.pos),
                None => Vec2::ZERO,
            }
        } else {
            self.away_from_her(bonus.pos) * rules.sea_drift
        };
        if flow != Vec2::ZERO {
            let to = bonus.pos + (Vec3::new(flow.x, 0.0, flow.y) * Ticks::SECONDS_PER_TICK);
            let blocked = deck
                .borrow()
                .blocked(bonus.pos, to, kind.height, self.rules.step_height);
            if !blocked {
                bonus.pos = to;
            }
        }

        if !self
            .footprint
            .grow(rules.adrift_at)
            .has_point(Vec2::new(bonus.pos.x, bonus.pos.z))
        {
            return false;
        }

        let water = pose.water_height(bonus.pos);
        let surfaces = deck.borrow();
        let floor = Self::floor_under(&surfaces, bonus.pos.with_y(water + rules.aground_depth));
        if let Some(height) = floor {
            if water - height <= rules.aground_depth {
                bonus.afloat = false;
                bonus.pos.y = height;
                return true;
            }
        }

        bonus.pos.y = water;
        surfaces.ceiling(bonus.pos, 0.0) > water + kind.height
    }

    /// The one standing over its x, else its own while it stands; -1 once that is gone.
    fn afloat_piece(&self, bonus: &BonusState, pose_now: &Arc<ShipPose>, tick: i32) -> i32 {
        let standing = &pose_now.standing;
        let mut piece = self.pieces.borrow().piece_at(standing, bonus.pos.x);
        if piece == -1 && standing.contains(&bonus.piece) {
            piece = bonus.piece;
        }

        if piece == -1 {
            return -1;
        }

        let gone = self.schedule.piece_gone_tick(piece);
        if gone != -1 && tick >= gone {
            -1
        } else {
            piece
        }
    }

    /// Across her, from her middle line.
    fn away_from_her(&self, at: Vec3) -> Vec2 {
        let middle = self.footprint.get_center();
        if at.z >= middle.y {
            Vec2::new(0.0, 1.0)
        } else {
            Vec2::new(0.0, -1.0)
        }
    }

    fn deck_of(&self, piece: i32) -> Shared<Surfaces> {
        let faces = self.pieces.borrow_mut().faces(piece);
        let deck = faces.borrow_mut().surfaces(Up::Deck as i32, None);
        deck
    }

    /// No crate's lid counts.
    fn floor_under(surfaces: &Surfaces, at: Vec3) -> Option<f64> {
        let under = surfaces.highest_at_or_below(at, surfaces.count(), Surfaces::NONE);
        (under != Surfaces::NONE).then(|| surfaces.height_at(under, at))
    }

    /// -1 unless its deck is a floor and not gone.
    pub(super) fn spot_piece(&self, at: Vec3, pose_now: &Arc<ShipPose>, tick: i32) -> i32 {
        let piece = self.pieces.borrow().piece_at(&pose_now.standing, at.x);
        if piece == -1 || self.state.up[piece as usize] != Up::Deck as i32 {
            return -1;
        }

        let gone = self.schedule.piece_gone_tick(piece);
        if gone != -1 && tick >= gone {
            -1
        } else {
            piece
        }
    }

    /// Afloat alongside her from sea_from while fewer than sea_least float, or with no place open.
    pub(super) fn bonuses_come(
        &mut self,
        pose_now: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let due = self.plan.due(tick);
        if due.is_empty() {
            return;
        }

        let rules = Arc::clone(
            self.config
                .bonus_rules
                .as_ref()
                .expect("bonus rules, for a plan"),
        );
        for planned in due {
            let late = (tick as f64) >= rules.sea_from * self.schedule.end_tick() as f64;
            let to_sea = rules.sea_least > 0 && late && self.afloat_off() < rules.sea_least;
            let mut made = None;
            if !to_sea {
                let open = self.open_places(pose_now, tick, rules.deck_spots);
                if !open.is_empty() {
                    let picked = Self::picked(self.plan.picks[planned as usize], open.len());
                    made = Some(match &open[picked] {
                        Place::Spot(spot) => {
                            let at = self.config.ship.bonus_spots[*spot as usize].point;
                            let mut bonus = BonusState::new(planned, 0, *spot);
                            bonus.piece = self.spot_piece(at, pose_now, tick);
                            bonus.pos = at;
                            bonus
                        }
                        Place::Deck(at) => {
                            let piece = self.spot_piece(*at, pose_now, tick);
                            BonusState::loose(0, -1, piece, *at, false)
                        }
                    });
                }
            }

            if made.is_none() && rules.sea_least > 0 {
                made = self.alongside(&rules, self.plan.seas[planned as usize], pose_now, tick);
            }

            let Some(mut bonus) = made else {
                continue;
            };
            bonus.planned = planned;
            bonus.kind = self.plan.kinds[planned as usize];
            bonus.id = self.state.next_bonus_id();
            events.push(SimEvent::bonus_came(tick, bonus.kind, bonus.spot));
            self.state.bonuses.push(bonus);
        }
    }

    /// BonusPlan.spot_of's rule.
    fn picked(pick: f64, count: usize) -> usize {
        let count = count as i32;
        SimMath::min_i32(SimMath::floor_to_int(pick * count as f64), count - 1) as usize
    }

    fn afloat_off(&self) -> i32 {
        self.state
            .bonuses
            .iter()
            .filter(|bonus| {
                bonus.afloat
                    && !self
                        .footprint
                        .has_point(Vec2::new(bonus.pos.x, bonus.pos.z))
            })
            .count() as i32
    }

    /// sea_off off her side, along her and on the side `sea` (0…1) says.
    fn alongside(
        &self,
        rules: &BonusRules,
        sea: f64,
        pose_now: &Arc<ShipPose>,
        tick: i32,
    ) -> Option<BonusState> {
        let her = self.footprint;
        let along = SimMath::lerp(her.position.x, her.end().x, (sea * 2.0).fract());
        let across = if sea < 0.5 {
            her.position.y - rules.sea_off
        } else {
            her.end().y + rules.sea_off
        };
        let mut at = Vec3::new(along, 0.0, across);
        let floating = BonusState::loose(0, -1, -1, at, true);
        let piece = self.afloat_piece(&floating, pose_now, tick);
        if piece == -1 {
            return None;
        }

        at.y = pose_now.of_piece(piece).water_height(at);
        Some(BonusState::loose(0, -1, piece, at, true))
    }

    /// Free spots with a dry floor; then, with `decks`, her spawns, dry and clear of bonuses.
    fn open_places(&self, pose_now: &Arc<ShipPose>, tick: i32, decks: bool) -> Vec<Place> {
        let mut open = Vec::new();
        for (spot, at) in self.config.ship.bonus_spots.iter().enumerate() {
            let spot = spot as i32;
            let lies = self.state.bonuses.iter().any(|bonus| bonus.spot == spot);
            let piece = if lies {
                -1
            } else {
                self.spot_piece(at.point, pose_now, tick)
            };
            if piece == -1 {
                continue;
            }

            let room = &self.config.ship.rooms[at.room as usize];
            let floor = self.pieces.borrow().on_piece(room.area, piece);
            let wet = self.surfaces.borrow().floor_wet(
                floor,
                room.floor_height,
                &pose_now.of_piece(piece),
            );
            if !wet {
                open.push(Place::Spot(spot));
            }
        }

        if !decks {
            return open;
        }

        let clear = self
            .config
            .bonus_rules
            .as_ref()
            .map_or(0.0, |rules| rules.deck_clear);
        for &at in &self.config.ship.spawns {
            let piece = self.spot_piece(at, pose_now, tick);
            let near = self
                .state
                .bonuses
                .iter()
                .any(|bonus| bonus.point(&self.config.ship).distance_to(at) < clear);
            if piece != -1 && !near && !self.surfaces.borrow().wet(at, &pose_now.of_piece(piece)) {
                open.push(Place::Deck(at));
            }
        }

        open
    }

    /// Knocked_loose + `more` (Heavy hands), each at its loose_chance; `way` in its piece's frame.
    pub(super) fn knock_loose(
        &mut self,
        seat: i32,
        by: i32,
        more: i32,
        way: Vec2,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let Some(rules) = &self.config.bonus_rules else {
            return;
        };
        let s = seat as usize;
        let count = rules.knocked_loose + more;
        let chance = self.rules_by_seat[s].loose_chance;
        if count <= 0 || self.state.seats[s].bonuses.is_empty() {
            return;
        }

        let up = self.up_of(self.state.seats[s].piece);
        let turned = Faces::to_ship(up) * Vec3::new(way.x, 0.0, way.y);
        let way = Vec2::new(turned.x, turned.z).normalized();
        let key = format!("bonus loose {tick} {seat}");
        let mut stream = SeedStreams::derive(self.config.match_seed, &key);
        for _ in 0..count {
            let held = &mut self.state.seats[s].bonuses;
            if held.is_empty() {
                break;
            }

            // Drawn only under a whole chance, so a seat without Steady loses what it always did.
            if chance < 1.0 && stream.randf() >= chance {
                continue;
            }

            let at = stream.randi_range(0, held.len() as i32 - 1);
            let kind = held.remove(at as usize);
            events.push(SimEvent::bonus_knocked_loose(tick, seat, kind, by));
            self.loosened.push(Loosened {
                seat,
                by,
                kind,
                way,
            });
        }

        self.rerule(seat);
    }

    /// Rules without drops let them go with it.
    pub(super) fn drop_all(&mut self, seat: i32, tick: i32, events: &mut Vec<SimEvent>) {
        let drops = self
            .config
            .bonus_rules
            .as_ref()
            .is_some_and(|rules| rules.drop_on_out);
        let held = std::mem::take(&mut self.state.seats[seat as usize].bonuses);
        if !drops || held.is_empty() {
            return;
        }

        for &kind in &held {
            events.push(SimEvent::bonus_dropped(tick, seat, kind));
        }

        self.dropped.push((seat, held));
    }

    /// One with no piece of her under it is lost.
    pub(super) fn bonuses_loosed(
        &mut self,
        pose_now: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let loosened = std::mem::take(&mut self.loosened);
        let dropped = std::mem::take(&mut self.dropped);
        let Some(rules) = self.config.bonus_rules.clone() else {
            return;
        };

        let mut falls: Vec<Fall> = Vec::new();
        for loose in &loosened {
            let from = self.seat_in_her(loose.seat);
            let to = from + (Vec3::new(loose.way.x, 0.0, loose.way.y) * rules.knock_flight);
            falls.push(Fall {
                knocked: Some((loose.seat, loose.by)),
                ..Fall::of(from, to, loose.kind, false)
            });
        }

        for (seat, kinds) in &dropped {
            let from = self.seat_in_her(*seat);
            for &kind in kinds {
                falls.push(Fall::of(from, from, kind, false));
            }
        }

        for index in self.plan.spills_due(tick) {
            let spill = &self.plan.spills[index];
            falls.push(Fall::of(spill.from, spill.from, spill.kind, true));
        }

        self.cargo_spills(&rules, tick, events, &mut falls);
        for fall in falls {
            let landed = self.fall_to(&rules, fall.from, fall.to, fall.kind, pose_now, tick);
            let Some(mut bonus) = landed else {
                events.push(SimEvent::bonus_lost(tick, fall.kind, -1));
                continue;
            };
            bonus.id = self.state.next_bonus_id();
            if fall.came {
                events.push(SimEvent::bonus_came(tick, fall.kind, -1));
            }

            if let Some((loser, knocker)) = fall.knocked {
                bonus.loosed = tick;
                bonus.loser = loser;
                bonus.knocker = knocker;
            }

            self.state.bonuses.push(bonus);
        }
    }

    fn seat_in_her(&self, seat: i32) -> Vec3 {
        let player = &self.state.seats[seat as usize];
        Faces::to_ship(self.up_of(player.piece)) * player.pos
    }

    /// A deck's for none.
    fn up_of(&self, piece: i32) -> i32 {
        usize::try_from(piece)
            .ok()
            .and_then(|piece| self.state.up.get(piece))
            .copied()
            .unwrap_or(Up::Deck as i32)
    }

    /// From crates the water lifted off their floors on the tick, each by spill_cargo.
    fn cargo_spills(
        &self,
        rules: &BonusRules,
        tick: i32,
        events: &[SimEvent],
        falls: &mut Vec<Fall>,
    ) {
        if rules.spill_cargo <= 0.0 {
            return;
        }

        let mut total = 0.0;
        for odd in &rules.odds {
            total += odd;
        }

        for event in events {
            if event.kind != EventKind::PropAfloat || event.tick != tick {
                continue;
            }

            let holdable = self.kinds[event.prop as usize]
                .as_ref()
                .is_some_and(|kind| kind.holdable);
            let key = format!("bonus spill {tick} {}", event.prop);
            let mut stream = SeedStreams::derive(self.config.match_seed, &key);
            if holdable || stream.randf() >= rules.spill_cargo {
                continue;
            }

            let at = self.state.props[event.prop as usize].pos;
            for _ in 0..stream.randi_range(1, rules.spill_most) {
                let kind = BonusPlan::kind(&rules.odds, stream.randf() * total);
                let spread = Vec3::new(
                    stream.randf_range(-rules.spill_spread, rules.spill_spread),
                    0.0,
                    stream.randf_range(-rules.spill_spread, rules.spill_spread),
                );
                falls.push(Fall::of(at, at + spread, kind, true));
            }
        }
    }

    /// Short of a wall on the way; afloat on a wet floor; none off every piece standing.
    fn fall_to(
        &self,
        rules: &BonusRules,
        from: Vec3,
        to: Vec3,
        kind: i32,
        pose_now: &Arc<ShipPose>,
        tick: i32,
    ) -> Option<BonusState> {
        let mut to = to;
        let floating = BonusState::loose(kind, -1, -1, to, true);
        let piece = self.afloat_piece(&floating, pose_now, tick);
        if piece == -1 {
            return None;
        }

        let deck = self.deck_of(piece);
        let surfaces = deck.borrow();
        let tall = rules.kinds[kind as usize].height;
        if to != from && surfaces.blocked(from, to, tall, self.rules.step_height) {
            to = from;
        }

        let pose = pose_now.of_piece(piece);
        let drop = to.with_y(SimMath::max(from.y, to.y) + rules.fall_lift);
        if let Some(floor) = Self::floor_under(&surfaces, drop) {
            let at = to.with_y(floor);
            let on_deck = self.state.up[piece as usize] == Up::Deck as i32;
            if on_deck && !self.surfaces.borrow().wet(at, &pose) {
                return Some(BonusState::loose(kind, -1, piece, at, false));
            }

            let water = SimMath::max(pose.water_height(at), floor);
            return Some(BonusState::loose(kind, -1, piece, at.with_y(water), true));
        }

        let at = to.with_y(pose.water_height(drop));
        Some(BonusState::loose(kind, -1, piece, at, true))
    }
}
