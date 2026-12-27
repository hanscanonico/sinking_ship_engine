# 0066 — The game's looks behind a material extension; the sea's dry boxes and the hull afloat named as Shoal's

Status: accepted (2026-12-09); revised by 0563 (told the height)

Summary: The game's looks behind a material extension (her livery moved to the client); the sea's dry boxes and the hull afloat named as Shoal's

Changes: revises 0038 (the livery the game's, its block apart from the material's uniform), 0061 (a file the caller's extension replaces), 0063 (`RendererConfig::material_extension`), 0017 (`DryHold` named `DryBox`)

## Context

A review of the engine boundary found the game's concepts baked into Shoal. `shoal_render`
shipped her livery (ADR 0038): Roman draft marks, a block font, "her port of registry", the
free functions `code`, `roman` and `glyph_bits` at its crate root, and a `Band` of its own that
the client translated `drawing::livery::Band` into. Every material's uniform carried the
livery's 56 vec4s (896 of its 1104 bytes) though only her shell's two paints use them.
`DryHold` was "a box of her hull", `HullAfloat` "her ship space". The rule (CLAUDE.md) is that
engine crates never depend on game crates; the engine should not know a ship either.

## Decision

1. **A material extension** (`shoal_render::MaterialExtension`), given in
   `RendererConfig::material_extension`: WGSL that defines
   `fn material_extension(p, fw, hand, upright, own, o: ptr<function, Plated>)`, and the number
   of vec4s of the block each material may carry for it (`MaterialDesc::extension`).
   - **Put in by the imports of ADR 0061.** `material_extension.wgsl` is an engine file that
     plating imports; its default binds one vec4 and lays nothing. A renderer made with an
     extension puts in its place `#import plated`, the binding
     `@group(1) @binding(5) var<uniform> mat_ext: array<vec4<f32>, N>` at the extension's size,
     and the caller's text, which may `#import` the engine's files (`common`, `material`,
     `plated`) and must not reuse their names. Only pbr, clear and skin_pbr (the modules that
     lay plating) are put together with it; the others are as before.
   - **Opaque.** The renderer binds a material's block at group 1 binding 5, cut or padded with
     zeros to the extension's size, and reads none of it. A material with no block binds the
     renderer's one buffer of zeros and has a flag of 0 in its uniform (`Material.extension.x`,
     the one vec4 added), and plating calls the hook on a uniform branch only where the flag is
     1. `update_material` writes the block again, or makes or drops its buffer (and the bind
     group) when one is given or taken away. With no extension, blocks are dropped.
   - **Where the hook runs**: where plating is laid, after it, with plating's paint in metres,
     a pixel's span, the face's hand and uprightness and the plate's own random share; it may
     change anything of `Plated` (its paint, finish, glow, grime, slope). It is not a hook for
     every material: nothing else of the game needs one, and plating's inputs are what an
     extension over a painted surface reads.
2. **Her livery is the game's** (`game/client/src/livery.rs`, `livery.wgsl`). The WGSL is the
   engine's livery.wgsl with `mat.livery[k]` read as `mat_ext[k]` and `livery_over` named
   `material_extension`: the same arithmetic in the same order. The block is packed straight
   from `drawing::livery::ShipLivery` (`livery::block`; `livery::light` sets the ports' lit
   share each frame), so there is one `Band`, one `Row`, one `Lettered`, one `Draft`: the
   drawing's. Checked bit for bit against the old `Livery::packed` for every ship of
   `data/ships`, unlit and lit, before the engine's was removed; only `[1].w`, the old flag
   nothing reads now, is 0 where it was 1. The client makes the renderer with it in its dev
   and release configs alike (`dev::renderer_config`), and its noop test validates it put
   together with the engine's modules.
   - **Why the client.** `game/drawing` is engine-free and has no wgpu (its dependencies are
     bytemuck, glam and sim); the livery's WGSL reads the renderer's `Plated` and `mat`, and its
     block is the renderer's layout, so it belongs beside the one game crate that speaks to the
     renderer. A crate of its own for one module and one shader would add a link and no
     boundary.
3. **Sizes.** A material's uniform is 14 vec4s (224 bytes), from 69 (1104). Her shell's two
   materials carry a 56-vec4 block (896 bytes) each, and the renderer one of zeros.
4. **The sea's dry boxes** (ADR 0017) are generic and are named so: `DryBox`, `set_dry_boxes`,
   `MAX_DRY_BOXES`, `FrameStats::dropped.dry_boxes`; in ocean.wgsl `DryBoxU`, `dry_boxes`,
   `in_dry_box`. A box the sea may be held off in where `LAYER_NO_SEA` is the nearest surface,
   whatever drew it. The client still cuts them from her hull (`dry.rs`).
5. **The hull afloat stays in Shoal, one hull.** `HullAfloat` is not game logic: it is a hull's
   plan by stations (half-breadth, sheer, keel), its motion and the heights the sea stood at on
   it, which the sea's foam skirt and the wet band of `Wet::sea` read. A hull meeting an FFT
   sea is an engine's concern, as Unity's water decals and foam generators were HDRP's; it
   names no ship, and its docs now say "the hull", not "her". It stays one hull: `Wet::sea`
   does not say which hull an item belongs to, and the skirt would loop per hull for every
   pixel of the sea, for a game that floats one ship. N hulls would take an item's hull index
   and per-hull arrays in the contact uniform; left for when a second hull is drawn. It does
   not fit behind the material hook: the sea reads it, not a material.
6. **Ice stays in Shoal** (ADR 0031, 0049): snow, glaze and light through ice are a material
   model, as skin, hair and cloth are (ADR 0039); no iceberg is named in it.

## Pixels

The shaders' arithmetic is unchanged: the livery's statements are the same text, reading the
same values from another binding; the flag that skips it is 1 exactly where the livery's was.
What the compiler sees differs: one more uniform binding in group 1, the material's cbuffer
without its livery array and the block a cbuffer of its own, so the HLSL's registers and DXC's
DXIL differ (ADR 0061 item 4 measured byte-identical DXIL; this change cannot). A difference in
pixels would come from DXC fusing or ordering the same floating-point operations differently
around the new loads, in `material_extension` (the livery) on her shell.

## Evaluated, not done

- **A storage buffer of every block, indexed from the material's uniform**: one binding for all,
  but a buffer to grow and every bind group made again when it does, and the block read through
  a storage path where the livery read a uniform before. A uniform per block is what the
  material's own uniform already is.
- **The flag in the caller's block** (`[1].w`, as the livery had it): the engine could not skip
  the hook for a material with none, and every caller would reserve a lane.
- **Several extensions, or one per material kind**: the game has one; a second would need an id
  in the flag and a switch in the hook's place.
