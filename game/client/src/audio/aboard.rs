//! What of her sounds on and on: her engine, alarm, fires, seams, lifts, water and bonuses.

use super::arriving::Arriving;
use super::hearing::Latest;
use drawing::axes;
use drawing::plumes::{self, Plume};
use drawing::sinking_fx::whole;
use glam::Vec3;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sinking::flood_cell::CellKind;
use sim::ticks::Ticks;
use sound::acoustics::Arrival;
use sound::bonus::BonusAboard;
use sound::kept::{self, Kept, Pour};
use sound::CueKind;

/// Where she sounds from, in her space, whatever becomes of her.
pub(super) struct Sources {
    engines: Vec<Engine>,
    /// Where her alarm bell hangs.
    bell: Vec3,
    funnels: Vec<Plume>,
}

impl Sources {
    pub fn of(ship: &ShipLayout) -> Sources {
        Sources {
            engines: engines_of(ship),
            bell: bell_of(ship),
            funnels: plumes::plumes(ship),
        }
    }

    /// All but the listener's own body and the pours.
    pub fn kept(&self, latest: &Latest, arriving: &Arriving) -> Kept<'static> {
        let fires = latest.fires.iter().map(|(at, piece, burns)| {
            let heard = arriving.hear(CueKind::Quench, axes::point(*at), *piece);
            (heard, *burns)
        });
        let seams = latest.straining.iter().map(|(at, piece, near)| {
            let heard = arriving.hear(CueKind::Strain, axes::point(*at), *piece);
            (heard, *near)
        });
        let lifts = latest.winding.iter().map(|lift| {
            let heard = arriving.hear(CueKind::Gate, axes::point(lift.at), lift.piece);
            (heard, lift.pace as f32)
        });
        Kept {
            engine: self.engine(&latest.pose, arriving),
            alarm: latest.struck.map(|struck| {
                let since = (latest.tick - struck) as f32 / Ticks::RATE as f32;
                (arriving.hear(CueKind::Horn, self.bell, arriving.on), since)
            }),
            fire: arriving.loudest(fires),
            funnel: self.funnel(&latest.pose, arriving),
            seams: arriving.loudest(seams),
            lift: arriving.loudest(lifts),
            ..Kept::default()
        }
    }

    /// The engine heard loudest, and whether it still turns; none once she has parted.
    fn engine(&self, pose: &ShipPose, arriving: &Arriving) -> Option<(Arrival, bool)> {
        if !whole(pose) {
            return None;
        }
        arriving.loudest(self.engines.iter().map(|engine| {
            let level = pose.levels.get(engine.cell).copied();
            let dry = level.is_none_or(|level| level - pose.world_height(engine.floor) < DROWNS);
            let lit = pose
                .lit
                .get(engine.cell)
                .is_none_or(|&power| power == MAINS);
            let heard = arriving.hear(CueKind::Creak, engine.at, 0);
            (heard, dry && lit)
        }))
    }

    /// Of those that stand; none once she has parted.
    fn funnel(&self, pose: &ShipPose, arriving: &Arriving) -> Option<Arrival> {
        if !whole(pose) {
            return None;
        }
        let stands = |plume: &&Plume| {
            let mut fallen = pose.falls.iter().chain(&pose.felled);
            let name = plume.funnel.as_ref();
            !name.is_some_and(|name| fallen.any(|fall| fall.fitting.name == *name))
        };
        let standing = self.funnels.iter().filter(stands);
        let heard = standing.map(|plume| (arriving.hear(CueKind::Horn, plume.mouth, 0), ()));
        arriving.loudest(heard).map(|(heard, ())| heard)
    }
}

pub(super) fn bonuses(latest: &Latest, arriving: &Arriving) -> Vec<BonusAboard> {
    let hums = latest.hums.iter().map(|(bonus, on)| {
        let heard = arriving.hear(CueKind::Hum, axes::point(bonus.at), *on);
        BonusAboard {
            spot: bonus.spot,
            heard,
            away: arriving.eye.distance(heard.at),
        }
    });
    hums.collect()
}

/// Loudest first.
pub(super) fn pours(latest: &Latest, arriving: &Arriving) -> Vec<Pour> {
    let pours = latest.running.iter().map(|water| Pour {
        opening: water.opening,
        heard: arriving.hear(CueKind::Pour, axes::point(water.at), water.piece),
        flow: water.flow as f32,
    });
    let mut pours: Vec<Pour> = pours.collect();
    kept::loudest_first(&mut pours, arriving.eye);
    pours
}

/// `ShipPose::lit`: driven by her generators.
const MAINS: u8 = 2;

struct Engine {
    cell: usize,
    /// Her space.
    at: Vec3,
    floor: sim::Vec3,
}

/// Metres of water over its floor that drown an engine.
const DROWNS: f64 = 1.0;

/// Her engine rooms, or where none is named one, her largest machinery space.
fn engines_of(ship: &ShipLayout) -> Vec<Engine> {
    let Some(structure) = &ship.structure else {
        return Vec::new();
    };
    let machinery = |named: bool| {
        structure
            .cells
            .iter()
            .enumerate()
            .filter(move |(_, cell)| {
                cell.kind == CellKind::Machinery && (!named || cell.name.contains("engine"))
            })
            .map(|(at, cell)| {
                let size = cell.high - cell.low;
                (size.x * size.y * size.z, at, cell)
            })
    };
    let mut found: Vec<_> = machinery(true).collect();
    if found.is_empty() {
        found.extend(machinery(false).max_by(|a, b| a.0.total_cmp(&b.0)));
    }
    found
        .into_iter()
        .map(|(_, cell, of)| {
            let middle = (of.low + of.high) * 0.5;
            let floor = sim::Vec3::new(middle.x, of.low.y, middle.z);
            Engine {
                cell,
                at: axes::point(floor) + Vec3::Y * 1.5,
                floor,
            }
        })
        .collect()
}

/// Her wheelhouse, or over the middle of her highest deck.
fn bell_of(ship: &ShipLayout) -> Vec3 {
    let over = |area: sim::rect2::Rect2, floor: f64| {
        let middle = area.get_center();
        Vec3::new(middle.x as f32, floor as f32 + 2.0, middle.y as f32)
    };
    let wheelhouse = ship.rooms.iter().find(|room| room.name == "wheelhouse");
    if let Some(room) = wheelhouse {
        return over(room.area, room.floor_height);
    }
    ship.platforms
        .iter()
        .max_by(|a, b| a.height.total_cmp(&b.height))
        .map_or(Vec3::ZERO, |deck| over(deck.area, deck.height))
}
