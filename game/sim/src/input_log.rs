//! Every frame a match was stepped with, as received, tick by tick — with the seed and the data
//! hash it was played under, so a replay refuses changed numbers. Held as each seat's runs of
//! ticks whose frames came alike, each run only what changed from the one before, in bytes
//! (`SeatRuns`): a match has no cap, and a crowd's frames a row a seat a tick ran to hundreds of
//! MB. Frame() makes the frame again, field for field as it came.
//!
//! Ported from the C# `InputLog.cs`; the runs (format 3) are the port's own.

use crate::byte_cursor::ByteCursor;
use crate::input_frame::InputFrame;
use crate::input_source::InputSource;
use crate::match_config::DataFields;
use crate::match_config::MatchConfig;
use crate::replay_input_source::ReplayInputSource;
use crate::vec2i::Vec2i;
use std::sync::Arc;

/// A seat's frame as the log keeps it: whether one came, then its seat, its tick less the tick it
/// was stepped on, its move's x and y, buttons and look yaw. A tick with no frame is all zeros.
type Row = [i32; InputLog::FIELD_COUNT as usize];

const NO_ROW: Row = [0; InputLog::FIELD_COUNT as usize];

/// Where reading a seat's runs may start without reading them from the first: a mark every
/// `MARK_EVERY` runs, with the run its bytes start and the row before it.
#[derive(Clone, Debug)]
struct Mark {
    at: usize,
    from: i32,
    before_from: i32,
    before: Row,
}

/// A seat's runs in bytes, each run: a byte of the fields that changed, its top bit set where the
/// run starts a tick after the last; else how many ticks after it starts (a zigzag varint); then
/// each changed field's change (zigzag varints).
#[derive(Clone, Debug, Default)]
struct SeatRuns {
    bytes: Vec<u8>,
    marks: Vec<Mark>,
    runs: usize,
    last_from: i32,
    last: Row,
}

impl SeatRuns {
    const MARK_EVERY: usize = 32;

    /// The top bit of a run's first byte: it starts a tick after the last.
    const NEXT_TICK: u8 = 0x80;

    /// A run from the log's `from`-th tick on, of a row; nothing when it is the last run's row.
    fn push(&mut self, from: i32, row: Row) {
        if self.runs > 0 && row == self.last {
            return;
        }

        if self.runs.is_multiple_of(Self::MARK_EVERY) {
            self.marks.push(Mark {
                at: self.bytes.len(),
                from,
                before_from: self.last_from,
                before: self.last,
            });
        }

        let gap = from - self.last_from;
        let mut changed = if gap == 1 { Self::NEXT_TICK } else { 0 };
        for (field, (now, was)) in row.iter().zip(&self.last).enumerate() {
            if now != was {
                changed |= 1 << field;
            }
        }

        self.bytes.push(changed);
        if gap != 1 {
            put_varint(&mut self.bytes, i64::from(gap));
        }

        for (now, was) in row.iter().zip(&self.last) {
            if now != was {
                put_varint(&mut self.bytes, i64::from(now.wrapping_sub(*was)));
            }
        }

        self.runs += 1;
        self.last_from = from;
        self.last = row;
    }

    /// The run at `at` read over the one before it: where it starts and its row, and where the
    /// next starts in the bytes; `None` for bytes that do not decode.
    fn read(bytes: &[u8], at: usize, from: i32, row: Row) -> Option<(i32, Row, usize)> {
        let mut at = at;
        let first = *bytes.get(at)?;
        at += 1;
        let gap = if first & Self::NEXT_TICK != 0 {
            1
        } else {
            varint(bytes, &mut at)?
        };
        let changed = first & !Self::NEXT_TICK;
        if changed >> InputLog::FIELD_COUNT != 0 {
            return None;
        }

        let mut now = row;
        for (field, slot) in now.iter_mut().enumerate() {
            if changed & (1 << field) != 0 {
                *slot = slot.wrapping_add(i32::try_from(varint(bytes, &mut at)?).ok()?);
            }
        }

        let from = i32::try_from(i64::from(from) + gap).ok()?;
        Some((from, now, at))
    }

    /// The row on the log's `index`-th tick: the last run started by then, read from the mark
    /// before it.
    fn row(&self, index: i32) -> Row {
        let marked = self.marks.partition_point(|mark| mark.from <= index);
        if marked == 0 {
            return NO_ROW;
        }

        let mark = &self.marks[marked - 1];
        let (mut at, mut from, mut row) = (mark.at, mark.before_from, mark.before);
        while at < self.bytes.len() {
            let Some((next, now, after)) = Self::read(&self.bytes, at, from, row) else {
                break;
            };
            if next > index {
                break;
            }

            (at, from, row) = (after, next, now);
        }

        row
    }

    /// A seat's runs as format 3 writes them, `count` ticks long, read back run by run, so
    /// every mark is made again; `None` where they do not add up.
    fn of_bytes(bytes: &[u8], runs: i64, count: i32) -> Option<SeatRuns> {
        let mut seat = SeatRuns::default();
        let (mut at, mut from, mut row) = (0, 0, NO_ROW);
        for run in 0..runs {
            let (next, now, after) = Self::read(bytes, at, from, row)?;
            let starts = if run == 0 { next == 0 } else { next > from };
            if !starts || next >= count || (run > 0 && now == row) {
                return None;
            }

            seat.push(next, now);
            (at, from, row) = (after, next, now);
        }

        (at == bytes.len() && (runs > 0) == (count > 0)).then_some(seat)
    }
}

/// Every frame a match was stepped with, as received, tick by tick — with the seed and the data hash it was played under, so a replay refuses changed numbers. Held as each seat's runs of frames that came alike, never as frame objects. Frame() makes the frame again, field for field as it came.
#[derive(Clone, Debug)]
pub struct InputLog {
    pub match_seed: i64,
    pub seats: i32,
    pub data_hash: String,
    pub first_tick: i32,
    seat_runs: Vec<SeatRuns>,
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

    /// 3 from when the frames were written as runs (ADR 0062); 2 from when the data hash took in
    /// the sea and the grid (ADR 0057). 1 and 2, a row a seat a tick, still read.
    pub const FORMAT: i32 = 3;

    /// A log of config's match from a tick, under its data's hash as a warmer kept it ahead (MatchConfig.KeptDataHash); config may be `None` for a log about to be filled from bytes (FromBytes).
    /// C# defaults: fromTick = 0.
    pub fn new(config: Option<&MatchConfig>, from_tick: i32) -> Self {
        let mut log = InputLog {
            match_seed: 0,
            seats: 0,
            data_hash: String::new(),
            first_tick: from_tick,
            seat_runs: Vec::new(),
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

    /// The log as bytes: Magic, Format, the seed, the seats, the data hash, the first tick and the
    /// tick count, then the frames: from format 3 each seat's run count and its runs' bytes
    /// (`SeatRuns`), before it a row a seat a tick. A log read from an older format is written in
    /// its own.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut written = ByteCursor::new();
        written.put_bytes(Self::MAGIC.as_bytes());
        written.put_s32(self.format);
        written.put_s64(self.match_seed);
        written.put_s32(self.seats);
        written.put_string(&self.data_hash);
        written.put_s32(self.first_tick);
        written.put_s32(self.count);
        if self.format >= 3 {
            for seat in 0..self.seats as usize {
                let runs = self.seat_runs.get(seat).cloned().unwrap_or_default();
                written.put_s32(runs.runs as i32);
                written.put_bytes(&runs.bytes);
            }
        } else {
            written.put_bytes(&self.rows());
        }

        written.bytes()
    }

    /// Formats 1 and 2's frames: a row of FieldCount little-endian integers a seat a tick, the
    /// tick as it came.
    fn rows(&self) -> Vec<u8> {
        let mut out =
            Vec::with_capacity((self.count * self.seats * Self::FIELD_COUNT * 4) as usize);
        for index in 0..self.count {
            for seat in 0..self.seats {
                let mut row = self.row(index, seat);
                if row[0] != 0 {
                    row[2] = row[2].wrapping_add(self.first_tick + index);
                }
                for field in row {
                    out.extend_from_slice(&field.to_le_bytes());
                }
            }
        }

        out
    }

    /// The log some bytes hold, as ToBytes wrote it; null for a buffer cut short, garbled, or of another layout.
    pub fn from_bytes(bytes: &[u8]) -> Option<InputLog> {
        let mut read = ByteCursor::from_bytes(bytes);
        if read.bytes_next() != Self::MAGIC.as_bytes() {
            return None;
        }

        let format = read.s32();
        if !(1..=Self::FORMAT).contains(&format) {
            return None;
        }

        let seed_value = read.s64();
        let seat_count = read.s32();
        let hash = read.string();
        let from_tick = read.s32();
        let count = read.s32();
        if !read.ok || seat_count < 1 || count < 0 || from_tick < 0 {
            return None;
        }

        let mut log = InputLog::new(None, from_tick);
        log.match_seed = seed_value;
        log.seats = seat_count;
        log.data_hash = hash;
        log.format = format;
        if format >= 3 {
            for _ in 0..seat_count {
                let runs = read.s32();
                let bytes = read.bytes_next();
                if !read.ok || runs < 0 {
                    return None;
                }

                log.seat_runs
                    .push(SeatRuns::of_bytes(&bytes, i64::from(runs), count)?);
            }

            log.count = count;
        } else {
            let rows = read.bytes_next();
            if !read.ok {
                return None;
            }

            log.read_rows(&rows, count)?;
        }

        read.at_end().then_some(log)
    }

    /// Formats 1 and 2's rows into the log, `count` ticks of every seat.
    fn read_rows(&mut self, frames: &[u8], count: i32) -> Option<()> {
        let width = i64::from(self.seats) * i64::from(Self::FIELD_COUNT);
        if frames.len() as i64 != i64::from(count) * width * 4 {
            return None;
        }

        let numbers: Vec<i32> = frames
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bits| i32::from_le_bytes(*bits))
            .collect();
        for (index, tick_rows) in numbers.chunks(width as usize).enumerate() {
            let rows: Vec<Option<InputFrame>> = tick_rows
                .as_chunks::<{ InputLog::FIELD_COUNT as usize }>()
                .0
                .iter()
                .map(|row| {
                    (row[0] != 0).then(|| {
                        InputFrame::new(row[1], row[2], Vec2i::new(row[3], row[4]), row[5], row[6])
                    })
                })
                .collect();
            self.record(self.first_tick + index as i32, &rows);
        }

        Some(())
    }

    pub fn record(&mut self, tick: i32, frames: &[Option<InputFrame>]) {
        if tick != self.first_tick + self.count {
            panic!("the log records ticks in order");
        }

        if self.seat_runs.len() < self.seats as usize {
            self.seat_runs
                .resize_with(self.seats as usize, SeatRuns::default);
        }

        for seat in 0..self.seats as usize {
            let row = match frames.get(seat).copied().flatten() {
                None => NO_ROW,
                Some(frame) => [
                    1,
                    frame.seat,
                    frame.tick.wrapping_sub(tick),
                    frame.move_.x,
                    frame.move_.y,
                    frame.buttons,
                    frame.look_yaw,
                ],
            };
            self.seat_runs[seat].push(self.count, row);
        }

        self.count += 1;
    }

    /// A seat's row on the log's `index`-th tick, its tick as an offset; all zeros for none.
    fn row(&self, index: i32, seat: i32) -> Row {
        self.seat_runs
            .get(seat as usize)
            .map_or(NO_ROW, |runs| runs.row(index))
    }

    /// The frame a seat sent on a tick, or null.
    pub fn frame(&self, tick: i32, seat: i32) -> Option<InputFrame> {
        let index = tick - self.first_tick;
        if index < 0 || index >= self.count || seat < 0 || seat >= self.seats {
            return None;
        }

        let row = self.row(index, seat);
        if row[0] == 0 {
            return None;
        }

        Some(InputFrame::new(
            row[1],
            row[2].wrapping_add(tick),
            Vec2i::new(row[3], row[4]),
            row[5],
            row[6],
        ))
    }

    pub fn last_tick(&self) -> i32 {
        self.first_tick + self.count - 1
    }

    /// How many runs of alike frames the log keeps, over every seat.
    pub fn run_count(&self) -> usize {
        self.seat_runs.iter().map(|runs| runs.runs).sum()
    }

    /// The bytes its frames take, as kept and as written in format 3.
    pub fn frame_bytes(&self) -> usize {
        self.seat_runs.iter().map(|runs| runs.bytes.len()).sum()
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

/// A whole number as a zigzag LEB128 varint: seven bits a byte, the smallest first.
fn put_varint(out: &mut Vec<u8>, value: i64) {
    let mut bits = ((value << 1) ^ (value >> 63)) as u64;
    while bits >= 0x80 {
        out.push((bits as u8) | 0x80);
        bits >>= 7;
    }

    out.push(bits as u8);
}

/// The varint at `at`, which it moves past; `None` for one cut short or too long.
fn varint(bytes: &[u8], at: &mut usize) -> Option<i64> {
    let mut bits: u64 = 0;
    for shift in (0..64).step_by(7) {
        let byte = *bytes.get(*at)?;
        *at += 1;
        bits |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some((bits >> 1) as i64 ^ -((bits & 1) as i64));
        }
    }

    None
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

    /// A seat walking one way for a while, then standing, then gone: a run each.
    fn walked() -> InputLog {
        let mut log = log_of_three();
        for tick in 40..340 {
            let walk = InputFrame::new(0, tick, Vec2i::new(0, 127), 0, 100);
            let stand = InputFrame::new(1, tick, Vec2i::ZERO, InputFrame::BRACE, 200);
            let late = InputFrame::new(2, tick - 1, Vec2i::new(-5, 9), 0, tick % 3);
            let frames = [
                Some(walk),
                (tick < 200).then_some(stand),
                (tick % 2 == 0).then_some(late),
            ];
            log.record(tick, &frames);
        }

        log
    }

    #[test]
    fn frames_alike_are_kept_as_one_run() {
        let log = walked();
        // Seat 0 one run, seat 1 two, seat 2 a run a tick.
        assert_eq!(log.run_count(), 1 + 2 + 300);
        let bytes = log.to_bytes();
        let back = InputLog::from_bytes(&bytes).expect("a log");
        assert_eq!(back.run_count(), log.run_count());
        for tick in 38..342 {
            for seat in 0..3 {
                assert_eq!(
                    back.frame(tick, seat),
                    log.frame(tick, seat),
                    "{tick} {seat}"
                );
            }
        }

        let rows = 300 * 3 * InputLog::FIELD_COUNT as usize * 4;
        assert!(
            bytes.len() * 4 < rows,
            "{} bytes for {rows} in rows",
            bytes.len()
        );
    }

    #[test]
    fn a_log_of_rows_still_reads_and_writes_as_it_was() {
        let log = walked();
        for format in [1, 2] {
            let mut old = log.clone();
            old.format = format;
            let bytes = old.to_bytes();
            let back = InputLog::from_bytes(&bytes).expect("a log of rows");
            assert_eq!(back.format, format);
            assert_eq!(back.to_bytes(), bytes, "format {format} written as it came");
            for tick in 40..340 {
                for seat in 0..3 {
                    assert_eq!(
                        back.frame(tick, seat),
                        log.frame(tick, seat),
                        "{tick} {seat}"
                    );
                }
            }
        }
    }

    #[test]
    fn runs_that_do_not_add_up_are_refused() {
        let log = walked();
        let bytes = log.to_bytes();
        assert!(
            InputLog::from_bytes(&bytes[..bytes.len() - 1]).is_none(),
            "a log cut short"
        );
        let mut short = log.clone();
        short.count -= 1;
        assert!(
            InputLog::from_bytes(&short.to_bytes()).is_none(),
            "runs past the log's ticks"
        );
    }
}
