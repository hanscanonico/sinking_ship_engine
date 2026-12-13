//! A client's seat on the host (D11; the Unity port's `SeatBuffer`); late frames are dropped.

use crate::net_rules::NetRules;
use indexmap::IndexMap;
use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::sim_math::SimMath;

/// Shared by the runner and the host (`SharedSource`, `ClientSeat`), as C# shares the object.
#[derive(Clone, Debug)]
pub struct SeatBuffer {
    pub seat: i32,
    /// Its ack, or -1.
    pub applied: i32,
    pub heard: i32,
    /// Ticks ahead of need the newest frame came; below zero, late and dropped.
    pub early: i32,
    /// The newest snapshot tick its client says it holds, or -1: its next is told against it.
    pub held: i32,
    frames: IndexMap<i32, InputFrame>,
}

impl SeatBuffer {
    pub fn new(seat_id: i32) -> SeatBuffer {
        SeatBuffer {
            seat: seat_id,
            applied: -1,
            heard: -1,
            early: 0,
            held: -1,
            frames: IndexMap::new(),
        }
    }

    /// Only a packet's last `input_redundancy` frames count, none past the prediction cap.
    pub fn take(&mut self, frames: &[InputFrame], next_tick: i32, net_rules: &NetRules) {
        let horizon = next_tick + net_rules.prediction_cap_ticks();
        let mut newest = -1;
        let first = SimMath::max_i32(frames.len() as i32 - net_rules.input_redundancy, 0);
        for frame in &frames[first as usize..] {
            if frame.tick > horizon {
                continue;
            }

            newest = SimMath::max_i32(newest, frame.tick);
            if frame.tick >= next_tick && !self.frames.contains_key(&frame.tick) {
                self.frames.insert(frame.tick, *frame);
            }
        }

        if newest > self.heard {
            self.heard = newest;
            self.early = newest - next_tick;
        }
    }
}

impl InputSource for SeatBuffer {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let found = self.frames.get(&tick).copied();
        self.frames.retain(|buffered, _| *buffered > tick);
        if found.is_some() {
            self.applied = tick;
        }

        found
    }
}
