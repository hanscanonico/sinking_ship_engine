//! A match's music by its stakes: a piece in layers, and what is written across it (ADR 0351).

use shoal_audio::{Bus, Controller, VoiceId, VoiceParams};

use crate::kit::{Clips, LayerSpec, SoundKit};
use crate::mix::db_to_gain;
use crate::music::MUSIC_PRIORITY;
use crate::CueKind;

/// Seconds in a bar of the piece: 100 beats a minute, four to the bar.
pub const BAR: f32 = 2.4;
/// Bars a layer takes to come in, and to go.
const COMES: f32 = 1.0;
const GOES: f32 = 3.0;

/// Metres over the sea under which it is at your feet.
const AT_YOUR_FEET: f32 = 4.0;

/// Seconds in which a tension that lasts grows familiar, and how much of it is then let go.
const FAMILIAR: f32 = 45.0;
const LET_GO: f32 = 0.35;

/// Seconds ahead a voice is asked for, more than a callback: all asked for at once begin at once.
const AHEAD: f64 = 0.06;
/// Seconds the layers take to give way to a moment, and to end for one that ends the match.
const GIVES_WAY: f32 = 0.35;

/// What the match is at for the one listening.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stakes {
    /// Since the strike.
    pub sinking: bool,
    /// Seats still in, and at the start.
    pub left: usize,
    pub seats: usize,
    /// Metres from the listener's feet down to the sea.
    pub over_sea: f32,
    pub under: bool,
    /// 0 to 1: the blows round the listener of late.
    pub heat: f32,
    /// 1 warm, 0 lost to the cold.
    pub warmth: f32,
}

/// 0 calm to 1.
pub fn tension(stakes: &Stakes) -> f32 {
    let heat = 0.3 * stakes.heat;
    if !stakes.sinking {
        return heat;
    }
    let last = match stakes.left {
        0..=2 => 1.0,
        3 => 0.85,
        left => 0.35 * (1.0 - left as f32 / stakes.seats.max(1) as f32),
    };
    let sea = 0.35 * (1.0 - stakes.over_sea / AT_YOUR_FEET).clamp(0.0, 1.0);
    let body = if stakes.under { 0.8 } else { 0.0 };
    let cold = 0.8 * (1.0 - stakes.warmth / 0.35).clamp(0.0, 1.0);
    let built = 0.2 + last + sea + heat;
    built.max(body).max(cold).min(1.0)
}

/// How far in a layer is, 0 to 1; one that tires hears `lasting` of the tension as let go.
pub fn heard(layer: &LayerSpec, tension: f32, lasting: f32) -> f32 {
    // The last two, or the very worst, are never let go.
    let tension = if layer.tires && tension < 1.0 {
        tension - LET_GO * lasting
    } else {
        tension
    };
    let over = |[from, to]: [f32; 2]| {
        let t = ((tension - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    layer.enters.map_or(1.0, over) * (1.0 - layer.leaves.map_or(0.0, over))
}

/// What is written for one moment of a match; a later one here cuts short an earlier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Moment {
    /// The listener's own seat, with others still in.
    Out,
    /// The ice.
    Struck,
    TwoLeft,
    Lost,
    Won,
}

impl Moment {
    pub fn of(kind: CueKind) -> Option<Moment> {
        match kind {
            CueKind::WinSting => Some(Moment::Won),
            CueKind::LossSting => Some(Moment::Lost),
            _ => None,
        }
    }
}

struct Written<'a> {
    file: &'a str,
    db: f32,
    blow: f32,
    again: Option<f32>,
    under: f32,
}

fn written(kit: &SoundKit, moment: Moment) -> Option<Written<'_>> {
    let ends = |kind: CueKind| {
        let spec = kit.cue(kind);
        Some(Written {
            file: spec.files.first()?,
            db: spec.db,
            blow: 0.0,
            again: None,
            under: 0.0,
        })
    };
    let spec = match moment {
        Moment::Won => return ends(CueKind::WinSting),
        Moment::Lost => return ends(CueKind::LossSting),
        Moment::Out => &kit.music.moments.out,
        Moment::Struck => &kit.music.moments.struck,
        Moment::TwoLeft => &kit.music.moments.two_left,
    };
    Some(Written {
        file: &spec.file,
        db: spec.db,
        blow: spec.blow,
        again: spec.again,
        under: spec.under,
    })
}

struct Sounding {
    moment: Moment,
    voice: VoiceId,
    begins: f64,
    /// When the layers come back: from their top, or as they went on under it.
    back: Option<f64>,
    from_the_top: bool,
    under: f32,
    gave_way: bool,
    /// The moment it cuts short, sounding on until it begins.
    cuts: Option<VoiceId>,
}

#[derive(Default)]
pub struct Score {
    playing: bool,
    voices: Vec<VoiceId>,
    /// How far in each is asked to be.
    levels: Vec<f32>,
    /// On the mixer's clock, where the next bar begins.
    next_bar: f64,
    /// The tension of late, slowly followed.
    familiar: f32,
    moment: Option<Sounding>,
    /// The last moment's end, sounding on over the layers come back.
    tail: Option<VoiceId>,
    /// Hz, while the listener's ears are dulled.
    dulled: Option<f32>,
}

impl Score {
    /// From its first bar, for a new match.
    pub(crate) fn start(&mut self, ctl: &mut Controller, clips: &mut Clips, kit: &SoundKit) {
        self.stop(ctl, 0.0);
        self.playing = true;
        self.familiar = 0.0;
        let begins = ctl.clock() + AHEAD;
        self.begin_layers(ctl, clips, kit, begins, 0.0);
    }

    pub(crate) fn playing(&self) -> bool {
        self.playing
    }

    fn begin_layers(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        begins: f64,
        tension: f32,
    ) {
        self.end_layers(ctl, GIVES_WAY);
        let layers = &kit.music.layers;
        let loaded: Vec<_> = layers
            .iter()
            .filter_map(|layer| clips.load(&layer.file).ok())
            .collect();
        // One missing would shift the others' places.
        if loaded.len() != layers.len() {
            return;
        }
        for (layer, clip) in layers.iter().zip(&loaded) {
            let level = heard(layer, tension, self.familiar);
            let params = VoiceParams::on(Bus::Music)
                .looping()
                .gain(db_to_gain(layer.db) * level)
                .begins(begins)
                .priority(MUSIC_PRIORITY);
            self.voices.push(ctl.play(clip, params));
            self.levels.push(level);
        }
        self.next_bar = begins + f64::from(BAR);
    }

    /// Asks for a moment whose blow falls `within` seconds; one of two left waits for the bar.
    pub fn moment(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        moment: Moment,
        within: f32,
    ) {
        let later = |now: &Sounding| now.moment >= moment;
        if !self.playing || self.moment.as_ref().is_some_and(later) {
            return;
        }
        let Some(written) = written(kit, moment) else {
            return;
        };
        let Ok(clip) = clips.load(written.file) else {
            return;
        };
        let now = ctl.clock() + AHEAD;
        let mut begins = now + f64::from(within - written.blow);
        if moment == Moment::TwoLeft {
            let blow = begins.max(now) + f64::from(written.blow);
            let bars = ((blow - self.next_bar) / f64::from(BAR)).ceil();
            begins = self.next_bar + bars * f64::from(BAR) - f64::from(written.blow);
        }
        let missed = (now - begins).max(0.0);
        let voice = ctl.play(
            &clip,
            VoiceParams::on(Bus::Music)
                .gain(db_to_gain(written.db))
                .begins(begins.max(now))
                .start_at(missed as f32)
                .priority(MUSIC_PRIORITY),
        );
        let cuts = match self.moment.take() {
            Some(waiting) if !waiting.gave_way => {
                ctl.stop(waiting.voice, 0.0);
                waiting.cuts
            }
            before => before.map(|before| before.voice),
        };
        let whole = f64::from(clip.duration());
        let back = match (written.again, written.under > 0.0) {
            (Some(again), _) => Some(begins + f64::from(again)),
            (None, true) => Some(begins + whole),
            (None, false) => None,
        };
        self.moment = Some(Sounding {
            moment,
            voice,
            begins: begins.max(now),
            back,
            from_the_top: written.again.is_some(),
            under: written.under,
            gave_way: false,
            cuts,
        });
    }

    /// Once a frame while a match is heard; a layer comes and goes on the bar.
    pub fn update(
        &mut self,
        ctl: &mut Controller,
        clips: &mut Clips,
        kit: &SoundKit,
        dt: f32,
        tension: f32,
    ) {
        let now = ctl.clock();
        self.familiar += (tension - self.familiar) * (1.0 - (-dt / FAMILIAR).exp());
        let on_the_bar = now >= self.next_bar;
        if on_the_bar {
            let bars = ((now - self.next_bar) / f64::from(BAR)).floor() + 1.0;
            self.next_bar += bars * f64::from(BAR);
        }
        if let Some(sounding) = &mut self.moment {
            if !sounding.gave_way && now + f64::from(GIVES_WAY) * 0.5 >= sounding.begins {
                sounding.gave_way = true;
                if let Some(before) = sounding.cuts.take() {
                    ctl.stop(before, GIVES_WAY);
                }
                let under = sounding.under;
                if sounding.back.is_none() {
                    self.end_layers(ctl, GIVES_WAY);
                } else {
                    self.set_layers(ctl, kit, under, GIVES_WAY);
                }
            }
            let sounding = self.moment.as_ref().expect("just read");
            let Some(back) = sounding.back.filter(|back| now + AHEAD * 2.0 >= *back) else {
                return;
            };
            let from_the_top = sounding.from_the_top;
            self.tail = Some(sounding.voice);
            self.moment = None;
            if from_the_top {
                self.begin_layers(ctl, clips, kit, back.max(now + AHEAD), tension);
            } else {
                self.set_layers(ctl, kit, 1.0, BAR);
            }
            return;
        }
        if !on_the_bar {
            return;
        }
        for (at, voice) in self.voices.iter().enumerate() {
            let layer = &kit.music.layers[at];
            let from = self.levels[at];
            // No faster down than up over GOES bars, so a lull between blows does not empty it.
            let to = heard(layer, tension, self.familiar).max(from - 1.0 / GOES);
            if (to - from).abs() < 1e-3 {
                continue;
            }
            self.levels[at] = to;
            ctl.set_gain(*voice, db_to_gain(layer.db) * to, COMES * BAR);
        }
    }

    /// The score sinks with the listener: all of it under `hz`, or open again.
    pub fn dull(&mut self, ctl: &mut Controller, hz: Option<f32>) {
        if hz.is_none() && self.dulled.is_none() {
            return;
        }
        self.dulled = hz;
        let moment = self.moment.as_ref().map(|sounding| sounding.voice);
        let cut = self.moment.as_ref().and_then(|sounding| sounding.cuts);
        let layers = self.voices.iter().copied();
        for voice in layers.chain(moment).chain(cut).chain(self.tail) {
            ctl.set_lowpass(voice, hz);
        }
    }

    /// Every layer at a share of where it is.
    fn set_layers(&self, ctl: &mut Controller, kit: &SoundKit, share: f32, ramp: f32) {
        for ((voice, level), layer) in self.voices.iter().zip(&self.levels).zip(&kit.music.layers) {
            ctl.set_gain(*voice, db_to_gain(layer.db) * level * share, ramp);
        }
    }

    pub fn levels(&self) -> &[f32] {
        &self.levels
    }

    pub fn sounding(&self) -> Option<Moment> {
        self.moment.as_ref().map(|sounding| sounding.moment)
    }

    fn end_layers(&mut self, ctl: &mut Controller, fade: f32) {
        for voice in self.voices.drain(..) {
            ctl.stop(voice, fade);
        }
        self.levels.clear();
    }

    pub(crate) fn stop(&mut self, ctl: &mut Controller, fade: f32) {
        self.end_layers(ctl, fade);
        if let Some(sounding) = self.moment.take() {
            for voice in sounding.cuts.into_iter().chain([sounding.voice]) {
                ctl.stop(voice, fade);
            }
        }
        if let Some(tail) = self.tail.take() {
            ctl.stop(tail, fade);
        }
        self.playing = false;
    }
}
