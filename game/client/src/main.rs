//! Last One Dry: the game, drawn by Shoal. For now a viewer of the sea and a block-out ship.
//!
//! `cargo run -p last_one_dry --release [-- --frames N] [--sun DEG]`
//! Click to look around, WASD/QE to fly (Shift faster), Esc to free the mouse, F12 to quit.

use glam::{Mat4, Vec3, Vec4};
use shoal_app::{AppConfig, Ctx, Game, KeyCode, MouseButton};
use shoal_render::{Camera, DrawItem, Lighting, MaterialDesc, MeshData, OceanSettings};

struct Viewer {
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
        let mat = |r: &mut shoal_render::Renderer, c: [f32; 3], rough: f32| {
            r.add_material(&MaterialDesc {
                base_color: Vec4::new(c[0], c[1], c[2], 1.0),
                roughness: rough,
                ..Default::default()
            })
        };
        let hull_mat = mat(r, [0.04, 0.04, 0.045], 0.5);
        let red = mat(r, [0.45, 0.06, 0.04], 0.55);
        let white = mat(r, [0.82, 0.8, 0.75], 0.6);
        let deck = mat(r, [0.45, 0.33, 0.22], 0.8);
        let funnel = mat(r, [0.75, 0.45, 0.12], 0.5);
        let hull = r.add_mesh(&MeshData::cuboid(Vec3::new(120.0, 9.0, 18.0)));
        let boot = r.add_mesh(&MeshData::cuboid(Vec3::new(120.2, 3.0, 18.2)));
        let deckm = r.add_mesh(&MeshData::cuboid(Vec3::new(119.0, 0.3, 17.0)));
        let house = r.add_mesh(&MeshData::cuboid(Vec3::new(60.0, 6.0, 14.0)));
        let fun = r.add_mesh(&MeshData::cuboid(Vec3::new(5.0, 12.0, 5.0)));
        let pose = Mat4::from_translation(Vec3::new(0.0, 0.0, -60.0))
            * Mat4::from_rotation_z(0.04)
            * Mat4::from_rotation_x(0.03);
        let at = |y: f32, x: f32| pose * Mat4::from_translation(Vec3::new(x, y, 0.0));
        self.items = vec![
            DrawItem {
                mesh: hull,
                material: hull_mat,
                transform: at(2.5, 0.0),
            },
            DrawItem {
                mesh: boot,
                material: red,
                transform: at(-0.5, 0.0),
            },
            DrawItem {
                mesh: deckm,
                material: deck,
                transform: at(7.1, 0.0),
            },
            DrawItem {
                mesh: house,
                material: white,
                transform: at(10.2, 5.0),
            },
        ];
        for k in 0..3 {
            self.items.push(DrawItem {
                mesh: fun,
                material: funnel,
                transform: at(19.0, -10.0 + k as f32 * 15.0),
            });
        }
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
    };
    let max_frames = arg("--frames").and_then(|n| n.parse().ok());
    let sun = arg("--sun").and_then(|n| n.parse().ok()).unwrap_or(20.0);
    let viewer = Viewer {
        camera: Camera::look_at(Vec3::new(-70.0, 6.0, 40.0), Vec3::new(10.0, 4.0, -60.0)),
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
