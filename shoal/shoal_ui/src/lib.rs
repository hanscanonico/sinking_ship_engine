//! Immediate-mode 2D UI over the tonemapped frame: logical pixels, y down, straight-alpha sRGB.
//! ```ignore
//! let mut fonts = Fonts::new();
//! let serif = fonts.load("assets/fonts/playfair_display.ttf", Some(700.0))?;
//! let mut ctx = UiContext::new(fonts);
//! let mut gpu = UiRenderer::new(&device, renderer.output_format());
//! // each frame
//! let mut ui = ctx.begin([w, h], dpi_scale, input);
//! ui.panel(Rect::new(64.0, 64.0, 460.0, 300.0), fill, gold, 2.0, 4.0);
//! if ui.button("play", rect, "Play", &style).clicked { /* … */ }
//! let list = ui.finish();
//! renderer.render_with(&items, &cam, &light, |o| gpu.render(o.device, o.queue, o.encoder, o.view, &mut ctx, &list));
//! ```

pub mod atlas;
pub mod draw;
pub mod font;
pub mod geom;
pub mod glyphs;
mod gpu;
pub mod memory;
pub mod mips;
pub mod soft;
pub mod text;
mod ui;
pub mod widgets;

pub use draw::{DrawCmd, DrawList, ImageId, UiVertex};
pub use font::{FontError, FontId, Fonts, LineMetrics};
pub use geom::{Color, Rect};
pub use gpu::UiRenderer;
pub use memory::{Id, Input, Nav};
pub use text::{Align, TextLayout, TextOutline, TextShadow, TextStyle, VAlign};
pub use ui::{Label, Skin, Slice, Ui, UiContext, ATLAS_MAX_SIZE, ATLAS_SIZE};
pub use widgets::{
    ButtonStyle, Column, ListResponse, ListStyle, Response, SliderStyle, ToggleStyle,
};

pub use glam::Vec2;

/// Beside a shipped game's executable, else the repository's.
pub fn fonts_dir() -> std::path::PathBuf {
    shoal_paths::find(
        "assets/fonts",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts"),
    )
}
