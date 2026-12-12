//! A client's seat on the host (D11; the Unity port's `SeatBuffer`): the frames heard from it by
//! tick, behind the same door as every seat's source. A tick with none is answered `None`, the
//! seat repeating its last frame; a frame that comes after its tick was stepped is dropped.

use crate::net_rules::NetRules;
use indexmap::IndexMap;
use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::sim_math::SimMath;

/// Shared by the runner and the host (`SharedSource`, `ClientSeat`), as C# shares the object.
#[derive(Clone, Debug)]
pub struct SeatBuffer {
    pub seat: i32,
    /// The tick of the last frame of this seat's that was applied, or -1: its ack.
    pub applied: i32,
    /// The newest tick a frame has been heard for, or -1.
    pub heard: i32,
    /// How many ticks before its tick was stepped that newest frame arrived; below zero it came
    /// late, and was dropped.
    pub early: i32,
    frames: IndexMap<i32, InputFrame>,
}

impl SeatBuffer {
    pub fn new(seat_id: i32) -> SeatBuffer {
        SeatBuffer {
            seat: seat_id,
            applied: -1,
            heard: -1,
            early: 0,
            frames: IndexMap::new(),
        }
    }

    /// Keeps each frame whose tick is the next to be stepped or later and was not heard before.
    /// Of a packet only its last `input_redundancy` frames count, and none past what a client may
    /// predict to: a frame further ahead is not heard of at all.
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
