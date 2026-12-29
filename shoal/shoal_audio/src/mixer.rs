//! Ended voices' clips are dropped by the game, never in the callback (`tests/no_alloc.rs`).

use shoal_os::time::Instant;
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex};

use glam::Vec3;

use crate::clip::{Clip, WHOLE};
use crate::limiter::Limiter;
use crate::range::{Squeeze, Squeezer};
use crate::reverb::{Reverb, Space};
use crate::spatial::{
    air_hz, distance_gain, one_pole_coefficient, pan_gains, Ears, Listener, Spatial, EAR_GAP_MOST,
    OPEN_HZ, SPATIAL_WIDTH,
};

/// The callback only tries the lock; the engine takes it to hand the voices to a new stream.
pub(crate) type SharedMixer = Arc<Mutex<Mixer>>;

/// Frames between updates of a voice's gains (2.7 ms at 48 kHz), ramped across so nothing zips.
pub const BLOCK_FRAMES: usize = 128;

/// Seconds, so a voice cut dead does not click.
pub const MIN_STOP_FADE: f32 = 0.003;

/// How far a full duck lowers the music and the ambience, linear.
pub const DUCKED: f32 = 0.35;
/// Seconds a duck takes to come on, and to let go.
const DUCK_ATTACK: f32 = 0.03;
const DUCK_RELEASE: f32 = 0.9;
/// A block's peak from which a ducking voice ducks in full.
const DUCK_FULL: f32 = 0.25;

/// Samples a voice keeps of its past, for the far ear to hear late; a power of two.
const PAST: usize = 256;

/// Every bus but `Master` goes through `Master`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bus {
    Master,
    Music,
    Sfx,
    Ambience,
    Ui,
}

impl Bus {
    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceParams {
    pub bus: Bus,
    /// Linear.
    pub gain: f32,
    /// Playback rate: 2 is an octave up and twice as fast.
    pub pitch: f32,
    /// -1 left … 1 right, for voices that are not positional.
    pub pan: f32,
    pub looping: bool,
    /// Seconds; 0 starts at full.
    pub fade_in: f32,
    /// Seconds into the clip (wrapped for a loop).
    pub start_at: f32,
    /// Seconds on [`Controller::clock`] before which it waits: voices given one begin together.
    pub begins: f64,
    /// All voices busy, it takes the oldest of the lowest no higher than its own, or is dropped.
    pub priority: u8,
    /// `None` plays in the head.
    pub spatial: Option<Spatial>,
    pub lowpass_hz: Option<f32>,
    /// Linear, how much of it the room answers ([`Controller::set_space`]).
    pub send: f32,
    /// 0…1, how far it pushes the music and the ambience down while it is loud.
    pub duck: f32,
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
            begins: 0.0,
            priority: 128,
            spatial: None,
            lowpass_hz: None,
            send: 0.0,
            duck: 0.0,
        }
    }
}

impl VoiceParams {
    pub fn on(bus: Bus) -> Self {
        VoiceParams {
            bus,
            ..Default::default()
        }
    }
    pub fn gain(mut self, gain: f32) -> Self {
        self.gain = gain;
        self
    }
    pub fn pitch(mut self, pitch: f32) -> Self {
        self.pitch = pitch;
        self
    }
    pub fn looping(mut self) -> Self {
        self.looping = true;
        self
    }
    pub fn fade_in(mut self, seconds: f32) -> Self {
        self.fade_in = seconds;
        self
    }
    pub fn start_at(mut self, seconds: f32) -> Self {
        self.start_at = seconds;
        self
    }
    pub fn begins(mut self, clock: f64) -> Self {
        self.begins = clock;
        self
    }
    /// Higher survives voice stealing.
    pub fn priority(mut self, priority: u8) -> Self {
        self.priority = priority;
        self
    }
    pub fn at(mut self, spatial: Spatial) -> Self {
        self.spatial = Some(spatial);
        self
    }
    pub fn lowpass(mut self, hz: f32) -> Self {
        self.lowpass_hz = Some(hz);
        self
    }
    pub fn send(mut self, level: f32) -> Self {
        self.send = level;
        self
    }
    pub fn duck(mut self, share: f32) -> Self {
        self.duck = share;
        self
    }
}

/// Commands to an ended voice are ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VoiceId(pub u64);

#[derive(Clone, Copy, Debug)]
pub struct MixerConfig {
    pub sample_rate: u32,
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
    Position {
        id: u64,
        position: Vec3,
    },
    Lowpass {
        id: u64,
        hz: Option<f32>,
    },
    BusVolume {
        bus: Bus,
        gain: f32,
        ramp: f32,
    },
    Listener(Listener),
    ListenerLowpass(Option<f32>),
    Space {
        space: Space,
        ramp: f32,
    },
    Squeeze(Option<Squeeze>),
    Mono(bool),
    StopBus {
        bus: Option<Bus>,
        fade: f32,
    },
}

impl Command {
    /// Nobody says it again: lost, a loop would never end, or a volume never change.
    fn is_said_once(&self) -> bool {
        match self {
            Command::Play { params, .. } => params.looping,
            Command::Stop { .. }
            | Command::StopBus { .. }
            | Command::BusVolume { .. }
            | Command::Space { .. }
            | Command::Squeeze(_)
            | Command::Mono(_) => true,
            Command::Gain { .. }
            | Command::Pitch { .. }
            | Command::Position { .. }
            | Command::Lowpass { .. }
            | Command::Listener(_)
            | Command::ListenerLowpass(_) => false,
        }
    }
}

/// A clip on its way back to be dropped where freeing is allowed.
struct Returned {
    id: u64,
    _clip: Clip,
}

#[derive(Default, Debug)]
pub struct MixerStats {
    renders: AtomicU64,
    frames: AtomicU64,
    /// Nanoseconds of sound made, at whatever rate.
    clock: AtomicU64,
    max_ns: AtomicU64,
    total_ns: AtomicU64,
    active: AtomicU32,
    stolen: AtomicU64,
    refused: AtomicU64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StatsSnapshot {
    pub renders: u64,
    pub frames: u64,
    pub max_render_us: f64,
    pub mean_render_us: f64,
    /// Voices cut to make room for one of higher or equal priority.
    pub stolen: u64,
    /// Voices dropped because every voice was busy with a higher priority.
    pub refused: u64,
}

impl MixerStats {
    pub fn snapshot(&self) -> StatsSnapshot {
        let renders = self.renders.load(Ordering::Relaxed);
        let total = self.total_ns.load(Ordering::Relaxed);
        StatsSnapshot {
            renders,
            frames: self.frames.load(Ordering::Relaxed),
            max_render_us: self.max_ns.load(Ordering::Relaxed) as f64 / 1000.0,
            mean_render_us: if renders == 0 {
                0.0
            } else {
                total as f64 / renders as f64 / 1000.0
            },
            stolen: self.stolen.load(Ordering::Relaxed),
            refused: self.refused.load(Ordering::Relaxed),
        }
    }
}

/// The [`Controller`] for the game's thread, the [`Mixer`] for the audio callback.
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
        late: VecDeque::new(),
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
        sent: vec![0.0; BLOCK_FRAMES * 2].into_boxed_slice(),
        dry: vec![0.0; BLOCK_FRAMES * 2].into_boxed_slice(),
        reverb: Reverb::new(config.sample_rate),
        ducked: 0.0,
        order: 0,
        stats,
        limiter: Limiter::standard(config.sample_rate),
        squeezer: Squeezer::new(config.sample_rate),
        mono: false,
        width: 1.0,
        clock: 0.0,
    };
    (controller, mixer)
}

/// Every call queues a command and returns at once.
pub struct Controller {
    tx: SyncSender<Command>,
    back: Receiver<Returned>,
    next_id: u64,
    live: HashSet<u64>,
    sample_rate: u32,
    dropped: u64,
    /// Said once and refused by a full queue: sent, in order, before anything else is.
    late: VecDeque<Command>,
    stats: Arc<MixerStats>,
}

impl Controller {
    fn send(&mut self, command: Command) -> bool {
        self.send_late();
        let refused = if self.late.is_empty() {
            match self.tx.try_send(command) {
                Ok(()) => return true,
                Err(refused) => refused,
            }
        } else {
            TrySendError::Full(command)
        };
        match refused {
            TrySendError::Full(command) if command.is_said_once() => {
                self.late.push_back(command);
                true
            }
            _ => {
                self.dropped += 1;
                false
            }
        }
    }

    fn send_late(&mut self) {
        while let Some(command) = self.late.pop_front() {
            if let Err(TrySendError::Full(command)) = self.tx.try_send(command) {
                self.late.push_front(command);
                return;
            }
        }
    }

    /// Commands lost to a full queue: a device that takes nothing for a while fills it.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// If the command queue is full only a loop waits to start; else not [`Controller::is_playing`].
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

    /// The fade is at least [`MIN_STOP_FADE`].
    pub fn stop(&mut self, voice: VoiceId, fade: f32) {
        self.send(Command::Stop { id: voice.0, fade });
    }

    /// `ramp` in seconds.
    pub fn set_gain(&mut self, voice: VoiceId, gain: f32, ramp: f32) {
        self.send(Command::Gain {
            id: voice.0,
            gain,
            ramp,
        });
    }

    pub fn set_pitch(&mut self, voice: VoiceId, pitch: f32) {
        self.send(Command::Pitch { id: voice.0, pitch });
    }

    pub fn set_position(&mut self, voice: VoiceId, position: Vec3) {
        self.send(Command::Position {
            id: voice.0,
            position,
        });
    }

    pub fn set_lowpass(&mut self, voice: VoiceId, hz: Option<f32>) {
        self.send(Command::Lowpass { id: voice.0, hz });
    }

    pub fn set_bus_volume(&mut self, bus: Bus, gain: f32, ramp: f32) {
        self.send(Command::BusVolume { bus, gain, ramp });
    }

    pub fn set_listener(&mut self, listener: Listener) {
        self.send(Command::Listener(listener));
    }

    /// Over every positional voice: the ears under water, or the world through a wall.
    pub fn set_listener_lowpass(&mut self, hz: Option<f32>) {
        self.send(Command::ListenerLowpass(hz));
    }

    /// The room the ears are in, come to over `ramp` seconds: voices that `send` are answered by it.
    pub fn set_space(&mut self, space: Space, ramp: f32) {
        self.send(Command::Space { space, ramp });
    }

    /// The whole mix's range, for a night's listening; `None` leaves it as it is made.
    pub fn set_squeeze(&mut self, squeeze: Option<Squeeze>) {
        self.send(Command::Squeeze(squeeze));
    }

    /// Both sides alike, and nothing placed to a side: for one ear, or one speaker.
    pub fn set_mono(&mut self, mono: bool) {
        self.send(Command::Mono(mono));
    }

    /// `None`: every bus.
    pub fn stop_bus(&mut self, bus: Option<Bus>, fade: f32) {
        self.send(Command::StopBus { bus, fade });
    }

    /// Drops the clips of voices that ended. Called by [`Controller::play`]; call it each frame.
    pub fn update(&mut self) {
        self.send_late();
        while let Ok(returned) = self.back.try_recv() {
            self.live.remove(&returned.id);
        }
    }

    /// As of the last [`Controller::update`].
    pub fn is_playing(&self, voice: VoiceId) -> bool {
        self.live.contains(&voice.0)
    }

    pub fn playing_count(&self) -> usize {
        self.live.len()
    }

    /// Seconds of sound made so far: what music is timed by, not the frames drawn.
    pub fn clock(&self) -> f64 {
        self.stats.clock.load(Ordering::Relaxed) as f64 * 1e-9
    }

    /// Load clips at it.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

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
    send: f32,
    out_send: f32,
    duck: f32,
    begins: f64,
    ears: Ears,
    /// Per ear, the head's shadow.
    shade: [f32; 2],
    past: [f32; PAST],
    past_at: usize,
    fresh: bool,
    order: u64,
}

impl Default for Voice {
    fn default() -> Self {
        Voice {
            id: 0,
            clip: None,
            pos: 0.0,
            pitch: 1.0,
            gain: 0.0,
            gain_target: 0.0,
            gain_rate: 0.0,
            fade: 0.0,
            fade_rate: 0.0,
            stopping: false,
            pan: 0.0,
            looping: false,
            bus: 0,
            priority: 0,
            spatial: None,
            lowpass_hz: None,
            filter: [0.0; 2],
            out_gains: [0.0; 2],
            send: 0.0,
            out_send: 0.0,
            duck: 0.0,
            begins: 0.0,
            ears: Ears::default(),
            shade: [0.0; 2],
            past: [0.0; PAST],
            past_at: 0,
            fresh: true,
            order: 0,
        }
    }
}

/// Owns every voice. [`Mixer::render`] is all a backend calls.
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
    /// What the voices send the room, interleaved stereo.
    sent: Box<[f32]>,
    /// One voice's block before its ears.
    dry: Box<[f32]>,
    reverb: Reverb,
    /// 0…1, how far the music and the ambience are held down.
    ducked: f32,
    order: u64,
    stats: Arc<MixerStats>,
    limiter: Limiter,
    squeezer: Squeezer,
    mono: bool,
    /// 1 as it is placed, 0 both sides alike.
    width: f32,
    /// Seconds of sound made.
    clock: f64,
}

/// Seconds the sides take to come together or apart.
const NARROWS_IN: f32 = 0.05;

pub trait OutputSample: Copy {
    /// From -1 … 1, already clamped.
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
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// For a device opened anew at its own rate: the voices play on.
    pub fn set_sample_rate(&mut self, rate: u32) {
        if rate != self.sample_rate && rate > 0 {
            self.sample_rate = rate;
            self.limiter = Limiter::standard(rate);
            let squeeze = self.squeezer.asked();
            self.squeezer = Squeezer::new(rate);
            self.squeezer.set(squeeze);
            let space = self.reverb.space();
            self.reverb = Reverb::new(rate);
            self.reverb.set(space, 0.0);
        }
    }

    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.id != 0).count()
    }

    /// Interleaved stereo.
    pub fn render(&mut self, out: &mut [f32]) {
        self.render_to(out, 2);
    }

    /// Left and right to the first two channels (one gets their mean), the rest silent.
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
        stats
            .clock
            .store((self.clock * 1e9) as u64, Ordering::Relaxed);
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
                Command::Space { space, ramp } => self.reverb.set(space, ramp),
                Command::Squeeze(squeeze) => self.squeezer.set(squeeze),
                Command::Mono(mono) => self.mono = mono,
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
                // The lowest priority, one already fading out first, then the oldest.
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
            send: params.send,
            duck: params.duck.clamp(0.0, 1.0),
            begins: params.begins,
            order: self.order,
            ..Voice::default()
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
                    // Sized so this cannot happen; if it did, leak rather than free in the callback.
                    let _ = std::mem::ManuallyDrop::new(returned);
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
        self.sent[..n * 2].fill(0.0);
        let master_from = self.buses[0].gain;
        for bus in &mut self.buses {
            bus.gain = approach(bus.gain, bus.target, bus.rate * dt);
        }
        let master = self.buses[0].gain;
        let held_down = 1.0 - self.ducked * (1.0 - DUCKED);
        let mut ducking = 0.0f32;
        let listener = self.listener;
        let sample_rate = self.sample_rate;
        let narrow = if self.mono { 0.0 } else { 1.0 };
        self.width = approach(self.width, narrow, dt / NARROWS_IN);
        let width = self.width;
        self.clock += f64::from(dt);
        for slot in 0..self.voices.len() {
            if self.voices[slot].id == 0 {
                continue;
            }
            if self.voices[slot].begins >= self.clock {
                if self.voices[slot].stopping {
                    self.retire(slot);
                }
                continue;
            }
            let bus = self.voices[slot].bus;
            let mut bus_gain = if bus == 0 { 1.0 } else { self.buses[bus].gain };
            if bus == Bus::Music.index() || bus == Bus::Ambience.index() {
                bus_gain *= held_down;
            }
            let v = &mut self.voices[slot];
            v.gain = approach(v.gain, v.gain_target, v.gain_rate * dt);
            v.fade = (v.fade + v.fade_rate * dt).clamp(0.0, 1.0);
            let level = v.gain * v.fade * bus_gain;
            let own_hz = v.lowpass_hz.unwrap_or(OPEN_HZ);
            let (attenuation, pan, cutoff, ears) = match v.spatial {
                Some(spatial) => {
                    let mut placed = listener.placed(spatial.position);
                    // Between the ears, it comes to both at once: summed, nothing is combed out.
                    placed.across *= width;
                    let cutoff = own_hz
                        .min(self.listener_lowpass.unwrap_or(OPEN_HZ))
                        .min(air_hz(placed.distance));
                    (
                        distance_gain(placed.distance, spatial.near, spatial.far),
                        placed.across * SPATIAL_WIDTH,
                        cutoff,
                        Some(Ears::hearing(placed, sample_rate)),
                    )
                }
                None => (1.0, v.pan * width, own_hz, None),
            };
            let (pl, pr) = pan_gains(pan, ears.is_some());
            let g = level * attenuation;
            let end = [g * pl, g * pr];
            // A room's answer falls off slower than the sound itself: far off is mostly room.
            let end_send = level * attenuation.sqrt() * v.send;
            let settled = v.fresh && v.fade_rate <= 0.0;
            let (start, start_send) = if settled {
                (end, end_send)
            } else {
                (v.out_gains, v.out_send)
            };
            let ears_from = if v.fresh {
                ears.unwrap_or_default()
            } else {
                v.ears
            };
            v.fresh = false;
            v.out_gains = end;
            v.out_send = end_send;
            v.ears = ears.unwrap_or_default();
            let clip = v.clip.as_ref().expect("a live voice has a clip");
            let step = v.pitch.max(0.0) as f64 * clip.sample_rate() as f64 / sample_rate as f64;
            let a = one_pole_coefficient(cutoff, sample_rate);
            let silent = start.iter().chain(&end).all(|g| g.abs() < 1e-6)
                && start_send.abs().max(end_send.abs()) < 1e-6;
            let still = if silent {
                skip(clip.frames(), &mut v.pos, step, v.looping, n)
            } else {
                let source = Source {
                    data: &clip.0.samples,
                    channels: clip.channels(),
                    frames: clip.frames(),
                    looping: v.looping,
                    downmix: v.spatial.is_some(),
                };
                let ramp = Ramp::new(start, end, n);
                if ears.is_none() && v.send <= 0.0 && v.duck <= 0.0 {
                    let out = &mut self.block[..n * 2];
                    mix(&source, &mut v.pos, step, out, ramp, a, &mut v.filter)
                } else {
                    let dry = &mut self.dry[..n * 2];
                    dry.fill(0.0);
                    let unity = Ramp::new([1.0; 2], [1.0; 2], n);
                    let still = mix(&source, &mut v.pos, step, dry, unity, a, &mut v.filter);
                    if v.duck > 0.0 {
                        let peak = dry.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                        let heard = peak * (end[0].max(end[1]) + end_send);
                        ducking = ducking.max(v.duck * (heard / DUCK_FULL).min(1.0));
                    }
                    let send = Ramp::new([start_send; 2], [end_send; 2], n);
                    add(dry, &mut self.sent[..n * 2], send);
                    let out = &mut self.block[..n * 2];
                    if ears.is_some() {
                        hear(v, ears_from, dry, out, ramp);
                    } else {
                        add(dry, out, ramp);
                    }
                    still
                }
            };
            let faded_out = v.stopping && v.fade <= 0.0;
            if !still || faded_out {
                self.retire(slot);
            }
        }
        let pace = if ducking > self.ducked {
            DUCK_ATTACK
        } else {
            DUCK_RELEASE
        };
        self.ducked += (ducking - self.ducked) * (1.0 - (-dt / pace).exp());
        self.reverb
            .render(&self.sent[..n * 2], &mut self.block[..n * 2]);
        let frames = self.block[..n * 2].as_chunks_mut::<2>().0;
        if width < 1.0 {
            for frame in frames.iter_mut() {
                let middle = 0.5 * (frame[0] + frame[1]);
                frame[0] = middle + (frame[0] - middle) * width;
                frame[1] = middle + (frame[1] - middle) * width;
            }
        }
        // Before the volume: turned down, the night's mix keeps its shape.
        self.squeezer.render(&mut self.block[..n * 2]);
        // Over the room's answer too: a tail does not outlast the volume turned down.
        let step = (master - master_from) / n as f32;
        let frames = self.block[..n * 2].as_chunks_mut::<2>().0;
        for (i, frame) in frames.iter_mut().enumerate() {
            let gain = master_from + step * (i + 1) as f32;
            frame[0] *= gain;
            frame[1] *= gain;
        }
    }
}

fn add(from: &[f32], out: &mut [f32], mut g: Ramp) {
    for (from, out) in from
        .as_chunks::<2>()
        .0
        .iter()
        .zip(out.as_chunks_mut::<2>().0)
    {
        out[0] += from[0] * g.gl;
        out[1] += from[1] * g.gr;
        g.gl += g.dl;
        g.gr += g.dr;
    }
}

/// A placed voice into the two ears: the far one hears it late, and dulled by the head between.
fn hear(v: &mut Voice, from: Ears, dry: &[f32], out: &mut [f32], mut g: Ramp) {
    const { assert!(PAST.is_power_of_two() && EAR_GAP_MOST as usize + 2 < PAST) };
    let to = v.ears;
    let share = 1.0 / (out.len() / 2).max(1) as f32;
    let late = [
        (to.late[0] - from.late[0]) * share,
        (to.late[1] - from.late[1]) * share,
    ];
    let mut back = from.late;
    for (dry, out) in dry
        .as_chunks::<2>()
        .0
        .iter()
        .zip(out.as_chunks_mut::<2>().0)
    {
        v.past[v.past_at] = dry[0];
        for ear in 0..2 {
            let whole = back[ear] as usize;
            let part = back[ear] - whole as f32;
            let newer = v.past[(v.past_at + PAST - whole) % PAST];
            let older = v.past[(v.past_at + PAST - whole - 1) % PAST];
            let s = newer + (older - newer) * part;
            v.shade[ear] += to.open[ear] * (s - v.shade[ear]);
            back[ear] += late[ear];
        }
        out[0] += v.shade[0] * g.gl;
        out[1] += v.shade[1] * g.gr;
        g.gl += g.dl;
        g.gr += g.dr;
        v.past_at = (v.past_at + 1) % PAST;
    }
}

struct Source<'a> {
    data: &'a [i16],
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

/// Adds a voice into stereo `out` through a one-pole low-pass `a`; false once played out.
fn mix(
    src: &Source,
    pos: &mut f64,
    step: f64,
    out: &mut [f32],
    ramp: Ramp,
    a: f32,
    filter: &mut [f32; 2],
) -> bool {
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

/// A straight copy when `F` (filtering) is off.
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

    fn times(self, by: f32) -> Ramp {
        Ramp {
            gl: self.gl * by,
            gr: self.gr * by,
            dl: self.dl * by,
            dr: self.dr * by,
        }
    }
}

trait Layout {
    /// Frame `i` blended toward frame `j` by `t`, filtered, added to `frame`.
    #[expect(
        clippy::too_many_arguments,
        reason = "the mixer's per-sample step, inlined: no struct between"
    )]
    fn add<const F: bool>(
        data: &[i16],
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
        data: &[i16],
        i: usize,
        j: usize,
        t: f32,
        a: f32,
        y: &mut [f32; 2],
        frame: &mut [f32],
        g: &Ramp,
    ) {
        let (s0, s1) = (f32::from(data[i]), f32::from(data[j]));
        let s = s0 + (s1 - s0) * t;
        pole::<F>(&mut y[0], s, a);
        frame[0] += y[0] * g.gl;
        frame[1] += y[0] * g.gr;
    }
}

#[inline(always)]
fn pair(data: &[i16], i: usize, j: usize, t: f32) -> [f32; 2] {
    [0, 1].map(|side| {
        let [from, to] = [i, j].map(|at| f32::from(data[2 * at + side]));
        from + (to - from) * t
    })
}

impl Layout for Stereo {
    #[inline(always)]
    fn add<const F: bool>(
        data: &[i16],
        i: usize,
        j: usize,
        t: f32,
        a: f32,
        y: &mut [f32; 2],
        frame: &mut [f32],
        g: &Ramp,
    ) {
        let [left, right] = pair(data, i, j, t);
        pole::<F>(&mut y[0], left, a);
        pole::<F>(&mut y[1], right, a);
        frame[0] += y[0] * g.gl;
        frame[1] += y[1] * g.gr;
    }
}

impl Layout for Downmix {
    #[inline(always)]
    fn add<const F: bool>(
        data: &[i16],
        i: usize,
        j: usize,
        t: f32,
        a: f32,
        y: &mut [f32; 2],
        frame: &mut [f32],
        g: &Ramp,
    ) {
        let [left, right] = pair(data, i, j, t);
        pole::<F>(&mut y[0], 0.5 * (left + right), a);
        frame[0] += y[0] * g.gl;
        frame[1] += y[0] * g.gr;
    }
}

/// Runs of frames before the clip's last sample skip end checks; that frame and the wrap do not.
fn run<L: Layout, const F: bool>(
    src: &Source,
    pos: &mut f64,
    step: f64,
    out: &mut [f32],
    ramp: Ramp,
    a: f32,
    filter: &mut [f32; 2],
) -> bool {
    let mut g = ramp.times(1.0 / WHOLE);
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

    /// Its limiter holds nothing back, so a frame comes out as it is asked for.
    fn setup(max_voices: usize) -> (Controller, Mixer) {
        let (ctl, mut mix) = mixer(MixerConfig {
            sample_rate: RATE,
            max_voices,
            command_capacity: 64,
        });
        mix.limiter = Limiter::looking(RATE, crate::LIMIT_CEILING, crate::LIMIT_RELEASE, 0);
        (ctl, mix)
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

    /// Asked for in two callbacks, they are heard from one.
    #[test]
    fn voices_given_a_time_wait_for_it_and_begin_together() {
        let (mut ctl, mut mix) = setup(8);
        let clip = dc(48_000, 0.25);
        let at = VoiceParams::on(Bus::Music).begins(0.1);
        ctl.play(&clip, at);
        pull(&mut mix, 1024);
        ctl.play(&clip, at);
        let dropped = ctl.play(&clip, at);
        ctl.stop(dropped, 0.0);
        assert!((ctl.clock() - 1024.0 / f64::from(RATE)).abs() < 1e-6);
        let out = pull(&mut mix, 9_600);
        let first = out.iter().position(|s| *s != 0.0).expect("heard") / 2;
        let waited = 1024 + first;
        assert!((4_800 - BLOCK_FRAMES..=4_800).contains(&waited), "{waited}");
        assert!((out[2 * first] - 0.5).abs() < 1e-6, "both from its start");
        assert_eq!(mix.active_voices(), 2);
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
    fn what_is_said_once_waits_for_room_in_a_full_queue() {
        let (mut ctl, mut mix) = setup(8);
        let clip = dc(100, 0.25);
        let looped = VoiceParams::on(Bus::Music).looping();
        let before = ctl.play(&clip, looped);
        pull(&mut mix, 128);
        for _ in 0..100 {
            ctl.set_position(before, Vec3::ZERO);
        }
        assert_eq!(ctl.dropped(), 36);
        ctl.stop(before, 0.0);
        let after = ctl.play(&clip, looped);
        let cue = ctl.play(&clip, VoiceParams::on(Bus::Sfx));
        ctl.set_bus_volume(Bus::Music, 0.5, 0.0);
        assert!(ctl.is_playing(after) && !ctl.is_playing(cue));
        pull(&mut mix, 128);
        ctl.update();
        let out = pull(&mut mix, 4096);
        ctl.update();
        assert!(!ctl.is_playing(before), "stopped, if late");
        assert!((out[out.len() - 1] - 0.125).abs() < 1e-6, "{out:?}");
        assert_eq!((mix.active_voices(), ctl.dropped()), (1, 37));
    }

    #[test]
    fn pitch_two_plays_twice_as_fast() {
        let (mut ctl, mut mix) = setup(8);
        let ramp: Vec<f32> = (0..1000).map(|i| i as f32 / 1000.0).collect();
        let clip = Clip::from_interleaved(1, RATE, &ramp, RATE);
        ctl.play(&clip, VoiceParams::on(Bus::Sfx).pitch(2.0));
        let out = pull(&mut mix, 600);
        assert!((out[2 * 100] - 0.2).abs() < 1.0 / WHOLE);
        assert_eq!(out[2 * 550], 0.0, "over after 500 frames");
    }

    #[test]
    fn the_master_turned_down_silences_the_rooms_tail() {
        let (mut ctl, mut mix) = setup(8);
        let space = Space {
            level: 1.0,
            decay: 3.0,
            ..Space::OPEN
        };
        ctl.set_space(space, 0.0);
        let clip = Clip::from_interleaved(1, RATE, &[0.5; 4_000], RATE);
        ctl.play(&clip, VoiceParams::on(Bus::Sfx).send(1.0));
        pull(&mut mix, 8_000);
        let tail = pull(&mut mix, 2_000);
        assert!(tail.iter().any(|s| s.abs() > 1e-4), "the room rings on");
        ctl.set_bus_volume(Bus::Master, 0.0, 0.0);
        pull(&mut mix, 256);
        assert!(pull(&mut mix, 2_000).iter().all(|s| *s == 0.0));
    }

    #[test]
    fn in_mono_both_sides_are_alike_wherever_a_sound_is() {
        let (mut ctl, mut mix) = setup(8);
        let clip = Clip::from_interleaved(2, RATE, &[0.8, 0.0].repeat(40_000), RATE);
        ctl.play(&clip, VoiceParams::on(Bus::Music));
        let tone: Vec<f32> = (0..40_000).map(|i| (i as f32 * 0.3).sin() * 0.2).collect();
        let placed = Clip::from_interleaved(1, RATE, &tone, RATE);
        let at = Spatial::new(Vec3::new(-3.0, 0.0, 0.0), 5.0, 50.0);
        ctl.play(&placed, VoiceParams::on(Bus::Sfx).at(at));
        let apart = pull(&mut mix, 4_000);
        let sides = |out: &[f32]| {
            let (frames, _) = out.as_chunks::<2>();
            frames
                .iter()
                .fold(0.0f32, |most, f| most.max((f[0] - f[1]).abs()))
        };
        assert!(sides(&apart) > 0.5, "apart as they are placed");
        ctl.set_mono(true);
        pull(&mut mix, 4_000);
        let together = pull(&mut mix, 4_000);
        assert!(sides(&together) < 1e-6, "{}", sides(&together));
        assert!(together.iter().any(|s| s.abs() > 0.3), "and still heard");
        ctl.set_mono(false);
        pull(&mut mix, 4_000);
        assert!(sides(&pull(&mut mix, 4_000)) > 0.5, "apart again");
    }

    #[test]
    fn the_night_lifts_a_quiet_mix_whatever_the_volume() {
        let (mut ctl, mut mix) = setup(8);
        let clip = Clip::from_interleaved(1, RATE, &vec![0.01; 96_000], RATE);
        ctl.play(&clip, VoiceParams::on(Bus::Sfx));
        ctl.set_bus_volume(Bus::Master, 0.5, 0.0);
        let plain = pull(&mut mix, 2_000)[3_000];
        ctl.set_squeeze(Some(Squeeze::NIGHT));
        pull(&mut mix, 40_000);
        let lifted = pull(&mut mix, 2_000)[3_000];
        let db = 20.0 * (lifted / plain).log10();
        assert!((db - 12.0).abs() < 0.2, "{db}");
    }

    #[test]
    fn a_voice_playing_changes_its_pitch() {
        let (mut ctl, mut mix) = setup(8);
        let ramp: Vec<f32> = (0..1000).map(|i| i as f32 / 1000.0).collect();
        let clip = Clip::from_interleaved(1, RATE, &ramp, RATE);
        let id = ctl.play(&clip, VoiceParams::on(Bus::Sfx));
        pull(&mut mix, 100);
        ctl.set_pitch(id, 3.0);
        let out = pull(&mut mix, 200);
        assert!((out[2 * 100] - 0.4).abs() < 1.0 / WHOLE, "{}", out[2 * 100]);
    }

    #[test]
    fn buses_scale_their_voices_and_master_scales_all() {
        let (mut ctl, mut mix) = setup(8);
        ctl.set_bus_volume(Bus::Music, 0.5, 0.0);
        ctl.set_bus_volume(Bus::Master, 0.5, 0.0);
        ctl.play(&dc(48_000, 1.0), VoiceParams::on(Bus::Music).looping());
        let out = pull(&mut mix, 1024);
        assert!((out[2000] - 0.25).abs() < 1.0 / WHOLE);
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
        // Under the limiter's ceiling throughout, so the levels read as they are.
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

    #[test]
    fn a_room_answers_what_is_sent_to_it_and_nothing_else() {
        let tail = |send: f32| {
            let (mut ctl, mut mix) = setup(8);
            let space = Space {
                level: 0.5,
                decay: 1.0,
                damping_hz: 8_000.0,
                reach: 0.03,
                size: 0.5,
            };
            ctl.set_space(space, 0.0);
            ctl.play(&dc(480, 0.5), VoiceParams::on(Bus::Sfx).send(send));
            pull(&mut mix, 1024);
            pull(&mut mix, 9_600).iter().map(|s| s * s).sum::<f32>()
        };
        assert_eq!(tail(0.0), 0.0);
        assert!(tail(1.0) > 1e-3);
    }

    #[test]
    fn a_ducking_voice_holds_the_music_down_and_lets_it_back() {
        let (mut ctl, mut mix) = setup(8);
        ctl.play(&dc(48_000, 0.2), VoiceParams::on(Bus::Music).looping());
        pull(&mut mix, 256);
        let silent_but_loud: Vec<f32> = (0..24_000)
            .map(|i| if i % 2 == 0 { 0.5 } else { -0.5 })
            .collect();
        let boom = Clip::from_interleaved(1, RATE, &silent_but_loud, RATE);
        ctl.play(&boom, VoiceParams::on(Bus::Sfx).duck(1.0));
        let mean = |out: &[f32]| out.iter().sum::<f32>() / out.len() as f32;
        pull(&mut mix, 19_200);
        let under = mean(&pull(&mut mix, 2_560));
        assert!((under - 0.2 * DUCKED).abs() < 0.01, "{under}");
        pull(&mut mix, 5 * 48_000);
        let back = mean(&pull(&mut mix, 2_560));
        assert!((back - 0.2).abs() < 0.01, "{back}");
    }

    #[test]
    fn a_sound_to_the_right_reaches_the_left_ear_later() {
        let (mut ctl, mut mix) = setup(8);
        let mut click = vec![0.0; 4_800];
        click[1_000..1_010].fill(0.8);
        let clip = Clip::from_interleaved(1, RATE, &click, RATE);
        let at = Spatial::new(Vec3::new(2.0, 0.0, 0.0), 4.0, 40.0);
        ctl.play(&clip, VoiceParams::on(Bus::Sfx).at(at));
        let out = pull(&mut mix, 2_048);
        let first = |ear: usize| {
            let loudest = out.chunks(2).map(|f| f[ear].abs()).fold(0.0, f32::max);
            out.chunks(2)
                .position(|f| f[ear].abs() > 0.2 * loudest)
                .unwrap()
        };
        let gap = first(0) - first(1);
        let whole = (crate::EAR_GAP * RATE as f32) as usize;
        assert!((whole - 2..=whole + 4).contains(&gap), "{gap} samples");
    }
}
