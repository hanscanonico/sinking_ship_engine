//! What a bot goes to take, a bonus or a buoy: given up once it gets no nearer, and let be a while.

use crate::ai::bot_profile::BotProfile;
use crate::ticks::Ticks;

/// One it turned from at `at`, its shortest way then, and the ticks it had got no nearer in.
#[derive(Clone, Debug)]
struct Left {
    id: i32,
    nearest: f64,
    vain: i32,
    at: i32,
}

#[derive(Clone, Debug)]
pub struct BotChase {
    /// With its shortest way so far, and when it last got nearer (ADR 0113); -1 for none.
    chasing: i32,
    nearest: f64,
    nearer_at: i32,
    /// The tick it left off going for it, or -1.
    paused_at: i32,
    /// Those it turned from for another: going to and fro between two, it reaches neither.
    left: Vec<Left>,
    /// Each with the tick till which it lets it be.
    forsaken: Vec<(i32, i32)>,
    /// Each with the times it gave it up: each time it lets it be twice as long (ADR 0306).
    gave_up: Vec<(i32, u32)>,
}

impl Default for BotChase {
    fn default() -> Self {
        BotChase {
            chasing: -1,
            nearest: f64::INFINITY,
            nearer_at: 0,
            paused_at: -1,
            left: Vec::new(),
            forsaken: Vec::new(),
            gave_up: Vec::new(),
        }
    }
}

impl BotChase {
    /// Most doublings of the time it lets one be: 15 s grows to 16 minutes, past any match.
    const MOST_DOUBLINGS: u32 = 7;

    /// Seconds one is left for another before going for it again is a new try.
    const BACK_S: f64 = 4.0;

    pub fn remember(&mut self, now: i32) {
        self.forsaken.retain(|&(_, until)| until > now);
    }

    pub fn lets_be(&self, id: i32) -> bool {
        self.forsaken.iter().any(|&(forsaken, _)| forsaken == id)
    }

    pub fn let_be(&mut self, id: i32, until: i32) {
        self.forsaken.push((id, until));
    }

    /// The tick till which to let `target` (-1 for none) be, `far` metres off, if it gives it up.
    pub fn gives_up(
        &mut self,
        (target, far): (i32, f64),
        going: bool,
        now: i32,
        profile: &BotProfile,
    ) -> Option<i32> {
        // Doing something else a while (a brace) stops the count: it does not start it again.
        if !going && target != -1 && target == self.chasing {
            if self.paused_at == -1 {
                self.paused_at = now;
            }

            return None;
        }

        if target == -1 || !going || target != self.chasing {
            self.turns_to(if going { target } else { -1 }, far, now);
            return None;
        }

        if self.paused_at != -1 {
            self.nearer_at += now - self.paused_at;
            self.paused_at = -1;
        }

        if far < self.nearest - profile.bonus_nearer_m {
            self.nearest = far;
            self.nearer_at = now;
            return None;
        }

        if profile.bonus_give_up_s <= 0.0
            || now - self.nearer_at < Ticks::from_seconds(profile.bonus_give_up_s)
        {
            return None;
        }

        self.chasing = -1;
        self.paused_at = -1;
        Some(self.until(target, now, profile))
    }

    /// To another, or to none; back at one it has just left, its count goes on.
    fn turns_to(&mut self, target: i32, far: f64, now: i32) {
        let back = Ticks::from_seconds(Self::BACK_S);
        self.left.retain(|left| now - left.at < back);
        if self.chasing != -1 {
            let until = if self.paused_at == -1 {
                now
            } else {
                self.paused_at
            };
            self.left.push(Left {
                id: self.chasing,
                nearest: self.nearest,
                vain: until - self.nearer_at,
                at: now,
            });
        }

        self.chasing = target;
        self.nearest = far;
        self.nearer_at = now;
        self.paused_at = -1;
        if let Some(at) = self.left.iter().position(|left| left.id == target) {
            let left = self.left.swap_remove(at);
            self.nearest = left.nearest;
            self.nearer_at = now - left.vain;
        }
    }

    /// The tick till which to let one be, given up now: twice as long each time.
    pub fn until(&mut self, id: i32, now: i32, profile: &BotProfile) -> i32 {
        let times = self.given_up_again(id);
        now + (Ticks::from_seconds(profile.bonus_forsake_s) << (times - 1))
    }

    pub fn all_let_be(&self) -> Vec<i32> {
        self.forsaken.iter().map(|&(id, _)| id).collect()
    }

    pub fn forget(&mut self) {
        *self = BotChase::default();
    }

    /// How many times it has now given this one up.
    fn given_up_again(&mut self, id: i32) -> u32 {
        match self.gave_up.iter_mut().find(|(one, _)| *one == id) {
            Some((_, times)) => {
                *times = (*times + 1).min(Self::MOST_DOUBLINGS);
                *times
            }
            None => {
                self.gave_up.push((id, 1));
                1
            }
        }
    }
}
