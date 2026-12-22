//! The intro's own sounds: a shout, a bell.

use glam::Vec3;
use shoal_audio::{Bus, Controller, Spatial, VoiceId, VoiceParams};

use crate::kit::{Clips, SoundKit};
use crate::mix::db_to_gain;

/// One of the kit's `film` by name, at a place in the world or in the head.
pub fn play(
    ctl: &mut Controller,
    clips: &mut Clips,
    kit: &SoundKit,
    name: &str,
    at: Option<Vec3>,
) -> Result<VoiceId, String> {
    let spec = kit.film.get(name).ok_or("not in the kit's film")?;
    let clip = clips.load(spec.files.first().ok_or("no file")?)?;
    let params = VoiceParams::on(Bus::Sfx)
        .gain(db_to_gain(spec.db))
        .pitch(spec.pitch)
        .priority(spec.priority)
        .send(spec.send);
    Ok(ctl.play(
        &clip,
        match at {
            Some(at) => params.at(Spatial::new(at, spec.near, spec.far)),
            None => params,
        },
    ))
}
