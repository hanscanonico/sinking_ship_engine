//! The ambience beds (MatchAudio's sea, wind, rush and lap) and the cues' underwater
//! muffling, following where the ears are every frame.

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

/// Where the ears are, read off the match each frame (MatchAudio.LateUpdate and ReadSinking).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surroundings {
    /// Metres above the sea (the world plane): the camera's height less the eye height.
    pub above_sea: f32,
    /// Whether the listening seat stands in one of her rooms (RoomIndex.RoomAt).
    pub enclosed: bool,
    /// Whether the ears are under the water (the pose's water level over the eye).
    pub under: bool,
    /// How fast she settles, m/s (her sink now less a second ago).
    pub sink_rate: f32,
    /// How fast the water climbs the listener's own cell, m/s (AmbienceMix.CellRise).
    pub cell_rise: f32,
    /// How deep the water stands over the listener's cell's floor, m; `-inf` for none.
    pub cell_depth: f32,
}

impl Default for Surroundings {
    fn default() -> Self {
        Surroundings {
            above_sea: 10.0,
            enclosed: false,
            under: false,
            sink_rate: 0.0,
            cell_rise: 0.0,
            cell_depth: f32::NEG_INFINITY,
        }
    }
}

/// The beds' gains and cutoffs for a frame, and the cues' cutoff.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BedMix {
    /// The sea's gain…
    pub sea: f32,
    /// …and cutoff, Hz.
    pub sea_hz: f32,
    /// The wind's gain…
    pub wind: f32,
    /// …and cutoff, Hz.
    pub wind_hz: f32,
    /// The rush's gain (0 on the menu).
    pub rush: f32,
    /// The lap's gain (0 on the menu).
    pub lap: f32,
    /// Every positional cue's cutoff, Hz (open on the menu).
    pub cue_hz: f32,
}

/// The beds playing, and the mix's state between frames.
pub struct Beds {
    sea: Option<VoiceId>,
    wind: Option<VoiceId>,
    rush: Option<VoiceId>,
    lap: Option<VoiceId>,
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
            in_match,
            enclosure: 0.0,
            cue_hz: mix::OPEN_HZ,
        }
    }

    /// Starts the beds, silent until the first [`Beds::update`], each from a random point
    /// of its loop: on the menu the sea and the wind, in a match the rush and the lap (the
    /// sea's bed pitched up) as well.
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
        }
        beds
    }

    /// Moves the mix on by `dt` seconds toward where the ears are now.
    pub fn mix(&mut self, dt: f32, ears: Surroundings) -> BedMix {
        let goal = if ears.enclosed { 1.0 } else { 0.0 };
        let step = dt / ENCLOSE_SECONDS;
        self.enclosure = if self.enclosure < goal {
            (self.enclosure + step).min(goal)
        } else {
            (self.enclosure - step).max(goal)
        };
        let above = ears.above_sea as f64;
        let enclosure = self.enclosure as f64;
        let gain = |db: f64| db_to_gain(db as f32);
        let mut out = BedMix {
            sea: gain(mix::sea_db(above)),
            sea_hz: mix::sea_cutoff_hz(above) as f32,
            wind: gain(mix::wind_db(above, enclosure, ears.under)),
            wind_hz: mix::outside_cutoff_hz(enclosure, ears.under) as f32,
            rush: 0.0,
            lap: 0.0,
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
        // The cues' cutoff moves evenly in octaves, as the ear hears a cutoff move.
        let goal = mix::cue_cutoff_hz(ears.under).log2();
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

    /// Moves the mix on and gives it to the beds and the listener's low-pass.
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
        ctl.set_listener_lowpass(if out.cue_hz >= mix::OPEN_HZ as f32 - 1.0 {
            None
        } else {
            Some(out.cue_hz)
        });
        out
    }

    /// Fades every bed out.
    pub fn stop(&mut self, ctl: &mut Controller, fade: f32) {
        for voice in [
            self.sea.take(),
            self.wind.take(),
            self.rush.take(),
            self.lap.take(),
        ]
        .into_iter()
        .flatten()
        {
            ctl.stop(voice, fade);
        }
    }
}
