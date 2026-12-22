//! The beds under all else (sea, wind, rush, lap, hull, under), and the cues' underwater muffling.

use shoal_audio::{Bus, Controller, VoiceId, VoiceParams};

use crate::kit::{Clips, SoundKit};
use crate::mix::{self, db_to_gain};
use crate::rng::Rng;

/// Seconds the mix takes from open deck to enclosed.
pub const ENCLOSE_SECONDS: f32 = 0.25;
/// Seconds the cues take to go muffled as the ears go under (and clear as they surface).
pub const UNDER_SECONDS: f32 = 0.15;
/// Beds are never stolen for a cue.
pub const BED_PRIORITY: u8 = 250;
/// Seconds a bed's level glides to each frame's (hides the frame steps).
pub const BED_RAMP: f32 = 0.05;

/// MatchAudio.LateUpdate and ReadSinking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surroundings {
    /// Metres: the camera's height less the eye height.
    pub above_sea: f32,
    /// 0 on deck to 1 deep in her ([`crate::acoustics::shelter`]).
    pub shelter: f32,
    pub under: bool,
    /// 0 to 1: a blast close by still in the ears.
    pub stunned: f32,
    /// M/s: her sink now less a second ago.
    pub sink_rate: f32,
    /// M/s (AmbienceMix.CellRise).
    pub cell_rise: f32,
    /// Over the listener's cell's floor, m; `-inf` for none.
    pub cell_depth: f32,
}

impl Default for Surroundings {
    fn default() -> Self {
        Surroundings {
            above_sea: 10.0,
            shelter: 0.0,
            under: false,
            stunned: 0.0,
            sink_rate: 0.0,
            cell_rise: 0.0,
            cell_depth: f32::NEG_INFINITY,
        }
    }
}

/// Cutoffs in Hz; on the menu only the sea and the wind are over 0, and the cues are open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BedMix {
    pub sea: f32,
    pub sea_hz: f32,
    pub wind: f32,
    pub wind_hz: f32,
    pub rush: f32,
    pub lap: f32,
    pub hull: f32,
    pub under: f32,
    pub cue_hz: f32,
}

impl BedMix {
    /// What all that is heard is under, or `None` with the ears clear.
    pub fn dulled(&self) -> Option<f32> {
        (self.cue_hz < mix::OPEN_HZ as f32 - 1.0).then_some(self.cue_hz)
    }
}

pub struct Beds {
    sea: Option<VoiceId>,
    wind: Option<VoiceId>,
    rush: Option<VoiceId>,
    lap: Option<VoiceId>,
    hull: Option<VoiceId>,
    under: Option<VoiceId>,
    in_match: bool,
    enclosure: f32,
    cue_hz: f64,
}

impl Beds {
    /// The mix alone, no voices (for tests, or before the clips load).
    pub fn new(in_match: bool) -> Beds {
        Beds {
            sea: None,
            wind: None,
            rush: None,
            lap: None,
            hull: None,
            under: None,
            in_match,
            enclosure: 0.0,
            cue_hz: mix::OPEN_HZ,
        }
    }

    /// Silent until the first [`Beds::update`], each from a random point of its loop.
    pub fn start(
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        in_match: bool,
        rng: &mut Rng,
    ) -> Beds {
        let mut beds = Beds::new(in_match);
        let mut bed = |name: &str, pitch: f32| -> Option<VoiceId> {
            let clip = clips.load(name).ok()?;
            let start = rng.range(0.0, clip.duration());
            let params = VoiceParams::on(Bus::Ambience)
                .looping()
                .gain(0.0)
                .pitch(pitch)
                .start_at(start)
                .priority(BED_PRIORITY);
            Some(ctl.play(&clip, params))
        };
        beds.sea = bed(&kit.beds.sea, 1.0);
        beds.wind = bed(&kit.beds.wind, 1.0);
        if in_match {
            beds.rush = bed(&kit.beds.rush, 1.0);
            beds.lap = bed(&kit.beds.sea, kit.beds.lap_pitch);
            beds.hull = bed(&kit.beds.hull, 1.0);
            beds.under = bed(&kit.beds.under, 1.0);
        }
        beds
    }

    pub fn mix(&mut self, dt: f32, ears: Surroundings) -> BedMix {
        let goal = ears.shelter.clamp(0.0, 1.0);
        let step = dt / ENCLOSE_SECONDS;
        self.enclosure = if self.enclosure < goal {
            (self.enclosure + step).min(goal)
        } else {
            (self.enclosure - step).max(goal)
        };
        let above = ears.above_sea as f64;
        let enclosure = self.enclosure as f64;
        let gain = |db: f64| db_to_gain(db as f32);
        let outside_hz = mix::outside_cutoff_hz(enclosure, ears.under);
        let mut out = BedMix {
            sea: gain(mix::sea_db(above) + mix::ENCLOSED_SEA_DB * enclosure),
            sea_hz: mix::sea_cutoff_hz(above).min(outside_hz) as f32,
            wind: gain(mix::wind_db(above, enclosure, ears.under)),
            wind_hz: outside_hz as f32,
            rush: 0.0,
            lap: 0.0,
            hull: 0.0,
            under: 0.0,
            cue_hz: mix::OPEN_HZ as f32,
        };
        if !self.in_match {
            return out;
        }
        out.rush = gain(
            mix::rush_db(ears.sink_rate as f64, above)
                .max(mix::cell_rush_db(ears.cell_rise as f64, ears.under)),
        );
        out.lap = gain(mix::lap_level_db(ears.cell_depth as f64, ears.under));
        out.hull = gain(mix::hull_db(enclosure, ears.under));
        out.under = gain(mix::under_db(ears.under));
        // Evenly in octaves, as the ear hears a cutoff move.
        let goal = mix::cue_cutoff_hz(ears.under, f64::from(ears.stunned)).log2();
        let octaves = (mix::OPEN_HZ / mix::UNDER_CUE_HZ).log2();
        let step = octaves * dt as f64 / UNDER_SECONDS as f64;
        let now = self.cue_hz.log2();
        let now = if goal > now {
            goal.min(now + step)
        } else {
            goal.max(now - step)
        };
        self.cue_hz = 2f64.powf(now);
        out.cue_hz = self.cue_hz as f32;
        out
    }

    pub fn update(&mut self, ctl: &mut Controller, dt: f32, ears: Surroundings) -> BedMix {
        let out = self.mix(dt, ears);
        let set = |ctl: &mut Controller, voice: Option<VoiceId>, gain: f32, hz: Option<f32>| {
            if let Some(voice) = voice {
                ctl.set_gain(voice, gain, BED_RAMP);
                ctl.set_lowpass(voice, hz);
            }
        };
        set(ctl, self.sea, out.sea, Some(out.sea_hz));
        set(ctl, self.wind, out.wind, Some(out.wind_hz));
        set(ctl, self.rush, out.rush, None);
        set(ctl, self.lap, out.lap, None);
        set(ctl, self.hull, out.hull, None);
        set(ctl, self.under, out.under, None);
        ctl.set_listener_lowpass(out.dulled());
        out
    }

    pub fn stop(&mut self, ctl: &mut Controller, fade: f32) {
        for voice in [
            self.sea.take(),
            self.wind.take(),
            self.rush.take(),
            self.lap.take(),
            self.hull.take(),
            self.under.take(),
        ]
        .into_iter()
        .flatten()
        {
            ctl.stop(voice, fade);
        }
    }
}
