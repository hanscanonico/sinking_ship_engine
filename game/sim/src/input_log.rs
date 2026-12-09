//! Every frame a match was stepped with, as received, tick by tick — with the seed and the data
//! hash it was played under, so a replay refuses changed numbers. Held packed, a row of
//! FieldCount integers per seat per tick, never as frame objects: a match has no cap, and hours
//! of eight seats' frames as objects run to gigabytes. Frame() makes the frame again, field for
//! field as it came.
//!
//! Ported from the C# `InputLog.cs`.

use crate::byte_cursor::ByteCursor;
use crate::input_frame::InputFrame;
use crate::input_source::InputSource;
use crate::match_config::DataFields;
use crate::match_config::MatchConfig;
use crate::replay_input_source::ReplayInputSource;
use crate::vec2i::Vec2i;
use std::sync::Arc;

/// Every frame a match was stepped with, as received, tick by tick — with the seed and the data hash it was played under, so a replay refuses changed numbers. Held packed, a row of FieldCount integers per seat per tick, never as frame objects. Frame() makes the frame again, field for field as it came.
#[derive(Clone, Debug)]
pub struct InputLog {
    pub match_seed: i64,
    pub seats: i32,
    pub data_hash: String,
    pub first_tick: i32,
    rows: Vec<i32>,
    /// The config's data its hash was made from (MatchConfig.DataFields), and that hash: Matches() takes a config holding the same data at it rather than walking her whole ship again, a second on a liner (#645). `None` for a log read from bytes.
    hashed_fields: Option<DataFields>,
    hashed: String,
    count: i32,
    /// The layout it was read from (ToBytes): a log of format 1 hashed its data without the
    /// sea and the grid (MatchConfig.DataHashBeforeSea).
    format: i32,
}

impl InputLog {
    /// Per seat per tick: whether a frame came, then its seat, tick, move x and y, buttons and look yaw as received.
    pub const FIELD_COUNT: i32 = 7;

    /// The bytes' first four, and the layout they announce (ToBytes).
    pub const MAGIC: &str = "SSIL";

    /// 2 from when the data hash took in the sea and the grid (ADR 0057); 1 still reads.
    pub const FORMAT: i32 = 2;

    /// A log of config's match from a tick, under its data's hash as a warmer kept it ahead (MatchConfig.KeptDataHash); config may be `None` for a log about to be filled from bytes (FromBytes).
    /// C# defaults: fromTick = 0.
    pub fn new(config: Option<&MatchConfig>, from_tick: i32) -> Self {
        let mut log = InputLog {
            match_seed: 0,
            seats: 0,
            data_hash: String::new(),
            first_tick: from_tick,
            rows: Vec::new(),
            hashed_fields: None,
            hashed: String::new(),
            count: 0,
            format: Self::FORMAT,
        };
        if let Some(config) = config {
            log.match_seed = config.match_seed;
            log.seats = config.seats;
            log.data_hash = config.kept_data_hash();
            log.hashed_fields = Some(config.data_fields());
            log.hashed = log.data_hash.clone();
        }

        log
    }

    /// The log as bytes: Magic, Format, the seed, the seats, the data hash, the first tick and the tick count, then the rows as they are kept.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut written = ByteCursor::new();
        written.put_bytes(Self::MAGIC.as_bytes());
        written.put_s32(self.format);
        written.put_s64(self.match_seed);
        written.put_s32(self.seats);
        written.put_string(&self.data_hash);
        written.put_s32(self.first_tick);
        written.put_s32(self.count);
        let mut rows = Vec::with_capacity(self.rows.len() * 4);
        for row in &self.rows {
            rows.extend_from_slice(&row.to_le_bytes());
        }

        written.put_bytes(&rows);
        written.bytes()
    }

    /// The log some bytes hold, as ToBytes wrote it; null for a buffer cut short, garbled, or of another layout.
    pub fn from_bytes(bytes: &[u8]) -> Option<InputLog> {
        let mut read = ByteCursor::from_bytes(bytes);
        if read.bytes_next() != Self::MAGIC.as_bytes() {
            return None;
        }

        let format = read.s32();
        if format != 1 && format != Self::FORMAT {
            return None;
        }

        let seed_value = read.s64();
        let seat_count = read.s32();
        let hash = read.string();
        let from_tick = read.s32();
        let count = read.s32();
        let rows = read.bytes_next();
        if !read.ok || !read.at_end() || seat_count < 1 || count < 0 || from_tick < 0 {
            return None;
        }

        if rows.len() as i64 != count as i64 * seat_count as i64 * Self::FIELD_COUNT as i64 * 4 {
            return None;
        }

        let mut log = InputLog::new(None, from_tick);
        log.match_seed = seed_value;
        log.seats = seat_count;
        log.data_hash = hash;
        log.rows = rows
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bits| i32::from_le_bytes([bits[0], bits[1], bits[2], bits[3]]))
            .collect();
        log.count = count;
        log.format = format;
        Some(log)
    }

    pub fn record(&mut self, tick: i32, frames: &[Option<InputFrame>]) {
        if tick != self.first_tick + self.count {
            panic!("the log records ticks in order");
        }

        for seat in 0..self.seats {
            let given = frames.get(seat as usize).copied().flatten();
            let Some(frame) = given else {
                for _ in 0..Self::FIELD_COUNT {
                    self.rows.push(0);
                }

                continue;
            };
            self.rows.push(1);
            self.rows.push(frame.seat);
            self.rows.push(frame.tick);
            self.rows.push(frame.move_.x);
            self.rows.push(frame.move_.y);
            self.rows.push(frame.buttons);
            self.rows.push(frame.look_yaw);
        }

        self.count += 1;
    }

    /// The frame a seat sent on a tick, or null.
    pub fn frame(&self, tick: i32, seat: i32) -> Option<InputFrame> {
        let index = tick - self.first_tick;
        if index < 0 || index >= self.count || seat < 0 || seat >= self.seats {
            return None;
        }

        let at = (((index * self.seats) + seat) * Self::FIELD_COUNT) as usize;
        if self.rows[at] == 0 {
            return None;
        }

        Some(InputFrame::new(
            self.rows[at + 1],
            self.rows[at + 2],
            Vec2i::new(self.rows[at + 3], self.rows[at + 4]),
            self.rows[at + 5],
            self.rows[at + 6],
        ))
    }

    pub fn last_tick(&self) -> i32 {
        self.first_tick + self.count - 1
    }

    /// Whether this log was played under config's seed, seats and data.
    pub fn matches(&self, config: &MatchConfig) -> bool {
        if config.match_seed != self.match_seed || config.seats != self.seats {
            return false;
        }

        if self.format == 1 {
            return config.data_hash_before_sea() == self.data_hash;
        }

        let known = match &self.hashed_fields {
            Some(fields) => config.holds(fields),
            None => false,
        };
        (if known {
            self.hashed.clone()
        } else {
            config.data_hash()
        }) == self.data_hash
    }

    /// One source per seat that answers this log's frames (ReplayInputSource, which keeps the log).
    pub fn replay_sources(self: &Arc<Self>) -> Vec<Box<dyn InputSource>> {
        let mut sources: Vec<Box<dyn InputSource>> = Vec::new();
        for seat in 0..self.seats {
            sources.push(Box::new(ReplayInputSource::new(Arc::clone(self), seat)));
        }

        sources
    }
}

#[cfg(test)]
mod tests {
    //! C#'s InputLogTests without a config (TestData.Config needs P2's MatchConfig): the
    //! header is set by hand. The config cases are in `tests/input_log.rs`.

    use super::*;

    fn log_of_three() -> InputLog {
        let mut log = InputLog::new(None, 40);
        log.match_seed = 1701;
        log.seats = 3;
        log.data_hash = "hash".into();
        log
    }

    fn same(back: Option<InputFrame>, given: InputFrame, what: &str) {
        let back = back.unwrap_or_else(|| panic!("{what}: a frame"));
        assert_eq!(
            [
                back.seat,
                back.tick,
                back.move_.x,
                back.move_.y,
                back.buttons,
                back.look_yaw
            ],
            [
                given.seat,
                given.tick,
                given.move_.x,
                given.move_.y,
                given.buttons,
                given.look_yaw
            ],
            "{what}"
        );
    }

    #[test]
    fn every_frame_comes_back_as_it_came() {
        let mut recorded = log_of_three();
        let sent = [
            Some(InputFrame::new(
                0,
                40,
                Vec2i::new(127, -127),
                InputFrame::SHOVE | InputFrame::JUMP | InputFrame::GRAB,
                65535,
            )),
            None,
            Some(InputFrame::new(5, 39, Vec2i::new(-300, 900), 0xFF, -12)),
        ];
        recorded.record(40, &sent);
        recorded.record(41, &[None, None, None]);
        assert_eq!([recorded.first_tick, recorded.last_tick()], [40, 41]);
        for seat in 0..3 {
            let back = recorded.frame(40, seat);
            match sent[seat as usize] {
                None => assert!(back.is_none(), "seat {seat} sent nothing"),
                Some(given) => same(back, given, &format!("seat {seat}")),
            }
        }

        assert!(recorded.frame(41, 0).is_none(), "a tick of no frames");
        assert!(recorded.frame(42, 0).is_none(), "a tick not yet stepped");
        assert!(recorded.frame(39, 0).is_none(), "a tick before the log");
        assert!(
            recorded.frame(40, 3).is_none(),
            "a seat the match does not have"
        );
    }

    #[test]
    fn the_log_comes_back_from_bytes_field_for_field() {
        let mut recorded = log_of_three();
        let sent = [
            Some(InputFrame::new(
                0,
                40,
                Vec2i::new(127, -127),
                InputFrame::SHOVE | InputFrame::JUMP,
                65535,
            )),
            None,
            Some(InputFrame::new(2, 40, Vec2i::new(-3, 9), 0xFF, -12)),
        ];
        recorded.record(40, &sent);
        recorded.record(41, &[None, None, None]);
        let back = InputLog::from_bytes(&recorded.to_bytes()).expect("a log");
        assert_eq!(back.match_seed, 1701, "the header");
        assert_eq!(back.seats, 3, "the header");
        assert_eq!(back.data_hash, "hash", "the header");
        assert_eq!([back.first_tick, back.last_tick()], [40, 41], "the header");
        for tick in [40, 41] {
            for seat in 0..3 {
                let came = recorded.frame(tick, seat);
                let read = back.frame(tick, seat);
                match came {
                    None => assert!(read.is_none(), "tick {tick} seat {seat} sent nothing"),
                    Some(came) => same(read, came, &format!("tick {tick} seat {seat}")),
                }
            }
        }

        let cut = &recorded.to_bytes()[..20];
        assert!(InputLog::from_bytes(cut).is_none(), "a log cut short");
    }

    #[test]
    fn a_replay_source_plays_its_seat_back() {
        let mut recorded = log_of_three();
        let frame = InputFrame::new(1, 40, Vec2i::new(3, 4), InputFrame::BRACE, 7);
        recorded.record(40, &[None, Some(frame), None]);
        let log = Arc::new(recorded);
        let mut sources = log.replay_sources();
        assert_eq!(sources.len(), 3);
        assert_eq!(sources[1].next_frame(40), Some(frame));
        assert_eq!(sources[0].next_frame(40), None);
        assert_eq!(sources[1].next_frame(41), None);
    }
}
