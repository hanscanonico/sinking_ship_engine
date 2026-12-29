//! A bot that walks and gets nowhere: what a player would try, one thing after another (ADR 0598).

use crate::brawl_rules::BrawlRules;
use crate::sim_math::SimMath;
use crate::surfaces::{ObstacleBody, Surfaces};
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::collections::VecDeque;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Try {
    /// At the prop in its way.
    Shove,
    /// By another door or stair than the one it cannot get to.
    Another,
    /// Out of a slot no body stands beside.
    Leap,
    /// Over floor a whole body stands on, out of the corner it presses into.
    BackOut,
}

/// Counts the ticks it walks round one place; the brain does what it says.
#[derive(Clone, Debug)]
pub struct BotUnstick {
    rules: Arc<BrawlRules>,
    from: Vec3,
    walked: i32,
    tried: usize,
    leaps: usize,
    way: VecDeque<Vec3>,
    way_ends: i32,
}

impl BotUnstick {
    /// Seconds walked at one place before each; the last over, they come again from the first.
    const LADDER: [(f64, Try); 8] = [
        (2.0, Try::Shove),
        (3.2, Try::Shove),
        (4.0, Try::Another),
        (5.0, Try::Leap),
        (6.5, Try::BackOut),
        (8.5, Try::Shove),
        (9.5, Try::Leap),
        (11.0, Try::BackOut),
    ];

    /// Body's radii from where it began that are headway: pacing to and fro is none (ADR 0601).
    const HEADWAY: f64 = 4.5;

    /// Of a body's radius: one it stands in with no more than a wall's touch.
    const WHOLE: f64 = 0.95;

    /// Of a jump's height, what a body surely clears on its way.
    const CLEARS: f64 = 0.7;

    const LEAP_WAYS: i32 = 16;

    /// Body's radii a jump may land off, the nearest first.
    const LEAP_REACH: [f64; 3] = [2.0, 2.5, 3.0];

    /// Metres a square, and squares each way, that it looks over for a way out.
    const SIDE: f64 = 0.15;
    const SQUARES: i32 = 18;

    const OUT_TICKS: i32 = Ticks::RATE * 5 / 2;

    pub fn new(rules: Arc<BrawlRules>) -> Self {
        BotUnstick {
            rules,
            from: Vec3::INF,
            walked: 0,
            tried: 0,
            leaps: 0,
            way: VecDeque::new(),
            way_ends: -1,
        }
    }

    pub fn forget(&mut self) {
        self.from = Vec3::INF;
        self.way.clear();
    }

    /// What to try now, its body seen at `at`; `walks`: its stick is out and nothing else holds it.
    pub fn tries(&mut self, at: Vec3, walks: bool) -> Option<Try> {
        let off = Vec2::new(at.x - self.from.x, at.z - self.from.z).length();
        // To another floor, not up and down the one stair: none is steeper than one in one.
        let gone = off >= self.rules.body_radius * Self::HEADWAY
            || SimMath::abs(at.y - self.from.y) > off + (self.rules.body_height * 0.5);
        if self.from == Vec3::INF || gone {
            self.from = at;
            self.walked = 0;
            self.tried = 0;
            self.leaps = 0;
        }

        if !walks {
            return None;
        }

        self.walked += 1;
        let (after, next) = Self::LADDER[self.tried];
        if self.walked < Ticks::from_seconds(after) {
            return None;
        }

        self.tried += 1;
        if self.tried == Self::LADDER.len() {
            self.tried = 0;
            self.walked = 0;
        }

        Some(next)
    }

    /// Where a body `radius` wide stands at `at`, over nothing taller than `step`.
    fn stands(&self, deck: &Surfaces, at: Vec3, radius: f64, step: f64) -> Option<(Vec3, i32)> {
        let rules = &self.rules;
        let on = deck.under(at, rules.step_height, Surfaces::NONE);
        if on == Surfaces::NONE {
            return None;
        }

        let feet = Vec3::new(at.x, deck.height_at(on, at), at.z);
        let body = ObstacleBody {
            step,
            ..ObstacleBody::on_foot(feet, radius, rules)
        };
        let held = deck.any_obstacle(&body)
            || deck.any_rail(feet, radius, on, rules.step_height, rules.railing_height);
        (!held).then_some((feet, on))
    }

    fn whole(&self) -> f64 {
        self.rules.body_radius * Self::WHOLE
    }

    /// No step a body's radius long, any of eight ways, leaves a body standing.
    fn hemmed(&self, deck: &Surfaces, from: Vec3) -> bool {
        (0..8).all(|turn| {
            let way = Vec2::from_angle(SimMath::TAU * f64::from(turn) / 8.0);
            let at = from + Vec3::new(way.x, 0.0, way.y) * self.rules.body_radius;
            self.stands(deck, at, self.whole(), self.rules.step_height)
                .is_none()
        })
    }

    /// Hemmed in, the way a jump lands it standing: the nearest first, another each time.
    pub fn leap(&mut self, deck: &Surfaces, from: Vec3, wish: Vec2) -> Option<Vec2> {
        if !self.hemmed(deck, from) {
            return None;
        }

        let mut found: Vec<(f64, f64, Vec2)> = Vec::new();
        for turn in 0..Self::LEAP_WAYS {
            let way = Vec2::from_angle(SimMath::TAU * f64::from(turn) / f64::from(Self::LEAP_WAYS));
            let lands = Self::LEAP_REACH
                .iter()
                .find(|&&reach| self.leaps_to(deck, from, way * (reach * self.rules.body_radius)));
            if let Some(&reach) = lands {
                found.push((reach, -way.dot(wish), way));
            }
        }

        found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let way = found.get(self.leaps % found.len().max(1))?.2;
        self.leaps += 1;
        Some(way)
    }

    /// A body stands there, and nothing a jump does not clear lies on the line to it.
    fn leaps_to(&self, deck: &Surfaces, from: Vec3, off: Vec2) -> bool {
        let to = from + Vec3::new(off.x, 0.0, off.y);
        let step = self.rules.step_height;
        if self.stands(deck, to, self.whole(), step).is_none() {
            return false;
        }

        let clears = self.rules.jump_height * Self::CLEARS;
        let lean = self.rules.body_radius * 0.5;
        let steps = SimMath::ceil_to_int(off.length() / lean);
        (1..steps).all(|index| {
            let part = off * (f64::from(index) / f64::from(steps));
            let at = from + Vec3::new(part.x, 0.0, part.y);
            self.stands(deck, at, lean, clears).is_some()
        })
    }

    /// Finds its way out by floor a whole body stands on: to `aim` if that is near, else far off.
    pub fn backs_out(&mut self, deck: &Surfaces, from: Vec3, aim: Option<Vec3>, tick: i32) {
        self.way.clear();
        let wide = (Self::SQUARES * 2) + 1;
        let cell = |x: i32, z: i32| ((z * wide) + x) as usize;
        let mut came = vec![-1i32; (wide * wide) as usize];
        let mut feet = vec![Vec3::INF; (wide * wide) as usize];
        let middle = cell(Self::SQUARES, Self::SQUARES);
        came[middle] = middle as i32;
        feet[middle] = from;
        let mut queue = VecDeque::from([(Self::SQUARES, Self::SQUARES)]);
        let mut best = (0.0, middle);
        while let Some((x, z)) = queue.pop_front() {
            let here = cell(x, z);
            let at = feet[here];
            let worth = match aim {
                Some(aim) => from.distance_to(aim) - at.distance_to(aim),
                None => Vec2::new(at.x - from.x, at.z - from.z).length(),
            };
            if worth > best.0 {
                best = (worth, here);
            }

            for (dx, dz) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let (nx, nz) = (x + dx, z + dz);
                if nx < 0 || nz < 0 || nx >= wide || nz >= wide || came[cell(nx, nz)] != -1 {
                    continue;
                }

                let there = Vec3::new(
                    from.x + f64::from(nx - Self::SQUARES) * Self::SIDE,
                    at.y,
                    from.z + f64::from(nz - Self::SQUARES) * Self::SIDE,
                );
                let stands = self.stands(deck, there, self.whole(), self.rules.step_height);
                if let Some((stood, _)) = stands {
                    came[cell(nx, nz)] = here as i32;
                    feet[cell(nx, nz)] = stood;
                    queue.push_back((nx, nz));
                }
            }
        }

        if best.0 < self.rules.body_radius {
            if aim.is_some() {
                self.backs_out(deck, from, None, tick);
            }

            return;
        }

        let mut at = best.1;
        while at != middle {
            self.way.push_front(feet[at]);
            at = came[at] as usize;
        }

        self.way_ends = tick + Self::OUT_TICKS;
    }

    /// The way of its stick while it backs out.
    pub fn out(&mut self, now_pos: Vec3, tick: i32) -> Option<Vec2> {
        if tick >= self.way_ends {
            self.way.clear();
        }

        let off = |to: &Vec3| Vec2::new(to.x - now_pos.x, to.z - now_pos.z);
        while self
            .way
            .front()
            .is_some_and(|to| off(to).length() < Self::SIDE)
        {
            self.way.pop_front();
        }

        self.way.front().map(|to| off(to).normalized())
    }
}
