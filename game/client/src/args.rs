//! The game's command line, read strictly: anything unknown is an error (ADR 0058).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use drawing::dusk::TimeOfDay;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Takes {
    Nothing,
    One,
    Two,
}

struct Flag {
    name: &'static str,
    takes: Takes,
    shown: &'static str,
    dev: bool,
    does: &'static str,
}

const fn flag(
    name: &'static str,
    takes: Takes,
    shown: &'static str,
    dev: bool,
    does: &'static str,
) -> Flag {
    Flag {
        name,
        takes,
        shown,
        dev,
        does,
    }
}

use Takes::{Nothing, One, Two};

const FLAGS: &[Flag] = &[
    flag("--help", Nothing, "", false, "this, and nothing else"),
    flag(
        "--play",
        Nothing,
        "",
        false,
        "straight into a match, past the menu",
    ),
    flag(
        "--ship",
        One,
        "NAME",
        false,
        "the ship (data/ships; titanic)",
    ),
    flag("--seed", One, "N", false, "the match's seed (1701)"),
    flag(
        "--seats",
        One,
        "N",
        false,
        "seats, 8 or her most; 64 to 128, a crowd",
    ),
    flag(
        "--time",
        One,
        "afternoon|dusk|night",
        false,
        "the time of day, over the settings'",
    ),
    flag(
        "--sun",
        One,
        "DEG",
        false,
        "the sun's height, over the time of day's",
    ),
    flag("--replay", One, "FILE", false, "watch a replay"),
    flag(
        "--server",
        One,
        "URL",
        false,
        "play online on this server (ws:// or wss://)",
    ),
    flag(
        "--online",
        One,
        "quick|create|CODE",
        false,
        "straight online: a quick game, a room made, or the room of a code",
    ),
    flag(
        "--name",
        One,
        "NAME",
        false,
        "the name played online under, over the one kept",
    ),
    flag(
        "--at",
        One,
        "MM:SS[.s]",
        false,
        "the replay opened at this moment, paused",
    ),
    flag(
        "--seat",
        One,
        "N",
        false,
        "whose eyes the replay (or a shot) is seen through",
    ),
    flag(
        "--settings",
        One,
        "DIR",
        false,
        "the settings kept in DIR, not the player's",
    ),
    flag(
        "--frames",
        One,
        "N",
        false,
        "quit after N frames (a timed run)",
    ),
    flag(
        "--bake",
        Nothing,
        "",
        false,
        "fill the asset cache and quit, no window",
    ),
    flag(
        "--shot",
        One,
        "PATH",
        true,
        "one frame drawn off screen into a PNG, and quit",
    ),
    flag(
        "--shots",
        One,
        "FILE",
        true,
        "shots of one ship (--ship) from one launch: a line each, its --shot flags parted by tabs",
    ),
    flag(
        "--ticks",
        One,
        "N",
        true,
        "the shot after N ticks of the match",
    ),
    flag(
        "--outside",
        Nothing,
        "",
        true,
        "the shot from off her starboard quarter",
    ),
    flag(
        "--room",
        One,
        "NAME",
        true,
        "the shot inside the first room named like NAME",
    ),
    flag(
        "--eye",
        One,
        "X,Y,Z,X,Y,Z",
        true,
        "the shot from one place aboard her to another, in her data's metres",
    ),
    flag("--near", One, "SEAT", true, "the shot close to a seat"),
    flag(
        "--spray",
        Nothing,
        "",
        true,
        "the shot shows the spray's sampler",
    ),
    flag("--grab", Two, "N PATH", true, "frame N saved to PATH"),
    flag(
        "--drive",
        One,
        "SCRIPT",
        true,
        "a playtest: a script file, or commands",
    ),
    flag(
        "--autopilot",
        Nothing,
        "",
        true,
        "a playtest: a bot plays your seat",
    ),
    flag("--menu", Nothing, "", true, "a playtest starts at the menu"),
    flag(
        "--intro",
        Nothing,
        "",
        true,
        "a playtest starts at the intro, as a game played by hand does",
    ),
    flag(
        "--studio",
        One,
        "FILE",
        true,
        "the intro's shots filmed one at a time as FILE asks, read again as it is written",
    ),
    flag(
        "--alone",
        Nothing,
        "",
        true,
        "the GPU to this run alone, for what is timed (exit 3 if another is on)",
    ),
    flag(
        "--wait",
        One,
        "S",
        true,
        "up to S seconds waited for a place on the GPU before exit 3",
    ),
    flag(
        "--unseen",
        Nothing,
        "",
        true,
        "no window shown, no sound, no pad or cursor taken, low priority",
    ),
    flag(
        "--log",
        One,
        "FILE",
        true,
        "a playtest's log (playtest-out/log.jsonl; - stdout)",
    ),
    flag(
        "--quit-after",
        One,
        "S",
        true,
        "a playtest quits after S seconds of match",
    ),
    flag("--speed", One, "X", true, "the match at X times its pace"),
    flag(
        "--start-at",
        One,
        "N",
        true,
        "a room made online starts its match once N play in it",
    ),
    flag(
        "--record",
        One,
        "DIR",
        true,
        "a playtest's frames saved into DIR while its script says `rec`",
    ),
    flag(
        "--fps",
        One,
        "N",
        true,
        "a recorded run's frames a second of its own clock (30)",
    ),
    flag(
        "--draft",
        Nothing,
        "",
        true,
        "a recorded run's frames drawn once each, as the window shows them: quicker, less smooth",
    ),
    flag(
        "--shaders",
        One,
        "NAME=DIR,…",
        true,
        "a playtest's shots taken by these folders' .wgsl files too, as PATH.NAME.png",
    ),
    flag("--size", One, "WxH", true, "the window's size (1600x900)"),
    flag(
        "--view",
        One,
        "NAME",
        true,
        "a buffer the frame is drawn from shown in its place (depth, normals, grid…)",
    ),
];

fn known() -> impl Iterator<Item = &'static Flag> {
    FLAGS.iter().filter(|f| cfg!(feature = "dev") || !f.dev)
}

pub fn usage() -> String {
    let mut text = String::from("last_one_dry [FLAGS]\n\n");
    for flag in known() {
        let head = format!("{} {}", flag.name, flag.shown);
        text.push_str(&format!("  {head:<34}{}\n", flag.does));
    }
    text.push_str("\nA value goes after its flag or after an equals sign: --seed 7, --seed=7.\n");
    text
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args {
    pub help: bool,
    pub bake: bool,
    pub play: bool,
    pub ship: Option<String>,
    pub seed: Option<u64>,
    pub seats: Option<usize>,
    pub time: Option<TimeOfDay>,
    pub sun: Option<f32>,
    pub replay: Option<PathBuf>,
    /// Seconds.
    pub at: Option<f64>,
    pub seat: Option<usize>,
    pub settings: Option<PathBuf>,
    pub frames: Option<u64>,
    pub shot: Option<String>,
    pub shots: Option<PathBuf>,
    pub ticks: Option<i32>,
    pub outside: bool,
    pub room: Option<String>,
    /// From the first three to the last three.
    pub eye: Option<[f32; 6]>,
    pub near: Option<usize>,
    pub spray: bool,
    pub grab: Option<(u64, String)>,
    pub drive: Option<String>,
    pub autopilot: bool,
    pub menu: bool,
    pub intro: bool,
    pub studio: Option<String>,
    pub unseen: bool,
    pub alone: bool,
    pub wait: Option<Duration>,
    pub log: Option<String>,
    pub quit_after: Option<f64>,
    pub speed: Option<f64>,
    pub server: Option<String>,
    pub online: Option<String>,
    pub name: Option<String>,
    pub start_at: Option<i32>,
    pub record: Option<String>,
    pub fps: Option<f64>,
    pub draft: bool,
    #[cfg(feature = "dev")]
    pub shaders: Vec<crate::shader_sets::Told>,
    pub size: Option<(u32, u32)>,
    pub view: Option<shoal_render::DebugView>,
}

fn read<T: std::str::FromStr>(name: &str, value: &str, what: &str) -> Result<T, String> {
    value
        .trim()
        .parse()
        .map_err(|_| format!("{name} takes {what}, not \"{value}\""))
}

/// `MM:SS[.s]`, `H:MM:SS` or seconds, as seconds.
fn clock(value: &str) -> Result<f64, String> {
    sim::match_args::MatchArgs::read_clock(value)
        .ok_or_else(|| format!("--at takes a moment as MM:SS[.s], not \"{value}\""))
}

fn eye(value: &str) -> Result<[f32; 6], String> {
    let numbers: Vec<f32> = value
        .split(',')
        .map(|part| read("--eye", part, "six numbers parted by commas"))
        .collect::<Result<_, _>>()?;
    numbers
        .try_into()
        .map_err(|_| format!("--eye takes six numbers parted by commas, not \"{value}\""))
}

impl Args {
    /// `args` without the program's name.
    pub fn parse<S: AsRef<str>>(args: &[S]) -> Result<Args, String> {
        let mut given: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
        let mut at = 0;
        while at < args.len() {
            let arg = args[at].as_ref();
            at += 1;
            let (name, inline) = match arg.split_once('=') {
                Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
                _ => (arg, None),
            };
            let Some(flag) = known().find(|f| f.name == name) else {
                return Err(if name.starts_with("--") {
                    format!("{name} is no flag of the game's")
                } else {
                    format!("\"{arg}\" is no flag (they start with --)")
                });
            };
            let wanted = match flag.takes {
                Nothing => 0,
                One => 1,
                Two => 2,
            };
            if wanted == 0 && inline.is_some() {
                return Err(format!("{name} takes no value"));
            }
            let mut values: Vec<String> = inline.into_iter().collect();
            while values.len() < wanted {
                match args.get(at).map(AsRef::as_ref) {
                    Some(next) if !next.starts_with("--") => {
                        values.push(next.to_string());
                        at += 1;
                    }
                    _ => return Err(format!("{name} needs {}", flag.shown)),
                }
            }
            if given.insert(flag.name, values).is_some() {
                return Err(format!("{name} is given twice"));
            }
        }
        Args::of(&given)
    }

    fn of(given: &BTreeMap<&'static str, Vec<String>>) -> Result<Args, String> {
        let on = |name: &str| given.contains_key(name);
        let one = |name: &str| given.get(name).map(|v| v[0].clone());
        let whole = |name: &str| one(name).map(|v| read::<u64>(name, &v, "a whole number"));
        let number = |name: &str| one(name).map(|v| read::<f64>(name, &v, "a number"));
        let seats = whole("--seats").transpose()?;
        if seats == Some(0) {
            return Err("--seats takes 1 or more".into());
        }
        let speed = number("--speed").transpose()?;
        if speed.is_some_and(|s| s <= 0.0 || !s.is_finite()) {
            return Err("--speed takes a pace over 0".into());
        }
        let time = one("--time")
            .map(|v| {
                drawing::dusk::parse(Some(&v))
                    .ok_or_else(|| format!("--time takes afternoon, dusk or night, not \"{v}\""))
            })
            .transpose()?;
        let grab = match given.get("--grab") {
            Some(v) => Some((
                read::<u64>("--grab", &v[0], "a frame number")?,
                v[1].clone(),
            )),
            None => None,
        };
        let fps = number("--fps").transpose()?;
        if fps.is_some_and(|f| !(1.0..=240.0).contains(&f)) {
            return Err("--fps takes 1 to 240".into());
        }
        let size = one("--size")
            .map(|v| {
                let wh = v.split_once(['x', 'X']).and_then(|(w, h)| {
                    Some((w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?))
                });
                wh.filter(|(w, h)| *w >= 64 && *h >= 64)
                    .ok_or_else(|| format!("--size takes WxH, as 1920x1080, not \"{v}\""))
            })
            .transpose()?;
        let view = one("--view")
            .map(|v| {
                shoal_render::DebugView::parse(&v).ok_or_else(|| {
                    format!(
                        "--view takes one of {}, not \"{v}\"",
                        shoal_render::DebugView::names()
                    )
                })
            })
            .transpose()?;
        let parsed = Args {
            help: on("--help"),
            bake: on("--bake"),
            play: on("--play"),
            ship: one("--ship"),
            seed: whole("--seed").transpose()?,
            seats: seats.map(|n| n as usize),
            time,
            sun: number("--sun").transpose()?.map(|n| n as f32),
            replay: one("--replay").map(PathBuf::from),
            at: one("--at").map(|v| clock(&v)).transpose()?,
            seat: whole("--seat").transpose()?.map(|n| n as usize),
            settings: one("--settings").map(PathBuf::from),
            frames: one("--frames")
                .map(|v| read::<u64>("--frames", &v, "a whole number"))
                .transpose()?,
            shot: one("--shot"),
            shots: one("--shots").map(PathBuf::from),
            ticks: one("--ticks")
                .map(|v| read::<i32>("--ticks", &v, "a whole number"))
                .transpose()?,
            outside: on("--outside"),
            room: one("--room"),
            eye: one("--eye").map(|v| eye(&v)).transpose()?,
            near: whole("--near").transpose()?.map(|n| n as usize),
            spray: on("--spray"),
            grab,
            drive: one("--drive"),
            autopilot: on("--autopilot"),
            menu: on("--menu"),
            intro: on("--intro") || on("--studio"),
            studio: one("--studio"),
            unseen: on("--unseen"),
            alone: on("--alone"),
            wait: whole("--wait").transpose()?.map(Duration::from_secs),
            log: one("--log"),
            quit_after: number("--quit-after").transpose()?,
            server: one("--server"),
            online: one("--online"),
            name: one("--name"),
            start_at: one("--start-at")
                .map(|v| read::<i32>("--start-at", &v, "a whole number"))
                .transpose()?,
            speed,
            record: one("--record"),
            fps,
            draft: on("--draft"),
            #[cfg(feature = "dev")]
            shaders: one("--shaders")
                .map(|v| crate::shader_sets::told(&v))
                .transpose()?
                .unwrap_or_default(),
            size,
            view,
        };
        if parsed.at.is_some() && parsed.replay.is_none() {
            return Err("--at is a moment of a replay: give --replay FILE too".into());
        }
        if parsed.draft && parsed.record.is_none() {
            return Err("--draft is how a run is recorded: give --record DIR too".into());
        }
        #[cfg(feature = "dev")]
        if !parsed.shaders.is_empty() && parsed.drive.is_none() {
            return Err("--shaders are for a script's shots: give --drive too".into());
        }
        if parsed.studio.is_some() && parsed.record.is_none() {
            return Err("--studio films into --record DIR: give it too".into());
        }
        Ok(parsed)
    }

    /// Drawn off screen, with no window.
    pub fn stills(&self) -> bool {
        self.shot.is_some() || self.shots.is_some()
    }

    /// The shots of `--shots`' file, `listed` its text.
    #[cfg(feature = "dev")]
    pub fn shots_of(&self, listed: &str) -> Result<Vec<Args>, String> {
        let lines = listed.lines().filter(|line| !line.trim().is_empty());
        let shots = lines
            .map(|line| {
                let shot = Args::parse(&line.split('\t').collect::<Vec<_>>())?;
                if shot.shot.is_none() {
                    return Err(format!("--shots: no --shot PATH in \"{line}\""));
                }
                // The launch's ship is the one its memory was asked for.
                if shot.ship != self.ship {
                    return Err(format!("--shots: another ship than --ship's in \"{line}\""));
                }
                Ok(shot)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if shots.is_empty() {
            return Err("--shots: no shot in the file".into());
        }
        Ok(shots)
    }

    pub fn playtest(&self) -> bool {
        self.drive.is_some() || self.autopilot || self.studio.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &str) -> Result<Args, String> {
        let args: Vec<&str> = line.split_whitespace().collect();
        Args::parse(&args)
    }

    #[test]
    fn a_value_goes_after_its_flag_or_after_an_equals_sign() {
        let spaced = parsed("--ship steamer --seed 7 --seats 6 --time night").unwrap();
        let equals = parsed("--ship=steamer --seed=7 --seats=6 --time=night").unwrap();
        assert_eq!(spaced, equals);
        assert_eq!(spaced.ship.as_deref(), Some("steamer"));
        assert_eq!(spaced.seed, Some(7));
        assert_eq!(spaced.seats, Some(6));
        assert_eq!(spaced.time, Some(TimeOfDay::Night));
        assert_eq!(parsed("").unwrap(), Args::default());
    }

    #[test]
    fn what_is_wrong_is_said_by_name() {
        let wrong = |line: &str| parsed(line).unwrap_err();
        assert!(wrong("--sed 7").contains("--sed is no flag"));
        assert!(wrong("titanic").contains("no flag"));
        assert!(wrong("--seed seven").contains("--seed takes a whole number"));
        assert!(wrong("--seed").contains("--seed needs N"));
        assert!(wrong("--ship --play").contains("--ship needs NAME"));
        assert!(wrong("--play=1").contains("takes no value"));
        assert!(wrong("--time noon").contains("afternoon, dusk or night"));
        assert!(wrong("--seats 0").contains("1 or more"));
        assert!(wrong("--seed 1 --seed 2").contains("twice"));
        assert!(wrong("--at 1:00").contains("--replay"));
        assert!(wrong("--replay a.replay --at 1:x").contains("MM:SS"));
        assert!(wrong("--view up").contains("one of off, scene"));
        assert!(wrong("--eye 1,2,3").contains("six numbers"));
        assert!(wrong("--eye 1,2,3,4,5,up").contains("six numbers"));
    }

    #[test]
    fn a_replay_opens_at_a_moment() {
        let args = parsed("--replay C:/r.replay --at 01:01.5 --seat 3").unwrap();
        assert_eq!(args.at, Some(61.5));
        assert_eq!(args.seat, Some(3));
        assert_eq!(args.replay, Some(PathBuf::from("C:/r.replay")));
    }

    #[test]
    fn the_usage_names_every_flag_this_build_knows() {
        let usage = usage();
        for flag in known() {
            assert!(usage.contains(flag.name), "{}", flag.name);
        }
        assert_eq!(usage.contains("--drive"), cfg!(feature = "dev"));
    }

    /// Every flag the repository's scripts and documents give the game is one it reads.
    #[cfg(feature = "dev")]
    #[test]
    fn the_flags_the_scripts_and_docs_use_are_read() {
        let lines = [
            "--drive scripts/playtests/walkabout.txt",
            "--autopilot --drive scripts/playtests/autopilot.txt --speed 3 --log - --quit-after 60",
            "--menu --drive scripts/playtests/flow.txt --autopilot --speed 4 --ship tug --seed 7 --seats 6",
            "--autopilot --drive scripts/playtests/win.txt --ship tug --seed 19 --seats 6 --speed 4",
            "--drive scripts/playtests/skip.txt --ship tug --seats 6 --speed 2",
            "--replay F.replay --at 01:01.5 --seat 0 --drive wait",
            "--shot a.png --ship titanic --ticks 200 --room engine --near 3 --outside",
            "--shot a.png --ship titanic --ticks 200 --eye -40.5,1.6,2,37.5,1.2,0",
            "--shot a.png --ticks 9000 --outside --time=night --sun 4 --spray",
            "--play --frames 600 --seats 128",
            "--play --frames 600 --alone --wait 600",
            "--settings playtest-out/s --grab 30 a.png",
            "--bake",
            "--autopilot --drive scripts/trailers/announce.txt --record trailers-out/announce --fps 30 --size 1920x1080",
            "--drive playtest-out/court.txt --record playtest-out/court --draft",
            "--studio playtest-out/asked.txt --record playtest-out/studio --draft",
            "--drive playtest-out/moment.txt --shaders old=playtest-out/old,new=shoal/shoal_render/src/shaders",
        ];
        for line in lines {
            parsed(line).unwrap_or_else(|why| panic!("{line}: {why}"));
        }
        assert!(parsed("--draft").unwrap_err().contains("--record"));
        assert!(parsed("--shaders a=b").unwrap_err().contains("--drive"));
    }

    #[cfg(feature = "dev")]
    #[test]
    fn shots_are_listed_a_line_each_all_of_one_ship() {
        let launch = parsed("--shots list.txt --ship tug").unwrap();
        assert!(launch.stills());
        let listed =
            "--shot\ta b.png\t--ship\ttug\t--room\tengine room\n\n--shot\tc.png\t--ship\ttug";
        let shots = launch.shots_of(listed).unwrap();
        assert_eq!(shots.len(), 2);
        assert_eq!(shots[0].shot.as_deref(), Some("a b.png"));
        assert_eq!(shots[0].room.as_deref(), Some("engine room"));
        let wrong = |listed: &str| launch.shots_of(listed).unwrap_err();
        assert!(wrong("--shot\ta.png\t--ship\ttitanic").contains("another ship"));
        assert!(wrong("--ship\ttug").contains("no --shot"));
        assert!(wrong("\n").contains("no shot"));
    }

    #[test]
    fn a_playtests_inline_script_is_one_value() {
        let args = Args::parse(&["--drive", "move 0 -1; wait 3; shot a.png; quit"]);
        if cfg!(feature = "dev") {
            assert_eq!(
                args.unwrap().drive.as_deref(),
                Some("move 0 -1; wait 3; shot a.png; quit")
            );
        } else {
            assert!(args.unwrap_err().contains("--drive is no flag"));
        }
    }
}
