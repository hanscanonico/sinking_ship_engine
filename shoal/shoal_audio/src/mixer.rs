//! The mixer: a [`Controller`] the game holds and a [`Mixer`] the audio callback owns,
//! joined by two bounded channels.
//!
//! The callback never allocates, frees or locks:
//! - commands arrive through `std::sync::mpsc::sync_channel` (the array flavour, created
//!   with its whole buffer) and are drained with `try_recv` into voice slots allocated
//!   up front;
//! - a voice that ends hands its [`Clip`] back through a second bounded channel with
//!   `try_send`, so the last reference to a sound's buffer is always dropped on the
//!   game's side ([`Controller::update`]), never in the callback;
//! - neither side ever blocks on a channel, so the channels' wakers (the one place they
//!   take a lock) always find nobody waiting and stay on their atomic fast path.
//!
//! `tests/no_alloc.rs` holds the callback to zero allocations and frees with a counting
//! allocator, and `examples/bench.rs` times it.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::Arc;
use std::time::Instant;

use glam::Vec3;

use crate::clip::Clip;
use crate::limiter::Limiter;
use crate::spatial::{
    distance_gain, one_pole_coefficient, pan_gains, Listener, Spatial, OPEN_HZ, SPATIAL_WIDTH,
};

/// Frames mixed between two updates of a voice's gains, fades and filter (2.7 ms at 48 kHz);
/// gains ramp linearly across each, so nothing zips.
pub const BLOCK_FRAMES: usize = 128;

/// The shortest fade a stop is given, so a voice cut dead does not click.
pub const MIN_STOP_FADE: f32 = 0.003;

/// Where a voice is mixed. Every bus but `Master` goes through `Master`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bus {
    /// The final mix; a voice on it skips the other buses' volumes.
    Master,
    /// Tunes and stings.
    Music,
    /// Sounds of the world.
    Sfx,
    /// Looping beds.
    Ambience,
    /// The menus' ticks and clicks.
    Ui,
}

impl Bus {
    /// Every bus, in index order.
    pub const ALL: [Bus; 5] = [Bus::Master, Bus::Music, Bus::Sfx, Bus::Ambience, Bus::Ui];

    fn index(self) -> usize {
        self as usize
    }
}

/// How a voice plays: set at [`Controller::play`], most of it changeable after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceParams {
    /// The bus it is mixed into.
    pub bus: Bus,
    /// Linear gain.
    pub gain: f32,
    /// Playback rate: 2 is an octave up and twice as fast.
    pub pitch: f32,
    /// -1 left … 1 right, for voices that are not positional.
    pub pan: f32,
    /// Whether it loops until stopped.
    pub looping: bool,
    /// Seconds it takes to fade in from silence; 0 starts at full.
    pub fade_in: f32,
    /// Seconds into the clip it starts (wrapped for a loop).
    pub start_at: f32,
    /// When the voices are all busy a new voice takes the place of the lowest-priority
    /// one no higher than its own (the oldest of those), or is dropped.
    pub priority: u8,
    /// Positional: where it is and how it carries. `None` plays in the head.
    pub spatial: Option<Spatial>,
    /// A one-pole low-pass on this voice, Hz; `None` is open.
    pub lowpass_hz: Option<f32>,
}

impl Default for VoiceParams {
    fn default() -> Self {
        VoiceParams {
            bus: Bus::Sfx,
            gain: 1.0,
            pitch: 1.0,
            pan: 0.0,
            looping: false,
            fade_in: 0.0,
            start_at: 0.0,
            priority: 128,
            spatial: None,
            lowpass_hz: None,
        }
    }
}

impl VoiceParams {
    /// A voice on a bus at unity gain and pitch.
    pub fn on(bus: Bus) -> Self {
        VoiceParams {
            bus,
            ..Default::default()
        }
    }
    /// With a linear gain.
    pub fn gain(mut self, gain: f32) -> Self {
        self.gain = gain;
        self
    }
    /// With a playback rate.
    pub fn pitch(mut self, pitch: f32) -> Self {
        self.pitch = pitch;
        self
    }
    /// Panned, -1 left … 1 right.
    pub fn pan(mut self, pan: f32) -> Self {
        self.pan = pan;
        self
    }
    /// Looping until stopped.
    pub fn looping(mut self) -> Self {
        self.looping = true;
        self
    }
    /// Fading in over so many seconds.
    pub fn fade_in(mut self, seconds: f32) -> Self {
        self.fade_in = seconds;
        self
    }
    /// Starting so many seconds in.
    pub fn start_at(mut self, seconds: f32) -> Self {
        self.start_at = seconds;
        self
    }
    /// With a priority for voice stealing (higher survives).
    pub fn priority(mut self, priority: u8) -> Self {
        self.priority = priority;
        self
    }
    /// Sounding from a place.
    pub fn at(mut self, spatial: Spatial) -> Self {
        self.spatial = Some(spatial);
        self
    }
    /// Through a low-pass at so many Hz.
    pub fn lowpass(mut self, hz: f32) -> Self {
        self.lowpass_hz = Some(hz);
        self
    }
}

/// A voice asked for: valid until it ends; commands to an ended voice are ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VoiceId(pub u64);

/// Sizes fixed when the mixer is made.
#[derive(Clone, Copy, Debug)]
pub struct MixerConfig {
    /// Output frames per second.
    pub sample_rate: u32,
    /// Voices that can sound at once.
    pub max_voices: usize,
    /// Commands that can wait between two callbacks.
    pub command_capacity: usize,
}

impl Default for MixerConfig {
    fn default() -> Self {
        MixerConfig {
            sample_rate: 48_000,
            max_voices: 64,
            command_capacity: 1024,
        }
    }
}

enum Command {
    Play {
        id: u64,
        clip: Clip,
        params: VoiceParams,
    },
    Stop {
        id: u64,
        fade: f32,
    },
    Gain {
        id: u64,
        gain: f32,
        ramp: f32,
    },
    Pitch {
        id: u64,
        pitch: f32,
    },
    Pan {
        id: u64,
        pan: f32,
    },
    Position {
        id: u64,
        position: Vec3,
    },
    Lowpass {
        id: u64,
        hz: Option<f32>,
    },
    Looping {
        id: u64,
        looping: bool,
    },
    BusVolume {
        bus: Bus,
        gain: f32,
        ramp: f32,
    },
    Listener(Listener),
    ListenerLowpass(Option<f32>),
    StopBus {
        bus: Option<Bus>,
        fade: f32,
    },
}

/// A voice's clip on its way back to be dropped where freeing is allowed.
struct Returned {
    id: u64,
    _clip: Clip,
}

/// Counters the callback keeps, readable from anywhere.
#[derive(Default, Debug)]
pub struct MixerStats {
    renders: AtomicU64,
    frames: AtomicU64,
    last_ns: AtomicU64,
    max_ns: AtomicU64,
    total_ns: AtomicU64,
    active: AtomicU32,
    stolen: AtomicU64,
    refused: AtomicU64,
}

/// A copy of [`MixerStats`] at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StatsSnapshot {
    /// Callbacks (calls to [`Mixer::render`]) so far.
    pub renders: u64,
    /// Frames rendered so far.
    pub frames: u64,
    /// Microseconds the last callback took.
    pub last_render_us: f64,
    /// The longest callback so far, µs.
    pub max_render_us: f64,
    /// The mean callback, µs.
    pub mean_render_us: f64,
    /// Voices sounding at the end of the last callback.
    pub active_voices: u32,
    /// Voices cut to make room for one of higher or equal priority.
    pub stolen: u64,
    /// Voices dropped because every voice was busy with a higher priority.
    pub refused: u64,
}

impl MixerStats {
    /// The counters now.
    pub fn snapshot(&self) -> StatsSnapshot {
        let renders = self.renders.load(Ordering::Relaxed);
        let total = self.total_ns.load(Ordering::Relaxed);
        StatsSnapshot {
            renders,
            frames: self.frames.load(Ordering::Relaxed),
            last_render_us: self.last_ns.load(Ordering::Relaxed) as f64 / 1000.0,
            max_render_us: self.max_ns.load(Ordering::Relaxed) as f64 / 1000.0,
            mean_render_us: if renders == 0 {
                0.0
            } else {
                total as f64 / renders as f64 / 1000.0
            },
            active_voices: self.active.load(Ordering::Relaxed),
            stolen: self.stolen.load(Ordering::Relaxed),
            refused: self.refused.load(Ordering::Relaxed),
        }
    }
}

/// Makes a mixer: the [`Controller`] for the game's thread, the [`Mixer`] for the audio
/// callback (or a test pulling samples).
pub fn mixer(config: MixerConfig) -> (Controller, Mixer) {
    let max_voices = config.max_voices.max(1);
    let commands = config.command_capacity.max(16);
    let returns = commands + max_voices + 16;
    let (tx, rx) = mpsc::sync_channel(commands);
    let (back_tx, back_rx) = mpsc::sync_channel(returns);
    let stats = Arc::new(MixerStats::default());
    let controller = Controller {
        tx,
        back: back_rx,
        next_id: 1,
        live: HashSet::with_capacity(returns),
        sample_rate: config.sample_rate,
        dropped: 0,
        stats: stats.clone(),
    };
    let mixer = Mixer {
        rx,
        back: back_tx,
        pending: Vec::with_capacity(returns),
        voices: (0..max_voices).map(|_| Voice::default()).collect(),
        sample_rate: config.sample_rate,
        buses: [BusState::default(); 5],
        listener: Listener::default(),
        listener_lowpass: None,
        block: vec![0.0; BLOCK_FRAMES * 2].into_boxed_slice(),
        order: 0,
        stats,
        limiter: Limiter::standard(config.sample_rate),
    };
    (controller, mixer)
}

/// The game's end of the mixer: every call queues a command and returns at once.
pub struct Controller {
    tx: SyncSender<Command>,
    back: Receiver<Returned>,
    next_id: u64,
    live: HashSet<u64>,
    sample_rate: u32,
    dropped: u64,
    stats: Arc<MixerStats>,
}

impl Controller {
    fn send(&mut self, command: Command) -> bool {
        match self.tx.try_send(command) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {
                self.dropped += 1;
                false
            }
        }
    }

    /// Starts a voice. If the command queue is full the voice never starts
    /// ([`Controller::is_playing`] is false at once).
    pub fn play(&mut self, clip: &Clip, params: VoiceParams) -> VoiceId {
        self.update();
        let id = self.next_id;
        self.next_id += 1;
        if self.send(Command::Play {
            id,
            clip: clip.clone(),
            params,
        }) {
            self.live.insert(id);
        }
        VoiceId(id)
    }

    /// Fades a voice out over so many seconds (at least [`MIN_STOP_FADE`]) and ends it.
    pub fn stop(&mut self, voice: VoiceId, fade: f32) {
        self.send(Command::Stop { id: voice.0, fade });
    }

    /// Moves a voice's gain to `gain` over `ramp` seconds.
    pub fn set_gain(&mut self, voice: VoiceId, gain: f32, ramp: f32) {
        self.send(Command::Gain {
            id: voice.0,
            gain,
            ramp,
        });
    }

    /// Sets a voice's playback rate.
    pub fn set_pitch(&mut self, voice: VoiceId, pitch: f32) {
        self.send(Command::Pitch { id: voice.0, pitch });
    }

    /// Pans a voice that is not positional.
    pub fn set_pan(&mut self, voice: VoiceId, pan: f32) {
        self.send(Command::Pan { id: voice.0, pan });
    }

    /// Moves a positional voice.
    pub fn set_position(&mut self, voice: VoiceId, position: Vec3) {
        self.send(Command::Position {
            id: voice.0,
            position,
        });
    }

    /// Sets or clears a voice's own low-pass.
    pub fn set_lowpass(&mut self, voice: VoiceId, hz: Option<f32>) {
        self.send(Command::Lowpass { id: voice.0, hz });
    }

    /// Makes a voice loop or play out.
    pub fn set_looping(&mut self, voice: VoiceId, looping: bool) {
        self.send(Command::Looping {
            id: voice.0,
            looping,
        });
    }

    /// Moves a bus's volume to `gain` over `ramp` seconds.
    pub fn set_bus_volume(&mut self, bus: Bus, gain: f32, ramp: f32) {
        self.send(Command::BusVolume { bus, gain, ramp });
    }

    /// Places the ears.
    pub fn set_listener(&mut self, listener: Listener) {
        self.send(Command::Listener(listener));
    }

    /// A low-pass over every positional voice — the ears under water, or the world heard
    /// through a wall; `None` is open.
    pub fn set_listener_lowpass(&mut self, hz: Option<f32>) {
        self.send(Command::ListenerLowpass(hz));
    }

    /// Fades out every voice of a bus (`None`: of every bus).
    pub fn stop_bus(&mut self, bus: Option<Bus>, fade: f32) {
        self.send(Command::StopBus { bus, fade });
    }

    /// Takes back the clips of voices that ended, dropping them here, and forgets those
    /// voices. Called by [`Controller::play`]; call it once a frame as well.
    pub fn update(&mut self) {
        while let Ok(returned) = self.back.try_recv() {
            self.live.remove(&returned.id);
        }
    }

    /// Whether a voice was started and has not been seen to end (as of the last [`Controller::update`]).
    pub fn is_playing(&self, voice: VoiceId) -> bool {
        self.live.contains(&voice.0)
    }

    /// Voices started and not yet seen to end.
    pub fn playing_count(&self) -> usize {
        self.live.len()
    }

    /// The mixer's output rate: load clips at it.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Commands dropped because the queue was full or the mixer gone.
    pub fn dropped_commands(&self) -> u64 {
        self.dropped
    }

    /// The callback's counters.
    pub fn stats(&self) -> StatsSnapshot {
        self.stats.snapshot()
    }
}

#[derive(Clone, Copy)]
struct BusState {
    gain: f32,
    target: f32,
    rate: f32,
}

impl Default for BusState {
    fn default() -> Self {
        BusState {
            gain: 1.0,
            target: 1.0,
            rate: 0.0,
        }
    }
}

#[derive(Default)]
struct Voice {
    /// 0 while the slot is free.
    id: u64,
    clip: Option<Clip>,
    pos: f64,
    pitch: f32,
    gain: f32,
    gain_target: f32,
    gain_rate: f32,
    fade: f32,
    fade_rate: f32,
    stopping: bool,
    pan: f32,
    looping: bool,
    bus: usize,
    priority: u8,
    spatial: Option<Spatial>,
    lowpass_hz: Option<f32>,
    filter: [f32; 2],
    out_gains: [f32; 2],
    fresh: bool,
    order: u64,
}

/// The audio callback's end: owns every voice. [`Mixer::render`] is all a backend calls.
pub struct Mixer {
    rx: Receiver<Command>,
    back: SyncSender<Returned>,
    pending: Vec<Returned>,
    voices: Box<[Voice]>,
    sample_rate: u32,
    buses: [BusState; 5],
    listener: Listener,
    listener_lowpass: Option<f32>,
    block: Box<[f32]>,
    order: u64,
    stats: Arc<MixerStats>,
    /// The master bus's limiter: the mix never leaves louder than its ceiling.
    limiter: Limiter,
}

/// A sample type a device takes.
pub trait OutputSample: Copy {
    /// From a float in -1 … 1 (already clamped).
    fn from_f32(value: f32) -> Self;
}

impl OutputSample for f32 {
    fn from_f32(value: f32) -> Self {
        value
    }
}

impl OutputSample for i16 {
    fn from_f32(value: f32) -> Self {
        (value * i16::MAX as f32) as i16
    }
}

impl OutputSample for u16 {
    fn from_f32(value: f32) -> Self {
        ((value + 1.0) * 0.5 * u16::MAX as f32) as u16
    }
}

impl OutputSample for i32 {
    fn from_f32(value: f32) -> Self {
        (value as f64 * i32::MAX as f64) as i32
    }
}

fn approach(value: f32, target: f32, step: f32) -> f32 {
    if value < target {
        (value + step).min(target)
    } else {
        (value - step).max(target)
    }
}

impl Mixer {
    /// The output rate.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Renders at another rate from now on (a device opened anew at its own): the voices play
    /// on, their clips stepped through at the new rate, the limiter's release kept in seconds.
    pub fn set_sample_rate(&mut self, rate: u32) {
        if rate != self.sample_rate && rate > 0 {
            self.sample_rate = rate;
            self.limiter = Limiter::standard(rate);
        }
    }

    /// Voices sounding now.
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.id != 0).count()
    }

    /// Fills interleaved stereo frames.
    pub fn render(&mut self, out: &mut [f32]) {
        self.render_to(out, 2);
    }

    /// Fills interleaved frames of any channel count and sample type: left and right go
    /// to the first two channels (one channel gets their mean), the rest are silent. The
    /// mix passes the master limiter on its way out ([`Limiter`]): it never clips.
    pub fn render_to<T: OutputSample>(&mut self, out: &mut [T], channels: usize) {
        let started = Instant::now();
        let channels = channels.max(1);
        self.drain_commands();
        let frames = out.len() / channels;
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(BLOCK_FRAMES);
            self.mix_block(n);
            let target = &mut out[done * channels..(done + n) * channels];
            for (frame, chunk) in target.chunks_exact_mut(channels).enumerate() {
                let (mut l, mut r) = (self.block[frame * 2], self.block[frame * 2 + 1]);
                self.limiter.frame(&mut l, &mut r);
                if channels == 1 {
                    chunk[0] = T::from_f32(0.5 * (l + r));
                } else {
                    chunk[0] = T::from_f32(l);
                    chunk[1] = T::from_f32(r);
                    for extra in &mut chunk[2..] {
                        *extra = T::from_f32(0.0);
                    }
                }
            }
            done += n;
        }
        self.flush_returns();
        let ns = started.elapsed().as_nanos() as u64;
        let stats = &self.stats;
        stats.renders.fetch_add(1, Ordering::Relaxed);
        stats.frames.fetch_add(frames as u64, Ordering::Relaxed);
        stats.last_ns.store(ns, Ordering::Relaxed);
        stats.max_ns.fetch_max(ns, Ordering::Relaxed);
        stats.total_ns.fetch_add(ns, Ordering::Relaxed);
        stats.active.store(
            self.voices.iter().filter(|v| v.id != 0).count() as u32,
            Ordering::Relaxed,
        );
    }

    fn voice(&mut self, id: u64) -> Option<&mut Voice> {
        self.voices.iter_mut().find(|v| v.id == id && id != 0)
    }

    fn drain_commands(&mut self) {
        loop {
            let command = match self.rx.try_recv() {
                Ok(command) => command,
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => return,
            };
            match command {
                Command::Play { id, clip, params } => self.start(id, clip, params),
                Command::Stop { id, fade } => {
                    if let Some(v) = self.voice(id) {
                        v.stopping = true;
                        v.fade_rate = -1.0 / fade.max(MIN_STOP_FADE);
                    }
                }
                Command::Gain { id, gain, ramp } => {
                    if let Some(v) = self.voice(id) {
                        v.gain_target = gain;
                        v.gain_rate = if ramp > 0.0 {
                            (gain - v.gain).abs() / ramp
                        } else {
                            f32::INFINITY
                        };
                    }
                }
                Command::Pitch { id, pitch } => {
                    if let Some(v) = self.voice(id) {
                        v.pitch = pitch;
                    }
                }
                Command::Pan { id, pan } => {
                    if let Some(v) = self.voice(id) {
                        v.pan = pan;
                    }
                }
                Command::Position { id, position } => {
                    if let Some(Some(spatial)) = self.voice(id).map(|v| v.spatial.as_mut()) {
                        spatial.position = position;
                    }
                }
                Command::Lowpass { id, hz } => {
                    if let Some(v) = self.voice(id) {
                        v.lowpass_hz = hz;
                    }
                }
                Command::Looping { id, looping } => {
                    if let Some(v) = self.voice(id) {
                        v.looping = looping;
                    }
                }
                Command::BusVolume { bus, gain, ramp } => {
                    let state = &mut self.buses[bus.index()];
                    state.target = gain;
                    state.rate = if ramp > 0.0 {
                        (gain - state.gain).abs() / ramp
                    } else {
                        f32::INFINITY
                    };
                }
                Command::Listener(listener) => self.listener = listener,
                Command::ListenerLowpass(hz) => self.listener_lowpass = hz,
                Command::StopBus { bus, fade } => {
                    for v in self.voices.iter_mut().filter(|v| v.id != 0) {
                        if bus.is_none_or(|b| b.index() == v.bus) {
                            v.stopping = true;
                            v.fade_rate = -1.0 / fade.max(MIN_STOP_FADE);
                        }
                    }
                }
            }
        }
    }

    fn start(&mut self, id: u64, clip: Clip, params: VoiceParams) {
        let slot = match self.voices.iter().position(|v| v.id == 0) {
            Some(free) => free,
            None => {
                // The lowest priority, a voice already fading out before one still
                // sounding, then the oldest.
                let (victim, lowest) = self
                    .voices
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| (v.priority, !v.stopping, v.order))
                    .map(|(i, v)| (i, v.priority))
                    .expect("at least one voice");
                if lowest > params.priority {
                    self.stats.refused.fetch_add(1, Ordering::Relaxed);
                    self.give_back(Returned { id, _clip: clip });
                    return;
                }
                self.stats.stolen.fetch_add(1, Ordering::Relaxed);
                self.retire(victim);
                victim
            }
        };
        let frames = clip.frames() as f64;
        let mut pos = (params.start_at.max(0.0) as f64) * clip.sample_rate() as f64;
        if params.looping && frames > 0.0 {
            pos %= frames;
        }
        if pos >= frames {
            self.give_back(Returned { id, _clip: clip });
            return;
        }
        self.order += 1;
        let fading_in = params.fade_in > 0.0;
        self.voices[slot] = Voice {
            id,
            clip: Some(clip),
            pos,
            pitch: params.pitch,
            gain: params.gain,
            gain_target: params.gain,
            gain_rate: 0.0,
            fade: if fading_in { 0.0 } else { 1.0 },
            fade_rate: if fading_in { 1.0 / params.fade_in } else { 0.0 },
            stopping: false,
            pan: params.pan,
            looping: params.looping,
            bus: params.bus.index(),
            priority: params.priority,
            spatial: params.spatial,
            lowpass_hz: params.lowpass_hz,
            filter: [0.0; 2],
            out_gains: [0.0; 2],
            fresh: true,
            order: self.order,
        };
    }

    fn retire(&mut self, slot: usize) {
        let voice = &mut self.voices[slot];
        let id = voice.id;
        voice.id = 0;
        if let Some(clip) = voice.clip.take() {
            self.give_back(Returned { id, _clip: clip });
        }
    }

    fn give_back(&mut self, returned: Returned) {
        if !self.pending.is_empty() {
            self.flush_returns();
        }
        match self.back.try_send(returned) {
            Ok(()) => {}
            Err(TrySendError::Full(returned)) | Err(TrySendError::Disconnected(returned)) => {
                if self.pending.len() < self.pending.capacity() {
                    self.pending.push(returned);
                } else {
                    // Sized so this cannot happen (every clip held here came through a
                    // command, and play() empties the way back first); if it did, leak
                    // rather than free in the callback.
                    std::mem::forget(returned);
                }
            }
        }
    }

    fn flush_returns(&mut self) {
        while let Some(returned) = self.pending.pop() {
            if let Err(TrySendError::Full(returned)) | Err(TrySendError::Disconnected(returned)) =
                self.back.try_send(returned)
            {
                self.pending.push(returned);
                return;
            }
        }
    }

    fn mix_block(&mut self, n: usize) {
        let dt = n as f32 / self.sample_rate as f32;
        self.block[..n * 2].fill(0.0);
        for bus in &mut self.buses {
            bus.gain = approach(bus.gain, bus.target, bus.rate * dt);
        }
        let master = self.buses[0].gain;
        for slot in 0..self.voices.len() {
            if self.voices[slot].id == 0 {
                continue;
            }
            let listener = self.listener;
            let listener_lowpass = self.listener_lowpass;
            let sample_rate = self.sample_rate;
            let bus_gain = if self.voices[slot].bus == 0 {
                master
            } else {
                self.buses[self.voices[slot].bus].gain * master
            };
            let v = &mut self.voices[slot];
            v.gain = approach(v.gain, v.gain_target, v.gain_rate * dt);
            v.fade = (v.fade + v.fade_rate * dt).clamp(0.0, 1.0);
            let (attenuation, pan, constant_power, cutoff) = match v.spatial {
                Some(spatial) => {
                    let (distance, across) = listener.locate(spatial.position);
                    let cutoff = v
                        .lowpass_hz
                        .unwrap_or(OPEN_HZ)
                        .min(listener_lowpass.unwrap_or(OPEN_HZ));
                    (
                        distance_gain(distance, spatial.near, spatial.far),
                        across * SPATIAL_WIDTH,
                        true,
                        cutoff,
                    )
                }
                None => (1.0, v.pan, false, v.lowpass_hz.unwrap_or(OPEN_HZ)),
            };
            let (pl, pr) = pan_gains(pan, constant_power);
            let g = v.gain * v.fade * bus_gain * attenuation;
            let end = [g * pl, g * pr];
            let start = if v.fresh && v.fade_rate <= 0.0 {
                end
            } else {
                v.out_gains
            };
            v.fresh = false;
            v.out_gains = end;
            let clip = v.clip.as_ref().expect("a live voice has a clip");
            let step = v.pitch.max(0.0) as f64 * clip.sample_rate() as f64 / sample_rate as f64;
            let a = one_pole_coefficient(cutoff, sample_rate);
            let still = if start.iter().chain(end.iter()).all(|g| g.abs() < 1e-6) {
                skip(clip.frames(), &mut v.pos, step, v.looping, n)
            } else {
                let source = Source {
                    data: clip.samples(),
                    channels: clip.channels(),
                    frames: clip.frames(),
                    looping: v.looping,
                    downmix: v.spatial.is_some(),
                };
                mix(
                    &source,
                    &mut v.pos,
                    step,
                    &mut self.block[..n * 2],
                    start,
                    end,
                    a,
                    &mut v.filter,
                )
            };
            let faded_out = v.stopping && v.fade <= 0.0;
            if !still || faded_out {
                self.retire(slot);
            }
        }
    }
}

struct Source<'a> {
    data: &'a [f32],
    channels: usize,
    frames: usize,
    looping: bool,
    downmix: bool,
}

/// Moves a silent voice on as if it had played; false once it has played out.
fn skip(frames: usize, pos: &mut f64, step: f64, looping: bool, n: usize) -> bool {
    *pos += step * n as f64;
    let length = frames as f64;
    if *pos >= length {
        if looping && length > 0.0 {
            *pos %= length;
        } else {
            return false;
        }
    }
    true
}

/// Adds a voice into interleaved stereo `out`, its gains ramping from `start` to `end`,
/// through a one-pole low-pass of coefficient `a`. False once it has played out.
#[allow(clippy::too_many_arguments)]
fn mix(
    src: &Source,
    pos: &mut f64,
    step: f64,
    out: &mut [f32],
    start: [f32; 2],
    end: [f32; 2],
    a: f32,
    filter: &mut [f32; 2],
) -> bool {
    let ramp = Ramp::new(start, end, out.len() / 2);
    // An open filter (a = 1) is skipped outright, which unchains the frames from each other.
    match (src.channels, src.downmix, a < 1.0) {
        (1, _, true) => run::<Mono, true>(src, pos, step, out, ramp, a, filter),
        (1, _, false) => run::<Mono, false>(src, pos, step, out, ramp, a, filter),
        (_, true, true) => run::<Downmix, true>(src, pos, step, out, ramp, a, filter),
        (_, true, false) => run::<Downmix, false>(src, pos, step, out, ramp, a, filter),
        (_, false, true) => run::<Stereo, true>(src, pos, step, out, ramp, a, filter),
        (_, false, false) => run::<Stereo, false>(src, pos, step, out, ramp, a, filter),
    }
}

/// One step of the one-pole low-pass, or a straight copy when `F` (filtering) is off.
#[inline(always)]
fn pole<const F: bool>(y: &mut f32, x: f32, a: f32) {
    if F {
        *y += a * (x - *y);
    } else {
        *y = x;
    }
}

#[derive(Clone, Copy)]
struct Ramp {
    gl: f32,
    gr: f32,
    dl: f32,
    dr: f32,
}

impl Ramp {
    fn new(start: [f32; 2], end: [f32; 2], n: usize) -> Ramp {
        let inv = 1.0 / n.max(1) as f32;
        Ramp {
            gl: start[0],
            gr: start[1],
            dl: (end[0] - start[0]) * inv,
            dr: (end[1] - start[1]) * inv,
        }
    }
}

/// How one frame of a clip is read, filtered and added.
#[allow(clippy::too_many_arguments)]
trait Layout {
    /// Reads frame `i` blended toward frame `j` by `t`, filters it and adds it to `frame`.
    fn add<const F: bool>(
        data: &[f32],
        i: usize,
        j: usize,
        t: f32,
        a: f32,
        y: &mut [f32; 2],
        frame: &mut [f32],
        g: &Ramp,
    );
}

struct Mono;
struct Stereo;
struct Downmix;

impl Layout for Mono {
    #[inline(always)]
    fn add<const F: bool>(
        data: &[f32],
        i: usize,
        j: usize,
        t: f32,
        a: f32,
        y: &mut [f32; 2],
        frame: &mut [f32],
        g: &Ramp,
    ) {
        let s = data[i] + (data[j] - data[i]) * t;
        pole::<F>(&mut y[0], s, a);
        frame[0] += y[0] * g.gl;
        frame[1] += y[0] * g.gr;
    }
}

impl Layout for Stereo {
    #[inline(always)]
    fn add<const F: bool>(
        data: &[f32],
        i: usize,
        j: usize,
        t: f32,
        a: f32,
        y: &mut [f32; 2],
        frame: &mut [f32],
        g: &Ramp,
    ) {
        let (l0, r0, l1, r1) = (data[2 * i], data[2 * i + 1], data[2 * j], data[2 * j + 1]);
        pole::<F>(&mut y[0], l0 + (l1 - l0) * t, a);
        pole::<F>(&mut y[1], r0 + (r1 - r0) * t, a);
        frame[0] += y[0] * g.gl;
        frame[1] += y[1] * g.gr;
    }
}

impl Layout for Downmix {
    #[inline(always)]
    fn add<const F: bool>(
        data: &[f32],
        i: usize,
        j: usize,
        t: f32,
        a: f32,
        y: &mut [f32; 2],
        frame: &mut [f32],
        g: &Ramp,
    ) {
        let (l0, r0, l1, r1) = (data[2 * i], data[2 * i + 1], data[2 * j], data[2 * j + 1]);
        let s = 0.5 * ((l0 + (l1 - l0) * t) + (r0 + (r1 - r0) * t));
        pole::<F>(&mut y[0], s, a);
        frame[0] += y[0] * g.gl;
        frame[1] += y[0] * g.gr;
    }
}

/// The mixing loop for one layout: runs of frames whose next frame is inside the clip go
/// through a loop with no end checks; only the frame on the clip's last sample (blending
/// into the loop's start, or held) and the wrap take the slow path.
fn run<L: Layout, const F: bool>(
    src: &Source,
    pos: &mut f64,
    step: f64,
    out: &mut [f32],
    mut g: Ramp,
    a: f32,
    filter: &mut [f32; 2],
) -> bool {
    let n = out.len() / 2;
    let frames = src.frames;
    let length = frames as f64;
    let last = length - 1.0;
    let data = src.data;
    let mut y = *filter;
    let mut k = 0;
    let mut playing = true;
    while k < n {
        if *pos >= length {
            if src.looping && frames > 0 {
                *pos %= length;
            } else {
                playing = false;
                break;
            }
        }
        if *pos < last {
            // Frames before the position reaches the last sample.
            let run = if step > 0.0 {
                (((last - *pos) / step).ceil() as usize).max(1)
            } else {
                n - k
            };
            let end = (k + run).min(n);
            for frame in out[2 * k..2 * end].as_chunks_mut::<2>().0 {
                let i = *pos as usize;
                let t = (*pos - i as f64) as f32;
                L::add::<F>(data, i, i + 1, t, a, &mut y, frame, &g);
                g.gl += g.dl;
                g.gr += g.dr;
                *pos += step;
            }
            k = end;
        } else {
            let i = frames - 1;
            let t = (*pos - i as f64) as f32;
            let j = if src.looping { 0 } else { i };
            L::add::<F>(data, i, j, t, a, &mut y, &mut out[2 * k..2 * k + 2], &g);
            g.gl += g.dl;
            g.gr += g.dr;
            *pos += step;
            k += 1;
        }
    }
    *filter = y;
    playing
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn dc(frames: usize, value: f32) -> Clip {
        Clip::from_interleaved(1, RATE, &vec![value; frames], RATE)
    }

    fn pull(mixer: &mut Mixer, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        mixer.render(&mut out);
        out
    }

    fn setup(max_voices: usize) -> (Controller, Mixer) {
        mixer(MixerConfig {
            sample_rate: RATE,
            max_voices,
            command_capacity: 64,
        })
    }

    #[test]
    fn a_voice_plays_its_clip_and_ends() {
        let (mut ctl, mut mix) = setup(8);
        let clip = dc(1000, 0.5);
        let id = ctl.play(&clip, VoiceParams::on(Bus::Sfx));
        let out = pull(&mut mix, 512);
        assert!(
            out.iter().all(|&s| (s - 0.5).abs() < 1e-6),
            "centre is unity on both sides"
        );
        let out = pull(&mut mix, 1024);
        assert!((out[2 * 487] - 0.5).abs() < 1e-6);
        assert_eq!(out[2 * 489], 0.0, "silent after its last frame");
        ctl.update();
        assert!(!ctl.is_playing(id));
        assert_eq!(mix.active_voices(), 0);
    }

    #[test]
    fn a_loop_keeps_going_until_stopped() {
        let (mut ctl, mut mix) = setup(8);
        let id = ctl.play(&dc(100, 0.25), VoiceParams::on(Bus::Ambience).looping());
        let out = pull(&mut mix, 4096);
        assert!(out.iter().all(|&s| (s - 0.25).abs() < 1e-6));
        ctl.stop(id, 0.01);
        let out = pull(&mut mix, 960);
        assert!(out[out.len() - 1].abs() < 1e-6, "faded out in 10 ms");
        assert!(out[200] > 0.0 && out[200] < 0.25, "fading");
        pull(&mut mix, 128);
        ctl.update();
        assert!(!ctl.is_playing(id));
    }

    #[test]
    fn pitch_two_plays_twice_as_fast() {
        let (mut ctl, mut mix) = setup(8);
        let ramp: Vec<f32> = (0..1000).map(|i| i as f32 / 1000.0).collect();
        let clip = Clip::from_interleaved(1, RATE, &ramp, RATE);
        ctl.play(&clip, VoiceParams::on(Bus::Sfx).pitch(2.0));
        let out = pull(&mut mix, 600);
        assert!((out[2 * 100] - 0.2).abs() < 1e-5);
        assert_eq!(out[2 * 550], 0.0, "over after 500 frames");
    }

    #[test]
    fn buses_scale_their_voices_and_master_scales_all() {
        let (mut ctl, mut mix) = setup(8);
        ctl.set_bus_volume(Bus::Music, 0.5, 0.0);
        ctl.set_bus_volume(Bus::Master, 0.5, 0.0);
        ctl.play(&dc(48_000, 1.0), VoiceParams::on(Bus::Music).looping());
        let out = pull(&mut mix, 1024);
        assert!((out[2000] - 0.25).abs() < 1e-6);
    }

    #[test]
    fn voices_summing_past_full_scale_are_limited_not_clipped() {
        let (mut ctl, mut mix) = setup(16);
        for _ in 0..12 {
            ctl.play(&dc(48_000, 0.6), VoiceParams::on(Bus::Sfx).looping());
        }
        let out = pull(&mut mix, 4096);
        assert!(out.iter().all(|s| s.abs() <= crate::LIMIT_CEILING));
        assert!(
            (out[4000] - crate::LIMIT_CEILING).abs() < 1e-5,
            "held at the ceiling"
        );
    }

    #[test]
    fn fade_in_rises_from_silence() {
        let (mut ctl, mut mix) = setup(8);
        ctl.play(
            &dc(48_000, 0.5),
            VoiceParams::on(Bus::Sfx).fade_in(0.1).looping(),
        );
        let out = pull(&mut mix, 4800);
        assert!(out[0] < 0.005);
        assert!(out[2 * 2400] > 0.2 && out[2 * 2400] < 0.3);
        let out = pull(&mut mix, 256);
        assert!((out[0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_full_mixer_steals_the_lowest_priority_and_refuses_lower() {
        let (mut ctl, mut mix) = setup(2);
        let clip = dc(48_000, 0.1);
        let low = ctl.play(&clip, VoiceParams::on(Bus::Sfx).priority(10));
        let high = ctl.play(&clip, VoiceParams::on(Bus::Sfx).priority(200));
        pull(&mut mix, 128);
        let mid = ctl.play(&clip, VoiceParams::on(Bus::Sfx).priority(100));
        pull(&mut mix, 128);
        ctl.update();
        assert!(!ctl.is_playing(low), "stolen");
        assert!(ctl.is_playing(high) && ctl.is_playing(mid));
        let lowest = ctl.play(&clip, VoiceParams::on(Bus::Sfx).priority(5));
        pull(&mut mix, 128);
        ctl.update();
        assert!(!ctl.is_playing(lowest), "refused");
        assert!(ctl.is_playing(high) && ctl.is_playing(mid));
        let stats = ctl.stats();
        assert_eq!((stats.stolen, stats.refused), (1, 1));
    }

    #[test]
    fn a_positional_voice_pans_and_fades_with_distance() {
        let (mut ctl, mut mix) = setup(8);
        ctl.set_listener(Listener::default());
        // Under the master limiter's ceiling throughout, so the levels read as they are.
        let id = ctl.play(
            &dc(48_000, 0.5),
            VoiceParams::on(Bus::Sfx).looping().at(Spatial::new(
                Vec3::new(1.0, 0.0, 0.0),
                2.0,
                40.0,
            )),
        );
        let out = pull(&mut mix, 256);
        assert!(
            out[201] > out[200] * 3.0,
            "to the right: L {} R {}",
            out[200],
            out[201]
        );
        ctl.set_position(id, Vec3::new(0.0, 0.0, -8.0));
        pull(&mut mix, 256);
        let out = pull(&mut mix, 256);
        assert!(
            (out[0] - 0.125).abs() < 1e-3 && (out[1] - 0.125).abs() < 1e-3,
            "ahead at 8 m with near 2: {} {}",
            out[0],
            out[1]
        );
        ctl.set_position(id, Vec3::new(0.0, 0.0, -50.0));
        pull(&mut mix, 256);
        let out = pull(&mut mix, 256);
        assert!(out.iter().all(|&s| s == 0.0), "past far");
    }

    #[test]
    fn the_listener_lowpass_dulls_positional_voices_only() {
        let (mut ctl, mut mix) = setup(8);
        let square: Vec<f32> = (0..48_000)
            .map(|i| if (i / 4) % 2 == 0 { 0.5 } else { -0.5 })
            .collect();
        let clip = Clip::from_interleaved(1, RATE, &square, RATE);
        ctl.set_listener_lowpass(Some(300.0));
        ctl.play(
            &clip,
            VoiceParams::on(Bus::Sfx).looping().at(Spatial::new(
                Vec3::new(0.0, 0.0, -1.0),
                2.0,
                40.0,
            )),
        );
        let muffled = pull(&mut mix, 2048);
        let peak = muffled[2048..].iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak < 0.1, "a 6 kHz square through 300 Hz: {peak}");
        ctl.stop_bus(None, 0.0);
        pull(&mut mix, 256);
        ctl.play(&clip, VoiceParams::on(Bus::Sfx).looping());
        let open = pull(&mut mix, 2048);
        let peak = open[2048..].iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.495, "in the head it is untouched: {peak}");
    }

    #[test]
    fn gains_ramp_without_steps() {
        let (mut ctl, mut mix) = setup(8);
        let id = ctl.play(&dc(48_000, 1.0), VoiceParams::on(Bus::Sfx).looping());
        pull(&mut mix, 256);
        ctl.set_gain(id, 0.0, 0.0);
        let out = pull(&mut mix, 256);
        let largest_step = out
            .chunks(2)
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| (w[1][0] - w[0][0]).abs())
            .fold(0.0f32, f32::max);
        assert!(
            largest_step < 0.01,
            "an instant gain change still ramps over a block: {largest_step}"
        );
    }
}
