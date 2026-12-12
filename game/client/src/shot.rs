//! A still of the game drawn without a window (`--shot PATH`, ADR 0058's dev build only): her
//! dressed at rest or her match stepped on this thread to `--ticks`, seen from outside, a room,
//! near a seat or a seat's eyes, and saved to a file. `tools/looks.py` takes its shots so.

use crate::args::Args;
use crate::match_loop::{Between, MatchLoop, Shown};
use crate::play::Play;
use crate::{crash, sinking, spray, view};
use glam::Vec3;
use shoal_render::{Camera, OceanSettings, Renderer};
use std::sync::Arc;

/// Draws the shot `args` ask for into `path`.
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
    if play.time_argued.is_some() {
        // The time of day's sky, her lit panes, her deck lights, her ports, and at night
        // her glow and the night's exposure (the shots without `--time` keep their 20°).
        play.light_sky(0.0);
        play.light_ports(&mut r);
        play.light_night(&mut r);
    }
    play.follow(0.0);
    place_eye(&mut play, args);
    let (mut drawn, mut lit) = (Vec::new(), Vec::new());
    if let (Some(view), Some(game)) = (&mut play.her.sinking, &play.view.game) {
        // Her pieces' bodies are built beside the shot: wait for them (half a minute at most).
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
    let mut items = play.scene(None);
    items.extend(drawn);
    let mut lights = play.lights();
    lights.extend(lit);
    // A still's eye fill as it stands, faded in whole.
    lights.extend(play.eye_fill(drawing::eye_fill::FADE));
    log_counts(&play);
    r.set_lights(&lights);
    play.light_rooms(&mut r);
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

/// Her match made and stepped on this thread to `ticks` (or its end), shown at its last tick.
fn step_to(play: &mut Play, args: &Args, ticks: i32) {
    let seat = i32::try_from(args.seat.unwrap_or(0)).unwrap_or(i32::MAX);
    let mut game = MatchLoop::begin(Arc::clone(&play.config), Arc::clone(&play.pool), seat)
        .wait()
        .unwrap_or_else(|why| crash::fatal(&format!("the match: {why}")));
    if let Some(sinking) = &play.her.sinking {
        game.sinking = Some(sinking.ticker());
    }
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

/// The eye `--near SEAT` or `--room NAME` asks for, over the seat's or the outside one.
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

/// Her fittings' and her swinging things' counts as the shot sees them.
fn log_counts(play: &Play) {
    if let Some(fittings) = &play.her.worn.fittings {
        let (cells, off) = fittings.counts();
        log::info!("fittings: {off} of {cells} cells of her rooms undrawn, far off");
    }
    if let Some(swinging) = &play.her.worn.swinging {
        let (hung, near) = swinging.counts();
        log::info!("swinging: {hung} things on hinges, {near} of them near enough to swing");
        let (hung, near) = swinging.lamp_counts();
        log::info!("swinging: {hung} lamps hanging, {near} of them near enough to swing");
    }
}

/// Her sinking's sprites by look (`SPRAY_DEBUG`): how many, their size and their alpha.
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
