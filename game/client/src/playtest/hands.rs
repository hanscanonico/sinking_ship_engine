//! The hands that play by themselves: a monkey at the screens, random hands, one that fights.

use super::device::Device;
use super::labels::Label;
use crate::match_loop::{SeatSeen, Shown, Wish};
use shoal_app::KeyCode;
use sim::input_frame::InputFrame;
use sim::player_state::PlayerBody;

/// What hands gone leave: nothing held.
pub(super) fn let_go(wish: &mut Wish) {
    wish.stick = sim::Vec2::new(0.0, 0.0);
    wish.buttons = 0;
}

/// xorshift64*: the same hands for the same seed.
struct Dice(u64);

impl Dice {
    fn seeded(seed: u64) -> Dice {
        Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// 0…1.
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[(self.roll() * from.len() as f64) as usize]
    }
}

/// Random presses of what the UI shows, and random keys.
pub(super) struct Monkey {
    dice: Dice,
    next_at: f64,
}

impl Monkey {
    pub fn new(seed: u64, clock: f64) -> Monkey {
        Monkey {
            dice: Dice::seeded(seed),
            next_at: clock,
        }
    }

    /// What it pressed, when its time had come.
    pub fn play(&mut self, clock: f64, labels: &[Label], device: &mut Device) -> Option<String> {
        const KEYS: [(&str, KeyCode); 12] = [
            ("escape", KeyCode::Escape),
            ("enter", KeyCode::Enter),
            ("space", KeyCode::Space),
            ("up", KeyCode::ArrowUp),
            ("down", KeyCode::ArrowDown),
            ("left", KeyCode::ArrowLeft),
            ("right", KeyCode::ArrowRight),
            ("tab", KeyCode::Tab),
            ("q", KeyCode::KeyQ),
            ("e", KeyCode::KeyE),
            ("c", KeyCode::KeyC),
            ("r", KeyCode::KeyR),
        ];
        if clock < self.next_at {
            return None;
        }
        let pressable: Vec<&Label> = labels
            .iter()
            .filter(|l| l.2 && monkey_may_press(&l.0))
            .collect();
        let what = if !pressable.is_empty() && self.dice.roll() < 0.6 {
            let (words, at, _) = self.dice.pick(&pressable);
            device.click(*at);
            format!("press {words}")
        } else {
            let (name, key) = self.dice.pick(&KEYS);
            device.tap(*key);
            format!("key {name}")
        };
        self.next_at = clock + 0.3 + self.dice.roll() * 0.7;
        Some(what)
    }
}

/// Never quit, nor the window's mode (it would take the screen), in any of the languages.
pub(super) fn monkey_may_press(label: &str) -> bool {
    let label = label.to_lowercase();
    ![
        "quit",
        "quitter",
        "salir",
        "fullscreen",
        "windowed",
        "plein écran",
        "fenêtr",
        "pantalla",
        "ventana",
        "beenden",
        "vollbild",
        "fenster",
        "esci",
        "schermo intero",
        "finestra",
    ]
    .iter()
    .any(|no| label.contains(no))
}

/// The stick, the look and the buttons changed every half second to two.
pub(super) struct Chaos {
    dice: Dice,
    next_at: f64,
}

impl Chaos {
    pub fn new(seed: u64, clock: f64) -> Chaos {
        Chaos {
            dice: Dice::seeded(seed),
            next_at: clock,
        }
    }

    pub fn play(&mut self, clock: f64, game: &Shown) {
        if clock < self.next_at {
            return;
        }
        let mut next = || self.dice.roll();
        let mut wish = game.wish();
        let (angle, reach) = (next() * std::f64::consts::TAU, next().sqrt());
        wish.stick = sim::Vec2::new(angle.cos() * reach, angle.sin() * reach);
        wish.yaw += (next() - 0.5) * std::f64::consts::PI;
        wish.pitch = ((next() - 0.5) * 80f64).to_radians();
        wish.buttons = 0;
        for bit in [
            InputFrame::SHOVE,
            InputFrame::BRACE,
            InputFrame::JUMP,
            InputFrame::GRAB,
        ] {
            if next() < 0.2 {
                wish.buttons |= bit;
            }
        }
        self.next_at = clock + 0.5 + next() * 1.5;
    }
}

/// The nearest dry seat on the same piece of her chased, faced and shoved when near.
pub(super) struct Fight {
    /// The seat chased last.
    chased: Option<usize>,
    /// The clock the shove was last pressed at.
    shoved_at: f64,
}

impl Fight {
    pub fn new() -> Fight {
        Fight {
            chased: None,
            shoved_at: f64::NEG_INFINITY,
        }
    }

    /// Whom it turned to, when that is another seat than before.
    pub fn play(&mut self, clock: f64, game: &Shown, me: &SeatSeen) -> Option<String> {
        let mut wish = game.wish();
        let Some((index, them, distance)) = self.nearest(game, me) else {
            let_go(&mut wish);
            return None;
        };
        let way = sim::Faces::to_frame(me.up) * (them.feet - me.feet);
        wish.yaw = way.z.atan2(way.x);
        wish.pitch = 0.0;
        wish.stick = sim::Vec2::new(0.0, if distance > 0.9 { -1.0 } else { 0.0 });
        if distance < 1.6 && clock - self.shoved_at > 0.5 {
            wish.buttons |= InputFrame::SHOVE;
            self.shoved_at = clock;
        } else if clock - self.shoved_at > 0.15 {
            wish.buttons &= !InputFrame::SHOVE;
        }
        if them.feet.y - me.feet.y > 0.6 && distance < 4.0 {
            wish.buttons |= InputFrame::JUMP;
        } else {
            wish.buttons &= !InputFrame::JUMP;
        }
        let turned = self.chased.replace(index) != Some(index);
        turned.then(|| format!("seat {index}, {distance:.1} m off"))
    }

    fn nearest<'a>(&self, game: &'a Shown, me: &SeatSeen) -> Option<(usize, &'a SeatSeen, f64)> {
        let mine = game.local_seat.max(0) as usize;
        let seats = game.now.seats.iter().enumerate();
        seats
            .filter(|(i, s)| *i != mine && s.body != PlayerBody::Out && s.piece == me.piece)
            .map(|(i, s)| (i, s, (s.feet - me.feet).length()))
            .min_by(|a, b| {
                // The seat chased keeps the chase until another is clearly nearer.
                let felt = |(i, _, off): &(usize, &SeatSeen, f64)| {
                    let kept = if self.chased == Some(*i) { 0.7 } else { 1.0 };
                    off * kept
                };
                felt(a).total_cmp(&felt(b))
            })
    }
}
