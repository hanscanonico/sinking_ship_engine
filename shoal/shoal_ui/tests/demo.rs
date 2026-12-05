//! The demo's menu and HUD, built on the CPU: one draw each (two with the image), everything
//! on screen, and the menu answering the mouse and the keys.

#[path = "../examples/hud/layout.rs"]
mod layout;

use shoal_ui::*;

fn setup() -> (UiContext, layout::DemoFonts) {
    let mut fonts = Fonts::new();
    let f = layout::load_fonts(&mut fonts).expect("fonts");
    (UiContext::new(fonts), f)
}

fn on_screen(list: &DrawList) {
    let (w, h) = (list.size[0] as f32, list.size[1] as f32);
    for v in &list.vertices {
        assert!(
            v.pos[0] >= -2.0 && v.pos[1] >= -2.0 && v.pos[0] <= w + 2.0 && v.pos[1] <= h + 2.0,
            "{:?} off a {w}×{h} screen",
            v.pos
        );
    }
}

#[test]
fn the_hud_is_one_draw_per_image_and_on_screen() {
    let (mut ctx, f) = setup();
    for scale in [1.0, 1.5] {
        let size = [(1920.0 * scale) as u32, (1080.0 * scale) as u32];
        let mut ui = ctx.begin(size, scale, Input::default());
        layout::hud(&mut ui, &f, &layout::HudData::default(), None);
        let list = ui.finish();
        assert_eq!(list.cmds.len(), 1);
        assert!(list.quads() > 200, "{}", list.quads());
        on_screen(&list);

        let mut ui = ctx.begin(size, scale, Input::default());
        layout::hud(&mut ui, &f, &layout::HudData::default(), Some(ImageId(0)));
        let list = ui.finish();
        assert_eq!(
            list.cmds.len(),
            1,
            "the image's draw takes the shapes along"
        );
        on_screen(&list);
    }
    assert_eq!(
        ctx.atlas().size(),
        ATLAS_SIZE,
        "the HUD's glyphs fit the first page"
    );
}

#[test]
fn the_menu_answers_clicks_and_keys() {
    let (mut ctx, f) = setup();
    let mut s = layout::MenuState::default();
    let frame = |ctx: &mut UiContext, s: &mut layout::MenuState, input: Input| {
        let mut ui = ctx.begin([1920, 1080], 1.0, input);
        layout::menu(&mut ui, &f, s, Some(ImageId(0)));
        ui.finish()
    };
    let list = frame(&mut ctx, &mut s, Input::default());
    on_screen(&list);
    assert!(list.cmds.len() <= 3, "{:?}", list.cmds);

    // Click Play (the first of the main buttons, 64 + 28 px in, 940 - 23 px down).
    let play = Vec2::new(64.0 + 28.0 + 40.0, 917.0);
    let press = |down| Input {
        mouse: Some(play),
        mouse_down: down,
        nav: Nav::default(),
    };
    frame(&mut ctx, &mut s, press(true));
    frame(&mut ctx, &mut s, press(false));
    assert_eq!(s.clicked, vec!["play"]);

    // Play has focus now: down moves to Watch, Enter presses it.
    let keys = |nav| Input {
        mouse: None,
        mouse_down: false,
        nav,
    };
    frame(
        &mut ctx,
        &mut s,
        keys(Nav {
            down: true,
            ..Nav::default()
        }),
    );
    frame(
        &mut ctx,
        &mut s,
        keys(Nav {
            activate: true,
            ..Nav::default()
        }),
    );
    assert_eq!(s.clicked, vec!["play", "watch"]);

    // Up twice from Watch reaches Survival (by way of Play); Enter toggles it.
    for _ in 0..2 {
        frame(
            &mut ctx,
            &mut s,
            keys(Nav {
                up: true,
                ..Nav::default()
            }),
        );
    }
    assert_eq!(ctx.focused(), Some(Id::new("survival")));
    frame(
        &mut ctx,
        &mut s,
        keys(Nav {
            activate: true,
            ..Nav::default()
        }),
    );
    assert!(s.survival);
}
