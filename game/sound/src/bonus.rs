//! Each bonus aboard hums (MatchAudio.KeepHumming); the finder pings (BonusSeeker).

use std::collections::HashMap;

use glam::Vec3;
use shoal_audio::{Bus, Controller, Spatial, VoiceId, VoiceParams};

use crate::acoustics::Arrival;
use crate::ambience::BED_RAMP;
use crate::kit::{Clips, SoundKit};
use crate::mix::db_to_gain;
use crate::CueKind;

/// Metres from the listener's feet to the bonus past which nothing pings.
pub const RANGE: f64 = 30.0;
/// Metres along her up: over a jump (0.9), under a deck over another (a body, 1.7, and more).
pub const LEVEL: f64 = 1.5;
/// Within this many metres the ping comes at its quickest and highest.
pub const CLOSE: f64 = 1.5;
/// Seconds between pings at the range's edge…
pub const SLOWEST: f64 = 1.4;
/// …and within `CLOSE`.
pub const QUICKEST: f64 = 0.18;
/// The ping's pitch at the range's edge…
pub const LOWEST: f64 = 1.0;
/// …and within `CLOSE`.
pub const HIGHEST: f64 = 1.3;

/// The Unity game's BonusSeeker: a metal detector's ping, faster and higher the closer.
#[derive(Clone, Debug, Default)]
pub struct BonusSeeker {
    /// Kept while nothing is sought, so a train coming back carries on rather than bursting.
    until: f64,
}

impl BonusSeeker {
    /// 0 at `RANGE` and beyond, 1 within `CLOSE`.
    pub fn closeness(distance: f64) -> f64 {
        ((RANGE - distance) / (RANGE - CLOSE)).clamp(0.0, 1.0)
    }

    pub fn interval(distance: f64) -> f64 {
        SLOWEST + (QUICKEST - SLOWEST) * BonusSeeker::closeness(distance)
    }

    pub fn pitch(distance: f64) -> f64 {
        LOWEST + (HIGHEST - LOWEST) * BonusSeeker::closeness(distance)
    }

    /// The wait never outlasts the interval now, so a train quickens at once as the bonus nears.
    pub fn ping(&mut self, delta: f64, distance: f64) -> bool {
        if distance > RANGE {
            return false;
        }
        let every = BonusSeeker::interval(distance);
        self.until = self.until.min(every) - delta;
        if self.until > 0.0 {
            return false;
        }
        self.until += every;
        if self.until <= 0.0 {
            self.until = every;
        }
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BonusAboard {
    /// CuePlanner keyed hums by position; a spot is the same thing.
    pub spot: usize,
    /// World space, where it is heard from, with what its way there took from it.
    pub heard: Arrival,
    /// Metres from the ears to where it is heard.
    pub away: f32,
}

/// A hum at each bonus aboard, the same voice for as long as it lies there; and the ping.
#[derive(Default)]
pub struct BonusSounds {
    hums: HashMap<usize, VoiceId>,
    seeker: BonusSeeker,
    ping: Option<VoiceId>,
}

impl BonusSounds {
    pub fn new() -> BonusSounds {
        BonusSounds::default()
    }

    pub fn humming(&self) -> usize {
        self.hums.len()
    }

    /// Moves each hum with her; ends those taken.
    pub fn keep_humming(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        aboard: &[BonusAboard],
    ) {
        let spec = kit.cue(CueKind::Hum);
        let far = spec.far.max(spec.near * 1.5);
        // One out of earshot is silent, and would hold a voice all the same.
        let near = |bonus: &&BonusAboard| bonus.away < far;
        for bonus in aboard.iter().filter(near) {
            match self.hums.get(&bonus.spot) {
                Some(&voice) => {
                    ctl.set_position(voice, bonus.heard.at);
                    ctl.set_gain(voice, db_to_gain(spec.db) * bonus.heard.gain, BED_RAMP);
                    ctl.set_lowpass(voice, bonus.heard.hz);
                }
                None => {
                    let Some(clip) = kit
                        .files(CueKind::Hum, Default::default())
                        .first()
                        .and_then(|n| clips.load(n).ok())
                    else {
                        continue;
                    };
                    let mut params = VoiceParams::on(Bus::Sfx)
                        .looping()
                        .gain(db_to_gain(spec.db) * bonus.heard.gain)
                        .priority(spec.priority)
                        .send(spec.send)
                        .at(Spatial::new(bonus.heard.at, spec.near, far));
                    params.lowpass_hz = bonus.heard.hz;
                    self.hums.insert(bonus.spot, ctl.play(&clip, params));
                }
            }
        }
        self.hums.retain(|spot, voice| {
            let kept = aboard.iter().filter(near).any(|b| b.spot == *spot);
            if !kept {
                ctl.stop(*voice, 0.05);
            }
            kept
        });
    }

    /// `sought`: the nearest bonus within `RANGE` and its distance from the listener's feet.
    pub fn keep_seeking(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        delta: f64,
        sought: Option<(Vec3, f64)>,
    ) -> bool {
        let Some((at, distance)) = sought else {
            self.seeker.ping(delta, f64::INFINITY);
            return false;
        };
        if let Some(voice) = self.ping {
            ctl.set_position(voice, at);
        }
        if !self.seeker.ping(delta, distance) {
            return false;
        }
        let spec = kit.cue(CueKind::Seek);
        let Some(clip) = kit
            .files(CueKind::Seek, Default::default())
            .first()
            .and_then(|n| clips.load(n).ok())
        else {
            return false;
        };
        if let Some(voice) = self.ping.take() {
            ctl.stop(voice, 0.01);
        }
        let far = spec.far.max(spec.near * 1.5);
        let params = VoiceParams::on(Bus::Sfx)
            .gain(db_to_gain(spec.db))
            .pitch(BonusSeeker::pitch(distance) as f32)
            .priority(spec.priority)
            .at(Spatial::new(at, spec.near, far));
        self.ping = Some(ctl.play(&clip, params));
        true
    }

    pub fn stop(&mut self, ctl: &mut Controller) {
        #[expect(clippy::iter_over_hash_type, reason = "every hum stops, in any order")]
        for (_, voice) in self.hums.drain() {
            ctl.stop(voice, 0.1);
        }
        if let Some(voice) = self.ping.take() {
            ctl.stop(voice, 0.05);
        }
    }
}
