//! `assets/audio/soundkit.json`: every sound by name, and how each cue kind sounds and
//! carries (the Unity game's SoundKit.asset and SoundBank.cs).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use shoal_audio::Clip;

/// What a cue is (the Unity game's `AudioCue.CueKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CueKind {
    /// A footfall, by what it comes down on.
    Footstep,
    /// A shove winding up, and a jump's effort.
    Grunt,
    /// A shove thrown.
    Whoosh,
    /// A shove landing, a body bowled over or knocked down.
    Impact,
    /// A vault over a rail.
    Vault,
    /// A body going over an edge.
    Fall,
    /// A body coming down, by what it comes down on.
    Landing,
    /// A body or a crate going into the sea.
    Splash,
    /// The match won by the seat heard through.
    WinSting,
    /// The match lost.
    LossSting,
    /// The hull straining.
    Creak,
    /// The hull complaining, from her low end or her keel.
    Groan,
    /// The sea breaking into a cell or across a deck.
    Flood,
    /// A lurch's telegraph: the horn, a second ahead of the swing.
    Horn,
    /// A deck giving way: as its collapse is telegraphed, and as it goes.
    Collapse,
    /// A swimmer's stroke, where a walker's footfall would be.
    Stroke,
    /// A crate dragged along the deck.
    Scrape,
    /// A crate coming down or stopped short, or a prop striking a brawler.
    Thud,
    /// A railing span or an opening breaking.
    Crack,
    /// The iceberg striking the hull.
    Holed,
    /// Water starting to pour through an opening.
    Pour,
    /// A prop taken, let go of, or knocked loose.
    Grab,
    /// A bonus taken.
    BonusTaken,
    /// A Double life spent.
    DoubleLifeSpent,
    /// A bonus aboard humming, for as long as it lies there.
    Hum,
    /// The finder's ping toward the nearest bonus.
    Seek,
}

impl CueKind {
    /// Every kind.
    pub const ALL: [CueKind; 26] = [
        CueKind::Footstep,
        CueKind::Grunt,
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
    ];

    /// Its key in `soundkit.json`.
    pub fn key(self) -> &'static str {
        match self {
            CueKind::Footstep => "footstep",
            CueKind::Grunt => "grunt",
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
        }
    }

    /// Whether it is the match's music rather than a sound of the world: the stings.
    pub fn is_sting(self) -> bool {
        matches!(self, CueKind::WinSting | CueKind::LossSting)
    }

    /// The kind of a name as C#'s `ToString()` has it ("WinSting"), which is what
    /// `drawing::sound_cue::CueKind::name` gives.
    pub fn from_name(name: &str) -> Option<CueKind> {
        CueKind::ALL
            .into_iter()
            .find(|kind| format!("{kind:?}") == name)
    }
}

impl Ground {
    /// The ground of a name as C#'s `ToString()` has it ("Wet"), which is what
    /// `drawing::sound_cue::Ground::name` gives.
    pub fn from_name(name: &str) -> Option<Ground> {
        [Ground::Wood, Ground::Metal, Ground::Wet]
            .into_iter()
            .find(|ground| format!("{ground:?}") == name)
    }
}

/// What a footfall or a landing comes down on.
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

/// How a kind sounds and carries.
#[derive(Clone, Debug, Deserialize)]
pub struct CueSpec {
    /// Level, dB.
    pub db: f32,
    /// Metres within which it plays at its level.
    pub near: f32,
    /// The farthest it is heard, metres (raised to 1.5 × `near` when played).
    pub far: f32,
    /// Playback rate.
    #[serde(default = "one")]
    pub pitch: f32,
    /// Voice-stealing priority.
    pub priority: u8,
    /// The files it draws from, by name.
    #[serde(default)]
    pub files: Vec<String>,
    /// For a footfall and a landing: the files by ground.
    #[serde(default)]
    pub by_ground: Option<ByGround>,
}

fn one() -> f32 {
    1.0
}

/// Files by what a body comes down on.
#[derive(Clone, Debug, Deserialize)]
pub struct ByGround {
    /// Planks.
    pub wood: Vec<String>,
    /// Stairs and lids.
    pub metal: Vec<String>,
    /// In a film of water.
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
    /// Pitch varies this much either way (a share).
    pub pitch_give: f32,
    /// Level varies this much either way, dB.
    pub level_give_db: f32,
}

/// The two tunes (MusicPlayer).
#[derive(Clone, Debug, Deserialize)]
pub struct MusicSpec {
    /// The menu's tune.
    pub menu: String,
    /// The match's tune.
    pub r#match: String,
    /// The menu's level, dB.
    pub menu_db: f32,
    /// The match's level, dB: under the sea and the brawl.
    pub match_db: f32,
    /// Seconds a full-scale crossfade takes.
    pub fade_seconds: f32,
}

/// The menus' two sounds (UiSounds).
#[derive(Clone, Debug, Deserialize)]
pub struct UiSpec {
    /// A control pointed at or reached.
    pub select: String,
    /// A control pressed.
    pub click: String,
    /// Their level, dB.
    pub db: f32,
}

/// The ambience beds (MatchAudio).
#[derive(Clone, Debug, Deserialize)]
pub struct BedSpec {
    /// The sea.
    pub sea: String,
    /// The wind.
    pub wind: String,
    /// The sea rushing in.
    pub rush: String,
    /// The water lapping in a part-flooded room: the sea's bed at this pitch.
    pub lap_pitch: f32,
}

#[derive(Deserialize)]
struct KitFile {
    files: BTreeMap<String, String>,
    mix: MixSpec,
    cues: BTreeMap<String, CueSpec>,
    music: MusicSpec,
    ui: UiSpec,
    beds: BedSpec,
}

/// The sound kit, read from `soundkit.json`.
#[derive(Clone, Debug)]
pub struct SoundKit {
    /// The folder the files are in.
    pub root: PathBuf,
    /// Every sound's file, relative to `root`, by name ("steps/wood_0").
    pub files: BTreeMap<String, String>,
    /// The cues' mix constants.
    pub mix: MixSpec,
    /// The tunes.
    pub music: MusicSpec,
    /// The menus' sounds.
    pub ui: UiSpec,
    /// The beds.
    pub beds: BedSpec,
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

    /// Parses the kit's JSON; its files are under `root`.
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
            cues,
        })
    }

    /// How a kind sounds and carries.
    pub fn cue(&self, kind: CueKind) -> &CueSpec {
        &self.cues[&kind]
    }

    /// The files a kind draws from: a footfall's and a landing's by what they come down on.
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
            all.extend(spec.files.iter().cloned());
            if let Some(by) = &spec.by_ground {
                all.extend(by.wood.iter().chain(&by.metal).chain(&by.wet).cloned());
            }
        }
        all.extend(
            [
                &self.music.menu,
                &self.music.r#match,
                &self.ui.select,
                &self.ui.click,
            ]
            .into_iter()
            .cloned(),
        );
        all.extend(
            [&self.beds.sea, &self.beds.wind, &self.beds.rush]
                .into_iter()
                .cloned(),
        );
        all
    }

    /// The path of a named sound.
    pub fn path(&self, name: &str) -> Option<PathBuf> {
        self.files.get(name).map(|file| self.root.join(file))
    }
}

/// Clips decoded on first use and kept, by name.
pub struct Clips {
    kit_root: PathBuf,
    files: BTreeMap<String, String>,
    sample_rate: u32,
    loaded: HashMap<String, Clip>,
}

impl Clips {
    /// No clips yet; they decode at `sample_rate` (the mixer's).
    pub fn new(kit: &SoundKit, sample_rate: u32) -> Clips {
        Clips {
            kit_root: kit.root.clone(),
            files: kit.files.clone(),
            sample_rate,
            loaded: HashMap::new(),
        }
    }

    /// Decodes every sound but the tunes now, so nothing decodes mid-match. Returns the
    /// names that failed with why.
    pub fn preload_effects(&mut self, kit: &SoundKit) -> Vec<String> {
        let music = [kit.music.menu.as_str(), kit.music.r#match.as_str()];
        let names: Vec<String> = self
            .files
            .keys()
            .filter(|n| !music.contains(&n.as_str()))
            .cloned()
            .collect();
        names
            .iter()
            .filter_map(|name| self.load(name).err())
            .collect()
    }

    /// The clip of a name, decoding it the first time.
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

    /// The clip of a name if it has been decoded.
    pub fn get(&self, name: &str) -> Option<&Clip> {
        self.loaded.get(name)
    }

    /// Puts a clip under a name (tests, or sounds made in code).
    pub fn insert(&mut self, name: &str, clip: Clip) {
        self.loaded.insert(name.to_owned(), clip);
    }
}
