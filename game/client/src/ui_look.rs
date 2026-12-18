//! The UI's typefaces and colours (the Unity game's stylesheets), for the HUD and the menus.

use shoal_ui::{
    fonts_dir, ButtonStyle, Color, FontError, FontId, Fonts, Rect, SliderStyle, TextStyle,
    ToggleStyle, Ui, UiContext, Vec2,
};

pub const REFERENCE_HEIGHT: f32 = 1080.0;

/// 15 px words never under 11 physical pixels.
pub const MIN_SCALE: f32 = 0.75;

/// Physical pixels per logical one.
pub fn ui_scale(size: [u32; 2]) -> f32 {
    (size[1] as f32 / REFERENCE_HEIGHT).max(MIN_SCALE)
}

/// The smallest screen the menus are laid out for, in logical pixels.
pub const ROOM: [f32; 2] = [1280.0, 720.0];

/// [`ui_scale`] made `percent` larger (ADR 0193), never so large the screen is under [`ROOM`].
pub fn sized(size: [u32; 2], percent: i32) -> f32 {
    let plain = ui_scale(size);
    // Times 100 over 100 is not the same number: a hairline's pixel went with the last bit.
    if percent <= 100 {
        return plain;
    }
    let room = (size[0] as f32 / ROOM[0]).min(size[1] as f32 / ROOM[1]);
    (plain * percent.max(100) as f32 / 100.0).min(room.max(plain))
}

// ---- Menu.uss ----

pub const PAPER: Color = Color::rgb(233, 228, 214);
pub const GOLD: Color = Color::rgb(184, 145, 58);
/// The boot-top red: the main button, the tab underline.
pub const BOOT: Color = Color::rgb(142, 43, 34);
pub const PLATE: Color = Color::rgb(34, 37, 43);
pub const FIELD: Color = Color::rgb(52, 36, 24);
pub const FIELD_BORDER: Color = Color::rgb(120, 94, 38);
/// A slider's brass knob: its edge, the light on it, its dimple.
pub const KNOB_EDGE: Color = Color::rgb(38, 25, 12);
pub const KNOB_LIGHT: Color = Color::rgb(240, 214, 140);
pub const KNOB_DIMPLE: Color = Color::rgb(112, 80, 28);
/// The tagline's and the fold's.
pub const SAND: Color = Color::rgb(222, 203, 160);
/// Hover.
pub const LIT: Color = Color::rgb(255, 230, 170);
pub const FOCUS: Color = Color::rgb(222, 196, 130);
/// The problem line's.
pub const AMBER: Color = Color::rgb(255, 184, 51);
/// The problem line while her sinking is worked out.
pub const WORKING: Color = Color::rgb(190, 200, 212);

// ---- MatchHud.uss / MatchResults.uss ----

pub const HUD_PLATE: Color = Color::rgba(15, 23, 33, 140);
/// The dark behind the HUD's words, let go at its edges.
pub const HUD_INK: Color = Color::rgb(11, 12, 15);
/// A key's letter on its ivory.
pub const KEY_INK: Color = Color::rgb(44, 34, 24);
/// The results' tables' headings.
pub const MUTED: Color = Color::rgb(150, 162, 176);
pub const LOCAL: Color = Color::rgb(255, 217, 77);
/// Chips, a low height.
pub const WARN: Color = Color::rgb(255, 64, 51);

/// The shell's RGBA floats 0..1, read as sRGB as the Unity game's panels read a `Color`.
pub fn color(c: [f32; 4]) -> Color {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color::rgba(byte(c[0]), byte(c[1]), byte(c[2]), byte(c[3]))
}

pub const SEPARATOR: &str = "  ·  ";

/// A hint broken into lines no wider than `max_width` between whole parts, never on a separator.
pub fn pack(ui: &mut shoal_ui::Ui, text: &str, style: &TextStyle, max_width: f32) -> String {
    let mut lines: Vec<String> = Vec::new();
    for given in text.split('\n') {
        let mut line = String::new();
        for part in given.split(SEPARATOR) {
            if line.is_empty() {
                line = part.to_string();
                continue;
            }
            let longer = format!("{line}{SEPARATOR}{part}");
            if ui.measure(&longer, style, None).x <= max_width {
                line = longer;
            } else {
                lines.push(std::mem::replace(&mut line, part.to_string()));
            }
        }
        lines.push(line);
    }
    lines.join("\n")
}

/// Playfair Display for the menus (`Menu.uss`), Inter for the HUD and the results' tables.
#[derive(Clone, Copy, Debug)]
pub struct UiLook {
    pub serif: FontId,
    pub serif_bold: FontId,
    pub serif_italic: FontId,
    pub sans: FontId,
    pub sans_bold: FontId,
    /// None while it is not loaded, or where a file is missing: plain shapes are drawn.
    pub art: Option<crate::ui_art::UiArt>,
}

impl UiLook {
    pub fn load(fonts: &mut Fonts) -> Result<UiLook, FontError> {
        let dir = fonts_dir();
        let serif = dir.join("playfair_display.ttf");
        let sans = dir.join("inter.ttf");
        Ok(UiLook {
            serif: fonts.load(&serif, Some(400.0))?,
            serif_bold: fonts.load(&serif, Some(700.0))?,
            serif_italic: fonts.load(dir.join("playfair_display_italic.ttf"), Some(400.0))?,
            sans: fonts.load(&sans, Some(400.0))?,
            sans_bold: fonts.load(&sans, Some(700.0))?,
            art: None,
        })
    }

    pub fn context() -> Result<(UiContext, UiLook), FontError> {
        let mut fonts = Fonts::new();
        let look = UiLook::load(&mut fonts)?;
        Ok((UiContext::new(fonts), look))
    }

    /// `.hud`.
    pub fn hud(&self, size: f32, bold: bool) -> TextStyle {
        TextStyle::new(
            if bold { self.sans_bold } else { self.sans },
            size,
            Color::WHITE,
        )
        .shadow(0.0, 1.0, 3.0, Color::rgba_f(0, 0, 0, 0.85))
    }

    /// The HUD's headings: a place, a banner, the countdown.
    pub fn heading(&self, size: f32) -> TextStyle {
        TextStyle::new(self.serif_bold, size, PAPER).shadow(
            0.0,
            1.0,
            4.0,
            Color::rgba_f(0, 0, 0, 0.85),
        )
    }

    pub fn menu(&self, size: f32) -> TextStyle {
        TextStyle::new(self.serif, size, PAPER)
    }

    /// `.plate-title`.
    pub fn plate_title(&self) -> TextStyle {
        TextStyle::new(self.serif_bold, 30.0, PAPER)
    }

    /// `.choice-name`.
    pub fn choice_name(&self) -> TextStyle {
        TextStyle::new(self.serif, 19.0, PAPER.fade(0.65))
    }

    /// A menu's plate: lacquer in a brass moulding.
    pub fn plaque(&self, ui: &mut Ui, r: Rect) {
        const SHADOW: f32 = 12.0;
        match &self.art {
            Some(art) => ui.slice(r.inset(-SHADOW), &art.plaque, Color::WHITE),
            None => ui.panel(r, PLATE, GOLD, 2.0, 4.0),
        }
    }

    /// The ornament under a plate's title, `r`'s middle its line.
    pub fn rule(&self, ui: &mut Ui, r: Rect) {
        if let Some(art) = &self.art {
            let line = Rect::centered(r.center(), Vec2::new(r.w, 12.0));
            ui.image(line, art.rule, [0.0, 0.0, 1.0, 1.0], Color::WHITE);
        }
    }

    /// What is typed or chosen in, sunk into its plate.
    pub fn field(&self, ui: &mut Ui, r: Rect, border: Color) {
        match &self.art {
            Some(art) => {
                ui.rect(r.inset(1.0), FIELD, 4.0);
                ui.slice(r, &art.well, Color::WHITE);
                ui.slice(r, &art.enamel.rim, border);
            }
            None => ui.panel(r, FIELD, border, 1.0, 3.0),
        }
    }

    /// `.button`.
    pub fn button(&self, size: f32) -> ButtonStyle {
        ButtonStyle {
            text: TextStyle::new(self.serif, size, PAPER).align(shoal_ui::Align::Center),
            text_hover: LIT,
            fill: Color::rgb(62, 41, 24),
            fill_hover: Color::rgb(97, 63, 37),
            fill_held: Color::rgb(41, 27, 16),
            border: FIELD_BORDER,
            border_hover: GOLD,
            border_focus: FOCUS,
            border_width: 1.0,
            radius: 3.0,
            skin: self.art.map(|art| art.enamel),
        }
    }

    /// `.button-main`.
    pub fn button_main(&self) -> ButtonStyle {
        ButtonStyle {
            fill: BOOT,
            fill_hover: Color::rgb(170, 58, 46),
            border: GOLD,
            ..self.button(21.0)
        }
    }

    /// `.button-quiet`.
    pub fn button_quiet(&self) -> ButtonStyle {
        self.button(18.0)
    }

    pub fn button_off(&self, size: f32) -> ButtonStyle {
        let grey = Color::rgb(40, 34, 30);
        ButtonStyle {
            text: TextStyle::new(self.serif, size, PAPER.fade(0.4)).align(shoal_ui::Align::Center),
            text_hover: PAPER.fade(0.4),
            fill: grey,
            fill_hover: grey,
            fill_held: grey,
            border: FIELD_BORDER.fade(0.5),
            border_hover: FIELD_BORDER.fade(0.5),
            border_focus: FIELD_BORDER,
            ..self.button(size)
        }
    }

    /// `.toggle`.
    pub fn toggle(&self) -> ToggleStyle {
        ToggleStyle {
            box_size: 22.0,
            fill: FIELD,
            border: GOLD,
            border_hover: LIT,
            focus: FOCUS,
            check: PAPER,
            radius: 3.0,
            gap: 8.0,
            skin: self.art.map(|art| art.enamel),
            ..ToggleStyle::new(self.menu(19.0))
        }
    }

    /// `.setting-slider`.
    pub fn slider(&self) -> SliderStyle {
        SliderStyle {
            track: FIELD,
            track_border: FIELD_BORDER,
            fill: FIELD_BORDER,
            knob: GOLD,
            knob_border: FOCUS,
            focus: LIT,
            track_height: 6.0,
            knob_radius: 9.0,
            knob_turned: Some([KNOB_EDGE, KNOB_LIGHT, KNOB_DIMPLE]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_is_a_reference_height_high_down_to_a_least_scale() {
        assert_eq!(ui_scale([1920, 1080]), 1.0);
        assert_eq!(sized([1920, 1080], 100), 1.0);
        assert_eq!(sized([1600, 900], 100), ui_scale([1600, 900]));
        assert_eq!(sized([1920, 1080], 150), 1.5);
        assert_eq!(sized([3840, 2160], 130), 2.6);
        // A small window keeps room for the menus: 900 lines give 125 %, 720 none.
        assert_eq!(sized([1600, 900], 150), 1.25);
        assert_eq!(sized([1280, 720], 150), 1.0);
        assert_eq!(sized([1024, 768], 150), 0.8);
        assert_eq!(ui_scale([1280, 720]), MIN_SCALE);
        assert!((ui_scale([1600, 900]) * REFERENCE_HEIGHT - 900.0).abs() < 1e-3);
    }

    #[test]
    fn shell_colours_read_as_the_stylesheets() {
        // shell::match_hud::colours::STEEP is `.steep`'s rgb(255, 184, 51).
        assert_eq!(
            color(shell::match_hud::colours::STEEP),
            Color::rgb(255, 184, 51)
        );
    }

    #[test]
    fn the_fonts_load() {
        let (_, look) = UiLook::context().expect("assets/fonts");
        assert_ne!(look.serif, look.sans);
    }
}
