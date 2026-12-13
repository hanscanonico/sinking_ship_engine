//! Cues to voices (the Unity game's MatchAudio.Play and .Pick).

use std::collections::HashMap;

use shoal_audio::{Bus, Controller, Spatial, VoiceId, VoiceParams};

use crate::events::Cue;
use crate::kit::{Clips, CueKind, Ground, SoundKit};
use crate::mix::{db_to_gain, linear_to_db};
use crate::rng::Rng;

#[derive(Clone, Debug, PartialEq)]
pub struct VoiceRequest {
    /// "brawl/impact_3".
    pub name: String,
    pub params: VoiceParams,
    /// Before it became a gain.
    pub level_db: f32,
}

/// Remembers each kind's (and ground's) last file, so none plays twice running.
pub struct CuePlayer {
    last_pick: HashMap<(CueKind, Ground), usize>,
    rng: Rng,
}

impl CuePlayer {
    pub fn new(seed: u64) -> CuePlayer {
        CuePlayer {
            last_pick: HashMap::new(),
            rng: Rng::new(seed),
        }
    }

    pub fn pick(&mut self, kit: &SoundKit, kind: CueKind, on: Ground) -> Option<String> {
        let files = kit.files(kind, on);
        if files.is_empty() {
            return None;
        }
        let last = self.last_pick.get(&(kind, on)).copied().unwrap_or(0);
        let pick = if files.len() < 2 {
            0
        } else {
            (last + self.rng.below(files.len() - 1) + 1) % files.len()
        };
        self.last_pick.insert((kind, on), pick);
        Some(files[pick].clone())
    }

    /// Every cue goes on the Sfx bus, the stings too.
    pub fn voice(&mut self, kit: &SoundKit, cue: &Cue) -> Option<VoiceRequest> {
        let name = self.pick(kit, cue.kind, cue.on)?;
        let spec = kit.cue(cue.kind);
        let mut level = spec.db
            + linear_to_db(cue.gain)
            + self
                .rng
                .range(-kit.mix.level_give_db, kit.mix.level_give_db);
        let mut pitch =
            spec.pitch * (1.0 + self.rng.range(-kit.mix.pitch_give, kit.mix.pitch_give));
        if cue.heavy {
            level += kit.mix.heavy_db;
            pitch *= kit.mix.heavy_pitch;
        }
        let mut params = VoiceParams::on(Bus::Sfx)
            .pitch(pitch)
            .priority(spec.priority);
        if cue.positional {
            let far = spec.far.max(spec.near * 1.5);
            params = params.at(Spatial::new(cue.at, spec.near, far));
        } else if cue.seat.is_some() {
            level += kit.mix.in_head_db;
        }
        params.gain = db_to_gain(level);
        Some(VoiceRequest {
            name,
            params,
            level_db: level,
        })
    }

    /// `None` when its sound is not loaded or it is silent.
    pub fn play(
        &mut self,
        ctl: &mut Controller,
        kit: &SoundKit,
        clips: &mut Clips,
        cue: &Cue,
    ) -> Option<VoiceId> {
        let request = self.voice(kit, cue)?;
        if request.params.gain <= 0.0 {
            return None;
        }
        let clip = clips.load(&request.name).ok()?;
        Some(ctl.play(&clip, request.params))
    }
}
