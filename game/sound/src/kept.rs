//! What goes on sounding: her engine, the water running into her, her alarm, the listener's body.

use std::collections::HashMap;

use glam::Vec3;
use shoal_audio::{Bus, Clip, Controller, Spatial, VoiceId, VoiceParams};

use crate::acoustics::Arrival;
use crate::ambience::BED_RAMP;
use crate::kit::{Clips, KeptSpec, SoundKit};
use crate::mix::db_to_gain;
use crate::rng::Rng;

/// Seconds her engine takes to come to its pace, and to run down once its room has drowned.
const SPIN_UP: f32 = 4.0;
const RUN_DOWN: f32 = 9.0;
/// The share of its pace at which it is last heard.
const LAST_TURN: f32 = 0.3;

/// The pours kept sounding at once, the loudest.
pub const POURS: usize = 5;
/// M³/s: what runs less is not heard, and what runs more is no louder.
const TRICKLE: f32 = 0.02;
const TORRENT: f32 = 6.0;
/// What a trickle stands under a torrent, dB, and the pitch of each.
const TRICKLE_DB: f32 = -20.0;
const TRICKLE_PITCH: f32 = 1.45;
const TORRENT_PITCH: f32 = 0.8;

/// Seconds the alarm rings from the strike, and between strokes of its bell.
pub const ALARM_RINGS: f32 = 16.0;
const ALARM_EVERY: f32 = 0.36;

/// Seconds her boilers take to lift their valves once her engine stops, and then blow off for.
const LIFTS: f32 = 2.5;
pub const BLOWS_OFF: f32 = 50.0;

/// The share of stamina gone from which breath is heard.
const WINDED: f32 = 0.45;
/// The share of warmth left under which the cold is in it.
const COLD: f32 = 0.35;
/// Seconds between breaths, in and out counted each, barely winded and run dry.
const BREATH_SLOW: f32 = 1.25;
const BREATH_QUICK: f32 = 0.62;
/// Beats a second.
const HEART_SLOW: f32 = 1.1;
const HEART_QUICK: f32 = 2.3;
/// What the gentlest breath and beat stand under the hardest, dB.
const GENTLE_DB: f32 = -16.0;
/// Seconds under water after which the ears' seat comes up gasping.
const HELD: f32 = 1.5;

/// Water running through an opening of hers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pour {
    pub opening: usize,
    pub heard: Arrival,
    /// M³/s.
    pub flow: f32,
}

/// The listener's own, 0…1: 1 fresh and 1 warm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub stamina: f32,
    pub warmth: f32,
    pub under: bool,
    /// Over a man's voice ([`crate::player::voice_of`]).
    pub voice: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Kept<'a> {
    /// Her engine, and whether it is still driven.
    pub engine: Option<(Arrival, bool)>,
    pub pours: &'a [Pour],
    /// Her alarm's place, and the seconds since the strike.
    pub alarm: Option<(Arrival, f32)>,
    pub body: Option<Body>,
    /// The fire heard loudest, and how well it burns, 0 to 1.
    pub fire: Option<(Arrival, f32)>,
    /// The funnel her steam is heard from, while one stands.
    pub funnel: Option<Arrival>,
    /// The room straining heard loudest, and how near it is to bursting, 0 to 1.
    pub seams: Option<(Arrival, f32)>,
    /// The lift under way heard loudest, and the share of its best pace it is at.
    pub lift: Option<(Arrival, f32)>,
}

#[derive(Default)]
pub struct KeptSounds {
    engine: Option<VoiceId>,
    /// 0 stopped, 1 at its pace.
    spin: f32,
    pours: HashMap<usize, VoiceId>,
    stroke: f32,
    breath: f32,
    breathes_in: bool,
    beat: f32,
    held: f32,
    fire: Option<VoiceId>,
    steam: Option<VoiceId>,
    seams: Option<VoiceId>,
    lift: Option<VoiceId>,
    /// Seconds since her engine stopped; none while it turns or before it has.
    stopped: Option<f32>,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// 0 for a trickle, 1 for a torrent, evenly in octaves of water.
pub fn torrent(flow: f32) -> f32 {
    ((flow.abs().max(TRICKLE) / TRICKLE).log2() / (TORRENT / TRICKLE).log2()).clamp(0.0, 1.0)
}

/// How hard the listener breathes and how hard its heart beats, each 0 (unheard) to 1.
pub fn strain(body: &Body) -> (f32, f32) {
    let over = |low: f32, v: f32| ((v - low) / (1.0 - low)).clamp(0.0, 1.0);
    let winded = over(WINDED, 1.0 - body.stamina);
    let cold = over(1.0 - COLD, 1.0 - body.warmth);
    (winded.max(0.6 * cold), cold.max(0.7 * over(0.3, winded)))
}

fn voiced(spec: &KeptSpec, clip_gain: f32, heard: Arrival) -> VoiceParams {
    let mut params = VoiceParams::on(Bus::Sfx)
        .gain(clip_gain * heard.gain)
        .priority(spec.priority)
        .send(spec.send)
        .at(Spatial::new(heard.at, spec.near, spec.far));
    params.lowpass_hz = heard.hz;
    params
}

/// Moves a loop with what it stands for.
fn keep(ctl: &mut Controller, voice: VoiceId, gain: f32, pitch: f32, heard: Arrival) {
    ctl.set_position(voice, heard.at);
    ctl.set_gain(voice, gain * heard.gain, BED_RAMP);
    ctl.set_pitch(voice, pitch);
    ctl.set_lowpass(voice, heard.hz);
}

impl KeptSounds {
    /// How many pours are kept sounding.
    pub fn pours_kept(&self) -> usize {
        self.pours.len()
    }

    /// 0 stopped, 1 at its pace.
    pub fn spin(&self) -> f32 {
        self.spin
    }

    pub fn update(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        rng: &mut Rng,
        dt: f32,
        kept: &Kept,
    ) {
        self.turn(ctl, clips, kit, dt, kept.engine);
        self.pour(ctl, clips, kit, rng, kept.pours);
        self.ring(ctl, clips, kit, dt, kept.alarm);
        self.live(ctl, clips, kit, rng, dt, kept.body);
        hold(&mut self.fire, ctl, clips, &kit.kept.fire, kept.fire);
        let blowing = self.blows_off(dt, kept.engine.map(|(_, driven)| driven));
        let steam = kept.funnel.map(|heard| (heard, blowing));
        hold(&mut self.steam, ctl, clips, &kit.kept.steam, steam);
        let near = kept.seams.map_or(0.0, |(_, near)| near);
        let hiss = kept
            .seams
            .map(|(heard, near)| (heard, lerp(0.12, 1.0, near * near)));
        hold(&mut self.seams, ctl, clips, &kit.kept.seams, hiss);
        if let Some(voice) = self.seams {
            // It climbs as she is pressed harder: a warning by itself, to a back turned on it.
            ctl.set_pitch(voice, kit.kept.seams.pitch * lerp(0.8, 1.35, near));
        }
        let pace = kept.lift.map_or(0.0, |(_, pace)| pace);
        let winding = kept.lift.map(|(heard, pace)| (heard, pace.sqrt()));
        hold(&mut self.lift, ctl, clips, &kit.kept.lift, winding);
        if let Some(voice) = self.lift {
            ctl.set_pitch(voice, kit.kept.lift.pitch * lerp(0.6, 1.0, pace));
        }
    }

    /// 0 to 1: nothing while her engine turns, all of it just after it stops.
    fn blows_off(&mut self, dt: f32, driven: Option<bool>) -> f32 {
        self.stopped = match (driven, self.stopped) {
            (Some(false), since) => Some(since.map_or(0.0, |since| since + dt)),
            _ => None,
        };
        self.steam()
    }

    /// 0 to 1, her steam now.
    pub fn steam(&self) -> f32 {
        self.stopped.map_or(0.0, |since| {
            (since / LIFTS).min(1.0) * (1.0 - (since - LIFTS) / BLOWS_OFF).clamp(0.0, 1.0)
        })
    }

    fn turn(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        dt: f32,
        engine: Option<(Arrival, bool)>,
    ) {
        let spec = &kit.kept.engine;
        let Some((heard, driven)) = engine else {
            if let Some(voice) = self.engine.take() {
                ctl.stop(voice, 0.4);
            }
            return;
        };
        if self.engine.is_none() && driven {
            // She has been under way for days.
            self.spin = 1.0;
        }
        self.spin = if driven {
            (self.spin + dt / SPIN_UP).min(1.0)
        } else {
            (self.spin - dt / RUN_DOWN).max(0.0)
        };
        if self.spin <= LAST_TURN && !driven {
            if let Some(voice) = self.engine.take() {
                ctl.stop(voice, 0.4);
            }
            return;
        }
        let gain = db_to_gain(spec.db) * (self.spin - LAST_TURN) / (1.0 - LAST_TURN);
        match self.engine {
            Some(voice) => keep(ctl, voice, gain, self.spin, heard),
            None => {
                if let Some(clip) = first(clips, spec) {
                    let params = voiced(spec, gain, heard).looping().fade_in(0.5);
                    self.engine = Some(ctl.play(&clip, params));
                }
            }
        }
    }

    fn pour(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        rng: &mut Rng,
        pours: &[Pour],
    ) {
        let spec = &kit.kept.pour;
        for pour in pours.iter().take(POURS) {
            let share = torrent(pour.flow);
            let gain = db_to_gain(spec.db + lerp(TRICKLE_DB, 0.0, share));
            let pitch = lerp(TRICKLE_PITCH, TORRENT_PITCH, share);
            match self.pours.get(&pour.opening) {
                Some(&voice) => keep(ctl, voice, gain, pitch, pour.heard),
                None => {
                    let Some(clip) = first(clips, spec) else {
                        return;
                    };
                    // No two in step: they are one recording.
                    let from = rng.range(0.0, clip.duration());
                    let params = voiced(spec, gain, pour.heard)
                        .looping()
                        .pitch(pitch)
                        .fade_in(0.6)
                        .start_at(from);
                    self.pours.insert(pour.opening, ctl.play(&clip, params));
                }
            }
        }
        self.pours.retain(|opening, voice| {
            let runs = pours.iter().take(POURS).any(|p| p.opening == *opening);
            if !runs {
                ctl.stop(*voice, 0.8);
            }
            runs
        });
    }

    fn ring(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        dt: f32,
        alarm: Option<(Arrival, f32)>,
    ) {
        self.stroke -= dt;
        let Some((heard, since)) = alarm.filter(|(_, since)| *since < ALARM_RINGS) else {
            return;
        };
        if self.stroke > 0.0 {
            return;
        }
        self.stroke = ALARM_EVERY;
        let spec = &kit.kept.alarm;
        // The hand on the bell tires over its last third.
        let tires = ((ALARM_RINGS - since) / (ALARM_RINGS / 3.0)).min(1.0);
        if let Some(clip) = first(clips, spec) {
            let gain = db_to_gain(spec.db - 8.0 * (1.0 - tires));
            ctl.play(&clip, voiced(spec, gain, heard).pitch(spec.pitch));
        }
    }

    fn live(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        rng: &mut Rng,
        dt: f32,
        body: Option<Body>,
    ) {
        let Some(body) = body else {
            (self.breath, self.beat, self.held) = (0.0, 0.0, 0.0);
            return;
        };
        let (breathes, beats) = strain(&body);
        self.beat -= dt;
        if beats > 0.0 && self.beat <= 0.0 {
            self.beat = 1.0 / lerp(HEART_SLOW, HEART_QUICK, beats);
            let spec = &kit.kept.heart;
            self.inward(ctl, clips, rng, spec, beats, 1.0);
        }

        if body.under {
            self.held += dt;
            self.breath = 0.0;
            self.breathes_in = true;
            return;
        }
        if self.held > HELD {
            self.breathes_in = false;
            self.breath = BREATH_QUICK;
            let spec = &kit.kept.breath_in;
            self.inward(ctl, clips, rng, spec, 1.0, 0.92 * body.voice);
        }
        self.held = 0.0;
        self.breath -= dt;
        if breathes > 0.0 && self.breath <= 0.0 {
            self.breath = lerp(BREATH_SLOW, BREATH_QUICK, breathes) * rng.range(0.92, 1.08);
            let spec = if self.breathes_in {
                &kit.kept.breath_in
            } else {
                &kit.kept.breath_out
            };
            self.breathes_in = !self.breathes_in;
            self.inward(ctl, clips, rng, spec, breathes, body.voice);
        }
    }

    /// Heard in the head, `share` 0…1 of its hardest.
    fn inward(
        &self,
        ctl: &mut Controller,
        clips: &mut Clips,
        rng: &mut Rng,
        spec: &KeptSpec,
        share: f32,
        voice: f32,
    ) {
        let Some(name) = spec.files.get(rng.below(spec.files.len().max(1))) else {
            return;
        };
        if let Ok(clip) = clips.load(name) {
            let gain = db_to_gain(spec.db + lerp(GENTLE_DB, 0.0, share));
            ctl.play(
                &clip,
                VoiceParams::on(Bus::Sfx)
                    .gain(gain)
                    .pitch(spec.pitch * voice * rng.range(0.96, 1.04))
                    .priority(spec.priority)
                    .send(spec.send),
            );
        }
    }

    pub fn stop(&mut self, ctl: &mut Controller) {
        if let Some(voice) = self.engine.take() {
            ctl.stop(voice, 0.5);
        }
        let held = [
            &mut self.fire,
            &mut self.steam,
            &mut self.seams,
            &mut self.lift,
        ];
        for voice in held.into_iter().filter_map(Option::take) {
            ctl.stop(voice, 0.5);
        }
        #[expect(clippy::iter_over_hash_type, reason = "every pour stops, in any order")]
        for (_, voice) in self.pours.drain() {
            ctl.stop(voice, 0.5);
        }
    }
}

/// A loop kept up while it is heard at some level, and let go once at none.
fn hold(
    slot: &mut Option<VoiceId>,
    ctl: &mut Controller,
    clips: &mut Clips,
    spec: &KeptSpec,
    heard: Option<(Arrival, f32)>,
) {
    let Some((heard, level)) = heard.filter(|(_, level)| *level > 0.01) else {
        if let Some(voice) = slot.take() {
            ctl.stop(voice, 0.8);
        }
        return;
    };
    let gain = db_to_gain(spec.db) * level;
    match *slot {
        Some(voice) => keep(ctl, voice, gain, spec.pitch, heard),
        None => {
            if let Some(clip) = first(clips, spec) {
                let params = voiced(spec, gain, heard).looping().fade_in(0.8);
                *slot = Some(ctl.play(&clip, params.pitch(spec.pitch)));
            }
        }
    }
}

fn first(clips: &mut Clips, spec: &KeptSpec) -> Option<Clip> {
    clips.load(spec.files.first()?).ok()
}

/// The loudest first: what runs, over how far off it is heard.
pub fn loudest_first(pours: &mut [Pour], ears: Vec3) {
    let loud = |pour: &Pour| {
        db_to_gain(lerp(TRICKLE_DB, 0.0, torrent(pour.flow))) * pour.heard.gain
            / ears.distance(pour.heard.at).max(1.0)
    };
    pours.sort_by(|a, b| loud(b).total_cmp(&loud(a)).then(a.opening.cmp(&b.opening)));
}
