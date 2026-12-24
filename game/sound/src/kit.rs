//! `assets/audio/soundkit.json` (the Unity game's SoundKit.asset and SoundBank.cs).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Deserialize;
use shoal_audio::Clip;

/// The Unity game's `AudioCue.CueKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CueKind {
    Footstep,
    /// A shove winding up, and a jump's effort.
    Grunt,
    /// What a blow knocks out of the seat it lands on.
    Hurt,
    Whoosh,
    Impact,
    Vault,
    Fall,
    Landing,
    Splash,
    WinSting,
    LossSting,
    Creak,
    Groan,
    Flood,
    /// A lurch's telegraph, a second ahead of the swing.
    Horn,
    Collapse,
    Stroke,
    Scrape,
    /// A crate coming down or stopped short, or a prop striking a brawler.
    Thud,
    Crack,
    /// The iceberg striking the hull.
    Holed,
    Pour,
    Grab,
    BonusTaken,
    DoubleLifeSpent,
    /// A bonus aboard humming, for as long as it lies there.
    Hum,
    /// The finder's ping toward the nearest bonus.
    Seek,
    Glass,
    PowerDown,
    PowerUp,
    Quench,
    Gull,
    /// A room under pressure, before it bursts.
    Strain,
    Burst,
    /// A lift's, running open or shut: iron on metal, oak on wood.
    Gate,
}

impl CueKind {
    pub const ALL: [CueKind; 35] = [
        CueKind::Footstep,
        CueKind::Grunt,
        CueKind::Hurt,
        CueKind::Whoosh,
        CueKind::Impact,
        CueKind::Vault,
        CueKind::Fall,
        CueKind::Landing,
        CueKind::Splash,
        CueKind::WinSting,
        CueKind::LossSting,
        CueKind::Creak,
        CueKind::Groan,
        CueKind::Flood,
        CueKind::Horn,
        CueKind::Collapse,
        CueKind::Stroke,
        CueKind::Scrape,
        CueKind::Thud,
        CueKind::Crack,
        CueKind::Holed,
        CueKind::Pour,
        CueKind::Grab,
        CueKind::BonusTaken,
        CueKind::DoubleLifeSpent,
        CueKind::Hum,
        CueKind::Seek,
        CueKind::Glass,
        CueKind::PowerDown,
        CueKind::PowerUp,
        CueKind::Quench,
        CueKind::Gull,
        CueKind::Strain,
        CueKind::Burst,
        CueKind::Gate,
    ];

    pub fn key(self) -> &'static str {
        match self {
            CueKind::Footstep => "footstep",
            CueKind::Grunt => "grunt",
            CueKind::Hurt => "hurt",
            CueKind::Whoosh => "whoosh",
            CueKind::Impact => "impact",
            CueKind::Vault => "vault",
            CueKind::Fall => "fall",
            CueKind::Landing => "landing",
            CueKind::Splash => "splash",
            CueKind::WinSting => "win_sting",
            CueKind::LossSting => "loss_sting",
            CueKind::Creak => "creak",
            CueKind::Groan => "groan",
            CueKind::Flood => "flood",
            CueKind::Horn => "horn",
            CueKind::Collapse => "collapse",
            CueKind::Stroke => "stroke",
            CueKind::Scrape => "scrape",
            CueKind::Thud => "thud",
            CueKind::Crack => "crack",
            CueKind::Holed => "holed",
            CueKind::Pour => "pour",
            CueKind::Grab => "grab",
            CueKind::BonusTaken => "bonus_taken",
            CueKind::DoubleLifeSpent => "double_life_spent",
            CueKind::Hum => "hum",
            CueKind::Seek => "seek",
            CueKind::Glass => "glass",
            CueKind::PowerDown => "power_down",
            CueKind::PowerUp => "power_up",
            CueKind::Quench => "quench",
            CueKind::Gull => "gull",
            CueKind::Strain => "strain",
            CueKind::Burst => "burst",
            CueKind::Gate => "gate",
        }
    }

    /// As C#'s `ToString()` has it ("WinSting"), which `drawing::sound_cue::CueKind::name` gives.
    pub fn from_name(name: &str) -> Option<CueKind> {
        CueKind::ALL
            .into_iter()
            .find(|kind| format!("{kind:?}") == name)
    }
}

impl Ground {
    /// As C#'s `ToString()` has it ("Wet"), which `drawing::sound_cue::Ground::name` gives.
    pub fn from_name(name: &str) -> Option<Ground> {
        [Ground::Wood, Ground::Metal, Ground::Wet]
            .into_iter()
            .find(|ground| format!("{ground:?}") == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub enum Ground {
    /// Planks: the platforms.
    #[default]
    Wood,
    /// Every other surface: a stair, a crate's lid.
    Metal,
    /// Feet within `WET_ABOVE` of the water.
    Wet,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CueSpec {
    pub db: f32,
    /// Metres within which it plays at its level.
    pub near: f32,
    /// Metres (raised to 1.5 × `near` when played).
    pub far: f32,
    #[serde(default = "one")]
    pub pitch: f32,
    /// Voice-stealing priority.
    pub priority: u8,
    /// Linear, how much of it a room answers.
    #[serde(default = "one")]
    pub send: f32,
    /// 0…1, how far it pushes the music and the beds down.
    #[serde(default)]
    pub duck: f32,
    #[serde(default)]
    pub files: Vec<String>,
    /// A voice's, in the place of `files` for a woman's seat.
    #[serde(default)]
    pub women: Vec<String>,
    /// For a footfall and a landing.
    #[serde(default)]
    pub by_ground: Option<ByGround>,
}

fn one() -> f32 {
    1.0
}

#[derive(Clone, Debug, Deserialize)]
pub struct ByGround {
    pub wood: Vec<String>,
    pub metal: Vec<String>,
    pub wet: Vec<String>,
}

/// The constants of MatchAudio.Play and SoundBank.
#[derive(Clone, Debug, Deserialize)]
pub struct MixSpec {
    /// A seat's own sounds, heard in the head, sit this far under the same heard from close by.
    pub in_head_db: f32,
    /// A heavy cue plays this much lower…
    pub heavy_pitch: f32,
    /// …and this much louder.
    pub heavy_db: f32,
    /// Either way, a share.
    pub pitch_give: f32,
    pub level_give_db: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MusicSpec {
    pub menu: String,
    pub menu_db: f32,
    /// Seconds the menu's piece and a match's score take to give way to each other.
    pub fade_seconds: f32,
    /// The match's score, calmest first (`crate::score`): loops of one length, of whole bars.
    pub layers: Vec<LayerSpec>,
    pub moments: MomentSpecs,
    /// A film's acts, by the names its reel gives them.
    #[serde(default)]
    pub film: BTreeMap<String, ActSpec>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LayerSpec {
    pub file: String,
    pub db: f32,
    /// The tension over which it comes in, from unheard to full; without it, it is there from none.
    #[serde(default)]
    pub enters: Option<[f32; 2]>,
    /// And over which it goes again.
    #[serde(default)]
    pub leaves: Option<[f32; 2]>,
    /// A tension that lasts is let go of.
    #[serde(default)]
    pub tires: bool,
}

/// A piece written for a moment of the match.
#[derive(Clone, Debug, Deserialize)]
pub struct MomentSpec {
    pub file: String,
    pub db: f32,
    /// Seconds into it at which its blow falls.
    pub blow: f32,
    /// Seconds into it from which the layers play again, from their first bar.
    #[serde(default)]
    pub again: Option<f32>,
    /// Without `again`: the share of their level the layers go on at while it plays.
    #[serde(default)]
    pub under: f32,
}

/// The match won and lost are the cues `win_sting` and `loss_sting`.
#[derive(Clone, Debug, Deserialize)]
pub struct MomentSpecs {
    pub struck: MomentSpec,
    pub two_left: MomentSpec,
    pub out: MomentSpec,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ActSpec {
    pub file: String,
    pub db: f32,
    #[serde(default)]
    pub loops: bool,
}

/// UiSounds.
#[derive(Clone, Debug, Deserialize)]
pub struct UiSpec {
    /// A control pointed at or reached.
    pub select: String,
    pub click: String,
    pub db: f32,
}

/// MatchAudio's beds.
#[derive(Clone, Debug, Deserialize)]
pub struct BedSpec {
    pub sea: String,
    pub wind: String,
    /// The sea rushing in.
    pub rush: String,
    /// The water lapping in a part-flooded room: the sea's bed at this pitch.
    pub lap_pitch: f32,
    /// Her insides at rest.
    pub hull: String,
    /// What ears under water hear of it.
    pub under: String,
}

/// A sound kept up, or made by a body or a blow; `near` and `far` only for one placed.
#[derive(Clone, Debug, Deserialize)]
pub struct KeptSpec {
    pub files: Vec<String>,
    pub db: f32,
    #[serde(default = "one")]
    pub near: f32,
    #[serde(default = "one")]
    pub far: f32,
    #[serde(default = "one")]
    pub pitch: f32,
    pub priority: u8,
    #[serde(default = "one")]
    pub send: f32,
}

/// `crate::kept`'s.
#[derive(Clone, Debug, Deserialize)]
pub struct KeptSpecs {
    pub engine: KeptSpec,
    pub pour: KeptSpec,
    pub alarm: KeptSpec,
    /// Under a full shove's impact.
    pub weight: KeptSpec,
    pub heart: KeptSpec,
    pub breath_in: KeptSpec,
    pub breath_out: KeptSpec,
    /// A furnace's fire at its door.
    pub fire: KeptSpec,
    /// Her boilers blowing off up her funnels.
    pub steam: KeptSpec,
    /// Water hissing through the seams of a room about to burst.
    pub seams: KeptSpec,
    /// A lift's winding engine and its car on its rails.
    pub lift: KeptSpec,
}

impl KeptSpecs {
    fn each_mut(&mut self) -> [(&'static str, &mut KeptSpec); 11] {
        [
            ("engine", &mut self.engine),
            ("pour_loop", &mut self.pour),
            ("alarm", &mut self.alarm),
            ("weight", &mut self.weight),
            ("heart", &mut self.heart),
            ("breath_in", &mut self.breath_in),
            ("breath_out", &mut self.breath_out),
            ("fire", &mut self.fire),
            ("steam", &mut self.steam),
            ("seams", &mut self.seams),
            ("lift", &mut self.lift),
        ]
    }

    fn all(&self) -> [&KeptSpec; 11] {
        [
            &self.engine,
            &self.pour,
            &self.alarm,
            &self.weight,
            &self.heart,
            &self.breath_in,
            &self.breath_out,
            &self.fire,
            &self.steam,
            &self.seams,
            &self.lift,
        ]
    }
}

#[derive(Deserialize)]
struct KitFile {
    files: BTreeMap<String, String>,
    mix: MixSpec,
    cues: BTreeMap<String, CueSpec>,
    music: MusicSpec,
    ui: UiSpec,
    beds: BedSpec,
    kept: KeptSpecs,
    film: BTreeMap<String, KeptSpec>,
}

#[derive(Clone, Debug)]
pub struct SoundKit {
    pub root: PathBuf,
    /// Relative to `root`, by name ("steps/wood_0").
    pub files: BTreeMap<String, String>,
    pub mix: MixSpec,
    pub music: MusicSpec,
    pub ui: UiSpec,
    pub beds: BedSpec,
    pub kept: KeptSpecs,
    /// The intro's own, by the names its reel gives them.
    pub film: BTreeMap<String, KeptSpec>,
    cues: HashMap<CueKind, CueSpec>,
}

impl SoundKit {
    /// Reads `soundkit.json` in a folder (`assets/audio`).
    pub fn load(root: impl AsRef<Path>) -> Result<SoundKit, String> {
        let root = root.as_ref();
        let path = root.join("soundkit.json");
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        SoundKit::parse(&text, root)
    }

    pub fn parse(text: &str, root: impl AsRef<Path>) -> Result<SoundKit, String> {
        let file: KitFile =
            serde_json::from_str(text).map_err(|e| format!("soundkit.json: {e}"))?;
        let mut cues = HashMap::new();
        for kind in CueKind::ALL {
            let spec = file
                .cues
                .get(kind.key())
                .ok_or_else(|| format!("soundkit.json has no cue `{}`", kind.key()))?;
            cues.insert(kind, spec.clone());
        }
        if let Some(unknown) = file
            .cues
            .keys()
            .find(|k| !CueKind::ALL.iter().any(|c| c.key() == k.as_str()))
        {
            return Err(format!("soundkit.json: unknown cue `{unknown}`"));
        }
        Ok(SoundKit {
            root: root.as_ref().to_path_buf(),
            files: file.files,
            mix: file.mix,
            music: file.music,
            ui: file.ui,
            beds: file.beds,
            kept: file.kept,
            film: file.film,
            cues,
        })
    }

    /// Silences all but the cues and kept sounds named, and `music`: to hear a mix in its parts.
    pub fn only(&mut self, names: &[&str]) {
        const NONE: f32 = -200.0;
        #[expect(clippy::iter_over_hash_type, reason = "each is set by itself")]
        for (kind, spec) in &mut self.cues {
            if !names.contains(&kind.key()) {
                spec.db = NONE;
            }
        }
        for (name, spec) in self.kept.each_mut() {
            if !names.contains(&name) {
                spec.db = NONE;
            }
        }
        if !names.contains(&"music") {
            self.music.menu_db = NONE;
            self.music.layers.iter_mut().for_each(|l| l.db = NONE);
            let moments = &mut self.music.moments;
            for moment in [&mut moments.struck, &mut moments.two_left, &mut moments.out] {
                moment.db = NONE;
            }
        }
    }

    pub fn cue(&self, kind: CueKind) -> &CueSpec {
        &self.cues[&kind]
    }

    pub fn files(&self, kind: CueKind, on: Ground) -> &[String] {
        let spec = self.cue(kind);
        match &spec.by_ground {
            Some(by) => match on {
                Ground::Wood => &by.wood,
                Ground::Metal => &by.metal,
                Ground::Wet => &by.wet,
            },
            None => &spec.files,
        }
    }

    /// Every name any cue, bed, tune or menu sound draws from, once each.
    pub fn all_names(&self) -> BTreeSet<String> {
        let mut all = BTreeSet::new();
        #[expect(clippy::iter_over_hash_type, reason = "gathered into a sorted set")]
        for spec in self.cues.values() {
            all.extend(spec.files.iter().chain(&spec.women).cloned());
            if let Some(by) = &spec.by_ground {
                all.extend(by.wood.iter().chain(&by.metal).chain(&by.wet).cloned());
            }
        }
        let music = &self.music;
        let moments = [
            &music.moments.struck,
            &music.moments.two_left,
            &music.moments.out,
        ];
        all.extend(
            [&music.menu, &self.ui.select, &self.ui.click]
                .into_iter()
                .chain(music.layers.iter().map(|layer| &layer.file))
                .chain(moments.into_iter().map(|moment| &moment.file))
                .chain(music.film.values().map(|act| &act.file))
                .cloned(),
        );
        for spec in self.kept.all().into_iter().chain(self.film.values()) {
            all.extend(spec.files.iter().cloned());
        }
        all.extend(
            [
                &self.beds.sea,
                &self.beds.wind,
                &self.beds.rush,
                &self.beds.hull,
                &self.beds.under,
            ]
            .into_iter()
            .cloned(),
        );
        all
    }

    pub fn path(&self, name: &str) -> Option<PathBuf> {
        self.files.get(name).map(|file| self.root.join(file))
    }
}

/// Threads the kit is decoded on at most: a match may be loading beside it.
const DECODERS: usize = 6;

/// Clips decoded on first use and kept, by name; a clone shares what is decoded.
#[derive(Clone)]
pub struct Clips {
    kit_root: PathBuf,
    files: BTreeMap<String, String>,
    sample_rate: u32,
    loaded: HashMap<String, Clip>,
}

impl Clips {
    /// They decode at `sample_rate` (the mixer's).
    pub fn new(kit: &SoundKit, sample_rate: u32) -> Clips {
        Clips {
            kit_root: kit.root.clone(),
            files: kit.files.clone(),
            sample_rate,
            loaded: HashMap::new(),
        }
    }

    /// Every sound of the kit, on several threads, so nothing decodes mid-match; the failures, why.
    pub fn preload(&mut self) -> Vec<String> {
        let waiting: Vec<(&String, PathBuf)> = self
            .files
            .iter()
            .filter(|(name, _)| !self.loaded.contains_key(*name))
            .map(|(name, file)| (name, self.kit_root.join(file)))
            .collect();
        let next = AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(DECODERS));
        let rate = self.sample_rate;
        let decode = || {
            let mut made = Vec::new();
            while let Some((name, path)) = waiting.get(next.fetch_add(1, Ordering::Relaxed)) {
                made.push((
                    (*name).clone(),
                    Clip::load(path, rate).map_err(|e| e.to_string()),
                ));
            }
            made
        };
        let made: Vec<_> = std::thread::scope(|scope| {
            let decoding: Vec<_> = (0..threads).map(|_| scope.spawn(decode)).collect();
            decoding
                .into_iter()
                .flat_map(|thread| thread.join().unwrap_or_default())
                .collect()
        });
        let mut failed = Vec::new();
        for (name, clip) in made {
            match clip {
                Ok(clip) => {
                    self.loaded.insert(name, clip);
                }
                Err(why) => failed.push(why),
            }
        }
        failed
    }

    pub fn load(&mut self, name: &str) -> Result<Clip, String> {
        if let Some(clip) = self.loaded.get(name) {
            return Ok(clip.clone());
        }
        let file = self
            .files
            .get(name)
            .ok_or_else(|| format!("no sound named {name}"))?;
        let clip =
            Clip::load(self.kit_root.join(file), self.sample_rate).map_err(|e| e.to_string())?;
        self.loaded.insert(name.to_owned(), clip.clone());
        Ok(clip)
    }

    /// Decoded again if it is asked for again; a voice playing it goes on.
    pub fn let_go(&mut self, name: &str) {
        self.loaded.remove(name);
    }

    /// For tests, or sounds made in code.
    pub fn insert(&mut self, name: &str, clip: Clip) {
        self.loaded.insert(name.to_owned(), clip);
    }
}
