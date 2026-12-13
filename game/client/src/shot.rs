//! `--shot PATH` (ADR 0058, dev only): a still drawn without a window, as `tools/looks.py` takes.

use crate::args::Args;
use crate::match_loop::{Between, Shown};
use crate::match_start::{Hookup, MatchStart, Order};
use crate::play::Play;
use crate::{crash, sinking, spray, view};
use glam::Vec3;
use shoal_render::{Camera, OceanSettings, Renderer};
use std::sync::Arc;

pub fn shoot(mut play: Play, args: &Args, path: &str) {
    let ctx = shoal_render::GpuContext::with_options(None, crate::dev::gpu_options())
        .unwrap_or_else(|e| crate::crash::fatal(&format!("--shot: {e}")));
    let pool = shoal_render::pool_per_core();
    let config = crate::dev::renderer_config();
    let mut r = Renderer::with_config(ctx, 1600, 900, pool, &config);
    r.ocean = Some(OceanSettings::default());
    let config = Arc::clone(&play.config);
    play.her.dress_now(&mut r, &config, &play.pool);
    play.camera = crate::dressing::outside_camera(&config.ship);
    if let Some(ticks) = args.ticks {
        step_to(&mut play, args, ticks);
    }
    // Only with `--time`: the shots without it keep their 20°, and her panes and deck lamps dark.
    play.lit_shown = play.time_argued.is_some();
    if play.lit_shown {
        play.light_sky(0.0);
        play.expose(&mut r);
    }
    play.follow(0.0);
    place_eye(&mut play, args);
    let (mut drawn, mut lit) = (Vec::new(), Vec::new());
    if let (Some(view), Some(game)) = (&mut play.her.sinking, &play.view.game) {
        // Her pieces' bodies are built beside the shot: wait for them, half a minute at most.
        let eye = sinking::eye(play.camera.position, play.camera.forward(), None);
        let waited = std::time::Instant::now();
        let mut grains = Vec::new();
        loop {
            drawn.clear();
            lit.clear();
            grains.clear();
            view.frame(
                &mut r,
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
            if !view.settling() || waited.elapsed().as_secs() > 30 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let foam: Vec<_> = view.foam().iter().map(spray::foam).collect();
        r.set_foam_patches(&foam);
        if let Some(spray) = &mut play.her.spray {
            spray.show(&mut r, &grains);
        }
        if std::env::var_os("SPRAY_DEBUG").is_some() {
            log_grains(&grains);
        }
        log::info!(
            "her sinking: {} sprites, body by pieces {}",
            grains.len(),
            view.draws_body()
        );
    }
    // A still's eye fill faded in whole.
    let (mut items, mut her) = play.scene(None, drawing::eye_fill::FADE);
    items.extend(drawn);
    let mut lights = std::mem::take(&mut her.lights);
    lights.extend(lit);
    lights.extend(her.eye_fill);
    log_counts(&play);
    r.set_lights(&lights);
    crate::her_lights::apply(&mut r, &her, &mut play.light);
    play.hold_the_sea(&mut r);
    let seconds = play
        .view
        .game
        .as_ref()
        .map_or(0.0, |g| g.now.tick as f32 / 30.0);
    play.pose_people(&mut r, seconds);
    if args.spray {
        let spray = play.her.spray.as_mut().expect("the spray");
        spray.show(&mut r, &spray::sampler(&play.camera));
        r.set_foam_patches(&[spray::foam_sampler(&play.camera)]);
    }
    let mut overlay = crate::overlay::Overlay::new();
    let shown = play.view.game.as_ref();
    let finder = play.finder_seen();
    let (w, h, px, stats) = r.capture_with(&items, &play.camera, &play.light, |target| {
        overlay.draw(target, shown, finder.as_ref());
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
    // A camera not at the seat's eyes draws the seat whole, not its arms.
    play.view.free = args.outside || args.room.is_some() || args.near.is_some();
    play.view.game = Some(Shown::of(&game));
    play.light_lamps();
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
}

fn log_counts(play: &Play) {
    if let Some(fittings) = &play.her.worn.fittings {
        let (cells, off) = fittings.counts();
        log::info!("fittings: {off} of {cells} cells of her rooms undrawn, far off");
    }
    if let Some(swinging) = &play.her.worn.swinging {
        let (hung, near) = swinging.counts();
        log::info!("swinging: {hung} things on hinges, {near} of them near enough to swing");
    }
    if let Some(lights) = &play.her.worn.lights {
        let (hung, near) = lights.swung();
        log::info!("swinging: {hung} lamps hanging, {near} of them near enough to swing");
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
