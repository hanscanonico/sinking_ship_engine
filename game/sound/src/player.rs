//! Cues to voices (the Unity game's MatchAudio.Play and .Pick).

use std::collections::HashMap;

use drawing::figure_look::{self, FigureLook};
use shoal_audio::{Bus, Spatial, VoiceParams};

use crate::events::Cue;
use crate::kit::SoundKit;
use crate::mix::{db_to_gain, linear_to_db};
use crate::rng::Rng;
use crate::{CueKind, Ground};

#[derive(Clone, Debug, PartialEq)]
pub struct VoiceRequest {
    /// "brawl/impact_3".
    pub name: String,
    pub params: VoiceParams,
    /// Before it became a gain.
    pub level_db: f32,
}

/// The pitch a seat's voice is at over the recordings', a man's: by its build, and its own.
pub fn voice_of(seat: usize) -> f32 {
    let figure = FigureLook::new(i32::try_from(seat).unwrap_or(0)).figure;
    let build = match figure {
        figure_look::STOUT => 0.88,
        figure_look::SLIGHT => 1.08,
        _ if figure_look::woman_of(figure) => 1.3,
        _ => 0.97,
    };
    build * own_pitch(seat)
}

/// Four in a row of one build still tell apart.
fn own_pitch(seat: usize) -> f32 {
    [1.0, 0.94, 1.05, 0.98][seat / 3 % 4]
}

pub fn is_woman(seat: usize) -> bool {
    figure_look::woman_of(FigureLook::new(i32::try_from(seat).unwrap_or(0)).figure)
}

/// Remembers each kind's last file (by ground and by voice), so none plays twice running.
pub struct CuePlayer {
    last_pick: HashMap<(CueKind, Ground, bool), usize>,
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
        self.pick_of((kind, on, false), kit.files(kind, on))
    }

    fn pick_of(&mut self, of: (CueKind, Ground, bool), files: &[String]) -> Option<String> {
        if files.is_empty() {
            return None;
        }
        let last = self.last_pick.get(&of).copied().unwrap_or(0);
        let pick = if files.len() < 2 {
            0
        } else {
            (last + self.rng.below(files.len() - 1) + 1) % files.len()
        };
        self.last_pick.insert(of, pick);
        Some(files[pick].clone())
    }

    /// The low knock under a full shove.
    pub fn weight(&mut self, kit: &SoundKit, cue: &Cue) -> Option<VoiceRequest> {
        let spec = &kit.kept.weight;
        let name = spec.files.first()?.clone();
        let mut level = spec.db + linear_to_db(cue.gain);
        let mut params = VoiceParams::on(Bus::Sfx)
            .priority(spec.priority)
            .send(spec.send)
            .pitch(spec.pitch * (1.0 + self.rng.range(-kit.mix.pitch_give, kit.mix.pitch_give)));
        if cue.positional {
            params = params.at(Spatial::new(cue.at, spec.near, spec.far));
        } else {
            level += kit.mix.in_head_db;
        }
        params.gain = db_to_gain(level);
        Some(VoiceRequest {
            name,
            params,
            level_db: level,
        })
    }

    /// Every cue goes on the Sfx bus, the stings too.
    pub fn voice(&mut self, kit: &SoundKit, cue: &Cue) -> Option<VoiceRequest> {
        let spec = kit.cue(cue.kind);
        let speaker = cue
            .seat
            .filter(|_| matches!(cue.kind, CueKind::Grunt | CueKind::Hurt));
        let womans = !spec.women.is_empty() && speaker.is_some_and(is_woman);
        let name = if womans {
            self.pick_of((cue.kind, cue.on, true), &spec.women)?
        } else {
            self.pick(kit, cue.kind, cue.on)?
        };
        let mut level = spec.db
            + linear_to_db(cue.gain)
            + self
                .rng
                .range(-kit.mix.level_give_db, kit.mix.level_give_db);
        let mut pitch =
            spec.pitch * (1.0 + self.rng.range(-kit.mix.pitch_give, kit.mix.pitch_give));
        if let Some(seat) = speaker {
            pitch *= if womans {
                own_pitch(seat)
            } else {
                voice_of(seat)
            };
        }
        if cue.heavy {
            level += kit.mix.heavy_db;
            pitch *= kit.mix.heavy_pitch;
        }
        let mut params = VoiceParams::on(Bus::Sfx)
            .pitch(pitch)
            .priority(spec.priority)
            .send(spec.send)
            .duck(spec.duck);
        params.lowpass_hz = cue.hz;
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
}
