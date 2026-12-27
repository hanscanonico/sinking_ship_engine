//! Last One Dry, drawn by Shoal; the shipped build has no `dev` (ADR 0058).

mod afloat;
mod aloft;
mod applied;
mod args;
mod arms;
mod audio;
mod bindings;
mod body;
mod bug_report;
mod bursting;
mod clock;
mod crash;
mod dev;
mod dressing;
mod dry;
mod extras;
mod far;
mod farther;
mod figure_bind;
mod figure_shading;
mod finder;
mod fitted;
mod flow;
#[cfg(feature = "dev")]
mod gpu_lock;
mod grasp;
mod her_frame;
mod her_lights;
pub mod hud;
mod intro;
mod kit;
mod livery;
#[cfg(test)]
mod lod_counts;
mod logs;
mod loose_furniture;
pub mod match_loop;
mod match_start;
mod match_view;
mod menu_view;
pub mod menus;
mod mirrors;
pub mod online;
mod opening;
mod overlay;
mod pad;
mod paints;
mod people;
mod photo;
mod play;
#[cfg(feature = "dev")]
mod playtest;
#[cfg(feature = "dev")]
pub mod portraits;
mod railings;
#[cfg(feature = "dev")]
mod record;
mod replay_memory;
pub mod results;
mod rigging;
mod sashes;
#[cfg(feature = "dev")]
mod shot;
pub mod sinking;
mod skirt_cloth;
mod splash;
pub mod spray;
mod straps;
mod swinging;
mod trimmings;
pub mod ui_art;
pub mod ui_look;
pub mod veil;
mod view;
mod waistcoat;
mod wet_eye;
mod worn_over;
#[cfg(any(test, feature = "dev"))]
mod worst_poses;

pub use audio::Recorded;
pub use intro::heard::film_heard;

use play::Play;
use shoal_app::AppConfig;
use shoal_jobs::{JobPool, Priority};
use sim::match_config::MatchConfig;
use std::sync::Arc;

/// The cold load is timed from it.
static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Beside a shipped game's executable, else this checkout's.
pub fn asset_path(rel: &str) -> std::path::PathBuf {
    shoal_paths::find(
        std::path::Path::new("assets").join(rel),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets")
            .join(rel),
    )
}

/// `--bake`, no window: a release is packed with its cache made this way.
fn bake() {
    let t = std::time::Instant::now();
    kit::ModelKit::load(&kit::models_dir())
        .unwrap_or_else(|e| crash::fatal(&format!("her fittings' models: {e:?}")));
    paints::PaintTextures::load()
        .unwrap_or_else(|e| crash::fatal(&format!("her paints' textures: {e}")));
    sinking::broken_ice::pictures()
        .unwrap_or_else(|e| crash::fatal(&format!("the ice's pictures: {e}")));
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

/// Over the flow's ships where there is one, so she is not read again.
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

fn opens_on_the_film(args: &args::Args, start: &play::Start) -> bool {
    let elsewhere = args.replay.is_some() || start.play_now || args.online.is_some();
    !elsewhere && (args.intro || !start.scripted)
}

/// Made before the window is.
fn flow_begun(args: &args::Args, start: &mut play::Start) -> flow::Flow {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    let mut flow = flow::Flow::new(flow::Setup {
        data_root: bots::data_root().into(),
        settings_folder: start.settings_folder.clone(),
        photos: flow::photos_folder(&start.settings_folder),
        credits: flow::credits_register(),
        seed,
        system_language: flow::system_language(),
    })
    .unwrap_or_else(|why| crash::fatal(&format!("the game's data: {why}")));
    if let Some(server) = &args.server {
        flow.set_server(server);
    }
    if let Some(name) = &args.name {
        flow.set_name(name);
    }
    start.first = if let Some(path) = &args.replay {
        let bytes = std::fs::read(path)
            .unwrap_or_else(|why| crash::fatal(&format!("--replay {}: {why}", path.display())));
        let at = match_start::At::argued(args.at, args.seat);
        flow.watch_file(&bytes, at)
            .unwrap_or_else(|why| crash::fatal(&format!("--replay: {why}")))
    } else if start.play_now {
        let config = config_argued(args, Some(&flow));
        flow.play_config(config)
    } else if let Some(ask) = &args.online {
        // Straight onto the server (OnlineAutoplay's role): the menu's ship behind its screens.
        let mut first = flow.menu_ship();
        let ask = shell::online_link::Ask::named(ask);
        first.extend(flow.go_online(ask));
        first
    } else if opens_on_the_film(args, start) {
        match intro::Film::load(&flow) {
            Ok(film) => flow.play_intro(film),
            Err(why) => {
                log::warn!("no intro: {why}");
                flow.menu_ship()
            }
        }
    } else {
        flow.menu_ship()
    };
    if let Some(players) = args.start_at {
        flow.auto_start(players);
    }
    flow
}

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

#[cfg(feature = "dev")]
fn playtest_argued(args: &args::Args, clock: &Arc<dyn clock::Clock>) -> Option<playtest::Playtest> {
    args.playtest().then(|| {
        playtest::Playtest::new(
            args.drive.as_deref(),
            args.autopilot,
            // Online, the script runs by the wall clock from the screens, as from the menu.
            args.menu || args.intro || args.online.is_some(),
            args.log.as_deref().unwrap_or("playtest-out/log.jsonl"),
            args.quit_after,
            Arc::clone(clock),
        )
        .map(|p| match args.replay {
            Some(_) => p.timed_from_match_shown(),
            None => p,
        })
        .unwrap_or_else(|why| crash::fatal(&format!("the playtest's script: {why}")))
    })
}

/// Who a scripted run goes beside, unseen and unheard: a game played by hand, an earlier run.
#[cfg(feature = "dev")]
fn beside_argued(args: &args::Args) -> Option<String> {
    let scripted = args.playtest()
        || args.frames.is_some()
        || args.grab.is_some()
        || args.stills()
        || args.record.is_some();
    // Before any wait for a place: the renderer finds it minutes later, and names no line (ADR 0444).
    if let Some(wrong) = scripted.then(shoal_render::broken_shaders).flatten() {
        crash::fatal(&format!("a shader is broken:\n{wrong}"));
    }
    let wait = args.wait.unwrap_or_default();
    let needs = gpu_lock::needs(args.ship.as_deref());
    let beside = gpu_lock::take(scripted, args.alone, args.replay.is_some(), needs, wait)
        .or_else(|| args.unseen.then(|| "--unseen".to_string()))?;
    gpu_lock::give_way_to_the_seat();
    let text = format!(
        "beside {beside}: unseen, silent, giving way to any game played by hand; its frame times are not its own"
    );
    log::info!("{text}");
    println!("{text}");
    Some(beside)
}

/// Beside the settings, so that every checkout's runs share them.
pub fn keep_shaders() {
    shoal_render::keep_shaders(flow::settings_folder().join("shaders"));
}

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
    keep_shaders();
    // A recorded run's clock is its frames' from the start: the match steps to each.
    let fixed_frame =
        (cfg!(feature = "dev") && args.record.is_some()).then(|| 1.0 / args.fps.unwrap_or(30.0));
    #[cfg(feature = "dev")]
    let frames = fixed_frame.map(|_| clock::Frames::new());
    let run_clock: Arc<dyn clock::Clock> = Arc::new(clock::Wall);
    #[cfg(feature = "dev")]
    let run_clock = frames
        .clone()
        .map_or(run_clock, |f| f as Arc<dyn clock::Clock>);
    #[cfg(feature = "dev")]
    let beside = beside_argued(&args);
    #[cfg(not(feature = "dev"))]
    let beside: Option<String> = None;
    let sun = args.sun.unwrap_or(applied::PLAIN_SUN);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    // Half the threads at the frame's priority: more held frames back, lower slowed ticks (ADR 0044).
    let bots = (threads / 2).max(1);
    let pool = Arc::new(JobPool::with_priority(bots, Priority::Normal));
    #[cfg(feature = "dev")]
    let playtest = playtest_argued(&args, &run_clock).map(|p| match &beside {
        Some(who) => p.beside(who),
        None => p,
    });
    let driven = args.playtest();
    let mut start = play::Start {
        play_now: args.play || (driven && !args.menu && !args.intro && args.online.is_none()),
        scripted: args.frames.is_some() || args.grab.is_some() || driven,
        silent: beside.is_some(),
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
        studio: args.studio.clone(),
        speed: args.speed.unwrap_or(1.0),
        clock: run_clock,
    };
    // The flow first, so the first ship is prepared while the window is made; a shot has none.
    let made = std::time::Instant::now();
    let shot = cfg!(feature = "dev") && args.stills();
    // Readied while the window and its renderer are made: half a second no match waits for.
    people::ready_figures_ahead(!shot && opens_on_the_film(&args, &start));
    #[cfg(feature = "dev")]
    let shots = shot.then(|| shot::argued(&args));
    let flow = (!shot).then(|| flow_begun(&args, &mut start));
    let shown = start.first.iter().find_map(flow::Effect::shown).cloned();
    #[cfg(feature = "dev")]
    let first = shots.as_ref().map_or(&args, |shots| &shots[0]);
    #[cfg(not(feature = "dev"))]
    let first = &args;
    let config = shown.unwrap_or_else(|| config_argued(first, flow.as_ref()));
    log::info!("config in {:?}", made.elapsed());
    let mut her = dressing::Her::default();
    if flow.is_some() {
        her.prepare_ahead(&config, &pool, dev::renderer_config().lod_making());
    }
    let play = Play {
        camera: dressing::outside_camera(&config.ship),
        config,
        pool,
        light: applied::plain_day(sun),
        her,
        view: match_view::MatchView::new(),
        drawn: Vec::new(),
        grains: Vec::new(),
        lit_shown: true,
        mains: 1.0,
        failing: Vec::new(),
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
        dev: dev::Dev {
            #[cfg(feature = "dev")]
            playtest,
            #[cfg(feature = "dev")]
            grab: args.grab.clone(),
            #[cfg(feature = "dev")]
            recorder: args.record.as_deref().map(record::Recorder::new),
            draft: args.draft,
            #[cfg(feature = "dev")]
            frames,
            #[cfg(feature = "dev")]
            view: args.view.unwrap_or_default(),
            ..Default::default()
        },
        grab_asked: false,
        photo: photo::Photo::default(),
        report: bug_report::BugReport::default(),
        session: None,
        room_time: None,
        bot_profiles: std::collections::HashMap::new(),
        wet_eye: Default::default(),
        feeling: Default::default(),
        opening: None,
        intro: None,
    };
    #[cfg(feature = "dev")]
    if let Some(shots) = &shots {
        return shot::shoot(play, shots);
    }
    // As the settings have it from the start, the wordmark on it meanwhile (ADR 0091).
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
            // On the threads the bots leave: sharing a core held frame jobs back (ADR 0044, 0086).
            jobs: Some(Arc::new(JobPool::new((threads - bots).max(1)))),
            fullscreen,
            splash,
            fixed_frame,
            unseen: beside.is_some(),
            width: args.size.map_or(1600, |s| s.0),
            height: args.size.map_or(900, |s| s.1),
            ..Default::default()
        },
        play,
    )
    .unwrap_or_else(|e| crash::fatal(&e.to_string()));
    let (med, p99, max) = times.summary();
    println!("frames: median {med:.2} ms, p99 {p99:.2} ms, max {max:.2} ms");
    // From a second after the match was made: its load and first frames left out.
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
