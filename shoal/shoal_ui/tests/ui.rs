//! Frames built on the CPU: the vertices and draws they make, and the widgets' state machines.

use shoal_ui::draw::{MODE_GLYPH, MODE_IMAGE, MODE_SHAPE};
use shoal_ui::*;

fn context() -> (UiContext, FontId) {
    let mut f = Fonts::new();
    let inter = f
        .load(fonts_dir().join("inter.ttf"), Some(400.0))
        .expect("inter");
    (UiContext::new(f), inter)
}

fn at(x: f32, y: f32, down: bool) -> Input {
    Input {
        mouse: Some(Vec2::new(x, y)),
        mouse_down: down,
        nav: Nav::default(),
    }
}

fn nav(n: Nav) -> Input {
    Input {
        mouse: None,
        mouse_down: false,
        nav: n,
    }
}

const DOWN: Nav = Nav {
    up: false,
    down: true,
    left: false,
    right: false,
    activate: false,
    back: false,
};
const UP: Nav = Nav {
    up: true,
    down: false,
    ..DOWN
};
const ENTER: Nav = Nav {
    activate: true,
    down: false,
    ..DOWN
};
const RIGHT: Nav = Nav {
    right: true,
    down: false,
    ..DOWN
};

#[test]
fn a_known_ui_makes_known_vertices() {
    let (mut ctx, _) = context();
    let mut ui = ctx.begin([200, 100], 2.0, Input::default());
    ui.rect(
        Rect::new(10.0, 10.0, 20.0, 10.0),
        Color::rgba(255, 0, 0, 255),
        3.0,
    );
    let list = ui.finish();
    assert_eq!(list.size, [200, 100]);
    assert_eq!(list.vertices.len(), 4);
    assert_eq!(list.indices, vec![0, 1, 2, 0, 2, 3]);
    assert_eq!(list.cmds.len(), 1);
    let v = &list.vertices;
    // Logical (10,10)-(30,20) at scale 2 is physical (20,20)-(60,40), grown by 1 px for AA.
    assert_eq!(v[0].pos, [19.0, 19.0]);
    assert_eq!(v[2].pos, [61.0, 41.0]);
    assert_eq!(v[0].local, [-21.0, -11.0]);
    assert_eq!(v[0].shape, [20.0, 10.0, 6.0, 0.0]);
    assert_eq!(v[0].clip, [0.0, 0.0, 200.0, 100.0]);
    assert_eq!(v[0].color, [255, 0, 0, 255]);
    assert!(v.iter().all(|v| v.mode == MODE_SHAPE));
}

#[test]
fn a_menu_frame_is_one_draw_and_images_add_one_each() {
    let (mut ctx, inter) = context();
    let style = ButtonStyle::new(TextStyle::new(inter, 21.0, Color::WHITE));
    let mut ui = ctx.begin([1920, 1080], 1.0, Input::default());
    ui.panel(
        Rect::new(64.0, 500.0, 460.0, 400.0),
        Color::rgb(34, 37, 43),
        Color::rgb(184, 145, 58),
        2.0,
        4.0,
    );
    ui.text(
        Vec2::new(90.0, 520.0),
        "Play vs bots",
        &TextStyle::new(inter, 30.0, Color::WHITE),
    );
    for (i, name) in ["Play", "Watch", "Online"].iter().enumerate() {
        ui.button(
            *name,
            Rect::new(90.0 + i as f32 * 140.0, 800.0, 130.0, 44.0),
            name,
            &style,
        );
    }
    let list = ui.finish();
    assert_eq!(list.cmds.len(), 1, "{:?}", list.cmds);
    let glyphs = list
        .vertices
        .iter()
        .filter(|v| v.mode == MODE_GLYPH)
        .count()
        / 4;
    // "Play vs bots" has 10 inked glyphs, the labels 4 + 5 + 6.
    assert_eq!(glyphs, 10 + 15);
    assert_eq!(list.quads(), 2 + 10 + 3 * 2 + 15);

    let mut ui = ctx.begin([1920, 1080], 1.0, Input::default());
    ui.rect(Rect::new(0.0, 0.0, 10.0, 10.0), Color::WHITE, 0.0);
    ui.image(
        Rect::new(0.0, 0.0, 10.0, 10.0),
        ImageId(0),
        [0.0, 0.0, 1.0, 1.0],
        Color::WHITE,
    );
    ui.text(Vec2::ZERO, "x", &TextStyle::new(inter, 12.0, Color::WHITE));
    ui.image(
        Rect::new(0.0, 0.0, 10.0, 10.0),
        ImageId(1),
        [0.0, 0.0, 1.0, 1.0],
        Color::WHITE,
    );
    let list = ui.finish();
    assert_eq!(list.cmds.len(), 2);
    assert_eq!(list.cmds[0].image, Some(ImageId(0)));
    assert_eq!(list.cmds[1].image, Some(ImageId(1)));
    assert_eq!(
        list.vertices
            .iter()
            .filter(|v| v.mode == MODE_IMAGE)
            .count(),
        8
    );
}

#[test]
fn text_lands_on_whole_pixels_and_reuses_the_atlas() {
    let (mut ctx, inter) = context();
    let s = TextStyle::new(inter, 20.0, Color::WHITE);
    let mut ui = ctx.begin([400, 100], 1.5, Input::default());
    ui.text(Vec2::new(10.3, 20.7), "Heel", &s);
    let a = ui.finish();
    let cached = ctx.cached_glyphs();
    assert!((3..=4).contains(&cached), "{cached}");
    let mut ui = ctx.begin([400, 100], 1.5, Input::default());
    ui.text(Vec2::new(10.3, 20.7), "Heel", &s);
    let b = ui.finish();
    assert_eq!(a, b, "the same text draws the same quads");
    assert_eq!(ctx.cached_glyphs(), cached);
    for v in &a.vertices {
        assert_eq!(v.pos[0].fract(), 0.0);
        assert_eq!(v.pos[1].fract(), 0.0);
    }
    // Two e's at the same sub-pixel offset share one atlas entry.
    let mut ui = ctx.begin([400, 100], 1.0, Input::default());
    ui.text(Vec2::ZERO, "e", &s);
    ui.text(Vec2::new(40.0, 0.0), "e", &s);
    let c = ui.finish();
    assert_eq!(c.vertices[0].uv, c.vertices[4].uv);
    assert_eq!(c.vertices[4].pos[0] - c.vertices[0].pos[0], 40.0);
}

#[test]
fn shadows_and_outlines_draw_under_the_fill() {
    let (mut ctx, inter) = context();
    let s = TextStyle::new(inter, 20.0, Color::WHITE)
        .shadow(0.0, 1.0, 3.0, Color::rgba_f(0, 0, 0, 0.85))
        .outline(1.0, Color::rgb(15, 23, 33));
    let mut ui = ctx.begin([400, 100], 1.0, Input::default());
    ui.text(Vec2::new(10.0, 10.0), "Hi", &s);
    let list = ui.finish();
    let colors: Vec<[u8; 4]> = list.vertices.iter().step_by(4).map(|v| v.color).collect();
    assert_eq!(colors.len(), 6);
    assert_eq!(colors[0], Color::rgba_f(0, 0, 0, 0.85).to_array());
    assert_eq!(colors[2], [15, 23, 33, 255]);
    assert_eq!(colors[5], [255, 255, 255, 255]);
    // The shadow's quad is bigger (blurred) and lower than the fill's.
    let quad = |i: usize| (list.vertices[i * 4].pos, list.vertices[i * 4 + 2].pos);
    let (sh, fill) = (quad(0), quad(4));
    assert!(sh.1[1] - sh.0[1] > fill.1[1] - fill.0[1]);
}

#[test]
fn clips_nest_and_cull() {
    let (mut ctx, _) = context();
    let mut ui = ctx.begin([100, 100], 1.0, Input::default());
    ui.clip(Rect::new(10.0, 10.0, 50.0, 50.0), |ui| {
        ui.clip(Rect::new(40.0, 0.0, 100.0, 100.0), |ui| {
            assert_eq!(ui.clip_rect(), Rect::new(40.0, 10.0, 20.0, 50.0));
            ui.rect(Rect::new(45.0, 20.0, 5.0, 5.0), Color::WHITE, 0.0);
            ui.rect(Rect::new(0.0, 0.0, 5.0, 5.0), Color::WHITE, 0.0);
        });
    });
    assert_eq!(ui.clip_rect(), Rect::new(0.0, 0.0, 100.0, 100.0));
    let list = ui.finish();
    assert_eq!(list.quads(), 1);
    assert_eq!(list.vertices[0].clip, [40.0, 10.0, 60.0, 60.0]);
}

#[test]
fn layers_draw_over_earlier_calls() {
    let (mut ctx, _) = context();
    let mut ui = ctx.begin([100, 100], 1.0, Input::default());
    ui.layer(10, |ui| {
        ui.rect(Rect::new(0.0, 0.0, 5.0, 5.0), Color::rgb(2, 0, 0), 0.0);
    });
    ui.rect(Rect::new(0.0, 0.0, 5.0, 5.0), Color::rgb(1, 0, 0), 0.0);
    let list = ui.finish();
    let reds: Vec<u8> = list
        .vertices
        .iter()
        .step_by(4)
        .map(|v| v.color[0])
        .collect();
    assert_eq!(reds, vec![1, 2]);
}

#[test]
fn nine_slice_keeps_corners() {
    let (mut ctx, _) = context();
    let mut ui = ctx.begin([400, 400], 1.0, Input::default());
    ui.nine_slice(
        Rect::new(0.0, 0.0, 200.0, 100.0),
        ImageId(3),
        [32, 32],
        [8.0; 4],
        1.0,
        Color::WHITE,
    );
    let list = ui.finish();
    assert_eq!(list.quads(), 9);
    assert_eq!(list.cmds.len(), 1);
    // The top-left cell is 8×8 and samples the image's first quarter.
    let v = &list.vertices[0..4];
    assert_eq!(v[0].shape[0..2], [4.0, 4.0]);
    assert!((v[2].uv[0] - v[0].uv[0] - 0.25 * 10.0 / 8.0).abs() < 1e-5);
}

fn button_frame(ctx: &mut UiContext, style: &ButtonStyle, input: Input) -> Response {
    let mut ui = ctx.begin([400, 300], 1.0, input);
    let r = ui.button("ok", Rect::new(10.0, 10.0, 100.0, 40.0), "OK", style);
    ui.finish();
    r
}

#[test]
fn a_button_clicks_on_release_over_it() {
    let (mut ctx, inter) = context();
    let style = ButtonStyle::new(TextStyle::new(inter, 16.0, Color::WHITE));
    let r = button_frame(&mut ctx, &style, at(50.0, 30.0, false));
    assert!(r.hovered && !r.held && !r.clicked);
    let r = button_frame(&mut ctx, &style, at(50.0, 30.0, true));
    assert!(r.held && !r.clicked && r.focused);
    let r = button_frame(&mut ctx, &style, at(52.0, 31.0, true));
    assert!(r.held && !r.clicked);
    let r = button_frame(&mut ctx, &style, at(52.0, 31.0, false));
    assert!(r.clicked && !r.held);
    let r = button_frame(&mut ctx, &style, at(52.0, 31.0, false));
    assert!(!r.clicked);
}

#[test]
fn a_button_does_not_click_when_released_elsewhere_or_pressed_outside() {
    let (mut ctx, inter) = context();
    let style = ButtonStyle::new(TextStyle::new(inter, 16.0, Color::WHITE));
    button_frame(&mut ctx, &style, at(50.0, 30.0, true));
    let r = button_frame(&mut ctx, &style, at(300.0, 200.0, true));
    assert!(r.held && !r.hovered);
    let r = button_frame(&mut ctx, &style, at(300.0, 200.0, false));
    assert!(!r.clicked);
    // Pressed outside, dragged in, released.
    button_frame(&mut ctx, &style, at(300.0, 200.0, true));
    let r = button_frame(&mut ctx, &style, at(50.0, 30.0, true));
    assert!(!r.hovered && !r.held);
    let r = button_frame(&mut ctx, &style, at(50.0, 30.0, false));
    assert!(!r.clicked);
}

fn menu_frame(ctx: &mut UiContext, style: &ButtonStyle, input: Input) -> Vec<Response> {
    let mut ui = ctx.begin([400, 300], 1.0, input);
    let mut col = Column::new(10.0, 10.0, 120.0, 6.0);
    let r = ["Play", "Watch", "Quit"]
        .iter()
        .map(|n| ui.button(*n, col.next(40.0), n, style))
        .collect();
    ui.finish();
    r
}

#[test]
fn keys_move_focus_down_the_list_and_enter_activates() {
    let (mut ctx, inter) = context();
    let style = ButtonStyle::new(TextStyle::new(inter, 16.0, Color::WHITE));
    let r = menu_frame(&mut ctx, &style, Input::default());
    assert!(r.iter().all(|r| !r.focused));
    let r = menu_frame(&mut ctx, &style, nav(DOWN));
    assert!(r[0].focused);
    assert_eq!(ctx.focused(), Some(Id::new("Play")));
    menu_frame(&mut ctx, &style, nav(DOWN));
    let r = menu_frame(&mut ctx, &style, nav(DOWN));
    assert!(r[2].focused);
    // Wraps round.
    let r = menu_frame(&mut ctx, &style, nav(DOWN));
    assert!(r[0].focused);
    let r = menu_frame(&mut ctx, &style, nav(UP));
    assert!(r[2].focused);
    let r = menu_frame(&mut ctx, &style, nav(ENTER));
    assert!(r[2].clicked && !r[0].clicked && !r[1].clicked);
    // Up with nothing focused starts at the end.
    ctx.set_focus(None);
    let r = menu_frame(&mut ctx, &style, nav(UP));
    assert!(r[2].focused);
}

#[test]
fn a_slider_follows_the_drag_and_steps_with_keys() {
    let (mut ctx, _) = context();
    let style = SliderStyle::default();
    let rect = Rect::new(0.0, 0.0, 218.0, 20.0);
    let mut v = 0.5f32;
    let frame = |ctx: &mut UiContext, v: &mut f32, input: Input| {
        let mut ui = ctx.begin([400, 300], 1.0, input);
        let r = ui.slider("vol", rect, v, 0.0..=1.0, 0.0, &style);
        ui.finish();
        r
    };
    // The track runs from x 9 to 209 (the knob's radius in from each end).
    frame(&mut ctx, &mut v, at(59.0, 10.0, true));
    assert!((v - 0.25).abs() < 1e-4, "{v}");
    let r = frame(&mut ctx, &mut v, at(500.0, 10.0, true));
    assert!(r.changed && v == 1.0);
    frame(&mut ctx, &mut v, at(500.0, 10.0, false));
    assert_eq!(v, 1.0);
    // Focused (it was clicked), left steps a twentieth.
    let r = frame(
        &mut ctx,
        &mut v,
        nav(Nav {
            left: true,
            ..Nav::default()
        }),
    );
    assert!(r.focused && r.changed);
    assert!((v - 0.95).abs() < 1e-5, "{v}");
    let mut stepped = 3.0f32;
    let mut ui = ctx.begin([400, 300], 1.0, nav(RIGHT));
    ui.slider("vol", rect, &mut stepped, 0.0..=10.0, 2.0, &style);
    ui.finish();
    assert_eq!(stepped, 6.0);
}

#[test]
fn a_toggle_flips_on_click_and_enter() {
    let (mut ctx, inter) = context();
    let style = ToggleStyle::new(TextStyle::new(inter, 16.0, Color::WHITE));
    let mut on = false;
    let frame = |ctx: &mut UiContext, on: &mut bool, input: Input| {
        let mut ui = ctx.begin([400, 300], 1.0, input);
        let r = ui.toggle(
            "survival",
            Rect::new(0.0, 0.0, 200.0, 30.0),
            on,
            "Survival",
            &style,
        );
        ui.finish();
        r
    };
    frame(&mut ctx, &mut on, at(150.0, 15.0, true));
    assert!(!on);
    let r = frame(&mut ctx, &mut on, at(150.0, 15.0, false));
    assert!(on && r.changed);
    let r = frame(&mut ctx, &mut on, nav(ENTER));
    assert!(!on && r.changed);
    let r = frame(&mut ctx, &mut on, Input::default());
    assert!(!r.changed);
}

#[test]
fn a_control_gone_leaves_the_focus_to_the_one_in_its_place() {
    let (mut ctx, inter) = context();
    let style = ButtonStyle::new(TextStyle::new(inter, 16.0, Color::WHITE));
    let mut frame = |names: &[&str], input: Input| {
        let mut ui = ctx.begin([400, 300], 1.0, input);
        for (at, name) in names.iter().enumerate() {
            let rect = Rect::new(0.0, 40.0 * at as f32, 100.0, 30.0);
            ui.button(*name, rect, name, &style);
        }
        ui.finish();
        ctx.focused()
    };
    frame(&["a", "b", "c"], Input::default());
    frame(&["a", "b", "c"], nav(DOWN));
    assert_eq!(frame(&["a", "b", "c"], nav(DOWN)), Some(Id::new("b")));
    assert_eq!(frame(&["a", "c"], Input::default()), Some(Id::new("c")));
    assert_eq!(frame(&["a"], Input::default()), Some(Id::new("a")));
    assert_eq!(frame(&[], Input::default()), None);
    assert_eq!(
        frame(&["a"], Input::default()),
        None,
        "nothing up: forgotten"
    );
}

#[test]
fn a_focused_list_takes_up_and_down_until_its_ends() {
    let (mut ctx, inter) = context();
    let style = ListStyle::new(TextStyle::new(inter, 16.0, Color::WHITE));
    let bstyle = ButtonStyle::new(TextStyle::new(inter, 16.0, Color::WHITE));
    let items = ["Steamer", "Trawler", "Titanic"];
    let mut sel = 0usize;
    let frame = |ctx: &mut UiContext, sel: &mut usize, input: Input| {
        let mut ui = ctx.begin([400, 300], 1.0, input);
        let b = ui.button("back", Rect::new(0.0, 200.0, 100.0, 30.0), "Back", &bstyle);
        let l = ui.list(
            "ships",
            Rect::new(0.0, 0.0, 200.0, 60.0),
            &items,
            sel,
            &style,
        );
        ui.finish();
        (b, l)
    };
    frame(&mut ctx, &mut sel, Input::default());
    // Down: focus to Back; down again: to the list.
    frame(&mut ctx, &mut sel, nav(DOWN));
    let (_, l) = frame(&mut ctx, &mut sel, nav(DOWN));
    assert!(l.response.focused && sel == 0);
    let (_, l) = frame(&mut ctx, &mut sel, nav(DOWN));
    assert!(l.response.focused && l.response.changed && sel == 1);
    frame(&mut ctx, &mut sel, nav(DOWN));
    assert_eq!(sel, 2);
    // At the last row, down leaves the list (wrapping to Back).
    let (b, l) = frame(&mut ctx, &mut sel, nav(DOWN));
    assert!(b.focused && !l.response.focused && sel == 2);
    // Back into it from below: up goes to the list, then moves its selection.
    let (_, l) = frame(&mut ctx, &mut sel, nav(UP));
    assert!(l.response.focused && sel == 2);
    frame(&mut ctx, &mut sel, nav(UP));
    assert_eq!(sel, 1);
    let (_, l) = frame(&mut ctx, &mut sel, nav(ENTER));
    assert_eq!(l.activated, Some(1));
    frame(&mut ctx, &mut sel, at(50.0, 5.0, true));
    let (_, l) = frame(&mut ctx, &mut sel, at(50.0, 5.0, false));
    assert!(l.activated.is_some());
    assert_eq!(l.activated, Some(sel));
}

#[test]
fn ids_differ_by_name_and_index() {
    assert_ne!(Id::new("a"), Id::new("b"));
    assert_eq!(Id::new("a"), Id::from("a"));
    assert_ne!(Id::new("row").with(1), Id::new("row").with(2));
}

#[test]
fn the_last_frames_words_say_where_to_press() {
    let (mut ctx, font) = context();
    let style = ButtonStyle::new(TextStyle::new(font, 16.0, Color::WHITE));
    let mut ui = ctx.begin([400, 200], 1.0, Input::default());
    ui.button("ok", Rect::new(10.0, 10.0, 100.0, 30.0), "Graphics", &style);
    ui.text(
        Vec2::new(200.0, 100.0),
        "Just words",
        &TextStyle::new(font, 16.0, Color::WHITE),
    );
    let _ = ui.finish();
    // Read at the next frame's start, of the frame drawn before it.
    let ui = ctx.begin([400, 200], 1.0, Input::default());
    let _ = ui.finish();
    let labels = ctx.labels();
    let graphics = labels.iter().find(|l| l.text == "Graphics").expect("drawn");
    assert!(graphics.pressable);
    assert_eq!(graphics.rect, Rect::new(10.0, 10.0, 100.0, 30.0));
    let words = labels
        .iter()
        .find(|l| l.text == "Just words")
        .expect("drawn");
    assert!(!words.pressable);
}

#[test]
fn words_under_a_smaller_button_are_not_its_words() {
    // A pause menu over a match's hint: the hint's middle is under Quit, but it is not Quit.
    let (mut ctx, font) = context();
    let words = TextStyle::new(font, 16.0, Color::WHITE);
    let mut ui = ctx.begin([800, 200], 1.0, Input::default());
    let hint = "Stay aboard while she floats, and shove the others into the sea";
    let wide = ui.measure(hint, &words, None);
    let at = Vec2::new(400.0 - wide.x * 0.5, 100.0);
    ui.text(at, hint, &words);
    let style = ButtonStyle::new(words);
    ui.button("quit", Rect::new(350.0, 90.0, 100.0, 40.0), "Quit", &style);
    let _ = ui.finish();
    let ui = ctx.begin([800, 200], 1.0, Input::default());
    let _ = ui.finish();
    let labels = ctx.labels();
    let quit = labels.iter().find(|l| l.text == "Quit").expect("drawn");
    assert!(quit.pressable);
    let under = labels.iter().find(|l| l.text == hint).expect("drawn");
    assert!(!under.pressable, "{under:?}");
}

#[test]
fn an_image_turns_clockwise_about_its_middle() {
    let (mut ctx, _) = context();
    let mut ui = ctx.begin([200, 200], 2.0, Input::default());
    let quarter = std::f32::consts::FRAC_PI_2;
    ui.image_turned(
        Vec2::new(50.0, 50.0),
        Vec2::new(40.0, 20.0),
        quarter,
        ImageId(1),
        Color::WHITE,
    );
    let list = ui.finish();
    assert_eq!(list.quads(), 1);
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3;
    let v = &list.vertices;
    // Its own top left, at the screen's top right; grown by 1 px for AA.
    assert!(near(v[0].pos, [121.0, 59.0]), "{:?}", v[0].pos);
    assert!(near(v[2].pos, [79.0, 141.0]), "{:?}", v[2].pos);
    assert_eq!(v[0].local, [-41.0, -21.0]);
    assert!(v.iter().all(|v| v.mode == MODE_IMAGE));
}

#[test]
fn a_nine_slices_cells_meet_on_whole_pixels() {
    let (mut ctx, _) = context();
    let mut ui = ctx.begin([400, 400], 0.83, Input::default());
    ui.nine_slice(
        Rect::new(10.3, 7.7, 151.1, 93.4),
        ImageId(3),
        [32, 32],
        [8.0; 4],
        1.3,
        Color::WHITE,
    );
    let list = ui.finish();
    for at in list.vertices.iter().flat_map(|v| v.pos) {
        assert!((at - at.round()).abs() < 1e-3, "{at} on a part of a pixel");
    }
}

#[test]
fn a_mipped_image_drawn_small_is_its_mean() {
    let stripes: Vec<u8> = (0..64 * 64)
        .flat_map(|i| {
            [if i % 2 == 0 { 255 } else { 0 }; 3]
                .into_iter()
                .chain([255])
        })
        .collect();
    let (mut ctx, _) = context();
    let mut ui = ctx.begin([16, 16], 1.0, Input::default());
    let all = Rect::new(0.0, 0.0, 8.0, 8.0);
    ui.image(all, ImageId(0), [0.0, 0.0, 1.0, 1.0], Color::WHITE);
    let list = ui.finish();
    let images = [(ImageId(0), soft::SoftImage::mipped([64, 64], stripes))].into();
    let mut target = vec![[0.0f32; 4]; 16 * 16];
    soft::render(&list, (1, &[0; 4]), &images, &mut target);
    for y in 1..7 {
        for x in 1..7 {
            let light = target[y * 16 + x][0];
            assert!((light - 0.5).abs() < 0.02, "{light} at {x} {y}");
        }
    }
}
