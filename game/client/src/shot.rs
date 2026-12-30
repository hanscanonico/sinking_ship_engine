//! Stills drawn without a window (dev only): `--shot PATH` (ADR 0058), `--shots FILE` (ADR 0365).

use crate::args::Args;
use crate::her_frame::{self, Moment};
use crate::match_order::Order;
use crate::match_start::{Hookup, MatchStart};
use crate::match_view::MatchView;
use crate::play::Play;
use crate::seen::Between;
use crate::{applied, config_argued, crash, sinking, spray, view};
use drawing::dusk::TimeOfDay;
use glam::Vec3;
use shoal_render::{Camera, OceanSettings, Renderer};
use std::sync::Arc;
use std::time::Duration;

/// Some 5 s on an idle machine, over 30 beside builds and soaks.
const SETTLED_WITHIN: Duration = Duration::from_secs(300);

/// One at least.
pub fn argued(args: &Args) -> Vec<Args> {
    let Some(file) = &args.shots else {
        return vec![args.clone()];
    };
    std::fs::read_to_string(file)
        .map_err(|why| format!("--shots {}: {why}", file.display()))
        .and_then(|listed| args.shots_of(&listed))
        .unwrap_or_else(|why| crash::fatal(&why))
}

/// `play` made for the first of `shots`.
pub fn shoot(mut play: Play, shots: &[Args]) {
    let ctx = shoal_render::GpuContext::with_options(None, crate::dev::gpu_options())
        .unwrap_or_else(|e| crate::crash::fatal(&format!("--shot: {e}")));
    let pool = shoal_render::pool_per_core();
    let config = crate::dev::renderer_config();
    let mut r = Renderer::with_config(ctx, 1600, 900, pool, &config);
    r.ocean = Some(OceanSettings::default());
    let mut last = None;
    for args in shots {
        stage(&mut play, &mut r, args, last);
        take(&mut play, &mut r, args);
        last = Some(args);
    }
}

/// Her and the match at `args`' moment, kept from the `last` shot where it is the same one.
fn stage(play: &mut Play, r: &mut Renderer, args: &Args, last: Option<&Args>) {
    let config_of = |args: &Args| (args.seed, args.seats);
    let moment_of = |args: &Args| (config_of(args), args.seat, args.ticks);
    if last.is_some_and(|last| config_of(last) != config_of(args)) {
        play.config = config_argued(args, None);
    }
    r.forget_frames();
    play.her.worn.forget();
    if let Some(people) = &mut play.her.people {
        people.forget();
    }
    let game = play.view.game.take();
    play.view = MatchView::new();
    play.opening = None;
    if last.is_some_and(|last| moment_of(last) == moment_of(args)) {
        play.view.game = game;
    } else {
        let config = Arc::clone(&play.config);
        play.her.dress_now(r, &config, &play.pool);
        if let Some(ticks) = args.ticks {
            step_to(play, args, ticks);
        }
    }
    play.light_lamps();
    // A camera not at the seat's eyes draws the seat whole, not its arms.
    let placed = args.room.is_some() || args.eye.is_some() || args.near.is_some();
    play.view.free = args.ticks.is_none() || args.outside || placed;
    play.camera = crate::dressing::outside_camera(&play.config.ship);
    play.sun = args.sun.unwrap_or(applied::PLAIN_SUN);
    play.light = applied::plain_day(play.sun);
    play.mains = 1.0;
    play.time_argued = args.time;
    play.sky = applied::Sun::new(args.time.unwrap_or(TimeOfDay::Afternoon), args.sun);
}

fn take(play: &mut Play, r: &mut Renderer, args: &Args) {
    let path = args.shot.as_deref().expect("a shot's path");
    r.debug_view = args.view.unwrap_or_default();
    // Only with `--time`: the shots without it keep their 20°, and her panes and deck lamps dark.
    play.lit_shown = play.time_argued.is_some();
    if play.lit_shown {
        play.light_sky(0.0);
    }
    play.expose(r);
    play.follow(0.0);
    let seconds = (play.view.game.as_ref()).map_or(0.0, |g| g.now.tick as f32 / 30.0);
    if let (Some(view), Some(_)) = (&mut play.her.sinking, &play.view.game) {
        view.take_plan(r);
    }
    play.make_way(r);
    play.bear(r, seconds, 0.0);
    place_eye(play, args);
    play.fit_lens(1600.0 / 900.0);
    let (mut drawn, mut lit, mut grains) = (Vec::new(), Vec::new(), Vec::new());
    let mut foam = Vec::new();
    if let (Some(view), Some(game)) = (&mut play.her.sinking, &play.view.game) {
        // Her pieces' bodies are built beside the shot, and one without them is another picture.
        let eye = sinking::eye(play.camera.position, play.camera.forward(), None);
        let waited = std::time::Instant::now();
        loop {
            drawn.clear();
            lit.clear();
            grains.clear();
            view.frame(
                r,
                Between {
                    then: &game.now,
                    now: &game.now,
                    alpha: 0.0,
                },
                eye,
                &mut drawn,
                &mut lit,
                &mut grains,
            );
            if !view.settling() {
                break;
            }
            if waited.elapsed() > SETTLED_WITHIN {
                crash::fatal(&format!(
                    "--shot {path}: her pieces not ready in {SETTLED_WITHIN:?}, no shot taken"
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let cuts = view.cuts(&game.now);
        play.her.worn.break_railings(r, Some(&game.now), cuts);
        foam.extend(view.foam().iter().map(spray::foam));
        if std::env::var_os("SPRAY_DEBUG").is_some() {
            log_grains(&grains);
        }
        log::info!(
            "her sinking: {} sprites, body by pieces {}",
            grains.len(),
            view.draws_body()
        );
    }
    let mut frame = play.her_frame(Moment::Still, None);
    play.leave_wake(&frame, &mut foam);
    r.set_foam_patches(&foam);
    frame.items.extend(drawn);
    play.fly(r, r.time, 0.0, &mut frame.items, &mut grains);
    if let Some(spray) = &mut play.her.spray {
        spray.show(r, &grains, 1.0);
    }
    play.her.worn.log_counts();
    her_frame::apply(r, &frame, &lit, &mut play.light);
    play.pose_people(r, seconds);
    if args.spray {
        let spray = play.her.spray.as_mut().expect("the spray");
        spray.show(r, &spray::sampler(&play.camera), 1.0);
        r.set_foam_patches(&[spray::foam_sampler(&play.camera)]);
    }
    let mut overlay = crate::overlay::Overlay::new();
    let shown = play.view.game.as_ref();
    let finder = play.finder_seen();
    let (w, h, px, stats) = r.capture_with(&frame.items, &play.camera, &play.light, |target| {
        overlay.draw(
            target,
            shown,
            finder.as_ref(),
            args.view.unwrap_or_default(),
        );
    });
    image::save_buffer(path, &px, w, h, image::ExtendedColorType::Rgba8)
        .unwrap_or_else(|why| crash::fatal(&format!("--shot {path}: {why}")));
    println!("{path}: {stats:?}");
}

fn step_to(play: &mut Play, args: &Args, ticks: i32) {
    let order = Order::Played {
        config: Arc::clone(&play.config),
        seat: i32::try_from(args.seat.unwrap_or(0)).unwrap_or(i32::MAX),
        session: None,
        recording: None,
    };
    let hookup = Hookup {
        sinking: play.her.sinking.as_ref().map(sinking::SinkingView::ticker),
        ..Hookup::default()
    };
    let mut game = MatchStart::begin(order, &play.pool, false)
        .wait(hookup)
        .unwrap_or_else(|why| crash::fatal(&format!("the match: {why}")))
        .game;
    while game.now.tick < ticks && !game.done() {
        game.step();
    }
    log::info!(
        "tick {}: pose origin {:?}",
        game.now.tick,
        game.now.pose.transform.origin
    );
    play.view.game = Some(game.shown());
}

fn place_eye(play: &mut Play, args: &Args) {
    if let (Some(seat), Some(game)) = (args.near, &play.view.game) {
        let shown = game
            .now
            .seats
            .get(seat)
            .unwrap_or_else(|| crash::fatal(&format!("--near: no seat {seat}")));
        let (at, turn) = view::place(&game.now, &game.now, shown.piece, 0.0);
        let feet =
            (at + turn * glam::DVec3::new(shown.feet.x, shown.feet.y, shown.feet.z)).as_vec3();
        let ahead = Vec3::new(shown.facing.cos() as f32, 0.0, shown.facing.sin() as f32);
        let eye = feet + ahead * 2.2 + Vec3::new(0.3, 1.9, 0.0);
        play.camera = Camera::look_at(eye, feet + Vec3::Y * 1.0);
        play.camera.near = 0.05;
        log::info!("near seat {seat}: {:?}, {:?}", feet, shown.body);
    }
    if let Some(named) = &args.room {
        play.camera = crate::dressing::room_camera(&play.config.ship, named, play.ship_matrix());
    }
    if let Some([x, y, z, to_x, to_y, to_z]) = args.eye {
        let (eye, to) = (Vec3::new(x, y, z), Vec3::new(to_x, to_y, to_z));
        play.camera = crate::dressing::camera_aboard(play.ship_matrix(), eye, to);
    }
}

fn log_grains(grains: &[drawing::sprites::Sprite]) {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let mut looks = std::collections::BTreeMap::new();
    for g in grains {
        lo = lo.min(g.at);
        hi = hi.max(g.at);
        let e = looks
            .entry(format!("{:?}", g.look))
            .or_insert((0, 0.0f32, 0.0f32));
        e.0 += 1;
        e.1 += g.size;
        e.2 += g.colour.w * g.fade;
    }
    log::info!("grains in {lo:?}..{hi:?}");
    for (look, (n, size, a)) in looks {
        log::info!(
            "  {look}: {n}, size {:.2}, alpha {:.3}",
            size / n as f32,
            a / n as f32
        );
    }
}
