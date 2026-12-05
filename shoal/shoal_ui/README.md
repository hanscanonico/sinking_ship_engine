# shoal_ui

Immediate-mode 2D UI for Shoal: text, panels, images and menu widgets, built each frame and
drawn **after tonemapping, onto the output** (sRGB target, premultiplied alpha, blended in
linear light). No dependency on `shoal_app`, winit or `game/*`; input comes in as a plain
struct.

## See the demo

One GPU process at a time (ADR 0001): run this only when nothing else holds the GPU.

```sh
cargo run -p shoal_ui --example hud
```

It writes `captures/ui_menu.png` (the Unity port's main menu, plus a settings plate showing
the slider, toggle and list) and `captures/ui_hud.png` (the match HUD mid-match with fake
data, over a solid background), both 1920 × 1080, through `Renderer::capture_with`. Options:

```sh
cargo run -p shoal_ui --example hud -- captures 1.5        # DPI scale 1.5: 2880 × 1620
cargo run -p shoal_ui --example hud -- captures 1 --sky    # the HUD over the renderer's sky and sea
cargo run -p shoal_ui --example hud -- captures 1 --cpu    # no GPU: a software copy of the shader, *_cpu.png
```

`--cpu` draws the very same draw lists with `examples/hud/soft.rs`, a CPU transcription of
`src/ui.wgsl`; the GPU captures should match those images to within a level or two per channel
(sampling and rounding). A difference is a GPU-side bug.

## Use

```rust
use shoal_ui::*;

// Once.
let mut fonts = Fonts::new();
let serif = fonts.load(fonts_dir().join("playfair_display.ttf"), Some(400.0))?;
let serif_bold = fonts.load(fonts_dir().join("playfair_display.ttf"), Some(700.0))?; // variable font, pinned
let mut ctx = UiContext::new(fonts);
let mut gpu = UiRenderer::new(&renderer.ctx.device, renderer.output_format());
let flag = gpu.add_image_rgba8(&renderer.ctx.device, &renderer.ctx.queue, w, h, &rgba, true);

// Each frame.
let input = Input { mouse: Some(Vec2::new(mx, my)), mouse_down, nav: Nav { down: key_down_pressed, activate: enter_pressed, ..Nav::default() } };
let mut ui = ctx.begin([width_px, height_px], dpi_scale, input);
ui.panel(Rect::new(64.0, 600.0, 460.0, 400.0), Color::rgb(34, 37, 43), Color::rgb(184, 145, 58), 2.0, 4.0);
ui.text(Vec2::new(92.0, 622.0), "Play vs bots", &TextStyle::new(serif_bold, 30.0, Color::WHITE));
if ui.button("play", Rect::new(92.0, 900.0, 130.0, 46.0), "Play", &style).clicked { start(); }
ui.slider("volume", rect, &mut volume, 0.0, 1.0, 0.05, &SliderStyle::default());
ui.image(rect, flag, [0.0, 0.0, 1.0, 1.0], Color::WHITE);
let list = ui.finish();

renderer.render_with(&items, &cam, &light, |o| {
    gpu.render(o.device, o.queue, o.encoder, o.view, &mut ctx, &list);
});
```

### Drawing (logical pixels, y down; `scale` = physical per logical)

| Call | Draws |
| --- | --- |
| `rect(r, color, radius)`, `rect_border(r, color, radius, width)`, `panel(r, fill, border, width, radius)` | Filled / outlined rounded boxes (border inside the box, as CSS) |
| `circle(c, r, color)`, `ring(c, r, width, color)`, `line(a, b, width, color)`, `polyline(points, width, color, closed)` | Round-capped strokes (the HUD's dials and crosshair) |
| `image(r, id, uv, tint)`, `image_rounded(…, radius)`, `nine_slice(r, id, image_size, border_px, border_scale, tint)` | Images uploaded with `UiRenderer::add_image_rgba8` |
| `text(pos, s, style)`, `text_in(rect, s, style, valign)`, `draw_layout(pos, &layout, style)` | Text; `text_in` wraps to the rect's width and aligns in it |
| `measure(s, style, max_width)`, `layout(s, style, max_width)` | Size / glyph positions without drawing (also on `UiContext`) |
| `push_clip(r)` / `pop_clip()` / `clip(r, \|ui\| …)` | Nested clip rects (intersected) |
| `set_layer(z)` / `layer(z, \|ui\| …)` | Z order: higher layers over lower; same layer keeps call order |

`TextStyle`: font, size (em, CSS `font-size`), colour, `align`, `line_height` multiplier,
`letter_spacing`, `tabular_digits` (every digit the widest's advance: clocks do not jitter),
`shadow(x, y, blur, color)` (CSS `text-shadow`), `outline(width, color)`.

### Widgets

`button`, `slider`, `toggle`, `list` (a scrolling pick-list), each returning a `Response`
(`hovered`, `held`, `clicked`, `focused`, `changed`); `interact(id, rect, focusable)` for your
own. `Column` stacks rows. Ids are names (`"play"`) or `Id::new(name).with(i)` in loops.

- Mouse: a click is press and release over the same widget; a press that starts on nothing
  lights nothing until it is released.
- Keys/pad (`Nav`, presses this frame): up/down move focus through every focusable widget in
  last frame's draw order (wrapping); `activate` clicks the focused one; left/right step a
  focused slider; a focused list takes up/down until its first/last row, then focus moves on.
  `back` is only reported. Focus is drawn after key navigation, not after a click.
  `UiContext::set_focus` picks the first widget when a menu opens.

## How it works

- **Text** — `ab_glyph` (pure Rust) outlines, rasterized at the exact physical size on
  demand, with ¼-pixel horizontal positioning, the baseline on whole pixels; variable fonts
  pinned to a `wght` (Playfair Display and Inter ship as variable fonts; that is how "bold"
  works). Kerning from GPOS pair-adjustment lookups (`ttf-parser`; format 1 and 2), falling
  back to `kern`. Shadows and outlines are CPU-made variants of each glyph (Gaussian blur,
  anti-aliased dilation) cached in the atlas like any glyph and drawn under the fill.
- **Why coverage rasterization, not SDF**: the HUD is mostly 13–24 px text, where
  per-size hinting-free coverage at the real size is visibly crisper than any SDF; the huge
  sizes (the 84 px wordmark, a 96 px countdown) are just bigger atlas entries, rasterized at
  the size they are drawn so they stay sharp too. The costs: each size/weight/effect is its own
  entry (a few hundred KB of atlas for a full menu + HUD) and text cannot scale smoothly in an
  animation without re-rasterizing — not needed by this game's UI.
- **Atlas** — one R8 page, shelf-packed, 1024² growing to 4096²; past that, the least recently
  used shelf that nothing drew this frame is emptied and reused. Only changed rows are copied to
  the GPU.
- **Batching** — every quad goes into one vertex buffer and one index buffer; rounded boxes,
  rings and capsules are signed-distance shapes in the fragment shader, glyphs sample the
  atlas, and clipping is per vertex, so a frame is **one draw** unless images change (an image
  draw takes shapes and text along). Layers are sorted at `finish()`.
- **Colour** — `Color` is sRGB + straight alpha as stylesheets write it; the vertex shader
  converts to linear and premultiplies; the target is the renderer's sRGB output format, so
  blending is gamma-correct. (On a non-sRGB target the shader encodes itself.)
- **Renderer hook** — `Renderer::render_with` / `capture_with` take a closure that gets an
  `OverlayTarget { device, queue, encoder, view, format, size }` after tonemapping;
  `render`/`capture` are those with an empty closure.

## Tests (no GPU)

`cargo test -p shoal_ui`: atlas packing, growth and LRU eviction; blur and dilation; font
metrics, GPOS kerning, bold vs regular, wrapping, hyphen and newline breaks, alignment,
tabular digits, letter spacing; exact vertices for a known rect; one draw for a menu frame,
one more per image; clip nesting and culling; layer order; nine-slice; pixel-snapped,
atlas-reusing text; shadow/outline order; button, slider, toggle and list state machines and
keyboard focus; the demo's menu and HUD (on screen, one draw, clicks and keys); and the WGSL
validated by naga with its inputs matched to the vertex layout.

## Not done yet

- No shaping beyond kerning (no ligatures, no right-to-left, no complex scripts); no
  fallback font for glyphs a font lacks (they draw as its `.notdef`).
- No text input field, dropdown popup, tooltip or scroll-bar dragging (lists scroll to
  follow the selection only).
- The glyph atlas is one page: an atlas full of glyphs all drawn in the same frame drops
  the extra glyphs that frame.
- Images have no mipmaps (drawn near their size, as UI images are).
