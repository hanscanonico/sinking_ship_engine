//! What is drawn over the frame (the shell's screens on `shoal_ui`): in a match, the HUD of
//! the tick shown and the knockout feed. The match thread makes their models (ADR 0007); this
//! only draws them. The UI's renderer is made on the first frame drawn, for the target's
//! format.

use crate::hud;
use crate::match_loop::Shown;
use crate::ui_look::{self, UiLook};
use shoal_render::OverlayTarget;
use shoal_ui::{UiContext, UiRenderer};

pub struct Overlay {
    ctx: UiContext,
    look: UiLook,
    gpu: Option<UiRenderer>,
}

impl Overlay {
    pub fn new() -> Self {
        let (ctx, look) = UiLook::context().unwrap_or_else(|e| panic!("the UI's fonts: {e:?}"));
        Self {
            ctx,
            look,
            gpu: None,
        }
    }

    /// The HUD and the feed of a match shown, over the frame.
    pub fn draw(&mut self, target: &mut OverlayTarget, shown: Option<&Shown>) {
        let size = [target.size.0, target.size.1];
        let mut ui = self
            .ctx
            .begin(size, ui_look::ui_scale(size), shoal_ui::Input::default());
        if let Some(shown) = shown {
            if let Some(model) = &shown.now.hud {
                hud::draw_hud(&mut ui, &self.look, model);
            }
            hud::draw_feed(&mut ui, &self.look, &shown.now.feed);
        }
        let list = ui.finish();
        let gpu = self
            .gpu
            .get_or_insert_with(|| UiRenderer::new(target.device, target.format));
        gpu.render(
            target.device,
            target.queue,
            target.encoder,
            target.view,
            &mut self.ctx,
            &list,
        );
    }
}
