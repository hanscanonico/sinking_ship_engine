//! What the player asks of their seat, from the window's thread to the match's.

use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::Vec2;
use std::sync::{Arc, Mutex};

/// LocalInputSource.PitchLimit.
pub const PITCH_LIMIT: f64 = 80.0 * std::f64::consts::PI / 180.0;

/// Written by the window each frame, read by the seat's source when the runner asks.
#[derive(Debug, Clone, Copy, Default)]
pub struct Wish {
    /// Radians round her up axis in the seat's frame; 0 looks to her bow.
    pub yaw: f64,
    /// Radians above the horizon: presentation only, never in a frame.
    pub pitch: f64,
    /// Screen-relative: x right, y down, no longer than one.
    pub stick: Vec2,
    pub buttons: i32,
    /// Pressed since the last tick, held still or not.
    pub tapped: i32,
    /// The seat stands still, its look kept (a menu is up).
    pub held: bool,
    /// Steps through the dry seats since the last tick (Q / E once out): never in a frame.
    pub cycle: i32,
    pub free: bool,
    /// The free eye keeps beside the seat watched.
    pub following: bool,
    pub ghost: bool,
    /// Free only since a ghost was asked for and had nowhere to stand.
    pub no_floor: bool,
    #[cfg(feature = "dev")]
    pub gifts: [Gift; 16],
    #[cfg(feature = "dev")]
    pub puts: [Put; 16],
}

/// A playtest's `put`: a seat dropped at a point of piece 0 to stage a shot; leaves it unrecorded.
#[cfg(feature = "dev")]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Put {
    pub seat: i32,
    pub at: [f64; 3],
    pub due: bool,
}

/// A playtest's `give` (ADR 0112): not in the input log, so a match given one is not recorded.
#[cfg(feature = "dev")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gift {
    pub seat: i32,
    pub kind: i32,
    pub count: i32,
}

#[cfg(feature = "dev")]
impl Wish {
    /// False while sixteen wait already.
    pub fn give(&mut self, gift: Gift) -> bool {
        match self.gifts.iter_mut().find(|slot| slot.count <= 0) {
            Some(slot) => {
                *slot = gift;
                true
            }
            None => false,
        }
    }

    /// False while sixteen wait already.
    pub fn put(&mut self, put: Put) -> bool {
        match self.puts.iter_mut().find(|slot| !slot.due) {
            Some(slot) => {
                *slot = put;
                true
            }
            None => false,
        }
    }
}

impl Wish {
    /// This frame's hands: a press is kept for the next tick, however short.
    pub fn hands(&mut self, stick: Vec2, buttons: i32) {
        self.tapped = if self.held {
            0
        } else {
            self.tapped | (buttons & !self.buttons)
        };
        self.stick = stick;
        self.buttons = buttons;
    }

    pub fn let_go(&mut self) {
        self.stick = Vec2::new(0.0, 0.0);
        (self.buttons, self.tapped) = (0, 0);
    }
}

/// Its frame is the wish as it stands, and what was pressed since the last.
pub struct LocalInputSource {
    seat: i32,
    wish: Arc<Mutex<Wish>>,
}

impl LocalInputSource {
    pub fn new(seat: i32, wish: Arc<Mutex<Wish>>) -> LocalInputSource {
        LocalInputSource { seat, wish }
    }
}

impl InputSource for LocalInputSource {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let (wish, tapped) = {
            let mut wish = self.wish.lock().unwrap_or_else(|e| e.into_inner());
            let tapped = std::mem::take(&mut wish.tapped);
            (*wish, tapped)
        };
        let look = InputFrame::quantize_yaw(wish.yaw);
        if wish.held {
            return Some(InputFrame::new(
                self.seat,
                tick,
                Default::default(),
                0,
                look,
            ));
        }
        Some(InputFrame::new(
            self.seat,
            tick,
            InputFrame::from_screen(wish.stick.limit_length(1.0), look),
            wish.buttons | tapped,
            look,
        ))
    }
}
