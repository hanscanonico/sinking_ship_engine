//! Shoal's 2D UI: text, panels, images and menu widgets, built immediate-mode each frame and
//! drawn over the tonemapped frame.
//!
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
//!
//! - Coordinates are logical pixels, y down; `scale` is physical pixels per logical one.
//! - Colours are sRGB with straight alpha ([`Color`]); the shader blends premultiplied in
//!   linear light onto an sRGB target, so blending is gamma-correct.
//! - Text is rasterized (ab_glyph) at its exact physical size into an on-demand glyph atlas
//!   (see [`atlas`]), with ¼-pixel horizontal positioning, GPOS kerning, and CPU-made blurred
//!   and dilated variants for shadows and outlines.
//! - Everything is quads in one vertex buffer; a new draw starts only when the bound image
//!   changes. Clipping is per vertex, so it never splits a draw.

pub mod atlas;
pub mod draw;
pub mod font;
pub mod geom;
pub mod glyphs;
mod gpu;
pub mod soft;
pub mod text;
mod ui;
pub mod widgets;

pub use draw::{DrawCmd, DrawList, ImageId, UiVertex};
pub use font::{FontError, FontId, Fonts, LineMetrics};
pub use geom::{Color, Rect};
pub use gpu::UiRenderer;
pub use text::{Align, TextLayout, TextOutline, TextShadow, TextStyle, VAlign};
pub use ui::{Label, Ui, UiContext, ATLAS_MAX_SIZE, ATLAS_SIZE};
pub use widgets::{
    ButtonStyle, Column, Id, Input, ListResponse, ListStyle, Nav, Response, SliderStyle,
    ToggleStyle,
};

pub use glam::Vec2;

/// The `assets/fonts` folder: beside a shipped game's executable, else the repository's.
pub fn fonts_dir() -> std::path::PathBuf {
    shoal_paths::find(
        "assets/fonts",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts"),
    )
}
