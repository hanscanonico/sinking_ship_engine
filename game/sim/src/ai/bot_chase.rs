//! What a bot goes to take, a bonus or a buoy: given up once it gets no nearer, and let be a while.

use crate::ai::bot_profile::BotProfile;
use crate::ticks::Ticks;

#[derive(Clone, Debug)]
pub struct BotChase {
    /// With its shortest way so far, and when it last got nearer (ADR 0113); -1 for none.
    chasing: i32,
    nearest: f64,
    nearer_at: i32,
    /// The tick it left off going for it, or -1.
    paused_at: i32,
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
            forsaken: Vec::new(),
            gave_up: Vec::new(),
        }
    }
}

impl BotChase {
    /// Most doublings of the time it lets one be: 15 s grows to 16 minutes, past any match.
    const MOST_DOUBLINGS: u32 = 7;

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
            self.chasing = if going { target } else { -1 };
            self.nearest = far;
            self.nearer_at = now;
            self.paused_at = -1;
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
        let times = self.given_up_again(target);
        Some(now + (Ticks::from_seconds(profile.bonus_forsake_s) << (times - 1)))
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
