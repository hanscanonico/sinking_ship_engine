//! Whether anything but a seat's own frames can have moved it over a span (R7; the Unity port's
//! `ContactWatch`): nothing else comes within a shove's reach of its predicted path, at the
//! rules' fastest plus the deck's pull downhill and her water's carry, across the ship plane.

use indexmap::IndexMap;
use sim::brawl_rules::BrawlRules;
use sim::currents::Currents;
use sim::falls::Falls;
use sim::match_config::MatchConfig;
use sim::pieces::Pieces;
use sim::prop_state::PropBody;
use sim::rect2::Rect2;
use sim::shared::Shared;
use sim::ship_pose::ShipPose;
use sim::sim_math::SimMath;
use sim::sink_schedule::SinkSchedule;
use sim::snapshot_field::{field, Snapshot};
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

pub struct ContactWatch {
    config: Arc<MatchConfig>,
    rules: Arc<BrawlRules>,
    schedule: Arc<SinkSchedule>,
    crate_radii: Vec<f64>,
    fastest: f64,
    /// The deck's pull downhill by tick, for the ticks asked about in the last second.
    pulls: IndexMap<i32, f64>,
    /// Per piece of her, made the first time asked: its currents and its falls, `None` for none.
    currents: Vec<Option<Shared<Currents>>>,
    falls: Vec<Option<Falls>>,
}

impl ContactWatch {
    /// A watch over a config's match, tilted as a schedule says.
    pub fn new(config: &Arc<MatchConfig>, schedule: &Arc<SinkSchedule>) -> ContactWatch {
        let rules = Arc::clone(&config.rules);
        let fastest = rules.fastest_speed();
        ContactWatch {
            config: Arc::clone(config),
            crate_radii: config.ship.props.iter().map(|prop| prop.radius).collect(),
            rules,
            schedule: Arc::clone(schedule),
            fastest,
            pulls: IndexMap::new(),
            currents: Vec::new(),
            falls: Vec::new(),
        }
    }

    /// Whether, from a snapshot's tick on, nothing in it but the seat can come within touching
    /// distance of the path — where the seat is, one point a tick from that tick — nor, for
    /// lookahead ticks more, of the path's end.
    pub fn clear(
        &mut self,
        snapshot: &Arc<Snapshot>,
        seat: i32,
        path: &[Vec3],
        lookahead: i32,
    ) -> bool {
        let tick = field(snapshot, "tick").as_i32();
        let ticks = path.len() as i32 - 1 + lookahead;
        let mut gained = self.pull(tick, ticks) * f64::from(ticks) * Ticks::SECONDS_PER_TICK;
        let body = self.rules.body_radius + self.rules.shove_reach;
        let seats = field(snapshot, "seats").as_records();
        let piece = field(&seats[seat as usize], "piece").as_i32();
        let mut widest = self.rules.body_radius;
        for radius in &self.crate_radii {
            widest = SimMath::max(widest, *radius);
        }

        let within =
            body + widest + ((self.fastest + gained) * f64::from(ticks) * Ticks::SECONDS_PER_TICK);
        gained += self.carried(tick, ticks, piece, path, within);
        let pose = self.schedule.pose_at(tick);
        let seen = Pieces::seen_from(snapshot, piece, &pose);
        for entry in field(&seen, "seats").as_records().iter() {
            if field(entry, "seat").as_i32() != seat
                && !field(entry, "out").as_bool()
                && !self.apart(
                    entry,
                    body + self.rules.body_radius,
                    path,
                    lookahead,
                    gained,
                )
            {
                return false;
            }
        }

        for entry in field(snapshot, "props").as_records().iter() {
            if field(entry, "state").as_i32() != PropBody::Lost as i32 {
                let prop = field(entry, "prop").as_i32();
                let radius = if prop >= 0 && (prop as usize) < self.crate_radii.len() {
                    self.crate_radii[prop as usize]
                } else {
                    widest
                };
                if !self.apart(entry, body + radius, path, lookahead, gained) {
                    return false;
                }
            }
        }

        true
    }

    /// The most the deck of any piece of her pulls anything downhill, across its ship plane,
    /// over the ticks from the first on.
    fn pull(&mut self, first: i32, ticks: i32) -> f64 {
        self.pulls.retain(|tick, _| *tick >= first - Ticks::RATE);
        let mut most: f64 = 0.0;
        for tick in first..first + ticks + 1 {
            let pull = match self.pulls.get(&tick) {
                Some(pull) => *pull,
                None => {
                    let pose = self.schedule.pose_at(tick);
                    let mut pull = 0.0;
                    for piece in 0..self.schedule.piece_count() {
                        let down = pose.of_piece(piece).ship_gravity(self.rules.gravity);
                        pull = SimMath::max(pull, Vec2::new(down.x, down.z).length());
                    }

                    self.pulls.insert(tick, pull);
                    pull
                }
            };
            most = SimMath::max(most, pull);
        }

        most
    }

    /// The fastest her water can carry a body that may touch the path from the first tick on:
    /// per tick and piece its fastest current near, a pour's throw and every blast under way,
    /// added; the area grows by what it carries until that finds no faster water.
    fn carried(&mut self, first: i32, ticks: i32, piece: i32, path: &[Vec3], within: f64) -> f64 {
        let span = f64::from(ticks) * Ticks::SECONDS_PER_TICK;
        let lasts = SimMath::max_i32(Ticks::from_seconds(self.rules.blast_time), 1);
        let mut poses: Vec<Arc<ShipPose>> = Vec::new();
        let mut areas: Vec<Rect2> = Vec::new();
        let mut on: Vec<usize> = Vec::new();
        let mut ticked: Vec<i32> = Vec::new();
        for tick in first..first + ticks + 1 {
            let pose = self.schedule.pose_at(tick);
            let seat_to = pose.of_piece(piece).transform;
            let pieces = if pose.pieces.is_empty() {
                1
            } else {
                self.schedule.piece_count()
            };
            for other in 0..pieces {
                if self.currents.len() as i32 <= other {
                    self.make(other);
                }

                if self.currents[other as usize].is_none() {
                    continue;
                }

                let mine = pose.of_piece(other);
                let into = mine.transform.affine_inverse() * seat_to;
                let mut area = Rect2::default();
                for (index, at) in path.iter().enumerate() {
                    let point = into * *at;
                    let here = Rect2::from_xywh(point.x, point.z, 0.0, 0.0);
                    area = if index == 0 { here } else { area.merge(here) };
                }

                poses.push(mine);
                areas.push(area);
                on.push(other as usize);
                ticked.push(tick);
            }
        }

        let mut carried: f64 = 0.0;
        let mut grew = true;
        while grew {
            let mut most: f64 = 0.0;
            for index in 0..poses.len() {
                let area = areas[index].grow(within + (carried * span));
                let other = on[index];
                let water = self.currents[other]
                    .as_ref()
                    .expect("a piece with currents")
                    .borrow_mut()
                    .fastest_in(&poses[index], area);
                let mut speed = water.x + (water.y * self.rules.current_wade_share);
                if let Some(falls) = self.falls[other].as_mut() {
                    for blast in 0..falls.blasts() {
                        let since = ticked[index] - falls.blast_at(blast).x;
                        if since < 0 || since >= lasts {
                            continue;
                        }

                        let Some(way) = falls.way_out_of(blast) else {
                            continue;
                        };
                        let low = way.centre - (way.size * 0.5);
                        let mouth = Rect2::from_xywh(low.x, low.z, way.size.x, way.size.z)
                            .grow(self.rules.blast_reach);
                        if mouth.intersects(area, true) {
                            speed += self.rules.blast_speed;
                        }
                    }
                }

                most = SimMath::max(most, speed);
            }

            grew = most > carried;
            carried = SimMath::max(carried, most);
        }

        carried
    }

    /// Makes a piece's currents and falls, and those of every piece before it.
    fn make(&mut self, piece: i32) {
        for other in self.currents.len() as i32..piece + 1 {
            let currents = Currents::of_piece(&self.config, &self.schedule, other).map(Shared::new);
            let falls = Falls::of_piece(&self.config, &self.schedule, other, currents.as_ref());
            self.currents.push(currents);
            self.falls.push(falls);
        }
    }

    /// Whether an entry — a seat's or a crate's — stays more than touch from every point of the
    /// path, however fast it may go, with gained more speed downhill at most.
    fn apart(
        &self,
        entry: &Snapshot,
        touch: f64,
        path: &[Vec3],
        lookahead: i32,
        gained: f64,
    ) -> bool {
        let pos = field(entry, "pos").as_vec3();
        let vel = field(entry, "vel").as_vec3();
        let speed = SimMath::max(self.fastest, Vec2::new(vel.x, vel.z).length()) + gained;
        for (index, at) in path.iter().enumerate() {
            let travel = speed * f64::from(index as i32 + lookahead) * Ticks::SECONDS_PER_TICK;
            let apart = Vec2::new(pos.x - at.x, pos.z - at.z).length();
            if apart <= touch + travel {
                return false;
            }
        }

        true
    }
}
