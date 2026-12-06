//! *Last One Dry* as heard: the Unity game's audio behaviour on `shoal_audio`.
//!
//! | Here | The Unity game's |
//! | --- | --- |
//! | [`kit`] (`assets/audio/soundkit.json`) | `SoundKit.asset`, `SoundBank.cs` |
//! | [`events`]: [`SoundEvent`] → [`Cue`] | `AudioCue.cs`, `CuePlanner.cs` (what each `SimEvent` and snapshot change sounds like) |
//! | [`player::CuePlayer`] | `MatchAudio.Play`, `.Pick`: random variants never twice running, level and pitch jitter, heavy cues, in the head or placed |
//! | [`mix`], [`ambience::Beds`] | `AmbienceMix.cs`, `MatchAudio.LateUpdate`: sea, wind, rush, lap; enclosure; under water |
//! | [`bonus`] | `BonusSeeker.cs`, `MatchAudio.KeepHumming`, `.KeepSeeking` |
//! | [`music::Music`] | `MusicPlayer.cs` |
//! | [`ui`] | `UiSounds.cs` |
//! | [`MatchSound`] | `MatchAudio` |
//! | [`readings`] | `MatchAudio.LateUpdate`'s and `.ReadSinking`'s readings of the sim, `BonusSeeker.Sought`, `AmbienceMix.CellRise`; `drawing`'s CuePlanner cues as [`Cue`]s |
//!
//! The client (`game/client/src/audio.rs`) plans each step's cues with `drawing`'s
//! `CuePlanner` (the port of the Unity game's, reading the sim's snapshots) and plays them
//! here through [`readings::cue_of`] and [`MatchSound::play_cue`]; [`SoundEvent`] remains for
//! callers without the sim.
//!
//! The sim is being ported in parallel, so the match reaches this crate as [`SoundEvent`]s
//! and [`ambience::Surroundings`]; the client (or an adapter over `game/sim` once it lands)
//! makes them. Not ported: the room reverb (`shoal_audio` has none; [`mix::reverb_wet`] is
//! kept for it) and CuePlanner's readings of the snapshots themselves — which crates slide,
//! which cells flood and when, which seat's stride completes — which need the sim; the
//! pure parts of those readings are here ([`events::Strides`], [`events::HullStrain`],
//! [`events::footfall_gain`], [`events::round_the_listener`]).

#![warn(missing_docs)]

pub mod ambience;
pub mod bonus;
pub mod events;
pub mod kit;
pub mod mix;
pub mod music;
pub mod player;
pub mod readings;
pub mod rng;
pub mod ui;

pub use events::{plan, Body, Cue, Ears, SoundEvent};
pub use kit::{Clips, CueKind, Ground, SoundKit};

use glam::Vec3;
use shoal_audio::Controller;

/// What became of a cue handed to [`MatchSound::play_cue`].
#[derive(Clone, Debug, PartialEq)]
pub enum CuePlayed {
    /// A voice sounds it.
    Sounded(shoal_audio::VoiceId),
    /// Its level came to silence.
    Silent,
    /// Its kind draws from no file, or the file it picked is not loaded nor loads: by name.
    Missing(String),
}

/// The match as heard (MatchAudio): the cues of each tick's events, the beds under them,
/// the bonuses' hums and the finder's ping. The tune is kept apart ([`music::Music`]) since
/// it lives across the menu and the match.
pub struct MatchSound {
    /// Who is listening.
    pub ears: Ears,
    player: player::CuePlayer,
    beds: ambience::Beds,
    bonuses: bonus::BonusSounds,
    planned: Vec<Cue>,
}

impl MatchSound {
    /// Starts the beds (the menu's two, or a match's four).
    pub fn start(
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        in_match: bool,
        ears: Ears,
        seed: u64,
    ) -> MatchSound {
        let mut rng = rng::Rng::new(seed ^ 0xBED5);
        MatchSound {
            ears,
            player: player::CuePlayer::new(seed),
            beds: ambience::Beds::start(ctl, clips, kit, in_match, &mut rng),
            bonuses: bonus::BonusSounds::new(),
            planned: Vec::new(),
        }
    }

    /// Plays a tick's events; returns how many cues sounded.
    pub fn on_events(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        events: &[SoundEvent],
    ) -> usize {
        self.planned.clear();
        for event in events {
            events::cues_of(event, self.ears, &mut self.planned);
        }
        let mut played = 0;
        for cue in &self.planned {
            played += usize::from(self.player.play(ctl, kit, clips, cue).is_some());
        }
        played
    }

    /// Plays one cue as it is (one of CuePlanner's, through [`readings::cue_of`]).
    pub fn play_cue(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        cue: &Cue,
    ) -> CuePlayed {
        let Some(request) = self.player.voice(kit, cue) else {
            return CuePlayed::Missing(cue.kind.key().to_owned());
        };
        if request.params.gain <= 0.0 {
            return CuePlayed::Silent;
        }
        match clips.load(&request.name) {
            Ok(clip) => CuePlayed::Sounded(ctl.play(&clip, request.params)),
            Err(_) => CuePlayed::Missing(request.name),
        }
    }

    /// Once a frame: the beds and the cues' muffling, the hums and the ping.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        dt: f32,
        surroundings: ambience::Surroundings,
        aboard: &[bonus::BonusAboard],
        sought: Option<(Vec3, f64)>,
    ) -> ambience::BedMix {
        let mix = self.beds.update(ctl, dt, surroundings);
        self.bonuses.keep_humming(ctl, clips, kit, aboard);
        self.bonuses
            .keep_seeking(ctl, clips, kit, dt as f64, sought);
        ctl.update();
        mix
    }

    /// Fades everything out (leaving the match).
    pub fn stop(&mut self, ctl: &mut Controller) {
        self.beds.stop(ctl, 0.5);
        self.bonuses.stop(ctl);
    }
}
