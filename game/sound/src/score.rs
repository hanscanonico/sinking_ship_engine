//! The match's music by its stakes: layers over the tune, in its key and on its beat (ADR 0180).

use shoal_audio::{Bus, Controller, VoiceId, VoiceParams};

use crate::kit::{Clips, SoundKit};
use crate::mix::db_to_gain;
use crate::music::MUSIC_PRIORITY;

/// Seconds in a bar of the tune: 100 beats a minute, four to the bar.
pub const BAR: f32 = 2.4;
/// Bars a layer takes to come in, and to go.
const COMES: f32 = 1.0;
const GOES: f32 = 3.0;
/// The tension over which each layer comes in, from unheard to full.
const ENTERS: [(f32, f32); 3] = [(0.12, 0.45), (0.38, 0.65), (0.68, 0.92)];

/// Metres over the sea under which it is at your feet.
const AT_YOUR_FEET: f32 = 4.0;

/// Seconds in which a tension that lasts grows familiar, and how much of it is then let go.
const FAMILIAR: f32 = 45.0;
const LET_GO: f32 = 0.35;

/// What the match is at for the one listening.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stakes {
    /// Since the strike.
    pub sinking: bool,
    /// Seats still in, and at the start.
    pub left: usize,
    pub seats: usize,
    /// Metres from the listener's feet down to the sea.
    pub over_sea: f32,
    pub under: bool,
    /// 0 to 1: the blows round the listener of late.
    pub heat: f32,
    /// 1 warm, 0 lost to the cold.
    pub warmth: f32,
}

/// 0 calm to 1.
pub fn tension(stakes: &Stakes) -> f32 {
    let heat = 0.3 * stakes.heat;
    if !stakes.sinking {
        return heat;
    }
    let last = match stakes.left {
        0..=2 => 1.0,
        3 => 0.85,
        left => 0.35 * (1.0 - left as f32 / stakes.seats.max(1) as f32),
    };
    let sea = 0.35 * (1.0 - stakes.over_sea / AT_YOUR_FEET).clamp(0.0, 1.0);
    let body = if stakes.under { 0.8 } else { 0.0 };
    let cold = 0.8 * (1.0 - stakes.warmth / 0.35).clamp(0.0, 1.0);
    let built = 0.2 + last + sea + heat;
    built.max(body).max(cold).min(1.0)
}

/// How far in each layer is, 0 to 1.
pub fn layers(tension: f32) -> [f32; 3] {
    ENTERS.map(|(from, to)| {
        let t = ((tension - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    })
}

#[derive(Default)]
pub struct Score {
    voices: Vec<VoiceId>,
    /// How far in each is asked to be.
    levels: [f32; 3],
    /// Seconds into the bar.
    beat: f32,
    /// The tension of late, slowly followed.
    familiar: f32,
}

impl Score {
    /// With the tune, in the same breath: all of them loop in whole bars, so they stay together.
    pub(crate) fn start(&mut self, ctl: &mut Controller, clips: &mut Clips, kit: &SoundKit) {
        self.stop(ctl, 0.0);
        let loaded: Vec<_> = kit
            .music
            .layers
            .iter()
            .filter_map(|layer| clips.load(&layer.file).ok())
            .collect();
        // One missing would shift the others' places.
        if loaded.len() != ENTERS.len() {
            return;
        }
        let params = VoiceParams::on(Bus::Music)
            .looping()
            .gain(0.0)
            .priority(MUSIC_PRIORITY);
        self.voices = loaded.iter().map(|clip| ctl.play(clip, params)).collect();
        (self.levels, self.beat, self.familiar) = ([0.0; 3], 0.0, 0.0);
    }

    /// Once a frame while the match's tune plays; a layer comes and goes on the bar.
    pub fn update(&mut self, ctl: &mut Controller, kit: &SoundKit, dt: f32, tension: f32) {
        self.beat += dt;
        self.familiar += (tension - self.familiar) * (1.0 - (-dt / FAMILIAR).exp());
        if self.beat < BAR {
            return;
        }
        self.beat %= BAR;
        // The last two, or the very worst, are never let go.
        let asked = layers(if tension >= 1.0 {
            1.0
        } else {
            tension - LET_GO * self.familiar
        });
        for (at, voice) in self.voices.iter().enumerate() {
            let from = self.levels[at];
            // No faster down than up over GOES bars, so a lull between blows does not empty it.
            let to = asked[at].max(from - 1.0 / GOES);
            if (to - from).abs() < 1e-3 {
                continue;
            }
            self.levels[at] = to;
            let gain = db_to_gain(kit.music.layers[at].db) * to;
            ctl.set_gain(*voice, gain, COMES * BAR);
        }
    }

    pub fn levels(&self) -> [f32; 3] {
        self.levels
    }

    pub(crate) fn stop(&mut self, ctl: &mut Controller, fade: f32) {
        for voice in self.voices.drain(..) {
            ctl.stop(voice, fade);
        }
        self.levels = [0.0; 3];
    }
}
