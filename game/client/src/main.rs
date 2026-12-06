//! Last One Dry: the game, drawn by Shoal. For now a viewer of the sea and a ship's block-out
//! from her data.
//!
//! `cargo run -p last_one_dry --release [-- --ship NAME] [--frames N] [--sun DEG]`
//! `[--shot PATH]` draws one frame off screen into a PNG and quits.
//! Click to look around, WASD/QE to fly (Shift faster), Esc to free the mouse, F12 to quit.

mod body;

use glam::{Mat4, Vec3};
use shoal_app::{AppConfig, Ctx, Game, KeyCode, MouseButton};
use shoal_render::{Camera, DrawItem, GpuContext, Lighting, OceanSettings, Renderer};
use sim::ship_layout::ShipLayout;

struct Viewer {
    layout: std::sync::Arc<ShipLayout>,
    camera: Camera,
    light: Lighting,
    items: Vec<DrawItem>,
    sun: f32,
    hud_timer: f64,
    frames: u32,
}

impl Game for Viewer {
    fn init(&mut self, ctx: &mut Ctx) {
        let r = &mut *ctx.renderer;
        r.ocean = Some(OceanSettings::default());
        self.items = ship_items(r, &self.layout);
    }

    fn tick(&mut self, _ctx: &mut Ctx, _dt: f64) {}

    fn frame(&mut self, ctx: &mut Ctx, dt: f64, _alpha: f64) {
        let input = ctx.input;
        if input.pressed(KeyCode::F12) {
            ctx.exit();
        }
        if input.mouse(MouseButton::Left) && !input.grabbed {
            ctx.grab_cursor(true);
        }
        if input.pressed(KeyCode::Escape) {
            ctx.grab_cursor(false);
        }
        if input.grabbed {
            let (dx, dy) = input.mouse_delta;
            self.camera.yaw -= dx as f32 * 0.0022;
            self.camera.pitch = (self.camera.pitch - dy as f32 * 0.0022).clamp(-1.5, 1.5);
        }
        let speed = if input.key(KeyCode::ShiftLeft) {
            40.0
        } else {
            8.0
        } * dt as f32;
        let f = self.camera.forward();
        let right = f.cross(Vec3::Y).normalize();
        let mut mv = Vec3::ZERO;
        if input.key(KeyCode::KeyW) {
            mv += f;
        }
        if input.key(KeyCode::KeyS) {
            mv -= f;
        }
        if input.key(KeyCode::KeyD) {
            mv += right;
        }
        if input.key(KeyCode::KeyA) {
            mv -= right;
        }
        if input.key(KeyCode::KeyE) {
            mv += Vec3::Y;
        }
        if input.key(KeyCode::KeyQ) {
            mv -= Vec3::Y;
        }
        self.camera.position += mv * speed;
        if input.key(KeyCode::BracketRight) {
            self.sun = (self.sun + 10.0 * dt as f32).min(89.0);
        }
        if input.key(KeyCode::BracketLeft) {
            self.sun = (self.sun - 10.0 * dt as f32).max(-10.0);
        }
        self.light = Lighting::from_sun_elevation(self.sun, 200.0);

        let r = &mut *ctx.renderer;
        r.time = ctx.time as f32;
        let stats = r.render(&self.items, &self.camera, &self.light);
        self.frames += 1;
        self.hud_timer += dt;
        if self.hud_timer >= 1.0 {
            ctx.window.set_title(&format!(
                "Last One Dry — {} fps — {:?}",
                self.frames,
                stats.unwrap_or_default()
            ));
            self.hud_timer = 0.0;
            self.frames = 0;
        }
    }
}

/// The data folder, beside the workspace.
fn data_root() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").to_owned()
}

/// A ship's layout from her data, her props handed the data's kinds.
fn load_ship(name: &str) -> ShipLayout {
    let root = data_root();
    let kinds = std::sync::Arc::new(
        sim::prop_kinds::PropKinds::load(&root).unwrap_or_else(|e| panic!("prop kinds: {e}")),
    );
    let relative = format!("ships/{name}.json");
    let value = sim::data::data_files::DataFiles::new(&root)
        .file(&relative)
        .unwrap_or_else(|e| panic!("{relative}: {e}"));
    let mut layout =
        sim::data::ship_loaders::ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))
            .unwrap_or_else(|e| panic!("{e}"));
    layout.resource_name = name.to_owned();
    layout
}

/// Her body's draw items, her waterline on the sea's face.
fn ship_items(r: &mut Renderer, layout: &std::sync::Arc<ShipLayout>) -> Vec<DrawItem> {
    let t = std::time::Instant::now();
    let built = body::build(layout);
    let waterline = layout
        .structure
        .as_ref()
        .map_or(layout.freeboard, |s| s.waterline_y) as f32;
    let items = body::upload(
        r,
        &built,
        Mat4::from_translation(Vec3::new(0.0, -waterline, 0.0)),
    );
    let (corners, triangles) = built.counts();
    let (inner_corners, inner_triangles) = built.indoor.as_ref().map_or((0, 0), |b| b.counts());
    println!(
        "{}: {corners} + {inner_corners} indoor corners, {triangles} + {inner_triangles} indoor triangles, {} draw items in {:?}",
        layout.resource_name,
        items.len(),
        t.elapsed()
    );
    items
}

/// Where the camera starts: off her starboard quarter, her whole length in view.
fn start_camera(layout: &ShipLayout) -> Camera {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for p in &layout.platforms {
        lo = lo.min(p.area.position.x as f32);
        hi = hi.max(p.area.end().x as f32);
    }
    let length = (hi - lo).max(10.0);
    let mid = (lo + hi) * 0.5;
    Camera::look_at(
        Vec3::new(mid - length * 0.55, length * 0.18, length * 0.75),
        Vec3::new(mid, 2.0, 0.0),
    )
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
    };
    let max_frames = arg("--frames").and_then(|n| n.parse().ok());
    let sun = arg("--sun").and_then(|n| n.parse().ok()).unwrap_or(20.0);
    let layout = std::sync::Arc::new(load_ship(arg("--ship").map_or("titanic", |s| s.as_str())));
    if let Some(path) = arg("--shot") {
        let mut r = Renderer::new(GpuContext::new(None), 1600, 900);
        r.ocean = Some(OceanSettings::default());
        let items = ship_items(&mut r, &layout);
        let light = Lighting::from_sun_elevation(sun, 200.0);
        let (w, h, px, stats) = r.capture(&items, &start_camera(&layout), &light);
        image::save_buffer(path, &px, w, h, image::ExtendedColorType::Rgba8).expect("the shot");
        println!("{path}: {stats:?}");
        return;
    }
    let viewer = Viewer {
        camera: start_camera(&layout),
        layout,
        light: Lighting::default(),
        items: Vec::new(),
        sun,
        hud_timer: 0.0,
        frames: 0,
    };
    let times = shoal_app::run(
        AppConfig {
            title: "Last One Dry".into(),
            max_frames,
            ..Default::default()
        },
        viewer,
    );
    let (med, p99, max) = times.summary();
    println!("frames: median {med:.2} ms, p99 {p99:.2} ms, max {max:.2} ms");
}
