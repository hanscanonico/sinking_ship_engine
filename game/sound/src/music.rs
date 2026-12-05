//! The menu's tune and the match's, crossfading (the Unity game's MusicPlayer). Not
//! adaptive: the sea and the ship carry the drama.

use shoal_audio::{Bus, Controller, VoiceId, VoiceParams};

use crate::kit::{Clips, SoundKit};
use crate::mix::db_to_gain;

/// Which tune.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tune {
    /// The menu's: has the room.
    Menu,
    /// The match's: sits under the sea and the brawl.
    Match,
}

/// Music never yields its voice to a cue.
pub const MUSIC_PRIORITY: u8 = 255;

/// Two players crossfading. Keep one across scenes: the same tune asked for again carries
/// on (only its level moves) rather than starting over.
#[derive(Default)]
pub struct Music {
    playing: Option<(String, VoiceId, f32)>,
}

impl Music {
    /// Nothing playing.
    pub fn new() -> Music {
        Music::default()
    }

    /// The tune now, by name.
    pub fn current(&self) -> Option<&str> {
        self.playing.as_ref().map(|(name, _, _)| name.as_str())
    }

    /// Plays a tune at its level, crossfading from the one playing. Unity moved a player's
    /// volume by 1 / `fade_seconds` a second, so a fade takes `fade_seconds` × the change.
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
        self.playing = Some((name, voice, target));
        Some(voice)
    }

    /// Fades the tune out.
    pub fn stop(&mut self, ctl: &mut Controller, kit: &SoundKit) {
        if let Some((_, voice, level)) = self.playing.take() {
            ctl.stop(voice, level * kit.music.fade_seconds);
        }
    }
}
