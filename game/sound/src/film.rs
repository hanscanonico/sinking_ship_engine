//! The intro heard: each shot's track and the voices over it, laid to its cut.

use shoal_audio::{Bus, Controller, VoiceId, VoiceParams};

use crate::kit::{Clips, SoundKit};
use crate::mix::db_to_gain;

/// Seconds what still sounds fades over once it is skipped.
const FADES: f32 = 0.6;

#[derive(Default)]
pub struct Film {
    voices: Vec<VoiceId>,
}

impl Film {
    /// One of the kit's `film` by name; its places are in its own two sides.
    pub fn play(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        name: &str,
    ) -> Result<(), String> {
        let spec = kit.film.get(name).ok_or("not in the kit's film")?;
        let clip = clips.load(spec.files.first().ok_or("no file")?)?;
        let params = VoiceParams::on(Bus::Sfx)
            .gain(db_to_gain(spec.db))
            .pitch(spec.pitch)
            .priority(spec.priority)
            .send(spec.send);
        self.voices.retain(|voice| ctl.is_playing(*voice));
        self.voices.push(ctl.play(&clip, params));
        Ok(())
    }

    pub fn stop(self, ctl: &mut Controller) {
        for voice in self.voices {
            ctl.stop(voice, FADES);
        }
    }
}

/// What only a film plays: two minutes of clips a match has no use for.
pub fn let_go(clips: &mut Clips, kit: &SoundKit) {
    let tracks = kit.film.values().flat_map(|spec| &spec.files);
    let acts = kit.music.film.values().map(|act| &act.file);
    for name in tracks.chain(acts) {
        clips.let_go(name);
    }
}
