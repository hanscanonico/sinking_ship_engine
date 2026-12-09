//! The game's UI look: its typefaces and colours (the Unity game's `Menu.uss`,
//! `MatchHud.uss` and `MatchResults.uss`), shared by [`crate::hud`] and [`crate::menus`].
//!
//! Every screen is laid out on the Unity panel's reference of 1080 logical pixels high
//! (`MatchHud.asset`: scale with screen size, match height), so a 1600 × 900 window draws
//! the same layout as a 1920 × 1080 one at five sixths the size. Below that the scale stops
//! at [`MIN_SCALE`], so the HUD's smallest words stay readable in a 1280 × 720 window (the
//! layout is anchored to the screen's edges and middle, and takes the room). Start each
//! frame with `ctx.begin(size, ui_scale(size), input)`.

use shoal_ui::{
    fonts_dir, ButtonStyle, Color, FontError, FontId, Fonts, ListStyle, SliderStyle, TextStyle,
    ToggleStyle, UiContext,
};

/// The reference height every screen is laid out on, in logical pixels.
pub const REFERENCE_HEIGHT: f32 = 1080.0;

/// The least scale: 15 px words never under 11 physical pixels.
pub const MIN_SCALE: f32 = 0.75;

/// Physical pixels per logical one for a frame of `size` physical pixels: the screen is
/// [`REFERENCE_HEIGHT`] logical pixels high, but never drawn smaller than [`MIN_SCALE`].
pub fn ui_scale(size: [u32; 2]) -> f32 {
    (size[1] as f32 / REFERENCE_HEIGHT).max(MIN_SCALE)
}

// ---- Menu.uss ----

/// The menus' paper white.
pub const PAPER: Color = Color::rgb(233, 228, 214);
/// The plates' gold trim.
pub const GOLD: Color = Color::rgb(184, 145, 58);
/// The boot-top red: the main button, the tab underline.
pub const BOOT: Color = Color::rgb(142, 43, 34);
/// The plates' fill.
pub const PLATE: Color = Color::rgb(34, 37, 43);
/// A field's fill.
pub const FIELD: Color = Color::rgb(52, 36, 24);
/// A field's border.
pub const FIELD_BORDER: Color = Color::rgb(120, 94, 38);
/// The tagline's and the fold's sand.
pub const SAND: Color = Color::rgb(222, 203, 160);
/// A lit word: hover.
pub const LIT: Color = Color::rgb(255, 230, 170);
/// A focused border.
pub const FOCUS: Color = Color::rgb(222, 196, 130);
/// The problem line's amber.
pub const AMBER: Color = Color::rgb(255, 184, 51);
/// The problem line while her sinking is worked out.
pub const WORKING: Color = Color::rgb(190, 200, 212);

// ---- MatchHud.uss / MatchResults.uss ----

/// The HUD's dim plates.
pub const HUD_PLATE: Color = Color::rgba(15, 23, 33, 140);
/// The results' grey: headings, the seed, the hint.
pub const MUTED: Color = Color::rgb(150, 162, 176);
/// The local seat's row.
pub const LOCAL: Color = Color::rgb(255, 217, 77);
/// The warning red: chips, a low height.
pub const WARN: Color = Color::rgb(255, 64, 51);

/// A colour the shell hands over as RGBA floats 0…1 (its `colours`, a feed line's ink),
/// as the Unity game's `Color` reads it on a panel: sRGB.
pub fn color(c: [f32; 4]) -> Color {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color::rgba(byte(c[0]), byte(c[1]), byte(c[2]), byte(c[3]))
}

/// The separator the shell's hints join their parts with ("WASD move  ·  Space jump").
pub const SEPARATOR: &str = "  ·  ";

/// A hint of parts joined by [`SEPARATOR`] broken into lines no wider than `max_width`
/// between whole parts, so no line starts or ends on a separator; its own line breaks kept.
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

/// The game's typefaces, loaded once: Playfair Display for the menus (`Menu.uss`'s
/// `-unity-font`), Inter for the HUD and the results (the panel's default sans).
#[derive(Clone, Copy, Debug)]
pub struct UiLook {
    /// Playfair Display, regular.
    pub serif: FontId,
    /// Playfair Display, bold.
    pub serif_bold: FontId,
    /// Playfair Display, italic.
    pub serif_italic: FontId,
    /// Inter, regular.
    pub sans: FontId,
    /// Inter, bold.
    pub sans_bold: FontId,
}

impl UiLook {
    /// The typefaces from `assets/fonts`.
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
        })
    }

    /// A UI context with the typefaces loaded, and the look naming them.
    pub fn context() -> Result<(UiContext, UiLook), FontError> {
        let mut fonts = Fonts::new();
        let look = UiLook::load(&mut fonts)?;
        Ok((UiContext::new(fonts), look))
    }

    /// The HUD's words: white, with `.hud`'s shadow.
    pub fn hud(&self, size: f32, bold: bool) -> TextStyle {
        TextStyle::new(
            if bold { self.sans_bold } else { self.sans },
            size,
            Color::WHITE,
        )
        .shadow(0.0, 1.0, 3.0, Color::rgba_f(0, 0, 0, 0.85))
    }

    /// The menus' words, paper on the plate.
    pub fn menu(&self, size: f32) -> TextStyle {
        TextStyle::new(self.serif, size, PAPER)
    }

    /// A plate's title (`.plate-title`).
    pub fn plate_title(&self) -> TextStyle {
        TextStyle::new(self.serif_bold, 30.0, PAPER)
    }

    /// A choice's name (`.choice-name`).
    pub fn choice_name(&self) -> TextStyle {
        TextStyle::new(self.serif, 19.0, PAPER.fade(0.65))
    }

    /// `.button`, at a size.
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
        }
    }

    /// `.button-main`: boot red, gold-rimmed.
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

    /// A button that cannot be pressed now.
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

    /// The results' `.button` (`MatchResults.uss`): steel blue, no border.
    pub fn results_button(&self, enabled: bool) -> ButtonStyle {
        let text = TextStyle::new(self.sans, 20.0, Color::WHITE).align(shoal_ui::Align::Center);
        if enabled {
            ButtonStyle {
                text,
                text_hover: Color::WHITE,
                fill: Color::rgb(46, 74, 104),
                fill_hover: Color::rgb(66, 104, 142),
                fill_held: Color::rgb(36, 58, 82),
                border: Color::TRANSPARENT,
                border_hover: Color::TRANSPARENT,
                border_focus: Color::rgb(160, 190, 220),
                border_width: 2.0,
                radius: 4.0,
            }
        } else {
            let fill = Color::rgb(40, 50, 60);
            let grey = Color::rgb(140, 150, 160);
            ButtonStyle {
                text: text.color(grey),
                text_hover: grey,
                fill,
                fill_hover: fill,
                fill_held: fill,
                border: Color::TRANSPARENT,
                border_hover: Color::TRANSPARENT,
                border_focus: Color::rgb(90, 100, 110),
                border_width: 2.0,
                radius: 4.0,
            }
        }
    }

    /// `.toggle`: a gold-rimmed box on the field's brown.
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
        }
    }

    /// A list of rows (the dropdowns' popup look).
    // No menu has a dropdown yet.
    #[allow(dead_code)]
    pub fn list(&self) -> ListStyle {
        ListStyle {
            row_height: 28.0,
            fill: PLATE,
            row_selected: Color::rgb(97, 63, 37),
            text_selected: LIT,
            border: GOLD,
            focus: FOCUS,
            ..ListStyle::new(self.menu(17.0))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_is_a_reference_height_high_down_to_a_least_scale() {
        assert_eq!(ui_scale([1920, 1080]), 1.0);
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
