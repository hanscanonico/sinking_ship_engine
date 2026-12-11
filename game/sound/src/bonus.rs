//! The bonuses aboard as heard: each hums where it lies (MatchAudio.KeepHumming), and the
//! finder pings from the one nearest the listener (BonusSeeker, MatchAudio.KeepSeeking).

use std::collections::HashMap;

use glam::Vec3;
use shoal_audio::{Bus, Controller, Spatial, VoiceId, VoiceParams};

use crate::kit::{Clips, CueKind, SoundKit};
use crate::mix::db_to_gain;

/// Metres from the listener's feet to the bonus past which nothing pings.
pub const RANGE: f64 = 30.0;
/// Metres over or under the listener's feet, along her up, past which a bonus is on another
/// floor and nothing pings: over a jump (0.9), under a deck over another (a body, 1.7, and more).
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

/// The finder's pace (the Unity game's BonusSeeker): a metal detector's ping, faster and a
/// little higher the closer the bonus.
#[derive(Clone, Debug, Default)]
pub struct BonusSeeker {
    /// Seconds until the next ping, kept while nothing is sought so a train coming back
    /// carries on rather than bursting.
    until: f64,
}

impl BonusSeeker {
    /// How near so many metres is: 0 at `RANGE` and beyond, 1 within `CLOSE`.
    pub fn closeness(distance: f64) -> f64 {
        ((RANGE - distance) / (RANGE - CLOSE)).clamp(0.0, 1.0)
    }

    /// Seconds between pings with the bonus so many metres off.
    pub fn interval(distance: f64) -> f64 {
        SLOWEST + (QUICKEST - SLOWEST) * BonusSeeker::closeness(distance)
    }

    /// The ping's pitch with the bonus so many metres off.
    pub fn pitch(distance: f64) -> f64 {
        LOWEST + (HIGHEST - LOWEST) * BonusSeeker::closeness(distance)
    }

    /// Whether a ping sounds this frame, `delta` seconds on, the bonus `distance` metres off
    /// (infinity for none: nothing pings and the wait left is kept). The wait is never
    /// longer than the interval now, so a train quickens at once as the bonus nears.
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

/// A bonus aboard: something that tells it from the others while it lies there (its spot)
/// and where it is, world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BonusAboard {
    /// Its spot's index (CuePlanner keyed hums by position; a spot is the same thing).
    pub spot: usize,
    /// Where it lies now, on the piece of her it lies along.
    pub at: Vec3,
}

/// A hum at each bonus aboard, the same voice for as long as it lies there; and the ping.
#[derive(Default)]
pub struct BonusSounds {
    hums: HashMap<usize, VoiceId>,
    seeker: BonusSeeker,
    ping: Option<VoiceId>,
}

impl BonusSounds {
    /// None humming.
    pub fn new() -> BonusSounds {
        BonusSounds::default()
    }

    /// Bonuses humming now.
    pub fn humming(&self) -> usize {
        self.hums.len()
    }

    /// Keeps a hum at every bonus aboard and moves it with her; ends those taken.
    pub fn keep_humming(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        aboard: &[BonusAboard],
    ) {
        let spec = kit.cue(CueKind::Hum);
        for bonus in aboard {
            match self.hums.get(&bonus.spot) {
                Some(&voice) => ctl.set_position(voice, bonus.at),
                None => {
                    let Some(clip) = kit
                        .files(CueKind::Hum, Default::default())
                        .first()
                        .and_then(|n| clips.load(n).ok())
                    else {
                        continue;
                    };
                    let far = spec.far.max(spec.near * 1.5);
                    let params = VoiceParams::on(Bus::Sfx)
                        .looping()
                        .gain(db_to_gain(spec.db))
                        .priority(spec.priority)
                        .at(Spatial::new(bonus.at, spec.near, far));
                    self.hums.insert(bonus.spot, ctl.play(&clip, params));
                }
            }
        }
        self.hums.retain(|spot, voice| {
            let kept = aboard.iter().any(|b| b.spot == *spot);
            if !kept {
                ctl.stop(*voice, 0.05);
            }
            kept
        });
    }

    /// Pings from the bonus sought — the one nearest the listener's feet within `RANGE`
    /// (`at`, `distance` from the feet) or `None` — `delta` seconds on.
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

    /// Silences every hum and the ping.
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
