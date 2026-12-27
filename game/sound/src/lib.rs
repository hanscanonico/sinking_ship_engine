//! *Last One Dry* as heard.

pub mod acoustics;
pub mod ambience;
pub mod bonus;
pub mod captions;
pub mod events;
pub mod film;
pub mod kept;
pub mod kit;
pub mod mix;
pub mod music;
pub mod player;
pub mod readings;
pub mod rng;
pub mod score;
pub mod ui;

pub use drawing::sound_cue::{CueKind, Ground};
pub use events::{Cue, Ears};
pub use kit::{Clips, SoundKit};

use std::collections::HashMap;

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
    pub kept: kept::Kept<'a>,
}

/// Seconds before a seat that has grunted or cried out can be made to again.
const CRY_APART: f32 = 1.5;

/// Seconds in which the heat of a brawl falls to a third.
const COOLS: f32 = 7.0;

/// MatchAudio; the tune is kept apart ([`music::Music`]), as it lives across menu and match.
pub struct MatchSound {
    pub ears: Ears,
    player: player::CuePlayer,
    beds: ambience::Beds,
    bonuses: bonus::BonusSounds,
    pub kept: kept::KeptSounds,
    rng: rng::Rng,
    clock: f32,
    /// 0 to 1, the blows round the listener of late.
    heat: f32,
    /// When each seat last gave voice, on `clock`.
    voiced: HashMap<usize, f32>,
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
            kept: kept::KeptSounds::default(),
            rng,
            clock: 0.0,
            heat: 0.0,
            voiced: HashMap::new(),
        }
    }

    /// One of CuePlanner's cues, through [`readings::cue_of`].
    pub fn play_cue(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        cue: &Cue,
    ) -> CuePlayed {
        self.under(ctl, clips, kit, cue);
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

    pub fn heat(&self) -> f32 {
        self.heat
    }

    /// What sounds with a blow: its weight where it is a full one, and the breath it knocks out.
    fn under(&mut self, ctl: &mut Controller, clips: &mut Clips, kit: &SoundKit, cue: &Cue) {
        if let (CueKind::Grunt, Some(seat)) = (cue.kind, cue.seat) {
            self.voiced.insert(seat, self.clock);
        }
        if cue.kind != CueKind::Impact {
            return;
        }
        // The listener's own blows are in the head, not placed.
        let near = if cue.positional { 0.08 } else { 0.3 };
        self.heat = (self.heat + near * cue.gain).min(1.0);
        if cue.heavy {
            if let Some(thump) = self.player.weight(kit, cue) {
                if let Ok(clip) = clips.load(&thump.name) {
                    ctl.play(&clip, thump.params);
                }
            }
        }
        let Some(seat) = cue.seat else {
            return;
        };
        let quiet = self
            .voiced
            .get(&seat)
            .is_none_or(|at| self.clock - at >= CRY_APART);
        let cries = if cue.heavy { 0.9 } else { 0.35 };
        if !quiet || self.rng.range(0.0, 1.0) >= cries {
            return;
        }
        self.voiced.insert(seat, self.clock);
        let cry = Cue {
            kind: CueKind::Hurt,
            gain: cue.gain * if cue.heavy { 0.9 } else { 0.5 },
            heavy: false,
            ..*cue
        };
        if let Some(cry) = self.player.voice(kit, &cry) {
            if let Ok(clip) = clips.load(&cry.name) {
                ctl.play(&clip, cry.params);
            }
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
            kept,
        } = heard;
        self.clock += dt;
        self.heat *= (-dt / COOLS).exp();
        let mix = self.beds.update(ctl, dt, surroundings);
        self.bonuses.keep_humming(ctl, clips, kit, aboard);
        self.bonuses
            .keep_seeking(ctl, clips, kit, dt as f64, sought);
        self.kept.update(ctl, clips, kit, &mut self.rng, dt, &kept);
        ctl.update();
        mix
    }

    pub fn stop(&mut self, ctl: &mut Controller) {
        self.beds.stop(ctl, 0.5);
        self.bonuses.stop(ctl);
        self.kept.stop(ctl);
    }
}
