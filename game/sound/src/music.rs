//! The Unity game's MusicPlayer, and over the match's tune its score ([`Score`], ADR 0180).

use shoal_audio::{Bus, Controller, VoiceId, VoiceParams};

use crate::kit::{Clips, SoundKit};
use crate::mix::db_to_gain;
use crate::score::Score;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tune {
    Menu,
    Match,
}

/// Music never yields its voice to a cue.
pub const MUSIC_PRIORITY: u8 = 255;

/// Keep one across scenes: the same tune asked for again carries on rather than starting over.
#[derive(Default)]
pub struct Music {
    playing: Option<(String, VoiceId, f32)>,
    pub score: Score,
}

impl Music {
    pub fn new() -> Music {
        Music::default()
    }

    pub fn current(&self) -> Option<&str> {
        self.playing.as_ref().map(|(name, _, _)| name.as_str())
    }

    /// As Unity, a fade takes `fade_seconds` × the change in volume.
    pub fn play(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        tune: Tune,
    ) -> Option<VoiceId> {
        let (name, db) = match tune {
            Tune::Menu => (kit.music.menu.clone(), kit.music.menu_db),
            Tune::Match => (kit.music.r#match.clone(), kit.music.match_db),
        };
        let target = db_to_gain(db);
        let fade = kit.music.fade_seconds;
        if let Some((playing, voice, level)) = &mut self.playing {
            if *playing == name && ctl.is_playing(*voice) {
                ctl.set_gain(*voice, target, (target - *level).abs() * fade);
                *level = target;
                return Some(*voice);
            }
            ctl.stop(*voice, *level * fade);
            self.score.stop(ctl, fade);
        }
        let clip = clips.load(&name).ok()?;
        let voice = ctl.play(
            &clip,
            VoiceParams::on(Bus::Music)
                .looping()
                .gain(0.0)
                .priority(MUSIC_PRIORITY),
        );
        ctl.set_gain(voice, target, target * fade);
        if tune == Tune::Match {
            self.score.start(ctl, clips, kit);
        }
        self.playing = Some((name, voice, target));
        Some(voice)
    }

    pub fn stop(&mut self, ctl: &mut Controller, kit: &SoundKit) {
        if let Some((_, voice, level)) = self.playing.take() {
            ctl.stop(voice, level * kit.music.fade_seconds);
        }
        self.score.stop(ctl, kit.music.fade_seconds);
    }
}
