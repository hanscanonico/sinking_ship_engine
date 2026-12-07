//! The GPU's time, pass by pass (ADR 0050): timestamp queries written round every pass, every
//! step of the frame and the dispatches and draws inside some passes, resolved at the end of a
//! frame into a buffer read back a few frames later, never waiting for the GPU.
//!
//! Off unless `SHOAL_PROFILE` holds `gpu` (`SHOAL_PROFILE=gpu`, or `gpu,passes` and the like):
//! then the device is asked for timestamp queries, and every 60 frames read the averages are
//! printed, a line per pass sorted by cost. Off, no query is made and a pass's
//! `timestamp_writes` is `None`, as before. Without the features (the noop backend, a GPU that
//! has none) it says so once and stays off.
//!
//! What is timed:
//! - a **pass**: every render and compute pass, from its own `timestamp_writes`;
//! - a **step**: one of a frame's steps (ADR 0018's `record::Pass`, the tail, the overlay),
//!   from timestamps written on its encoder before and after it
//!   (`TIMESTAMP_QUERY_INSIDE_ENCODERS`). What it holds outside its passes is the barriers,
//!   the copies and wgpu's own work between passes: the check of the indirect draws' arguments
//!   (a compute dispatch before each pass that multi-draws, ADR 0047) is there;
//! - a **part** of a pass: the dispatches of a compute pass, the items, the people, the sea,
//!   the sky of a render pass, from timestamps written inside it
//!   (`TIMESTAMP_QUERY_INSIDE_PASSES`). Work inside a pass overlaps, so a part's time is where
//!   the GPU's progress stood, not that part's work alone.
//!
//! The room probe's capture (`Renderer::refresh_room_probe`) is timed with the frame drawn
//! after it and reported apart, its steps only.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

/// Queries a frame may write; more are not timed (said once).
const CAPACITY: u32 = 2048;
/// Frames in flight: a frame's results are read back while the next ones are drawn.
const SLOTS: usize = 4;
/// Frames read before the averages are printed.
const PRINT_EVERY: u32 = 60;

/// What `SHOAL_PROFILE` asks for: its value is a list of words split by commas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Profile {
    /// The CPU's phases every 60th frame (`shoal prepare`, `shoal encode`): any word but `gpu`.
    pub encode: bool,
    /// Every 60th frame recorded a pass at a time (`passes`).
    pub passes: bool,
    /// The GPU's timestamps (`gpu`).
    pub gpu: bool,
}

impl Profile {
    pub(crate) fn parse(value: Option<&str>) -> Profile {
        let mut p = Profile::default();
        for word in value.into_iter().flat_map(|v| v.split(',')).map(str::trim) {
            match word {
                "gpu" => p.gpu = true,
                "passes" => {
                    p.passes = true;
                    p.encode = true;
                }
                _ => p.encode = true,
            }
        }
        p
    }

    pub(crate) fn from_env() -> Profile {
        let v = std::env::var_os("SHOAL_PROFILE");
        Profile::parse(v.as_ref().map(|v| v.to_string_lossy()).as_deref())
    }
}

/// The features GPU timing asks of a device whose adapter offers `offered`
/// (`GpuContext::new` asks them when `SHOAL_PROFILE` holds `gpu`).
pub fn timing_features(offered: wgpu::Features) -> wgpu::Features {
    offered
        & (wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
            | wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES)
}

/// Whether `SHOAL_PROFILE` asks for the GPU's times.
pub(crate) fn wanted() -> bool {
    Profile::from_env().gpu
}

/// What a timed stretch is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Kind {
    Pass,
    Step,
    Part,
}

/// A timed stretch: its label and the queries at its two ends.
#[derive(Clone, Copy, Debug)]
struct Span {
    label: &'static str,
    kind: Kind,
    /// Stamped for the room probe (`GpuTimer::set_probe`), not the frame's own view.
    probe: bool,
    begin: u32,
    end: u32,
}

/// What a stretch's times are summed under: its kind, whether it is the probe's, its label.
type Key = (Kind, bool, &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Free,
    /// Resolved in the frame's last command buffer, not yet submitted.
    Resolved,
    /// Submitted and asked to map.
    Mapping,
}

struct Slot {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    state: State,
    spans: Vec<Span>,
    used: u32,
    frame: u64,
    /// 0 waiting, 1 mapped, 2 failed: set by the map's callback.
    mapped: Arc<AtomicU8>,
}

/// The averages of the last frames read (`Renderer::gpu_summary`), in ms a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GpuSummary {
    /// Frames averaged.
    pub frames: u32,
    /// From a frame's first timestamp to its last.
    pub span_ms: f64,
    /// The time inside any pass or step: the GPU at work on the frame.
    pub busy_ms: f64,
    /// From one frame's first timestamp to the next's, where both were read (0 when none were).
    pub period_ms: f64,
    /// The passes' times summed.
    pub passes_ms: f64,
}

/// Sums over the frames read since the last print.
#[derive(Default)]
struct Sums {
    frames: u32,
    span: f64,
    busy: f64,
    passes: f64,
    period: f64,
    periods: u32,
    queries: u64,
    /// Each key's ms, times seen, and for a step its ms outside its passes.
    each: BTreeMap<Key, (f64, u32, f64)>,
}

/// The GPU timer (ADR 0050). Its stamps are taken from `&self` on any recording thread; a
/// frame is opened, closed and read from `&mut self` on the renderer's.
pub struct GpuTimer {
    /// Wanted (`SHOAL_PROFILE=gpu` or `Renderer::set_gpu_timing`) and offered.
    on: bool,
    encoders: bool,
    passes: bool,
    /// ns a tick.
    period: f64,
    slots: Vec<Slot>,
    /// The slot the frame being recorded writes into.
    open: Option<usize>,
    next: AtomicU32,
    spans: Mutex<Vec<Span>>,
    overflowed: AtomicBool,
    /// Stamps now are the room probe's.
    probe: AtomicBool,
    told_overflow: bool,
    /// Queries the last frame closed wrote.
    last_used: u32,
    frames: u64,
    skipped: u64,
    /// The last frame read and its first timestamp, for the time from one frame to the next.
    last_first: Option<(u64, u64)>,
    sums: Sums,
    summary: Option<GpuSummary>,
}

/// The query a step begun on an encoder ends on.
#[must_use]
pub(crate) struct StepEnd(u32);

/// Stretches inside a pass, each from the last mark (`GpuTimer::laps`).
pub(crate) struct Laps<'a> {
    timer: &'a GpuTimer,
    last: Option<u32>,
}

/// A pass a timestamp can be written inside.
pub(crate) trait Stamp {
    fn stamp(&mut self, set: &wgpu::QuerySet, index: u32);
}

impl Stamp for wgpu::RenderPass<'_> {
    fn stamp(&mut self, set: &wgpu::QuerySet, index: u32) {
        self.write_timestamp(set, index);
    }
}

impl Stamp for wgpu::ComputePass<'_> {
    fn stamp(&mut self, set: &wgpu::QuerySet, index: u32) {
        self.write_timestamp(set, index);
    }
}

impl Laps<'_> {
    /// The stretch since the last mark (or the start) is `label`'s.
    pub(crate) fn lap(&mut self, pass: &mut impl Stamp, label: &'static str) {
        let Some(last) = self.last else {
            return;
        };
        let Some((set, i)) = self.timer.take(1) else {
            self.last = None;
            return;
        };
        pass.stamp(set, i);
        self.timer.push(Span {
            label,
            kind: Kind::Part,
            probe: false,
            begin: last,
            end: i,
        });
        self.last = Some(i);
    }
}

impl GpuTimer {
    /// A timer for `device`, on when `wanted` and the device has timestamp queries.
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue, wanted: bool) -> GpuTimer {
        let f = device.features();
        let on = wanted && f.contains(wgpu::Features::TIMESTAMP_QUERY);
        if wanted && !on {
            eprintln!(
                "shoal gpu: this device was not given timestamp queries (TIMESTAMP_QUERY): no GPU times"
            );
        }
        let encoders = on && f.contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
        let passes = on && f.contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES);
        let slots = if on {
            (0..SLOTS).map(|_| Slot::new(device)).collect()
        } else {
            Vec::new()
        };
        if on {
            eprintln!(
                "shoal gpu: timestamps on: passes{}{}; {} ns a tick",
                if encoders { ", steps" } else { "" },
                if passes { ", parts of passes" } else { "" },
                queue.get_timestamp_period()
            );
        }
        GpuTimer {
            on,
            encoders,
            passes,
            period: f64::from(queue.get_timestamp_period()),
            slots,
            open: None,
            next: AtomicU32::new(0),
            spans: Mutex::new(Vec::new()),
            overflowed: AtomicBool::new(false),
            probe: AtomicBool::new(false),
            told_overflow: false,
            last_used: 0,
            frames: 0,
            skipped: 0,
            last_first: None,
            sums: Sums::default(),
            summary: None,
        }
    }

    /// Whether the GPU is timed.
    pub(crate) fn on(&self) -> bool {
        self.on
    }

    /// Queries the last frame closed wrote.
    pub(crate) fn last_used(&self) -> u32 {
        self.last_used
    }

    /// The averages printed last.
    pub(crate) fn summary(&self) -> Option<GpuSummary> {
        self.summary
    }

    /// Whether what is stamped from now is the room probe's capture (reported apart).
    pub(crate) fn set_probe(&self, on: bool) {
        self.probe.store(on, Ordering::Relaxed);
    }

    /// `n` queries of the open frame's set, or none (no frame open, or too many).
    fn take(&self, n: u32) -> Option<(&wgpu::QuerySet, u32)> {
        let slot = self.open?;
        let i = self.next.fetch_add(n, Ordering::Relaxed);
        if i + n > CAPACITY {
            self.overflowed.store(true, Ordering::Relaxed);
            return None;
        }
        Some((&self.slots[slot].set, i))
    }

    fn push(&self, mut span: Span) {
        span.probe = self.probe.load(Ordering::Relaxed);
        self.spans
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(span);
    }

    fn pair(&self, label: &'static str, kind: Kind) -> Option<(&wgpu::QuerySet, u32)> {
        let (set, i) = self.take(2)?;
        self.push(Span {
            label,
            kind,
            probe: false,
            begin: i,
            end: i + 1,
        });
        Some((set, i))
    }

    /// A render pass's `timestamp_writes`, timing it as `label`.
    pub(crate) fn render(
        &self,
        label: &'static str,
    ) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let (set, i) = self.pair(label, Kind::Pass)?;
        Some(wgpu::RenderPassTimestampWrites {
            query_set: set,
            beginning_of_pass_write_index: Some(i),
            end_of_pass_write_index: Some(i + 1),
        })
    }

    /// A compute pass's `timestamp_writes`, timing it as `label`.
    pub(crate) fn compute(
        &self,
        label: &'static str,
    ) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        let (set, i) = self.pair(label, Kind::Pass)?;
        Some(wgpu::ComputePassTimestampWrites {
            query_set: set,
            beginning_of_pass_write_index: Some(i),
            end_of_pass_write_index: Some(i + 1),
        })
    }

    /// `f`'s commands on `enc`, timed as the step `label` when timestamps may be written on
    /// encoders.
    pub(crate) fn step<R>(
        &self,
        enc: &mut wgpu::CommandEncoder,
        label: &'static str,
        f: impl FnOnce(&mut wgpu::CommandEncoder) -> R,
    ) -> R {
        let end = self.begin_step(enc, label);
        let r = f(enc);
        self.end_step(enc, end);
        r
    }

    /// The start of the step `label` on `enc`, for [`GpuTimer::end_step`] (where `step`'s
    /// closure would borrow too much).
    pub(crate) fn begin_step(
        &self,
        enc: &mut wgpu::CommandEncoder,
        label: &'static str,
    ) -> Option<StepEnd> {
        if !self.encoders {
            return None;
        }
        let (set, i) = self.pair(label, Kind::Step)?;
        enc.write_timestamp(set, i);
        Some(StepEnd(i + 1))
    }

    /// The end of a step begun on `enc`.
    pub(crate) fn end_step(&self, enc: &mut wgpu::CommandEncoder, end: Option<StepEnd>) {
        if let (Some(StepEnd(i)), Some(k)) = (end, self.open) {
            enc.write_timestamp(&self.slots[k].set, i);
        }
    }

    /// Marks in `pass` from here, each timing the stretch since the last (`Laps::lap`), when
    /// timestamps may be written inside passes.
    pub(crate) fn laps(&self, pass: &mut impl Stamp) -> Laps<'_> {
        let mut laps = Laps {
            timer: self,
            last: None,
        };
        if self.passes {
            if let Some((set, i)) = self.take(1) {
                pass.stamp(set, i);
                laps.last = Some(i);
            }
        }
        laps
    }

    /// Starts timing a frame (nothing when one is open already, or when every slot is still
    /// in flight: that frame is not timed). Reads first whatever earlier frames the GPU has
    /// finished, without waiting.
    pub(crate) fn open(&mut self, device: &wgpu::Device) {
        if !self.on || self.open.is_some() {
            return;
        }
        self.collect(device);
        match self.slots.iter().position(|s| s.state == State::Free) {
            Some(k) => {
                self.open = Some(k);
                self.next.store(0, Ordering::Relaxed);
                self.spans.lock().unwrap_or_else(|e| e.into_inner()).clear();
            }
            None => {
                // Its number is taken all the same: the frames on either side are not
                // one after the other.
                self.skipped += 1;
                self.frames += 1;
            }
        }
    }

    /// Ends the open frame: a command buffer resolving its queries, to submit after the
    /// frame's own, then [`GpuTimer::submitted`].
    pub(crate) fn close(&mut self, device: &wgpu::Device) -> Option<wgpu::CommandBuffer> {
        let k = self.open.take()?;
        self.set_probe(false);
        let used = self.next.load(Ordering::Relaxed).min(CAPACITY);
        self.last_used = used;
        let spans = std::mem::take(&mut *self.spans.lock().unwrap_or_else(|e| e.into_inner()));
        if self.overflowed.swap(false, Ordering::Relaxed) && !self.told_overflow {
            eprintln!(
                "shoal gpu: a frame wanted more than {CAPACITY} timestamps; the rest were not timed"
            );
            self.told_overflow = true;
        }
        if used == 0 || spans.is_empty() {
            return None;
        }
        let slot = &mut self.slots[k];
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("gpu times"),
        });
        enc.resolve_query_set(&slot.set, 0..used, &slot.resolve, 0);
        enc.copy_buffer_to_buffer(&slot.resolve, 0, &slot.read, 0, u64::from(used) * 8);
        slot.state = State::Resolved;
        slot.spans = spans;
        slot.used = used;
        slot.frame = self.frames;
        self.frames += 1;
        Some(enc.finish())
    }

    /// After the closing command buffer was submitted: its read-back is asked to map.
    pub(crate) fn submitted(&mut self) {
        for slot in &mut self.slots {
            if slot.state == State::Resolved {
                slot.state = State::Mapping;
                slot.mapped.store(0, Ordering::Relaxed);
                let mapped = Arc::clone(&slot.mapped);
                slot.read
                    .map_async(wgpu::MapMode::Read, ..u64::from(slot.used) * 8, move |r| {
                        mapped.store(if r.is_ok() { 1 } else { 2 }, Ordering::Release)
                    });
            }
        }
    }

    /// Reads every frame the GPU has finished, oldest first, without waiting.
    fn collect(&mut self, device: &wgpu::Device) {
        if !self.slots.iter().any(|s| s.state == State::Mapping) {
            return;
        }
        let _ = device.poll(wgpu::PollType::Poll);
        let mut done: Vec<usize> = (0..self.slots.len())
            .filter(|&k| {
                self.slots[k].state == State::Mapping
                    && self.slots[k].mapped.load(Ordering::Acquire) != 0
            })
            .collect();
        done.sort_by_key(|&k| self.slots[k].frame);
        for k in done {
            let slot = &mut self.slots[k];
            let ok = slot.mapped.load(Ordering::Acquire) == 1;
            let ticks: Option<Vec<u64>> = if ok {
                let read = slot
                    .read
                    .get_mapped_range(..u64::from(slot.used) * 8)
                    .ok()
                    .map(|m| {
                        m.as_chunks::<8>()
                            .0
                            .iter()
                            .map(|c| u64::from_le_bytes(*c))
                            .collect()
                    });
                slot.read.unmap();
                read
            } else {
                None
            };
            slot.state = State::Free;
            let spans = std::mem::take(&mut slot.spans);
            let frame = slot.frame;
            if let Some(ticks) = ticks {
                self.digest(&ticks, &spans, frame);
            }
        }
    }

    /// Adds a frame's times to the sums; prints and starts again every `PRINT_EVERY` frames.
    fn digest(&mut self, ticks: &[u64], spans: &[Span], frame: u64) {
        let Some(f) = frame_times(ticks, spans, self.period) else {
            return;
        };
        let s = &mut self.sums;
        s.frames += 1;
        s.span += f.span;
        s.busy += f.busy;
        s.passes += f.passes;
        s.queries += ticks.len() as u64;
        if let Some((last, first)) = self.last_first {
            if last + 1 == frame && f.first >= first {
                s.period += (f.first - first) as f64 * self.period * 1e-6;
                s.periods += 1;
            }
        }
        self.last_first = Some((frame, f.first));
        for (key, ms, outside) in f.each {
            let e = s.each.entry(key).or_default();
            e.0 += ms;
            e.1 += 1;
            e.2 += outside;
        }
        if s.frames >= PRINT_EVERY {
            let sums = std::mem::take(&mut self.sums);
            let (summary, text) = report(&sums, self.skipped);
            self.summary = Some(summary);
            eprintln!("{text}");
        }
    }
}

impl Slot {
    fn new(device: &wgpu::Device) -> Slot {
        let buffer = |label, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: u64::from(CAPACITY) * 8,
                usage,
                mapped_at_creation: false,
            })
        };
        Slot {
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("gpu times"),
                ty: wgpu::QueryType::Timestamp,
                count: CAPACITY,
            }),
            resolve: buffer(
                "gpu times resolved",
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            read: buffer(
                "gpu times read",
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            ),
            state: State::Free,
            spans: Vec::new(),
            used: 0,
            frame: 0,
            mapped: Arc::new(AtomicU8::new(0)),
        }
    }
}

/// One frame's times, in ms.
struct FrameTimes {
    /// Its first timestamp, in ticks.
    first: u64,
    span: f64,
    busy: f64,
    passes: f64,
    /// Each stretch: its key, its ms, and for a step its ms outside its passes.
    each: Vec<(Key, f64, f64)>,
}

/// A frame's stretches timed from its resolved `ticks` (`period` ns a tick); `None` when none
/// could be (no stretch whose stamps were written in order).
fn frame_times(ticks: &[u64], spans: &[Span], period: f64) -> Option<FrameTimes> {
    let ms = |a: u64, b: u64| (b - a) as f64 * period * 1e-6;
    // Stretches whose stamps were written and in order (a query never written reads 0).
    let good: Vec<(Span, u64, u64)> = spans
        .iter()
        .filter_map(|s| {
            let (a, b) = (*ticks.get(s.begin as usize)?, *ticks.get(s.end as usize)?);
            (a > 0 && b >= a).then_some((*s, a, b))
        })
        .collect();
    let first = good.iter().map(|g| g.1).min()?;
    let last = good.iter().map(|g| g.2).max()?;
    // The GPU at work: the passes' and steps' stretches joined where they overlap.
    let mut outer: Vec<(u64, u64)> = good
        .iter()
        .filter(|g| g.0.kind != Kind::Part)
        .map(|g| (g.1, g.2))
        .collect();
    outer.sort_unstable();
    let mut busy = 0.0;
    let mut run: Option<(u64, u64)> = None;
    for (a, b) in outer {
        run = match run {
            Some((ra, rb)) if a <= rb => Some((ra, rb.max(b))),
            Some((ra, rb)) => {
                busy += ms(ra, rb);
                Some((a, b))
            }
            None => Some((a, b)),
        };
    }
    if let Some((ra, rb)) = run {
        busy += ms(ra, rb);
    }
    let passes: Vec<(u64, u64)> = good
        .iter()
        .filter(|g| g.0.kind == Kind::Pass)
        .map(|g| (g.1, g.2))
        .collect();
    let each = good
        .iter()
        .map(|(s, a, b)| {
            let t = ms(*a, *b);
            let outside = if s.kind == Kind::Step {
                let inside: f64 = passes
                    .iter()
                    .filter(|(pa, pb)| pa >= a && pb <= b)
                    .map(|(pa, pb)| ms(*pa, *pb))
                    .sum();
                (t - inside).max(0.0)
            } else {
                0.0
            };
            ((s.kind, s.probe, s.label), t, outside)
        })
        .collect();
    Some(FrameTimes {
        first,
        span: ms(first, last),
        busy,
        passes: passes.iter().map(|(a, b)| ms(*a, *b)).sum(),
        each,
    })
}

/// The averages of `sums` and their print: a head line, then a line per pass, step and part,
/// each kind sorted by cost, then the room probe's steps.
fn report(sums: &Sums, skipped: u64) -> (GpuSummary, String) {
    let n = f64::from(sums.frames.max(1));
    let summary = GpuSummary {
        frames: sums.frames,
        span_ms: sums.span / n,
        busy_ms: sums.busy / n,
        period_ms: if sums.periods > 0 {
            sums.period / f64::from(sums.periods)
        } else {
            0.0
        },
        passes_ms: sums.passes / n,
    };
    let mut out = format!(
        "shoal gpu: {} frames, {} queries a frame: busy {:.2} ms, first to last stamp {:.2} ms, \
         frame start to next {:.2} ms (idle {:.2}); in passes {:.2} ms{}",
        sums.frames,
        sums.queries / u64::from(sums.frames.max(1)),
        summary.busy_ms,
        summary.span_ms,
        summary.period_ms,
        (summary.period_ms - summary.busy_ms).max(0.0),
        summary.passes_ms,
        if skipped > 0 {
            format!(" ({skipped} frames untimed so far: every slot in flight)")
        } else {
            String::new()
        }
    );
    for (kind, probe, head) in [
        (Kind::Pass, false, "passes (ms a frame, times a frame):"),
        (
            Kind::Step,
            false,
            "steps, stamped on the encoder (outside: in none of its passes: barriers, copies, \
             wgpu's indirect-draw checks):",
        ),
        (
            Kind::Part,
            false,
            "parts of passes (stamped inside them; work overlaps):",
        ),
        (
            Kind::Step,
            true,
            "the room probe's refreshes, averaged over every frame:",
        ),
    ] {
        let mut rows: Vec<(&'static str, f64, f64, f64)> = sums
            .each
            .iter()
            .filter(|((k, p, _), _)| *k == kind && *p == probe)
            .map(|((_, _, label), (ms, count, outside))| {
                (*label, ms / n, f64::from(*count) / n, outside / n)
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        rows.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        out.push_str(&format!("\n  {head}"));
        for (label, ms, times, outside) in rows {
            out.push_str(&format!("\n    {ms:7.3}  {label}"));
            if !(0.95..=1.05).contains(&times) {
                out.push_str(&format!(" (x{times:.1})"));
            }
            if kind == Kind::Step {
                out.push_str(&format!(", outside {outside:.3}"));
            }
        }
    }
    (summary, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_is_read_word_by_word() {
        assert_eq!(Profile::parse(None), Profile::default());
        let gpu = Profile::parse(Some("gpu"));
        assert!(gpu.gpu && !gpu.encode && !gpu.passes);
        let one = Profile::parse(Some("1"));
        assert!(one.encode && !one.gpu && !one.passes);
        let passes = Profile::parse(Some("passes"));
        assert!(passes.encode && passes.passes && !passes.gpu);
        let both = Profile::parse(Some("gpu,passes"));
        assert!(both.encode && both.passes && both.gpu);
    }

    fn span(label: &'static str, kind: Kind, begin: u32) -> Span {
        Span {
            label,
            kind,
            probe: false,
            begin,
            end: begin + 1,
        }
    }

    /// A step holding a pass: its time outside the pass is what came between; busy joins
    /// what overlaps and leaves out the gaps; a part is counted in neither.
    #[test]
    fn a_frame_is_read_from_its_stamps() {
        // 1 tick = 1 µs.
        let ticks = vec![
            1000, 5000, // step "lit": 4 ms
            2000, 4500, // pass "main" inside it: 2.5 ms
            2000, 3000, // a part of it: 1 ms
            7000, 8000, // pass "tonemap": 1 ms, after a 2 ms gap
            0, 9000, // never written: left out
        ];
        let spans = [
            span("lit", Kind::Step, 0),
            span("main", Kind::Pass, 2),
            span("main: items", Kind::Part, 4),
            span("tonemap", Kind::Pass, 6),
            span("lost", Kind::Pass, 8),
        ];
        let f = frame_times(&ticks, &spans, 1000.0).expect("times");
        assert_eq!(f.first, 1000);
        assert!((f.span - 7.0).abs() < 1e-9, "{}", f.span);
        assert!((f.busy - 5.0).abs() < 1e-9, "{}", f.busy);
        assert!((f.passes - 3.5).abs() < 1e-9, "{}", f.passes);
        let lit = f
            .each
            .iter()
            .find(|e| e.0 == (Kind::Step, false, "lit"))
            .expect("the step");
        assert!(
            (lit.1 - 4.0).abs() < 1e-9 && (lit.2 - 1.5).abs() < 1e-9,
            "{lit:?}"
        );
        assert!(!f.each.iter().any(|e| e.0 .2 == "lost"));
        assert!(frame_times(&[0, 0], &spans[..1], 1.0).is_none());
    }

    #[test]
    fn the_report_sorts_each_kind_by_cost() {
        let mut sums = Sums {
            frames: 2,
            ..Default::default()
        };
        sums.each
            .insert((Kind::Pass, false, "cheap"), (0.2, 2, 0.0));
        sums.each.insert((Kind::Pass, false, "dear"), (6.0, 4, 0.0));
        sums.each.insert((Kind::Step, false, "lit"), (8.0, 2, 1.0));
        sums.each
            .insert((Kind::Pass, true, "probe pass"), (0.5, 1, 0.0));
        sums.each
            .insert((Kind::Step, true, "probe step"), (0.6, 1, 0.1));
        let (summary, text) = report(&sums, 0);
        assert_eq!(summary.frames, 2);
        let dear = text.find("dear").expect("dear");
        let cheap = text.find("cheap").expect("cheap");
        assert!(dear < cheap, "{text}");
        assert!(text.contains("  3.000  dear (x2.0)"), "{text}");
        assert!(text.contains("  4.000  lit, outside 0.500"), "{text}");
        // The probe's passes are not printed among the frame's: its steps are, apart.
        assert!(!text.contains("probe pass"), "{text}");
        assert!(
            text.contains("  0.300  probe step (x0.5), outside 0.050"),
            "{text}"
        );
    }
}
