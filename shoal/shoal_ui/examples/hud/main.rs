//! Headless capture of the UI demo: the main menu and a mid-match HUD, drawn with
//! `Renderer::capture_with` over the tonemapped frame.
//!
//! `cargo run -p shoal_ui --example hud -- [out_dir] [scale] [--sky] [--cpu]`
//!
//! Writes `out_dir/ui_menu.png` and `out_dir/ui_hud.png` (default `captures/`). `scale` is
//! the DPI scale (1 gives 1920 × 1080; 1.5 gives 2880 × 1620). `--sky` leaves the HUD over
//! the renderer's sky and sea instead of a solid colour. `--cpu` opens no GPU: it draws the
//! same draw lists with a software copy of the shader into `ui_menu_cpu.png` and
//! `ui_hud_cpu.png`, for comparing.

mod layout;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use glam::Vec3;
use shoal_render::{Camera, GpuContext, Lighting, OceanSettings, Renderer};
use shoal_ui::soft;
use shoal_ui::*;

/// The demo image's id: the first (and only) image the UI renderer is given.
const BADGE: ImageId = ImageId(0);
const HUD_BACKGROUND: Color = Color::rgb(58, 74, 88);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let sky = args.iter().any(|a| a == "--sky");
    let cpu = args.iter().any(|a| a == "--cpu");
    let rest: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let out = PathBuf::from(rest.first().map(|s| s.as_str()).unwrap_or("captures"));
    let scale: f32 = rest.get(1).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    std::fs::create_dir_all(&out).expect("output folder");
    let size = [(1920.0 * scale) as u32, (1080.0 * scale) as u32];

    let mut fonts = Fonts::new();
    let f = layout::load_fonts(&mut fonts).expect("fonts (assets/fonts; `git lfs pull`?)");
    let mut ctx = UiContext::new(fonts);

    // The menu: a frame to learn the focus order, then one with the focus moved to Play by
    // a key and the pointer over Watch.
    let mut state = layout::MenuState::default();
    let mut ui = ctx.begin(size, scale, Input::default());
    layout::menu(&mut ui, &f, &mut state, Some(BADGE));
    ui.finish();
    ctx.set_focus(Some(Id::new("survival")));
    let input = Input {
        mouse: Some(Vec2::new(292.0, 917.0)),
        mouse_down: false,
        nav: Nav {
            down: true,
            ..Nav::default()
        },
    };
    let mut ui = ctx.begin(size, scale, input);
    layout::menu(&mut ui, &f, &mut state, Some(BADGE));
    let menu = ui.finish();

    // The HUD, mid-match.
    let mut ui = ctx.begin(size, scale, Input::default());
    if !sky {
        let s = ui.screen();
        ui.rect(s, HUD_BACKGROUND, 0.0);
    }
    layout::hud(&mut ui, &f, &layout::HudData::default(), Some(BADGE));
    let hud = ui.finish();

    if cpu {
        let images = HashMap::from([(
            BADGE,
            soft::SoftImage {
                size: [64, 64],
                rgba: layout::badge_rgba(),
            },
        )]);
        for (list, name) in [(&menu, "ui_menu_cpu.png"), (&hud, "ui_hud_cpu.png")] {
            let mut target = vec![[0.0f32, 0.0, 0.0, 1.0]; (size[0] * size[1]) as usize];
            let atlas = ctx.atlas();
            soft::render(list, (atlas.size(), atlas.pixels()), &images, &mut target);
            save(
                &out.join(name),
                size[0],
                size[1],
                &soft::to_srgb8(&target),
                list,
                &ctx,
            );
        }
        return;
    }

    let mut r = Renderer::new(GpuContext::new(None).expect("a GPU"), size[0], size[1]);
    let mut gpu = UiRenderer::new(&r.ctx.device, r.output_format());
    let badge = gpu.add_image_rgba8(
        &r.ctx.device,
        &r.ctx.queue,
        64,
        64,
        &layout::badge_rgba(),
        true,
    );
    assert_eq!(badge, BADGE);
    let cam = Camera {
        position: Vec3::new(0.0, 6.0, 30.0),
        ..Default::default()
    };
    let light = Lighting::default();
    if sky {
        r.ocean = Some(OceanSettings::default());
    }
    for (list, name) in [(&menu, "ui_menu.png"), (&hud, "ui_hud.png")] {
        let (w, h, rgba, _) = r.capture_with(&[], &cam, &light, |o| {
            gpu.render(o.device, o.queue, o.encoder, o.view, &mut ctx, list);
        });
        save(&out.join(name), w, h, &rgba, list, &ctx);
    }
}

fn save(path: &Path, w: u32, h: u32, rgba: &[u8], list: &DrawList, ctx: &UiContext) {
    image::save_buffer(path, rgba, w, h, image::ExtendedColorType::Rgba8).expect("png");
    println!(
        "{}: {} quads in {} draw(s), glyph atlas {}²",
        path.display(),
        list.quads(),
        list.cmds.len(),
        ctx.atlas().size()
    );
}
