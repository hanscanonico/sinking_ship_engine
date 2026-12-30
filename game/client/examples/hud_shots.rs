//! The game's UI drawn on the CPU (`shoal_ui`'s software rasterizer) into `captures/ui/`.
//! ```sh
//! [SHOT_LANG=fr] cargo run --profile play -p last_one_dry --example hud_shots [-- out_dir [ship [backdrop.png]]]
//! ```

use shell::keys::Action;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use drawing::dusk::TimeOfDay;
use last_one_dry::ui_art::UiArt;
use last_one_dry::ui_look::{self, UiLook};
use last_one_dry::{hud, menus, results};
use shell::game_settings::GameSettings;
use shell::knockout_feed::{FeedLine, KnockoutFeed};
use shell::main_menu::{MainMenu, MenuInput};
use shell::match_hud::{Badge, HudModel, HudView, MatchHud};
use shell::match_results::{self, OutModel, ResultsModel};
use shell::pause_menu;
use shell::session::{SessionPoints, SessionTally};
use shell::settings_menu::SettingsMenu;
use shell::{KeyWords, Language, Seats, Words};
use shoal_ui::{soft, Color, ImageId, Input, UiContext, Vec2};
use sim::bonus_kind::BonusKind;
use sim::match_args::RunMatch;
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::match_stats::MatchStats;
use sim::snapshot_field::field;
use sound::{captions, CueKind};

const BACKGROUND: Color = Color::rgb(22, 36, 56);
const SIZES: [[u32; 2]; 2] = [[1600, 900], [1280, 720]];

/// A HUD as the client keeps one.
struct Eyes<'a> {
    words: Words<'a>,
    hud: MatchHud,
    feed: KnockoutFeed,
    view: HudView,
}

/// The model, the feed as it stood, and how good a picture it makes.
type Moment = (HudModel, Vec<FeedLine>, i32);

fn better(best: &mut Option<Moment>, model: &HudModel, feed: &KnockoutFeed, score: i32) {
    if best.as_ref().is_none_or(|(_, _, s)| score > *s) {
        *best = Some((model.clone(), feed.lines().to_vec(), score));
    }
}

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
                    out_plate = Some(e.words.out_plate(&stats, false));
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

fn bonus_kinds(ship: &str) -> Vec<Arc<BonusKind>> {
    let config = bots::config(ship, 1701, 8);
    let rules = config.bonus_rules.as_ref().expect("the bonuses' rules");
    rules.kinds.clone()
}

fn shoot(
    (ctx, images): (&mut UiContext, &HashMap<ImageId, soft::SoftImage>),
    behind: Option<ImageId>,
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
        match behind {
            Some(picture) => ui.image(screen, picture, [0.0, 0.0, 1.0, 1.0], Color::WHITE),
            None => ui.rect(screen, BACKGROUND, 0.0),
        }
        draw(&mut ui);
        let list = ui.finish();
        let mut target = vec![[0.0f32, 0.0, 0.0, 1.0]; (size[0] * size[1]) as usize];
        let atlas = ctx.atlas();
        soft::render(&list, (atlas.size(), atlas.pixels()), images, &mut target);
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
    let (mut ctx, mut look) = UiLook::context().expect("assets/fonts");
    let mut images = HashMap::new();
    look.art = UiArt::load_or_none(|w, h, rgba| {
        let id = ImageId(images.len() as u32);
        images.insert(id, soft::SoftImage::mipped([w, h], rgba.to_vec()));
        id
    });
    // A frame of the game, its own HUD off, to see how the words read over it.
    let behind = args.get(2).map(|path| {
        let frame = image::open(path).expect("the backdrop").into_rgba8();
        let (w, h) = frame.dimensions();
        let id = ImageId(images.len() as u32);
        images.insert(id, soft::SoftImage::mipped([w, h], frame.into_raw()));
        id
    });
    let code = std::env::var("SHOT_LANG").unwrap_or_else(|_| "en".into());
    let lang = Language::load(&code, &PathBuf::from(bots::data_root()));
    let keys = KeyWords::keyboard(&lang);
    let buttons = KeyWords::new(true);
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

    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "hud_countdown",
        none,
        &mut |ui| {
            hud::draw_hud(ui, &look, &played.countdown, None);
            hud::draw_fps(ui, &look, 60.0);
        },
    );
    let (mid, mid_feed, _) = &played.mid;
    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "hud_mid",
        none,
        &mut |ui| {
            // Shoves winding up to starboard, to port and round behind.
            let wedge = |bearing: f32, seat: i32| drawing::seat_marks::Wedge {
                bearing,
                colour: drawing::seat_marks::colour_of(seat),
            };
            hud::draw_wedges(ui, &look, &[wedge(1.1, 2), wedge(-1.9, 5), wedge(2.8, 3)]);
            hud::draw_hud(ui, &look, mid, None);
            hud::draw_feed(ui, &look, mid_feed);
            hud::draw_prompt(ui, &look, "E to grab the lifebuoy");
            hud::draw_fps(ui, &look, 60.0);
        },
    );
    // All it may have to say at once: each kind held, every warning, a tip and a banner.
    let mut busy = mid.clone();
    busy.banner = "Flooding".to_string();
    busy.dials.steep = true;
    busy.dials.heel_deg = 31.0;
    busy.hints = words.hints();
    busy.controls = words.controls();
    if let Some(readouts) = &mut busy.readouts {
        readouts.low = true;
        readouts.stamina = 0.18;
        readouts.exhausted = true;
        readouts.warmth = 0.3;
        readouts.freezing = true;
        readouts.crosshair_lit = true;
        readouts.spares = 2;
        readouts.badges = bonus_kinds(ship)
            .into_iter()
            .enumerate()
            .map(|(k, kind)| Badge {
                kind,
                count: 1 + (k as i32) % 3 / 2,
            })
            .collect();
    }
    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "hud_busy",
        none,
        &mut |ui| {
            hud::draw_hud(ui, &look, &busy, None);
            hud::draw_feed(ui, &look, mid_feed);
            hud::draw_lesson(ui, &look, "Hold F, then let go: a harder shove", false);
        },
    );
    let up = lang.t_in("d-pad up", "pad");
    let down = lang.t_in("d-pad down", "pad");
    let by_pad = [
        &lang.t("Left stick"),
        "LT",
        "RT",
        "LB",
        &up,
        &down,
        "A",
        "B",
    ];
    let photo_lines = [
        lang.f(
            "Photo mode · %s, %s, %s fly · Shift faster · Wheel zooms · Space takes it · Esc back",
            &["W A S D", "Q", "E"].map(shell::Arg::from),
        ),
        lang.f(
            "Photo mode · %s, %s, %s fly · %s faster · %s, %s zoom · %s takes it · %s back",
            &by_pad.map(shell::Arg::from),
        ),
    ];
    let heard = [CueKind::Horn, CueKind::Burst, CueKind::Holed, CueKind::Seek];
    let told: Vec<_> = heard
        .into_iter()
        .filter_map(captions::words)
        .map(|said| (lang.t(said), captions::Side::Around(0.8), 1.0))
        .collect();
    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "photo",
        none,
        &mut |ui| {
            hud::draw_note(ui, &look, &photo_lines[0]);
            hud::draw_photo_line(ui, &look, &photo_lines[1]);
        },
    );
    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "captions",
        none,
        &mut |ui| {
            hud::draw_captions(ui, &look, &told);
        },
    );
    if mid.chips.is_empty() {
        // No warning reached this seat: the shell's own chips, to see where they stand.
        let mut chipped = mid.clone();
        chipped.chips = vec![
            shell::dial_text::lurch(&lang, 1.0, keys.word(Action::Brace)),
            lang.f("THE %s IS GOING", &[shell::Arg::from("STERN")]),
        ];
        chipped.blink = false;
        shoot(
            (&mut ctx, &images),
            behind,
            &out,
            "hud_chips",
            none,
            &mut |ui| {
                hud::draw_hud(ui, &look, &chipped, None);
                hud::draw_feed(ui, &look, mid_feed);
            },
        );
    }
    if let Some((model, feed, _)) = &played.swim {
        shoot(
            (&mut ctx, &images),
            behind,
            &out,
            "hud_swim",
            none,
            &mut |ui| {
                hud::draw_hud(ui, &look, model, None);
                hud::draw_feed(ui, &look, feed);
            },
        );
    }
    if let Some((model, feed, _)) = &played.out {
        shoot(
            (&mut ctx, &images),
            behind,
            &out,
            "hud_out",
            none,
            &mut |ui| {
                hud::draw_hud(ui, &look, model, None);
                hud::draw_feed(ui, &look, feed);
                if let Some(plate) = &played.out_plate {
                    let view = results::OutView {
                        ready: true,
                        baking: false,
                        skipped: None,
                        online: false,
                    };
                    results::draw_out_plate(ui, &look, &lang, plate, &view);
                }
            },
        );
    }
    let view = results::ResultsView {
        seed: results::seed_line(&lang, played.seed as u64),
        ready: true,
        baking: false,
        replay_playable: true,
        online: false,
    };
    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "results",
        none,
        &mut |ui| {
            results::draw_results(ui, &look, &lang, &played.results, &view);
        },
    );

    let pause = pause_menu::model(&words, false);
    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "pause",
        none,
        &mut |ui| {
            hud::draw_hud(ui, &look, mid, None);
            menus::draw_pause(ui, &look, &lang, &pause);
        },
    );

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
        daily: "Today's sinking · Steamer".to_string(),
    };
    // The pointer over Watch.
    let over_watch = Input {
        mouse: Some(Vec2::new(330.0, 920.0)),
        ..Input::default()
    };
    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "main_menu",
        over_watch,
        &mut |ui| {
            menus::draw_main_menu(ui, &look, &lang, &menu, &menu_view);
        },
    );
    let online = shell::online_menu::OnlineMenu::new("", "Ada");
    let online_view = menus::OnlineView::default();
    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "online",
        none,
        &mut |ui| {
            menus::draw_online(ui, &look, &lang, &online, &online_view);
        },
    );
    let row = |lead: &str, name: &str, tags: &[(&str, bool)]| shell::room_screen::RoomRow {
        lead: lead.to_owned(),
        name: name.to_owned(),
        you: tags.iter().any(|tag| tag.0 == "you"),
        bot: false,
        tags: tags
            .iter()
            .map(|&(tag, gold)| (tag.to_owned(), gold))
            .collect(),
    };
    let mut room = shell::room_screen::RoomModel {
        title: "Your room".to_owned(),
        code: "KDRW".to_owned(),
        code_hint: "Friends join with this code".to_owned(),
        status: "Waiting for the host to start".to_owned(),
        note: String::new(),
        aboard: "3 of 8 aboard · bots take the rest".to_owned(),
        rows: vec![
            row("1", "Ada", &[("host", true), ("you", true)]),
            row("2", "Grace", &[]),
            row("3", "Edsger", &[("gone · a bot plays", false)]),
            row("·", "Barbara", &[("watching", false)]),
        ],
        start: "Start".to_owned(),
        start_enabled: true,
        watching: false,
        watch_enabled: true,
        choices: vec![
            ("Ship".to_owned(), "Titanic".to_owned()),
            ("Seats".to_owned(), "8".to_owned()),
            ("Time".to_owned(), "Dusk".to_owned()),
        ],
        choosing: true,
    };
    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "room_host",
        none,
        &mut |ui| {
            menus::draw_room(ui, &look, &lang, &room, Some(&menu));
        },
    );
    room.choosing = false;
    room.start_enabled = false;
    room.note = "The room is full".to_owned();
    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "room_guest",
        none,
        &mut |ui| {
            menus::draw_room(ui, &look, &lang, &room, None);
        },
    );
    menu.input(&rules, MenuInput::Fold);
    menu.input(&rules, MenuInput::Seed("1701".into()));
    menu.set_baking(&lang, true);
    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "main_menu_custom",
        none,
        &mut |ui| {
            menus::draw_main_menu(ui, &look, &lang, &menu, &menu_view);
        },
    );

    let settings = GameSettings::default();
    for (page, name) in shell::settings_menu::PAGES.iter().enumerate() {
        let screen = SettingsMenu::open(page);
        let controls = screen.controls(
            &lang,
            &settings,
            &|action| keys.both(action).to_string(),
            &|action| lang.t(menus::key_title(action)),
            &|action| buttons.both(action).to_string(),
        );
        shoot(
            (&mut ctx, &images),
            behind,
            &out,
            &format!("settings_{name}"),
            none,
            &mut |ui| {
                let scroll = (&mut menus::PageScroll::default(), 0.0);
                menus::draw_settings(ui, &look, &lang, &screen, &controls, scroll);
            },
        );
    }

    let register = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/CREDITS.md"),
    )
    .unwrap_or_default();
    let lines = shell::credits::lines(&lang, &register);
    let mut scroll = 0.0;
    shoot(
        (&mut ctx, &images),
        behind,
        &out,
        "credits",
        none,
        &mut |ui| {
            menus::draw_credits(ui, &look, &lang, ("Credits", &lines), &mut scroll);
        },
    );
}
