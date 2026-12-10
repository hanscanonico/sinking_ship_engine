//! The Unity port's main menu (`Assets/UI/MainMenu.uxml`, `Menu.uss`) and match HUD
//! (`MatchHud.uxml`, `MatchHud.uss`, `MatchHud.cs`) rebuilt on `shoal_ui`, at the Unity
//! panel's reference resolution of 1920 × 1080 logical pixels. Numbers are the stylesheets'.

#![allow(dead_code, reason = "each example draws its own part of the HUD")]

use shoal_ui::*;

pub struct DemoFonts {
    pub serif: FontId,
    pub serif_bold: FontId,
    pub serif_italic: FontId,
    pub sans: FontId,
    pub sans_bold: FontId,
}

pub fn load_fonts(fonts: &mut Fonts) -> Result<DemoFonts, FontError> {
    let dir = fonts_dir();
    let serif = dir.join("playfair_display.ttf");
    let sans = dir.join("inter.ttf");
    Ok(DemoFonts {
        serif: fonts.load(&serif, Some(400.0))?,
        serif_bold: fonts.load(&serif, Some(700.0))?,
        serif_italic: fonts.load(dir.join("playfair_display_italic.ttf"), Some(400.0))?,
        sans: fonts.load(&sans, Some(400.0))?,
        sans_bold: fonts.load(&sans, Some(700.0))?,
    })
}

// ---- Menu.uss ----

const PAPER: Color = Color::rgb(233, 228, 214);
const GOLD: Color = Color::rgb(184, 145, 58);
const BOOT: Color = Color::rgb(142, 43, 34);
const PLATE: Color = Color::rgb(34, 37, 43);
const FIELD: Color = Color::rgb(52, 36, 24);
const FIELD_BORDER: Color = Color::rgb(120, 94, 38);
const SAND: Color = Color::rgb(222, 203, 160);

pub struct MenuState {
    pub ship: &'static str,
    pub seats: &'static str,
    pub tier: &'static str,
    pub survival: bool,
    pub volume: f32,
    pub sensitivity: f32,
    pub show_fps: bool,
    pub replay: usize,
    pub clicked: Vec<&'static str>,
}

impl Default for MenuState {
    fn default() -> Self {
        Self {
            ship: "Steamer",
            seats: "8",
            tier: "Fair",
            survival: false,
            volume: 0.8,
            sensitivity: 0.35,
            show_fps: true,
            replay: 1,
            clicked: Vec::new(),
        }
    }
}

fn button_style(f: &DemoFonts, size: f32) -> ButtonStyle {
    ButtonStyle {
        text: TextStyle::new(f.serif, size, PAPER).align(Align::Center),
        text_hover: Color::rgb(255, 230, 170),
        fill: Color::rgb(62, 41, 24),
        fill_hover: Color::rgb(97, 63, 37),
        fill_held: Color::rgb(41, 27, 16),
        border: FIELD_BORDER,
        border_hover: GOLD,
        border_focus: Color::rgb(222, 196, 130),
        border_width: 1.0,
        radius: 3.0,
    }
}

/// The menu: wordmark top-left, the "Play vs bots" plate bottom-left, and (to show the
/// rest of the widgets) a settings plate on the right.
pub fn menu(ui: &mut Ui, f: &DemoFonts, s: &mut MenuState, image: Option<ImageId>) {
    let screen = ui.screen();
    ui.rect(screen, Color::rgb(26, 38, 50), 0.0);
    // A horizon to read the wordmark's shadow against.
    ui.rect(
        Rect::new(0.0, screen.h * 0.42, screen.w, screen.h * 0.58),
        Color::rgb(16, 28, 38),
        0.0,
    );

    // .wordmark
    let title = TextStyle::new(f.serif_bold, 84.0, PAPER).shadow(
        2.0,
        3.0,
        6.0,
        Color::rgba_f(10, 12, 16, 0.75),
    );
    let t = ui.text(Vec2::new(64.0, 56.0), "Last One Dry", &title);
    let mut y = t.bottom();
    for (h, color, margin) in [(2.0, GOLD, 0.0), (8.0, BOOT, 3.0), (2.0, GOLD, 0.0)] {
        y += margin;
        ui.rect(Rect::new(64.0, y, t.w, h), color, 0.0);
        y += h + margin;
    }
    let tag = TextStyle::new(f.serif_italic, 20.0, SAND).shadow(
        1.0,
        2.0,
        4.0,
        Color::rgba_f(10, 12, 16, 0.85),
    );
    let words = "A brawl aboard a sinking steamer";
    let size = ui.measure(words, &tag, None);
    let band = Rect::new(54.0, y + 10.0, size.x + 20.0, size.y + 4.0);
    ui.rect(band, Color::rgba_f(10, 12, 16, 0.45), 3.0);
    ui.text(Vec2::new(64.0, band.y + 2.0), words, &tag);

    // .menu-plate: left 64, bottom 64, 460 wide; padding 22 28.
    let body = TextStyle::new(f.serif, 19.0, PAPER);
    let plate_h = 22.0 + 42.0 + 4.0 * 40.0 + 36.0 + 2.0 * 16.0 + 46.0 + 38.0 + 22.0;
    let plate = Rect::new(64.0, screen.h - 64.0 - plate_h, 460.0, plate_h);
    ui.panel(plate, PLATE, GOLD, 2.0, 4.0);
    let inner = plate.inset_xy(28.0, 22.0);
    let mut col = Column::new(inner.x, inner.y, inner.w, 0.0);
    ui.text(
        col.next(42.0).min(),
        "Play vs bots",
        &TextStyle::new(f.serif_bold, 30.0, PAPER),
    );
    for (name, value) in [("Ship", s.ship), ("Seats", s.seats), ("Bots", s.tier)] {
        let row = col.next(40.0);
        let (label, field) = row.split_left(row.w - 230.0);
        ui.text_in(label, name, &body.color(PAPER.fade(0.65)), VAlign::Middle);
        dropdown(ui, f, field.inset_xy(0.0, 4.0), value);
    }
    let row = col.next(40.0);
    let (label, field) = row.split_left(row.w - 230.0);
    ui.text_in(label, "Goal", &body.color(PAPER.fade(0.65)), VAlign::Middle);
    let toggle = ToggleStyle {
        fill: FIELD,
        border: GOLD,
        border_hover: Color::rgb(255, 230, 170),
        focus: Color::rgb(222, 196, 130),
        check: PAPER,
        ..ToggleStyle::new(body)
    };
    ui.toggle("survival", field, &mut s.survival, "Survival", &toggle);
    // .fold
    let fold = col.next(36.0);
    ui.text_in(
        fold.inset_xy(0.0, 4.0),
        "+ Custom match",
        &TextStyle::new(f.serif, 18.0, SAND),
        VAlign::Bottom,
    );
    col.skip(16.0);
    let main = button_style(f, 21.0);
    let row = col.next(46.0);
    let cells = row.columns(3, 6.0);
    let play_style = ButtonStyle {
        fill: BOOT,
        fill_hover: Color::rgb(170, 58, 46),
        border: GOLD,
        ..main
    };
    if ui.button("play", cells[0], "Play", &play_style).clicked {
        s.clicked.push("play");
    }
    if ui.button("watch", cells[1], "Watch", &main).clicked {
        s.clicked.push("watch");
    }
    if ui.button("online", cells[2], "Online", &main).clicked {
        s.clicked.push("online");
    }
    col.skip(16.0);
    let quiet = button_style(f, 18.0);
    let row = col.next(38.0);
    for (cell, name) in row
        .columns(4, 6.0)
        .into_iter()
        .zip(["Replays", "Settings", "Credits", "Quit"])
    {
        if ui.button(name, cell, name, &quiet).clicked {
            s.clicked.push(name);
        }
    }

    // A settings plate with the other widgets.
    let plate = Rect::new(screen.w - 64.0 - 560.0, 300.0, 560.0, 470.0);
    ui.panel(plate, PLATE, GOLD, 2.0, 4.0);
    let inner = plate.inset_xy(28.0, 22.0);
    let mut col = Column::new(inner.x, inner.y, inner.w, 0.0);
    ui.text(
        col.next(46.0).min(),
        "Settings",
        &TextStyle::new(f.serif_bold, 30.0, PAPER),
    );
    let slider = SliderStyle {
        track: FIELD,
        track_border: FIELD_BORDER,
        fill: Color::rgb(120, 94, 38),
        knob: GOLD,
        knob_border: Color::rgb(222, 196, 130),
        focus: Color::rgb(255, 230, 170),
        track_height: 6.0,
        knob_radius: 9.0,
    };
    for (id, name, value) in [
        ("volume", "Master volume", &mut s.volume),
        ("sensitivity", "Mouse sensitivity", &mut s.sensitivity),
    ] {
        let row = col.next(40.0);
        let (label, rest) = row.split_left(200.0);
        let (bar, number) = rest.split_left(rest.w - 64.0);
        ui.text_in(label, name, &body.color(PAPER.fade(0.65)), VAlign::Middle);
        ui.slider(id, bar.inset_xy(12.0, 0.0), value, 0.0..=1.0, 0.05, &slider);
        ui.text_in(
            number,
            &format!("{:.0}%", *value * 100.0),
            &body.align(Align::Right).font(f.sans).tabular(),
            VAlign::Middle,
        );
    }
    ui.toggle(
        "fps",
        col.next(40.0),
        &mut s.show_fps,
        "Show frames per second",
        &toggle,
    );
    col.skip(10.0);
    ui.text(
        col.next(30.0).min(),
        "Replays",
        &TextStyle::new(f.serif_bold, 22.0, SAND),
    );
    let list = ListStyle {
        row_height: 34.0,
        fill: Color::rgb(28, 30, 35),
        row_selected: Color::rgb(97, 63, 37),
        text_selected: Color::rgb(255, 230, 170),
        border: FIELD_BORDER,
        focus: Color::rgb(222, 196, 130),
        ..ListStyle::new(TextStyle::new(f.serif, 17.0, PAPER))
    };
    let items = [
        "Steamer · 8 seats · seed 1701 · you came 2nd",
        "Trawler · 4 seats · seed 7 · last one dry",
        "Titanic · 64 seats · seed 42 · overboard at 06:12",
        "Steamer · 8 seats · seed 3 · survival, 09:40 aboard",
        "Trawler · 8 seats · seed 99 · drowned",
        "Titanic · 8 seats · seed 1912 · sunk with her",
    ];
    let lr = ui.list(
        "replays",
        col.next(34.0 * 4.0),
        &items,
        &mut s.replay,
        &list,
    );
    if lr.activated.is_some() {
        s.clicked.push("replay");
    }
    col.skip(14.0);
    ui.text_in(
        col.next(60.0),
        "Up and down move between buttons; Enter presses one. In the list, up and down pick a replay until its ends.",
        &TextStyle::new(f.serif, 15.0, PAPER.fade(0.65)),
        VAlign::Top,
    );

    // .version, with the image and a nine-slice frame round it.
    let version = TextStyle::new(f.serif, 15.0, PAPER.fade(0.55)).align(Align::Right);
    ui.text_in(
        Rect::new(screen.w - 22.0 - 400.0, screen.h - 16.0 - 20.0, 400.0, 20.0),
        "Shoal UI demo · v0.1.0",
        &version,
        VAlign::Bottom,
    );
    if let Some(img) = image {
        let r = Rect::new(screen.w - 64.0 - 96.0, 160.0, 96.0, 96.0);
        ui.nine_slice(
            r.inset(-10.0),
            img,
            [64, 64],
            [12.0; 4],
            0.5,
            Color::rgba_f(255, 255, 255, 0.5),
        );
        ui.image_rounded(r, img, [0.0, 0.0, 1.0, 1.0], Color::WHITE, 8.0);
    }
}

/// A closed dropdown: its value and a chevron.
fn dropdown(ui: &mut Ui, f: &DemoFonts, rect: Rect, value: &str) {
    ui.panel(rect, FIELD, FIELD_BORDER, 1.0, 3.0);
    ui.text_in(
        rect.inset_xy(10.0, 0.0),
        value,
        &TextStyle::new(f.serif, 18.0, PAPER),
        VAlign::Middle,
    );
    let c = Vec2::new(rect.right() - 16.0, rect.center().y);
    ui.line(
        c + Vec2::new(-5.0, -2.5),
        c + Vec2::new(0.0, 2.5),
        2.0,
        GOLD,
    );
    ui.line(c + Vec2::new(0.0, 2.5), c + Vec2::new(5.0, -2.5), 2.0, GOLD);
}

// ---- MatchHud.uss ----

const INK: Color = Color::rgba(15, 23, 33, 230);
const STEEP: Color = Color::rgb(255, 184, 51);

pub struct HudData {
    pub seats_left: u32,
    pub seats: u32,
    pub clock: &'static str,
    pub phase: &'static str,
    pub heel_deg: f32,
    pub trim_deg: f32,
    pub feed: Vec<&'static str>,
    pub chip: Option<&'static str>,
    pub prompt: Option<&'static str>,
    pub breath: f32,
    pub place: &'static str,
    pub height: &'static str,
    pub stamina: f32,
    pub warmth: f32,
    pub spares: u32,
    pub fps: Option<u32>,
    pub lit: bool,
}

impl Default for HudData {
    fn default() -> Self {
        Self {
            seats_left: 6,
            seats: 8,
            clock: "04:12",
            phase: "Listing",
            heel_deg: 7.4,
            trim_deg: -2.1,
            feed: vec!["Bot 3 went overboard", "Bot 6 drowned below D deck"],
            chip: Some("LURCH TO STARBOARD — BRACE (B)"),
            prompt: Some("Grab the lifebuoy (E)"),
            breath: 0.62,
            place: "Second-class corridor, D deck",
            height: "4.2 m above the sea",
            stamina: 0.72,
            warmth: 0.45,
            spares: 2,
            fps: Some(61),
            lit: true,
        }
    }
}

fn hud_text(font: FontId, size: f32) -> TextStyle {
    // .hud { text-shadow: 0 1px 3px rgba(0, 0, 0, 0.85) }
    TextStyle::new(font, size, Color::WHITE).shadow(0.0, 1.0, 3.0, Color::rgba_f(0, 0, 0, 0.85))
}

/// A label on the HUD's dim plate (`.readout`, `.feed-line`): returns its box.
fn readout(
    ui: &mut Ui,
    pos: Vec2,
    text: &str,
    style: &TextStyle,
    pad: Vec2,
    right_aligned: bool,
) -> Rect {
    let size = ui.measure(text, style, None);
    let mut r = Rect::new(pos.x, pos.y, size.x + pad.x * 2.0, size.y + pad.y * 2.0);
    if right_aligned {
        r.x -= r.w;
    }
    ui.rect(r, Color::rgba_f(15, 23, 33, 0.55), 4.0);
    ui.text(r.min() + pad, text, style);
    r
}

/// The match HUD at a moment mid-match.
pub fn hud(ui: &mut Ui, f: &DemoFonts, d: &HudData, image: Option<ImageId>) {
    let screen = ui.screen();
    // .hud { padding: 24px 32px }
    let area = screen.inset_xy(32.0, 24.0);
    let bold = |s| hud_text(f.sans_bold, s);
    let regular = |s| hud_text(f.sans, s);

    if let Some(fps) = d.fps {
        let s = TextStyle::new(f.sans, 13.0, Color::rgba_f(255, 255, 255, 0.75));
        ui.text(Vec2::new(32.0, 4.0), &format!("{fps} fps"), &s);
    }

    // .hud-top: three equal columns.
    let cols = area.columns(3, 0.0);
    readout(
        ui,
        cols[0].min(),
        &format!("Seats left {} / {}", d.seats_left, d.seats),
        &bold(20.0),
        Vec2::new(10.0, 4.0),
        false,
    );
    let clock_style = bold(24.0).tabular();
    let clock_w = ui.measure(d.clock, &clock_style, None).x + 20.0;
    let clock = readout(
        ui,
        Vec2::new(cols[1].center().x - clock_w * 0.5, cols[1].y),
        d.clock,
        &clock_style,
        Vec2::new(10.0, 4.0),
        false,
    );
    ui.text_in(
        Rect::new(cols[1].x, clock.bottom() + 10.0, cols[1].w, 40.0),
        d.phase,
        &bold(26.0).align(Align::Center),
        VAlign::Top,
    );

    // The dials, right-aligned; each 68 × 68 with two lines under it.
    let steep = d.heel_deg.abs() > 6.0 || d.trim_deg.abs() > 6.0;
    let right = cols[2].right();
    let dial_text = regular(15.0).align(Align::Center);
    let mut x = right;
    let mut dial_bottom: f32 = 0.0;
    for (hull, deg, words) in [
        (
            &TRIM_PROFILE[..],
            d.trim_deg,
            format!(
                "Trim {:+.1}°\n{}",
                d.trim_deg,
                low(d.trim_deg, "bow low", "stern low")
            ),
        ),
        (
            &HEEL_SECTION[..],
            d.heel_deg,
            format!(
                "Heel {:+.1}°\n{}",
                d.heel_deg,
                low(d.heel_deg, "starboard low", "port low")
            ),
        ),
    ] {
        let lay = ui.layout(&words, &dial_text, None);
        let w = lay.width.max(68.0);
        let bx = Rect::new(x - w, cols[2].y, w, 68.0);
        dial(
            ui,
            Rect::centered(bx.center(), Vec2::splat(68.0)),
            hull,
            deg,
            steep,
        );
        let color = if steep { STEEP } else { Color::WHITE };
        let origin = Vec2::new(bx.x, bx.bottom() + 4.0);
        ui.draw_layout(origin, &lay, &dial_text.color(color));
        dial_bottom = dial_bottom.max(origin.y + lay.height);
        x = bx.x - 18.0;
    }

    // .feed: right-aligned lines under the dials.
    let mut y = dial_bottom + 18.0;
    for line in &d.feed {
        let r = readout(
            ui,
            Vec2::new(right, y),
            line,
            &bold(18.0),
            Vec2::new(10.0, 2.0),
            true,
        );
        y = r.bottom() + 4.0;
    }

    let c = screen.center();
    crosshair(ui, c, d.lit);

    // .chips: centred, 70 px over the middle.
    if let Some(chip) = d.chip {
        let s = TextStyle::new(f.sans_bold, 20.0, Color::rgb(255, 64, 51));
        let size = ui.measure(chip, &s, None);
        let r = Rect::new(
            c.x - size.x * 0.5 - 14.0,
            c.y - 70.0 - size.y - 8.0,
            size.x + 28.0,
            size.y + 8.0,
        );
        ui.panel(
            r,
            Color::rgba_f(15, 23, 33, 0.9),
            Color::rgb(255, 64, 51),
            2.0,
            0.0,
        );
        ui.text(Vec2::new(r.x + 14.0, r.y + 4.0), chip, &s);
    }
    // .prompt: 60 px under the middle.
    if let Some(prompt) = d.prompt {
        let s =
            bold(20.0)
                .align(Align::Center)
                .shadow(1.0, 1.0, 3.0, Color::rgba_f(15, 23, 33, 0.95));
        ui.text_in(
            Rect::new(0.0, c.y + 60.0 - 12.0, screen.w, 24.0),
            prompt,
            &s,
            VAlign::Middle,
        );
    }
    // .breath: 92 px under the middle.
    if d.breath < 1.0 {
        let s = regular(16.0).align(Align::Center).shadow(
            1.0,
            1.0,
            2.0,
            Color::rgba_f(15, 23, 33, 0.9),
        );
        let t = ui.text_in(
            Rect::new(0.0, c.y + 92.0, screen.w, 20.0),
            "Breath",
            &s,
            VAlign::Top,
        );
        let bar = Rect::new(c.x - 90.0, c.y + 92.0 + t.height + 2.0, 180.0, 10.0);
        meter(ui, bar, d.breath, Color::rgb(199, 237, 255));
    }

    // .readouts: bottom-left plate.
    let name = TextStyle::new(f.sans, 17.0, Color::rgba_f(255, 255, 255, 0.6)).shadow(
        0.0,
        1.0,
        3.0,
        Color::rgba_f(0, 0, 0, 0.85),
    );
    let place = regular(19.0).color(Color::rgba_f(255, 255, 255, 0.85));
    let height = bold(20.0);
    let place_size = ui.measure(d.place, &place, None);
    let height_size = ui.measure(d.height, &height, None);
    let meters_h = 2.0 * (4.0 + 22.0);
    let spares_h = d.spares as f32 * 7.0;
    let badge_h = if image.is_some() { 36.0 } else { 0.0 };
    let inner_w = place_size.x.max(height_size.x).max(88.0 + 140.0);
    let inner_h = place_size.y + 4.0 + height_size.y + 6.0 + meters_h + spares_h + badge_h;
    let plate = Rect::new(
        area.x,
        area.bottom() - inner_h - 20.0,
        inner_w + 28.0,
        inner_h + 20.0,
    );
    ui.rect(plate, Color::rgba_f(15, 23, 33, 0.55), 4.0);
    let mut col = Column::new(plate.x + 14.0, plate.y + 10.0, inner_w, 0.0);
    ui.text(col.next(place_size.y + 4.0).min(), d.place, &place);
    let low_height = d.height.starts_with('0');
    ui.text(
        col.next(height_size.y + 6.0).min(),
        d.height,
        &height.color(if low_height {
            Color::rgb(255, 77, 64)
        } else {
            Color::WHITE
        }),
    );
    for (label, value, fill) in [
        ("Stamina", d.stamina, Color::rgb(140, 230, 115)),
        ("Warmth", d.warmth, Color::rgb(255, 196, 122)),
    ] {
        col.skip(4.0);
        let row = col.next(22.0);
        let (l, bar) = row.split_left(88.0);
        ui.text_in(l, label, &name, VAlign::Middle);
        meter(
            ui,
            Rect::new(bar.x, bar.center().y - 7.0, 140.0, 14.0),
            value,
            fill,
        );
    }
    for _ in 0..d.spares {
        let r = col.next(7.0);
        ui.rect(
            Rect::new(r.x + 88.0, r.y + 3.0, 140.0, 4.0),
            Color::rgb(255, 196, 122),
            0.0,
        );
    }
    if let Some(img) = image {
        let r = col.next(36.0);
        ui.image_rounded(
            Rect::new(r.x, r.y + 10.0, 26.0, 26.0),
            img,
            [0.0, 0.0, 1.0, 1.0],
            Color::WHITE,
            4.0,
        );
    }
}

fn low(deg: f32, positive: &str, negative: &str) -> String {
    if deg.abs() < 0.5 {
        "level".into()
    } else if deg > 0.0 {
        positive.into()
    } else {
        negative.into()
    }
}

/// `.bar` and its `.fill`.
fn meter(ui: &mut Ui, bar: Rect, value: f32, fill: Color) {
    ui.rect(bar, Color::rgba_f(15, 23, 33, 0.9), 0.0);
    let inner = bar.inset(1.0);
    ui.rect(
        Rect::new(inner.x, inner.y, inner.w * value.clamp(0.0, 1.0), inner.h),
        fill,
        0.0,
    );
    ui.rect_border(bar, Color::rgba_f(255, 255, 255, 0.35), 0.0, 1.0);
}

// MatchHud.cs: the hulls the dials turn, in shares of a dial's radius.
const HEEL_SECTION: [[f32; 2]; 5] = [
    [-0.8, 0.0],
    [-0.55, 0.45],
    [0.55, 0.45],
    [0.8, 0.0],
    [-0.8, 0.0],
];
const TRIM_PROFILE: [[f32; 2]; 5] = [
    [-0.8, -0.05],
    [-0.7, 0.3],
    [0.6, 0.3],
    [0.9, -0.05],
    [-0.8, -0.05],
];

/// MatchHud.Dial: the hull turned by its angle against a level line.
fn dial(ui: &mut Ui, box_: Rect, hull: &[[f32; 2]], deg: f32, steep: bool) {
    let c = box_.center();
    let r = box_.w.min(box_.h) * 0.5 - 4.0;
    let colour = if steep { STEEP } else { Color::WHITE };
    ui.circle(c, r + 4.0, INK);
    ui.ring(c, r, 1.5, colour.fade(0.5));
    ui.line(
        c - Vec2::new(r, 0.0),
        c + Vec2::new(r, 0.0),
        1.0,
        Color::rgba_f(255, 255, 255, 0.35),
    );
    let a = deg.to_radians();
    let turn = |p: Vec2| Vec2::new(p.x * a.cos() - p.y * a.sin(), p.x * a.sin() + p.y * a.cos());
    let points: Vec<Vec2> = hull
        .iter()
        .map(|p| c + turn(Vec2::new(p[0], p[1]) * r))
        .collect();
    ui.polyline(&points, 2.5, colour, false);
    ui.line(c, c + turn(Vec2::new(0.0, -r * 0.6)), 2.0, colour);
}

/// MatchHud.Crosshair: four ticks and a dot, ringed and wider apart while a shove would land.
fn crosshair(ui: &mut Ui, c: Vec2, lit: bool) {
    let colour = if lit {
        Color::rgb(255, 217, 77)
    } else {
        Color::rgba_f(255, 255, 255, 0.75)
    };
    let gap = if lit { 7.0 } else { 5.0 };
    for d in [Vec2::Y, -Vec2::Y, Vec2::X, -Vec2::X] {
        let (a, b) = (c + d * gap, c + d * (gap + 7.0));
        ui.line(a, b, 4.0, INK);
        ui.line(a, b, 2.0, colour);
    }
    ui.circle(c, 1.5, colour);
    if lit {
        ui.ring(c, 16.0, 2.5, colour);
    }
}

/// A 64 × 64 test image: a pennant on a sea gradient, with a gold frame for nine-slicing.
pub fn badge_rgba() -> Vec<u8> {
    let mut px = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64u32 {
        for x in 0..64u32 {
            let edge = x < 4 || y < 4 || x >= 60 || y >= 60;
            let flag = (18..50).contains(&x) && (y as i32 - 32).unsigned_abs() * 2 < (50 - x);
            let mast = (14..18).contains(&x) && (12..54).contains(&y);
            let c = if edge {
                [184, 145, 58, 255]
            } else if flag {
                [142, 43, 34, 255]
            } else if mast {
                [233, 228, 214, 255]
            } else {
                [20, 40 + y as u8, 70 + y as u8, 255]
            };
            px.extend_from_slice(&c);
        }
    }
    px
}
