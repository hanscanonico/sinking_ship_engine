//! The game's UI drawn on the CPU, no window and no GPU: a Titanic match (seed 1701, eight
//! bots) played to its end through the shell's models, its HUD at the countdown, mid-match
//! (through the eyes of the seat that stands longest), in the water, and once the seat
//! played is out with its out plate; the results; and the main menu, the pause, each
//! settings page and the credits. Each is drawn by the client's own `hud`, `results` and
//! `menus` with `shoal_ui`'s software rasterizer over a plain dark blue, at 1600 × 900 and
//! 1280 × 720, into `captures/ui/`.
//!
//! `cargo run --release -p last_one_dry --example hud_shots [-- out_dir [ship]]`

#[path = "../src/hud.rs"]
#[allow(dead_code)]
mod hud;
#[path = "../src/menus.rs"]
#[allow(dead_code)]
mod menus;
#[path = "../src/results.rs"]
#[allow(dead_code)]
mod results;
#[path = "../../../shoal/shoal_ui/examples/hud/soft.rs"]
mod soft;
#[path = "../src/ui_look.rs"]
#[allow(dead_code)]
mod ui_look;
#[path = "../src/veil.rs"]
#[allow(dead_code)]
mod veil;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use drawing::dusk::TimeOfDay;
use shell::game_settings::GameSettings;
use shell::knockout_feed::{FeedLine, KnockoutFeed};
use shell::main_menu::{MainMenu, MenuInput};
use shell::match_hud::{HudModel, HudView, MatchHud};
use shell::match_results::{self, OutModel, ResultsModel};
use shell::pause_menu;
use shell::session::{SessionPoints, SessionTally};
use shell::settings_menu::SettingsMenu;
use shell::{KeyWords, Language, Seats, Words};
use shoal_ui::{Color, Input, UiContext, Vec2};
use sim::match_args::RunMatch;
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::match_stats::MatchStats;
use sim::snapshot_field::field;
use ui_look::UiLook;

const BACKGROUND: Color = Color::rgb(22, 36, 56);
const SIZES: [[u32; 2]; 2] = [[1600, 900], [1280, 720]];

/// A HUD as the client keeps one: its words (whose seat is "you"), its model's memory, its
/// feed, its view.
struct Eyes<'a> {
    words: Words<'a>,
    hud: MatchHud,
    feed: KnockoutFeed,
    view: HudView,
}

/// A moment worth drawing: the model, the feed as it stood, and how good a picture it makes.
type Moment = (HudModel, Vec<FeedLine>, i32);

fn better(best: &mut Option<Moment>, model: &HudModel, feed: &KnockoutFeed, score: i32) {
    if best.as_ref().is_none_or(|(_, _, s)| score > *s) {
        *best = Some((model.clone(), feed.lines().to_vec(), score));
    }
}

/// What the match left to draw.
struct Played {
    countdown: HudModel,
    mid: Moment,
    swim: Option<Moment>,
    out: Option<Moment>,
    out_plate: Option<OutModel>,
    results: ResultsModel,
    seed: i64,
}

fn play(ship: &str, lang: &Language, keys: &KeyWords, seats: &[Seats; 2]) -> Played {
    let config = bots::config(ship, 1701, 8);
    let mut runner = RunMatch::bots_only(&config);
    let mut stats = MatchStats::new(config.seats, config.countdown_ticks);
    // A HUD for each seat played here, through its own eyes.
    let mut eyes: Vec<Eyes> = seats
        .iter()
        .map(|seats| {
            let words = Words::new(lang, keys, seats);
            let mut feed = KnockoutFeed::new();
            feed.setup(&words, config.seats);
            Eyes {
                words,
                hud: MatchHud::new(),
                feed,
                view: HudView {
                    eye_seat: seats.local,
                    viewed: seats.local,
                    ..HudView::default()
                },
            }
        })
        .collect();
    let started = Instant::now();
    let mut countdown = None;
    let mut mid = None;
    let mut swim = None;
    let mut out = None;
    let mut out_plate = None;
    let mut chips = 0;
    let max_ticks = 30 * 60 * 20;
    while !runner.is_over() && runner.tick() < max_ticks {
        let events = runner.step();
        stats.add(&events);
        let snapshot = runner.snapshot.clone();
        let tick = field(&snapshot, "tick").as_i32();
        if tick % 3000 == 0 {
            println!("tick {tick} ({:.1} s)", started.elapsed().as_secs_f32());
        }
        for (at, e) in eyes.iter_mut().enumerate() {
            e.feed.add(&e.words, Some(&runner.sim), &snapshot, &events);
            e.feed.tick(1.0 / 30.0);
            if !MatchHud::shown(&snapshot, &e.view) {
                continue;
            }
            let model = e.hud.model(&e.words, &runner.sim, &snapshot, &e.view);
            if at == 0 {
                if countdown.is_none() && tick >= config.countdown_ticks / 2 {
                    countdown = Some(model.clone());
                }
                if model.readouts.is_none() && !model.spectating.is_empty() && out.is_none() {
                    out = Some((model.clone(), e.feed.lines().to_vec(), 0));
                }
                if out_plate.is_none() && match_results::out_due(Some(&stats), 0) {
                    out_plate = Some(e.words.out_plate(&stats, false, false));
                }
                continue;
            }
            let Some(readouts) = &model.readouts else {
                continue;
            };
            chips += !model.chips.is_empty() as i32;
            if model.veil.frost_step > 0 || model.veil.breath < 1.0 {
                // The frost a third of the way in, the breath running short.
                let score =
                    30 - (model.veil.frost_step - 8).abs() + (model.veil.breath < 0.9) as i32 * 20;
                better(&mut swim, &model, &e.feed, score);
                continue;
            }
            // Mid-match: a chip lit, her heel showing, the feed busy, a bonus held.
            let score = (!model.chips.is_empty() && !model.blink) as i32 * 6
                + (model.dials.heel_deg.abs() > 2.0) as i32 * 3
                + e.feed.lines().len().min(3) as i32 * 2
                + (!readouts.badges.is_empty()) as i32 * 3
                + (!readouts.place.is_empty()) as i32;
            if tick > config.countdown_ticks + 30 * 20 {
                better(&mut mid, &model, &e.feed, score);
            }
        }
    }
    println!(
        "played {} ticks in {:.1} s; over: {}; {chips} ticks with warning chips",
        runner.tick(),
        started.elapsed().as_secs_f32(),
        stats.ended
    );
    let words = &eyes[0].words;
    let mut session = SessionTally::new(SessionPoints::load(&PathBuf::from(bots::data_root())));
    let names = match_results::session_names(stats.seats.len());
    session.begin(config.seats, false);
    session.count(&stats, &names);
    session.begin(config.seats, true);
    session.count(&stats, &names);
    let results = words.results(&runner.sim, &stats, Some(&session), false);
    Played {
        countdown: countdown.expect("a countdown"),
        mid: mid.expect("a seat stood past the countdown"),
        swim,
        out,
        out_plate,
        results,
        seed: config.match_seed,
    }
}

fn shoot(
    ctx: &mut UiContext,
    out: &Path,
    name: &str,
    input: Input,
    draw: &mut dyn FnMut(&mut shoal_ui::Ui),
) {
    for size in SIZES {
        let scale = ui_look::ui_scale(size);
        // A frame to learn the focus order, then the one drawn.
        let mut ui = ctx.begin(size, scale, Input::default());
        draw(&mut ui);
        ui.finish();
        let mut ui = ctx.begin(size, scale, input);
        let screen = ui.screen();
        ui.rect(screen, BACKGROUND, 0.0);
        draw(&mut ui);
        let list = ui.finish();
        let mut target = vec![[0.0f32, 0.0, 0.0, 1.0]; (size[0] * size[1]) as usize];
        let atlas = ctx.atlas();
        soft::render(
            &list,
            (atlas.size(), atlas.pixels()),
            &HashMap::new(),
            &mut target,
        );
        let path = out.join(format!("{name}_{}x{}.png", size[0], size[1]));
        image::save_buffer(
            &path,
            &soft::to_srgb8(&target),
            size[0],
            size[1],
            image::ExtendedColorType::Rgba8,
        )
        .expect("png");
        println!("{}", path.display());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(args.first().map_or("captures/ui", String::as_str));
    let ship = args.get(1).map_or("titanic", String::as_str);
    std::fs::create_dir_all(&out).expect("output folder");
    let (mut ctx, look) = UiLook::context().expect("assets/fonts");
    let lang = Language::english();
    let keys = KeyWords::keyboard(&lang);
    // Seat 0 played; and, for the mid-match picture, the last seat played (it stands longest).
    let seats = [
        Seats::offline(),
        Seats {
            local: 7,
            ..Seats::offline()
        },
    ];
    let words = Words::new(&lang, &keys, &seats[0]);
    let played = play(ship, &lang, &keys, &seats);
    let none = Input::default();

    shoot(&mut ctx, &out, "hud_countdown", none, &mut |ui| {
        hud::draw_hud(ui, &look, &played.countdown, None);
        hud::draw_fps(ui, &look, 60.0);
    });
    let (mid, mid_feed, _) = &played.mid;
    shoot(&mut ctx, &out, "hud_mid", none, &mut |ui| {
        hud::draw_hud(ui, &look, mid, None);
        hud::draw_feed(ui, &look, mid_feed);
        hud::draw_prompt(ui, &look, "G to grab the lifebuoy");
        // Shoves winding up beside and behind: one to starboard, one to port, one coming
        // round behind.
        let wedge = |bearing: f32, seat: i32| drawing::seat_marks::Wedge {
            bearing,
            colour: drawing::seat_marks::colour_of(seat),
        };
        hud::draw_wedges(ui, &[wedge(1.1, 2), wedge(-1.9, 5), wedge(2.8, 3)]);
        hud::draw_fps(ui, &look, 60.0);
    });
    if mid.chips.is_empty() {
        // Her sinking gave this seat no warning while it stood: the shell's own chips on the
        // mid-match HUD, to see where they stand.
        let mut chipped = mid.clone();
        chipped.chips = vec![
            shell::dial_text::lurch(&lang, 1.0, keys.word("brace")),
            lang.f("THE %s IS GOING", &[shell::Arg::from("STERN")]),
        ];
        chipped.blink = false;
        shoot(&mut ctx, &out, "hud_chips", none, &mut |ui| {
            hud::draw_hud(ui, &look, &chipped, None);
            hud::draw_feed(ui, &look, mid_feed);
        });
    }
    if let Some((model, feed, _)) = &played.swim {
        shoot(&mut ctx, &out, "hud_swim", none, &mut |ui| {
            hud::draw_hud(ui, &look, model, None);
            hud::draw_feed(ui, &look, feed);
        });
    }
    if let Some((model, feed, _)) = &played.out {
        shoot(&mut ctx, &out, "hud_out", none, &mut |ui| {
            hud::draw_hud(ui, &look, model, None);
            hud::draw_feed(ui, &look, feed);
            if let Some(plate) = &played.out_plate {
                results::draw_out_plate(ui, &look, &lang, plate, true, false);
            }
        });
    }
    let view = results::ResultsView {
        seed: results::seed_line(&lang, played.seed as u64),
        ready: true,
        baking: false,
        replay_playable: true,
    };
    shoot(&mut ctx, &out, "results", none, &mut |ui| {
        results::draw_results(ui, &look, &lang, &played.results, &view);
    });

    let pause = pause_menu::model(&words);
    shoot(&mut ctx, &out, "pause", none, &mut |ui| {
        hud::draw_hud(ui, &look, mid, None);
        menus::draw_pause(ui, &look, &lang, &pause);
    });

    let rules = Arc::new(
        MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH).expect("the match rules"),
    );
    let mut menu = MainMenu::new(
        &PathBuf::from(bots::data_root()),
        &rules,
        &MatchChoices::new(),
        TimeOfDay::Afternoon,
    );
    let menu_view = menus::MenuView {
        version: shell::menu_text::version("0.1.0"),
        typed: menus::Typed::default(),
    };
    // The pointer over Watch.
    let over_watch = Input {
        mouse: Some(Vec2::new(330.0, 920.0)),
        ..Input::default()
    };
    shoot(&mut ctx, &out, "main_menu", over_watch, &mut |ui| {
        menus::draw_main_menu(ui, &look, &lang, &menu, &menu_view);
    });
    menu.input(&rules, MenuInput::Fold);
    menu.input(&rules, MenuInput::Seed("1701".into()));
    menu.set_baking(&lang, true);
    shoot(&mut ctx, &out, "main_menu_custom", none, &mut |ui| {
        menus::draw_main_menu(ui, &look, &lang, &menu, &menu_view);
    });

    let settings = GameSettings::default();
    for (page, name) in shell::settings_menu::PAGES.iter().enumerate() {
        let screen = SettingsMenu::open(page);
        let controls = screen.controls(
            &lang,
            &settings,
            &|action| keys.word(action).to_string(),
            &|action| lang.t(menus::key_title(action)),
        );
        shoot(
            &mut ctx,
            &out,
            &format!("settings_{name}"),
            none,
            &mut |ui| {
                menus::draw_settings(ui, &look, &lang, &screen, &controls);
            },
        );
    }

    let register = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/SOURCES.md"),
    )
    .unwrap_or_default();
    let lines = shell::credits::lines(&lang, &register);
    let mut scroll = 0.0;
    shoot(&mut ctx, &out, "credits", none, &mut |ui| {
        menus::draw_credits(ui, &look, &lang, &lines, &mut scroll);
    });
}
