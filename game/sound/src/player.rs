//! Cues to voices (the Unity game's MatchAudio.Play and .Pick): which file, how loud, how
//! high, from where.

use std::collections::HashMap;

use shoal_audio::{Bus, Controller, Spatial, VoiceId, VoiceParams};

use crate::events::Cue;
use crate::kit::{Clips, CueKind, Ground, SoundKit};
use crate::mix::{db_to_gain, linear_to_db};
use crate::rng::Rng;

/// A voice a cue asks for: the sound's name and how it plays.
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceRequest {
    /// The sound, by name ("brawl/impact_3").
    pub name: String,
    /// How it plays.
    pub params: VoiceParams,
    /// Its level before it became a gain, dB.
    pub level_db: f32,
}

/// Picks files and jitters cues. Remembers the last file of each kind (and ground), so a
/// kind never plays the same file twice running.
pub struct CuePlayer {
    last_pick: HashMap<(CueKind, Ground), usize>,
    rng: Rng,
}

impl CuePlayer {
    /// A player drawing its variations from a seed.
    pub fn new(seed: u64) -> CuePlayer {
        CuePlayer {
            last_pick: HashMap::new(),
            rng: Rng::new(seed),
        }
    }

    /// Which of a cue's files plays: never the one before (for kinds with two or more).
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

    /// The voice a cue asks for: the kind's level plus the cue's gain, ±`level_give_db`;
    /// the kind's pitch ±`pitch_give`; heavy cues `heavy_db` louder and `heavy_pitch` lower;
    /// a seat's own sounds `in_head_db` quieter in the head; positional ones carrying from
    /// the kind's near to its far (at least 1.5 × near). Every cue goes on the Sfx bus (the
    /// stings too: Unity scaled them by the effects volume).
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

    /// Plays a cue; `None` when its sound is not loaded or it is silent.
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
