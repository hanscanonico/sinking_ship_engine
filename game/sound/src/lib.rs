//! *Last One Dry* as heard, on `shoal_audio`. The client plans each step's cues with `drawing`'s
//! `CuePlanner` and plays them here ([`readings::cue_of`], [`MatchSound::play_cue`]); the room
//! reverb is not done (`shoal_audio` has none; [`mix::reverb_wet`] is kept for it).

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

/// What a frame hears of the match.
#[derive(Clone, Copy, Debug)]
pub struct Heard<'a> {
    /// Where the ears are.
    pub surroundings: ambience::Surroundings,
    /// The bonuses aboard, each humming.
    pub aboard: &'a [bonus::BonusAboard],
    /// The bonus sought and how far off it is, for the finder's ping.
    pub sought: Option<(Vec3, f64)>,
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

    /// Once a frame: the beds and the cues' muffling, the hums and the ping, as `heard` has them.
    pub fn update(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        dt: f32,
        heard: Heard,
    ) -> ambience::BedMix {
        let Heard {
            surroundings,
            aboard,
            sought,
        } = heard;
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
