//! What music plays: the menu's piece, a match's score ([`Score`], ADR 0180), or a film's acts.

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

/// Seconds a film's act gives way to the next, and is cut in.
const ACT_FADES: f32 = 0.4;
const ACT_CUT: f32 = 0.05;
/// And the score of a match left behind.
const LEFT_FADES: f32 = 1.5;

/// Keep one across scenes: the same tune asked for again carries on rather than starting over.
#[derive(Default)]
pub struct Music {
    menu: Option<VoiceId>,
    pub score: Score,
    act: Option<VoiceId>,
}

impl Music {
    pub fn new() -> Music {
        Music::default()
    }

    pub fn current(&self) -> Option<Tune> {
        match (self.menu, self.score.playing()) {
            (_, true) => Some(Tune::Match),
            (Some(_), false) => Some(Tune::Menu),
            (None, false) => None,
        }
    }

    /// The other tune, or a film's act, fades out over the kit's `fade_seconds`.
    pub fn play(&mut self, ctl: &mut Controller, clips: &mut Clips, kit: &SoundKit, tune: Tune) {
        let fade = kit.music.fade_seconds;
        if let Some(act) = self.act.take() {
            ctl.stop(act, fade);
        }
        match tune {
            Tune::Menu => {
                self.score.stop(ctl, fade);
                if self.menu.is_some_and(|voice| ctl.is_playing(voice)) {
                    return;
                }
                let Ok(clip) = clips.load(&kit.music.menu) else {
                    return;
                };
                let params = VoiceParams::on(Bus::Music)
                    .looping()
                    .gain(db_to_gain(kit.music.menu_db))
                    .fade_in(fade)
                    .priority(MUSIC_PRIORITY);
                self.menu = Some(ctl.play(&clip, params));
            }
            Tune::Match => {
                if let Some(voice) = self.menu.take() {
                    ctl.stop(voice, fade);
                }
                if !self.score.playing() {
                    self.score.start(ctl, clips, kit);
                }
            }
        }
    }

    /// For another match, or one sought back: the score next asked for begins at its first bar.
    pub fn leave_match(&mut self, ctl: &mut Controller) {
        self.score.stop(ctl, LEFT_FADES);
    }

    /// One of the kit's `music.film` alone, over the act before it; `None` cuts it dead.
    pub fn act(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        name: Option<&str>,
    ) -> Result<(), String> {
        if let Some(voice) = self.menu.take() {
            ctl.stop(voice, ACT_FADES);
        }
        self.score.stop(ctl, ACT_FADES);
        let fades = if name.is_some() { ACT_FADES } else { ACT_CUT };
        if let Some(voice) = self.act.take() {
            ctl.stop(voice, fades);
        }
        let Some(name) = name else {
            return Ok(());
        };
        let spec = kit.music.film.get(name).ok_or("not in the kit's film")?;
        let clip = clips.load(&spec.file)?;
        let mut params = VoiceParams::on(Bus::Music)
            .gain(db_to_gain(spec.db))
            .priority(MUSIC_PRIORITY);
        params.looping = spec.loops;
        self.act = Some(ctl.play(&clip, params));
        Ok(())
    }

    pub fn stop(&mut self, ctl: &mut Controller, kit: &SoundKit) {
        for voice in [self.menu.take(), self.act.take()].into_iter().flatten() {
            ctl.stop(voice, kit.music.fade_seconds);
        }
        self.score.stop(ctl, kit.music.fade_seconds);
    }
}
