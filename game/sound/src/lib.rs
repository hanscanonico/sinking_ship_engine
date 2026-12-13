//! *Last One Dry* as heard; no room reverb yet (`shoal_audio` has none).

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

#[derive(Clone, Debug, PartialEq)]
pub enum CuePlayed {
    Sounded(shoal_audio::VoiceId),
    Silent,
    /// No file for its kind, or the file picked does not load: by name.
    Missing(String),
}

#[derive(Clone, Copy, Debug)]
pub struct Heard<'a> {
    pub surroundings: ambience::Surroundings,
    pub aboard: &'a [bonus::BonusAboard],
    /// For the finder's ping: where and how far off.
    pub sought: Option<(Vec3, f64)>,
}

/// MatchAudio; the tune is kept apart ([`music::Music`]), as it lives across menu and match.
pub struct MatchSound {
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

    /// Returns how many cues sounded.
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

    /// One of CuePlanner's cues, through [`readings::cue_of`].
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

    pub fn stop(&mut self, ctl: &mut Controller) {
        self.beds.stop(ctl, 0.5);
        self.bonuses.stop(ctl);
    }
}
