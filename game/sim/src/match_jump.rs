//! A match begun at a moment of its sinking rather than at its first tick — a tool's, never a
//! rule (§5b.4), and valid because the sinking never depends on play (D7, Q19). It is the match
//! MatchSim.Create starts, moved on to that tick and live, standing on whichever of her faces
//! are floors then (Faces, from her decks), every seat stood on dry footing: on its own spawn
//! where that is dry, else on the dry floors, highest in the world first, each taking its turn,
//! a body's width apart along it. Nothing else of the time before is made up: railings whole,
//! crates as loaded. A snapshot (D5), which a host and its client start from as from any other.
//!
//! Ported from the C# `MatchJump.cs`.

use crate::faces::{Faces, Up};
use crate::input_frame::InputFrame;
use crate::match_config::MatchConfig;
use crate::match_sim::MatchSim;
use crate::match_state::MatchPhase;
use crate::ship_platform::ShipPlatform;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sink_schedule::SinkSchedule;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

/// A match begun at a moment of its sinking rather than at its first tick — a tool's, never a rule (§5b.4), and valid because the sinking never depends on play (D7, Q19). It is the match MatchSim.Create starts, moved on to that tick and live, standing on whichever of her faces are floors then (Faces, from her decks), every seat stood on dry footing: on its own spawn where that is dry, else on the dry floors, highest in the world first, each taking its turn, a body's width apart along it. Nothing else of the time before is made up: railings whole, crates as loaded. A snapshot (D5), which a host and its client start from as from any other.
pub struct MatchJump;

impl MatchJump {
    /// Seats sharing one floor stand this far apart along her, in metres.
    pub const APART: f64 = 0.9;

    /// The snapshot of a config's match jumped to a tick: once she has broken (SH33), each seat on the piece of her its spawn stands over — the aft one, where it stands in a gap between two — on that piece's own floors.
    pub fn snapshot(config: &Arc<MatchConfig>, tick: i32) -> Arc<Snapshot> {
        let mut sim = MatchSim::create(config);
        sim.state.tick = tick;
        if tick >= config.countdown_ticks {
            sim.state.phase = MatchPhase::Live;
        }

        let pose = sim.schedule.pose_at(tick);
        let step = config.rules.step_height;
        let mut placed: IndexMap<i32, i32> = IndexMap::new();
        let mut dry_of: IndexMap<i32, Vec<i32>> = IndexMap::new();
        for seat in 0..sim.state.seats.len() {
            let pos = sim.state.seats[seat].pos;
            let mut piece = sim.pieces.borrow().piece_at(&pose.standing, pos.x);
            if piece == -1 {
                piece = Self::aft_of(&sim.schedule, &pose.standing, pos.x);
            }

            sim.state.seats[seat].piece = piece;
            let faces = sim.pieces.borrow_mut().faces(piece);
            let own = pose.of_piece(piece);
            let up = faces.borrow().up_at(&own, Up::Deck as i32);
            let framed = faces.borrow_mut().framed(&own, up);
            let surfaces = faces.borrow_mut().surfaces(up, Some(&framed));
            if !dry_of.contains_key(&piece) {
                sim.state.up[piece as usize] = up;
                if up == Up::Deck as i32 {
                    let broken = sim.state.broken_railings();
                    sim.pieces
                        .borrow_mut()
                        .honour(piece, &pose, &broken, &sim.state.props, false);
                } else {
                    surfaces.borrow_mut().honour(&framed, None, None, false);
                }

                let layout = faces.borrow_mut().layout(up);
                let dry = Self::dry_platforms(&layout.platforms, &surfaces.borrow(), &framed, step);
                dry_of.insert(piece, dry);
                placed.insert(piece, 0);
            }

            let floors = faces.borrow_mut().layout(up);
            let dry = &dry_of[&piece];
            let into = Faces::to_frame(up);
            let mut feet = into * pos;
            let surfaces = surfaces.borrow();
            if !(Self::dry(&surfaces, &framed, feet, step) || dry.is_empty()) {
                let at = placed[&piece];
                let count = dry.len() as i32;
                let platform = &floors.platforms[dry[(at % count) as usize] as usize];
                let centre = platform.area.get_center();
                let along = ((at / count) as f64) * Self::APART;
                let x = SimMath::clamp(
                    centre.x + along,
                    platform.area.position.x,
                    platform.area.end().x,
                );
                feet = Vec3::new(x, platform.height, centre.y);
                let player = &mut sim.state.seats[seat];
                player.last_look = InputFrame::quantize_yaw(Vec2::new(-feet.x, -feet.z).angle());
                player.facing = InputFrame::yaw_angle(player.last_look);
                placed.insert(piece, at + 1);
            }

            let player = &mut sim.state.seats[seat];
            player.surface = surfaces.under(feet, step, Surfaces::NONE);
            player.pos = Faces::to_ship(up) * feet;
        }

        sim.snapshot()
    }

    /// The piece standing aft of a point along her, of those standing: the first whose span reaches it, else the last.
    fn aft_of(schedule: &SinkSchedule, standing: &[i32], x: f64) -> i32 {
        for &piece in standing {
            if x <= schedule.span_of(piece).y {
                return piece;
            }
        }

        standing[standing.len() - 1]
    }

    /// Whether feet stand on a surface out of the water.
    fn dry(surfaces: &Surfaces, pose: &ShipPose, feet: Vec3, step: f64) -> bool {
        let under = surfaces.under(feet, step, Surfaces::NONE);
        under != Surfaces::NONE && !surfaces.wet(feet, pose)
    }

    /// The floors whose middle is dry footing on itself, highest in the world first, by index on a tie.
    fn dry_platforms(
        floors: &[ShipPlatform],
        surfaces: &Surfaces,
        pose: &ShipPose,
        step: f64,
    ) -> Vec<i32> {
        let mut found: Vec<(f64, i32)> = Vec::new();
        for (index, platform) in floors.iter().enumerate() {
            let centre = platform.area.get_center();
            let feet = Vec3::new(centre.x, platform.height, centre.y);
            if Self::dry(surfaces, pose, feet, step)
                && surfaces.under(feet, step, Surfaces::NONE) == index as i32
            {
                found.push((pose.world_height(feet), index as i32));
            }
        }

        // C#'s comparison, a total order but for NaN heights, which it ranks by index as here.
        found.sort_by(|a, b| {
            if a.0 > b.0 {
                std::cmp::Ordering::Less
            } else if a.0 < b.0 {
                std::cmp::Ordering::Greater
            } else {
                a.1.cmp(&b.1)
            }
        });
        found.into_iter().map(|(_, index)| index).collect()
    }
}
