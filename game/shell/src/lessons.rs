//! What a new player is told in their first matches, a thing at a time until they have done it.

use crate::keys::Action;
use sim::brawl_rules::BrawlRules;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::prop_state::PropState;
use sim::snapshot_field::{field, Snapshot};
use sim::ticks::Ticks;
use sim::Vec3;

use crate::f;
use crate::hud_text::Words;
use crate::language::small;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Lesson {
    Walk,
    Jump,
    Shove,
    Charge,
    Brace,
    Grab,
    /// The last two come as they are needed, before any other.
    Swim,
    Climb,
}

const IN_TURN: [Lesson; 6] = [
    Lesson::Walk,
    Lesson::Jump,
    Lesson::Shove,
    Lesson::Charge,
    Lesson::Brace,
    Lesson::Grab,
];

/// All learned, as bits.
pub const ALL: u32 = (1 << 8) - 1;

/// Seconds one stands undone before the next has its turn; it comes back in the next match.
pub const STANDS: f64 = 20.0;
/// Seconds it stays up once done.
pub const PRAISE: f64 = 1.2;
/// Metres.
const WALKED: f64 = 3.0;
const CLIMBED: f64 = 2.0;
/// Seconds.
const BRACED: f64 = 0.4;

impl Lesson {
    pub fn bit(self) -> u32 {
        1 << self as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Up {
    lesson: Lesson,
    since: i32,
    done: Option<i32>,
    /// Metres, where the seat stood as it came up.
    height: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Did {
    pos: Option<Vec3>,
    walked: f64,
    braced: i32,
    charging: bool,
    swimming: bool,
}

/// One match's; what is learned is kept by the player's settings.
#[derive(Clone, Debug, Default)]
pub struct Lessons {
    tick: i32,
    up: Option<Up>,
    /// Stood long enough this match, as bits.
    put_off: u32,
    did: Did,
}

impl Lessons {
    /// The one up, and whether it was just done.
    pub fn up(&self) -> Option<(Lesson, bool)> {
        self.up.map(|up| (up.lesson, up.done.is_some()))
    }

    /// A frame's snapshot, the same or some ticks on; true where `learned` gained one.
    pub fn see(
        &mut self,
        learned: &mut u32,
        snapshot: &Snapshot,
        seat: i32,
        countdown: i32,
        rules: &BrawlRules,
    ) -> bool {
        if *learned & ALL == ALL && self.up.is_none() {
            return false;
        }
        let tick = field(snapshot, "tick").as_i32();
        if tick < self.tick {
            *self = Lessons::default();
        }
        let ticks = tick - self.tick;
        if ticks == 0 {
            return false;
        }
        self.tick = tick;
        let seats = field(snapshot, "seats").as_records();
        let me = usize::try_from(seat).ok().and_then(|seat| seats.get(seat));
        let Some(me) = me.filter(|me| !field(me, "out").as_bool()) else {
            self.up = None;
            return false;
        };
        if tick < countdown {
            return false;
        }
        let height = field(me, "pos").as_vec3().y;
        let mut did = self.watch(me, ticks);
        // Her props are many: looked through only while the lesson is open.
        if *learned & Lesson::Grab.bit() == 0 && holds(snapshot, me, seat) {
            did |= Lesson::Grab.bit();
        }
        if let Some(up) = self.up {
            if up.lesson == Lesson::Climb && height >= up.height + CLIMBED {
                did |= Lesson::Climb.bit();
            }
        }
        let before = *learned;
        *learned |= did;

        if let Some(up) = &mut self.up {
            if up.done.is_none() && *learned & up.lesson.bit() != 0 {
                up.done = Some(tick);
            }
            let over = match up.done {
                Some(done) => tick - done >= Ticks::from_seconds(PRAISE),
                None => tick - up.since >= Ticks::from_seconds(STANDS),
            };
            if over {
                if up.done.is_none() {
                    self.put_off |= up.lesson.bit();
                }
                self.up = None;
            }
        }
        let known = *learned | self.put_off;
        let open = |lesson: &Lesson| known & lesson.bit() == 0;
        let soaked = rules.soak_dries > 0.0 && field(me, "soak").as_f64() > 0.0;
        let urgent = if self.did.swimming {
            Some(Lesson::Swim)
        } else if soaked {
            Some(Lesson::Climb)
        } else {
            None
        }
        .filter(open);
        let next = match (urgent, self.up) {
            (Some(lesson), Some(up)) if up.lesson != lesson && up.done.is_none() => Some(lesson),
            (_, Some(_)) => None,
            (Some(lesson), None) => Some(lesson),
            (None, None) => IN_TURN.into_iter().find(open),
        };
        if let Some(lesson) = next {
            self.up = Some(Up {
                lesson,
                since: tick,
                done: None,
                height,
            });
        }
        *learned != before
    }

    /// What the seat has done by this tick, as bits, asked for or not.
    fn watch(&mut self, me: &Snapshot, ticks: i32) -> u32 {
        let did = &mut self.did;
        let mut bits = 0;
        let pos = field(me, "pos").as_vec3();
        let input = field(me, "last_input").as_ints();
        let walking = input.len() >= 2 && (input[0] != 0 || input[1] != 0);
        if let (Some(was), true) = (did.pos, walking) {
            did.walked += (pos - was).length();
        }
        did.pos = Some(pos);
        if did.walked >= WALKED {
            bits |= Lesson::Walk.bit();
        }
        if field(me, "jumped").as_bool() {
            bits |= Lesson::Jump.bit();
        }
        let action = PlayerAction::from_i32(field(me, "action").as_i32()).unwrap_or_default();
        if action == PlayerAction::Active {
            bits |= Lesson::Shove.bit();
        }
        let charging = action == PlayerAction::Charge;
        if did.charging && !charging {
            bits |= Lesson::Charge.bit();
        }
        did.charging = charging;
        did.braced = if field(me, "bracing").as_bool() {
            did.braced + ticks
        } else {
            0
        };
        if did.braced >= Ticks::from_seconds(BRACED) {
            bits |= Lesson::Brace.bit();
        }
        let body = PlayerBody::from_i32(field(me, "state").as_i32()).unwrap_or_default();
        if did.swimming && body == PlayerBody::Grounded {
            bits |= Lesson::Swim.bit();
        }
        did.swimming = match body {
            PlayerBody::Swimming => true,
            // Between the water and a deck it is in neither yet.
            PlayerBody::Airborne => did.swimming,
            _ => false,
        };
        bits
    }
}

fn holds(snapshot: &Snapshot, me: &Snapshot, seat: i32) -> bool {
    !field(me, "bonuses").as_ints().is_empty() || PropState::held_in(snapshot, seat, None) >= 0
}

impl Words<'_> {
    pub fn lesson(&self, lesson: Lesson) -> String {
        let (lang, keys) = (self.lang, self.keys);
        match lesson {
            Lesson::Walk => {
                let look = if keys.pad {
                    small(&lang.t("Right stick"))
                } else {
                    lang.t("the mouse")
                };
                f!(lang, "%s to walk, %s to look around", self.moving(), look)
            }
            Lesson::Jump => f!(
                lang,
                "%s to jump over what is in your way",
                keys.word(Action::Jump)
            ),
            Lesson::Shove => f!(
                lang,
                "%s to shove whoever is in front of you",
                keys.word(Action::Shove)
            ),
            Lesson::Charge => f!(
                lang,
                "Hold %s, then let go, to shove harder",
                keys.word(Action::Shove)
            ),
            Lesson::Brace => f!(
                lang,
                "Hold %s to brace: a shove from ahead hardly moves you",
                keys.word(Action::Brace)
            ),
            Lesson::Grab => f!(
                lang,
                "%s to take a bonus, or grab what stands on deck",
                keys.word(Action::Grab)
            ),
            Lesson::Swim => lang.t("The cold is killing you: swim to her and climb out"),
            Lesson::Climb => lang.t("The water only rises: find the stairs and go up"),
        }
    }
}
