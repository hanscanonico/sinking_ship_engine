//! Last One Dry: the game, drawn by Shoal. The flags are `args.rs`'s (`--help`); `PROFILE=1`
//! logs the frame's parts once a second. A build without `dev` (the one shipped, ADR 0058) has
//! no console, no playtests, no shots and no sun keys. The window's part is `play.rs`'s.

mod afloat;
mod applied;
mod args;
mod arms;
mod audio;
mod bindings;
mod body;
mod crash;
mod daylight;
mod deck_lamps;
mod dev;
mod dressing;
mod dry;
mod far;
mod figure_shading;
mod finder;
mod fitted;
mod flow;
#[cfg(feature = "dev")]
mod gpu_lock;
pub mod hud;
mod kit;
mod lamps;
mod lit_panes;
mod livery;
#[cfg(test)]
mod lod_counts;
mod logs;
pub mod match_loop;
mod match_view;
mod menu_view;
pub mod menus;
mod night;
pub mod online;
mod overlay;
mod paints;
mod people;
mod play;
#[cfg(feature = "dev")]
mod playtest;
mod prop_models;
mod railings;
mod record;
pub mod results;
#[cfg(feature = "dev")]
mod shot;
pub mod sinking;
mod splash;
mod spray;
mod straps;
mod swinging;
pub mod ui_look;
pub mod veil;
mod view;

use play::Play;
use shoal_app::AppConfig;
use shoal_jobs::{JobPool, Priority};
use shoal_render::Lighting;
use sim::match_config::MatchConfig;
use std::sync::Arc;

/// When the process started (`main`'s first line): the cold load is timed from it.
static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// `assets/<rel>`: beside a shipped game's executable, else this checkout's (`shoal_paths`).
pub fn asset_path(rel: &str) -> std::path::PathBuf {
    shoal_paths::find(
        std::path::Path::new("assets").join(rel),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets")
            .join(rel),
    )
}

/// Everything the game reads from the asset cache, baked first where it is missing or stale
/// (`--bake`): no window, no GPU. A release is packed with its cache made this way.
fn bake() {
    let t = std::time::Instant::now();
    kit::ModelKit::load(&kit::models_dir())
        .unwrap_or_else(|e| crash::fatal(&format!("her fittings' models: {e:?}")));
    paints::PaintTextures::load()
        .unwrap_or_else(|e| crash::fatal(&format!("her paints' textures: {e}")));
    shoal_asset::bake::load_or_bake_figures(
        &people::figure_paths(),
        &shoal_asset::bake::default_cache_dir(),
        shoal_asset::bake::BakeOptions::default(),
    )
    .unwrap_or_else(|e| crash::fatal(&format!("the people's figures: {e:?}")));
    println!(
        "asset cache {} ready in {:.2} s",
        shoal_asset::bake::default_cache_dir().display(),
        t.elapsed().as_secs_f64()
    );
}

/// The match the command line asks for (`--ship`, `--seed`, `--seats`) under the data's match
/// rules, as the menu makes one; eight seats unless told, or as many as a smaller ship takes.
/// Over the ships a flow has read where there is one, so she is not read again.
fn config_argued(args: &args::Args, flow: Option<&flow::Flow>) -> Arc<MatchConfig> {
    let ship = args.ship.as_deref().unwrap_or("titanic");
    let seed = args.seed.unwrap_or(1701);
    // With no flow (a shot), under rules read here.
    let own_rules = std::cell::OnceCell::new();
    let rules_read = || {
        let data_root = bots::data_root();
        sim::match_rules::MatchRules::load(&data_root, sim::match_rules::MatchRules::DEFAULT_PATH)
            .map(Arc::new)
            .unwrap_or_else(|why| crash::fatal(&format!("the match data in {data_root}: {why}")))
    };
    let config_of = |seats: usize| {
        let mut choices = sim::match_choices::MatchChoices::new();
        choices.ship = ship.to_string();
        choices.seed_text = seed.to_string();
        choices.seats = i32::try_from(seats).unwrap_or(i32::MAX);
        let made = match flow {
            Some(flow) => flow.config_over(&choices),
            None => flow::config_of(own_rules.get_or_init(rules_read), &choices),
        };
        made.unwrap_or_else(|why| {
            crash::fatal(&format!("no match of the ship {ship}, seed {seed}: {why}"))
        })
    };
    let seats = args
        .seats
        .unwrap_or_else(|| 8.min(config_of(0).ship.max_seats.max(1) as usize));
    config_of(seats)
}

/// The game's flow, made before the window is, and what the run starts with (`Start::first`):
/// straight into a replay or the match argued, or the menu over the ship it offers.
fn flow_begun(args: &args::Args, start: &mut play::Start) -> flow::Flow {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    let mut flow = flow::Flow::new(flow::Setup {
        data_root: bots::data_root().into(),
        settings_folder: start.settings_folder.clone(),
        credits: flow::credits_register(),
        seed,
        system_language: flow::system_language(),
    })
    .unwrap_or_else(|why| crash::fatal(&format!("the game's data: {why}")));
    if let Some(server) = &args.server {
        flow.set_server(server);
    }
    start.first = if let Some(path) = &args.replay {
        let bytes = std::fs::read(path)
            .unwrap_or_else(|why| crash::fatal(&format!("--replay {}: {why}", path.display())));
        // Standing still once made where a moment was argued (`--at`).
        flow.watch_file(&bytes, args.at.is_some())
            .unwrap_or_else(|why| crash::fatal(&format!("--replay: {why}")))
    } else if start.play_now {
        let config = config_argued(args, Some(&flow));
        flow.play_config(config)
    } else if let Some(ask) = &args.online {
        // Straight onto the server (OnlineAutoplay's role): the menu's ship behind its screens.
        let mut first = flow.menu_ship();
        let ask = shell::online_link::Ask::named(ask);
        first.extend(flow.go_online(ask, args.name.as_deref()));
        first
    } else {
        flow.menu_ship()
    };
    if let Some(players) = args.start_at {
        flow.auto_start(players);
    }
    flow
}

/// The command line read, or the run ended with what is wrong and the usage.
fn args_read() -> args::Args {
    let given: Vec<String> = std::env::args().skip(1).collect();
    log::info!("arguments: {given:?}");
    let args = args::Args::parse(&given).unwrap_or_else(|why| {
        log::error!("{why}");
        eprintln!("\n{}", args::usage());
        crash::tell(&format!("{why}\n\n{}", args::usage()), true);
        std::process::exit(2)
    });
    if args.help {
        print!("{}", args::usage());
        crash::tell(&args::usage(), false);
        std::process::exit(0)
    }
    args
}

/// The match played by a script or a bot in the seat, if the command line asks for one.
#[cfg(feature = "dev")]
fn playtest_argued(args: &args::Args) -> Option<playtest::Playtest> {
    args.playtest().then(|| {
        playtest::Playtest::new(
            args.drive.as_deref(),
            args.autopilot,
            // Online, the script runs by the wall clock from the screens, as from the menu.
            args.menu || args.online.is_some(),
            args.log.as_deref().unwrap_or("playtest-out/log.jsonl"),
            args.quit_after,
        )
        .map(|p| match args.replay {
            Some(_) => p.timed_from_match_shown(),
            None => p,
        })
        .unwrap_or_else(|why| crash::fatal(&format!("the playtest's script: {why}")))
    })
}

/// The game, as `main` runs it.
pub fn run() {
    STARTED.get_or_init(std::time::Instant::now);
    let player_folder = flow::settings_folder();
    let log_file = logs::start(&player_folder, cfg!(feature = "dev"));
    crash::install(player_folder);
    log::info!(
        "Last One Dry {} on {} {}; log {}",
        crash::build(),
        std::env::consts::OS,
        std::env::consts::ARCH,
        log_file.map_or_else(|| "on stderr only".into(), |p| p.display().to_string())
    );
    let args = args_read();
    if args.bake {
        return bake();
    }
    // A recorded run's clock is its frames' from the start: the match steps to each.
    let fixed_frame =
        (cfg!(feature = "dev") && args.record.is_some()).then(|| 1.0 / args.fps.unwrap_or(30.0));
    #[cfg(feature = "dev")]
    if fixed_frame.is_some() {
        record::virtual_clock();
    }
    #[cfg(feature = "dev")]
    gpu_lock::take();
    // The window's sun is the settings' time of day unless argued; a shot's 20° unless argued.
    let sun = args.sun.unwrap_or(20.0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    // The bots think on half the threads, at the frame's own priority (ADR 0044): on all but two,
    // a tick mid-frame held the frame's jobs back; below it, their ticks' p99 went from 13 to 32 ms.
    let bots = (threads / 2).max(1);
    let pool = Arc::new(JobPool::with_priority(bots, Priority::Normal));
    // Readied while the window and its renderer are made: half a second no match waits for.
    people::ready_figures_ahead();
    #[cfg(feature = "dev")]
    let playtest = playtest_argued(&args);
    let driven = args.playtest();
    let mut start = play::Start {
        play_now: args.play || (driven && !args.menu && args.online.is_none()),
        scripted: args.frames.is_some() || args.grab.is_some() || driven,
        settings_folder: args.settings.clone().unwrap_or_else(|| {
            if driven {
                // Fresh at each playtest, in English: scripts press the UI's English words.
                let folder = std::path::PathBuf::from("playtest-out/settings");
                let _ = std::fs::remove_dir_all(&folder);
                let mut fresh = shell::game_settings::GameSettings {
                    language: "en".into(),
                    ..Default::default()
                };
                let _ = fresh.save(&shell::game_settings::GameSettings::path_in(&folder));
                folder
            } else {
                flow::settings_folder()
            }
        }),
        first: Vec::new(),
    };
    // The flow before the window, so the first ship shown is known and prepared while the
    // window and its renderer are made (her drawing's CPU half asks for neither); a shot has
    // no flow, and dresses the ship argued itself.
    let made = std::time::Instant::now();
    let shot = cfg!(feature = "dev") && args.shot.is_some();
    let flow = (!shot).then(|| flow_begun(&args, &mut start));
    let shown = start.first.iter().find_map(flow::Effect::shown).cloned();
    let config = shown.unwrap_or_else(|| config_argued(&args, flow.as_ref()));
    log::info!("config in {:?}", made.elapsed());
    let mut her = dressing::Her::default();
    if flow.is_some() {
        her.prepare_ahead(&config, &pool, dev::renderer_config().lod_making());
    }
    let play = Play {
        camera: dressing::outside_camera(&config.ship),
        config,
        pool,
        // The day's light until a sky is put on it (`Play::light_sky`), exposed as the day's.
        light: Lighting {
            local_exposure: applied::local_exposure(Some(drawing::dusk::DAY_LOCAL_EXPOSURE)),
            ..Lighting::from_sun_elevation(sun, 200.0)
        },
        her,
        view: match_view::MatchView::new(
            args.replay.as_ref().map(|_| {
                let seconds = args.at.unwrap_or(0.0);
                let tick = (seconds * sim::ticks::Ticks::RATE as f64).round() as i32;
                let seat = i32::try_from(args.seat.unwrap_or(0)).unwrap_or(i32::MAX);
                (tick, seat, args.at.is_some())
            }),
            args.speed.unwrap_or(1.0),
        ),
        drawn: Vec::new(),
        lit_shown: false,
        mains: 1.0,
        time_argued: args.time,
        overlay: None,
        audio: None,
        ahead: None,
        sun,
        sky: applied::Sun::new(
            args.time.unwrap_or(drawing::dusk::TimeOfDay::Afternoon),
            args.sun,
        ),
        counted: play::Counted::default(),
        flow,
        start,
        eye_fill: drawing::eye_fill::EyeFill::default(),
        dev: dev::Dev {
            #[cfg(feature = "dev")]
            playtest,
            #[cfg(feature = "dev")]
            grab: args.grab.clone(),
            #[cfg(feature = "dev")]
            recorder: args.record.as_deref().map(record::Recorder::new),
            ..Default::default()
        },
        grab_asked: false,
        session: None,
        room_time: None,
        bot_profiles: std::collections::HashMap::new(),
    };
    #[cfg(feature = "dev")]
    if let Some(path) = &args.shot {
        return shot::shoot(play, &args, path);
    }
    // The window as the settings have it from the start, the wordmark on it while the renderer
    // is made (ADR 0091); a scripted run's stays a window, as `ApplySettings` leaves it.
    let (fullscreen, splash) = play.flow.as_ref().map_or((false, None), |flow| {
        let windowed = flow.settings().window == shell::game_settings::Window::Windowed;
        let fullscreen = !windowed && !play.start.scripted;
        (fullscreen, Some(splash::splash(flow.lang())))
    });
    let steps = Some(Arc::clone(&play.view.steps));
    let made_on = Arc::clone(&play.view.made_on);
    let times = shoal_app::run(
        AppConfig {
            title: "Last One Dry".into(),
            max_frames: args.frames,
            gpu: dev::gpu_options(),
            renderer: dev::renderer_config(),
            // One pool for the frame: the renderer's, her fittings', the figures' poses (ADR
            // 0044, 0063), on the threads the bots' (`play.pool`) leaves: of a thread a core
            // beside theirs, one now and then held a frame's job a time slice (ADR 0086).
            jobs: Some(Arc::new(JobPool::new((threads - bots).max(1)))),
            fullscreen,
            splash,
            fixed_frame,
            width: args.size.map_or(1600, |s| s.0),
            height: args.size.map_or(900, |s| s.1),
            ..Default::default()
        },
        play,
    )
    .unwrap_or_else(|e| crash::fatal(&e.to_string()));
    let (med, p99, max) = times.summary();
    println!("frames: median {med:.2} ms, p99 {p99:.2} ms, max {max:.2} ms");
    // The match's frames alone: from a second after it was made, its load and first frames
    // (her pieces' bodies uploaded, the shadows' first fill) left out.
    let made = made_on.load(std::sync::atomic::Ordering::Relaxed) as usize;
    if made > 0 {
        let playing = times.since(made + 60);
        let (med, p99, max) = playing.summary();
        println!(
            "frames playing: {} from frame {}, median {med:.2} ms, p99 {p99:.2} ms, max {max:.2} ms",
            playing.frames.len(),
            made + 60
        );
        if std::env::var_os("SHOAL_PROFILE")
            .is_some_and(|v| v.to_string_lossy().split(',').any(|w| w.trim() == "passes"))
        {
            // One frame in 60 is recorded a pass at a time, on one thread: more than one in a
            // hundred frames is slow by that alone (ADR 0044).
            println!(
                "  (SHOAL_PROFILE=passes records every 60th frame's passes one by one: the p99 is \
                 theirs; time the frames without it)"
            );
        }
    }
    if let Some(steps) = steps {
        let mut steps = steps.lock().unwrap().clone();
        steps.sort_by(f32::total_cmp);
        if !steps.is_empty() {
            let at = |q: f64| steps[((steps.len() - 1) as f64 * q) as usize];
            println!(
                "ticks: {} stepped, median {:.2} ms, p99 {:.2} ms, max {:.2} ms",
                steps.len(),
                at(0.5),
                at(0.99),
                at(1.0)
            );
        }
    }
    // A match left as the window closed is recorded on its own thread: waited for.
    match_loop::finish_leaving();
}
