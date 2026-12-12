//! A client's seat on the server (D10, D11; the Unity port's `ClientSeat`): its frames as they
//! come off the wire while the client is there, and a bot's once it has gone (SH12). The bot
//! watches every snapshot from the first, so it takes over with the view it would have had.

use crate::seat_buffer::SeatBuffer;
use crate::shared_source::held;
use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::ship_pose::ShipPose;
use sim::snapshot_field::Snapshot;
use std::sync::{Arc, Mutex};

/// A room holds it shared (`SharedSource`) to hand it over; its buffer is the host's to fill.
pub struct ClientSeat {
    pub buffer: Arc<Mutex<SeatBuffer>>,
    /// Whether the client has gone and the bot plays the seat.
    pub handed_over: bool,
    bot: Box<dyn InputSource>,
}

impl ClientSeat {
    pub fn new(seat_buffer: Arc<Mutex<SeatBuffer>>, bot: Box<dyn InputSource>) -> ClientSeat {
        ClientSeat {
            buffer: seat_buffer,
            handed_over: false,
            bot,
        }
    }

    pub fn hand_to_bot(&mut self) {
        self.handed_over = true;
    }
}

impl InputSource for ClientSeat {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        if self.handed_over {
            self.bot.next_frame(tick)
        } else {
            held(&self.buffer).next_frame(tick)
        }
    }

    fn observe(&mut self, snapshot: &Arc<Snapshot>, pose: &Arc<ShipPose>) {
        self.bot.observe(snapshot, pose);
    }

    /// The bot's once it plays the seat; a buffer's frame is no work. Not a C# method.
    fn weight(&self) -> u32 {
        if self.handed_over {
            self.bot.weight()
        } else {
            0
        }
    }
}
