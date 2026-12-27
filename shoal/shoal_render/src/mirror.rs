//! Flat mirrors' pictures (ADR 0189): the scene drawn again from the eye's image behind each glass.

use crate::Camera;
use bytemuck::{Pod, Zeroable};
use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_to_mat4;
use glam::{Mat4, Vec2, Vec3, Vec4};

/// Planes with a picture at once; one is drawn a frame, the first given most often.
pub const MIRRORS: usize = 4;
const FORMAT: wgpu::TextureFormat = crate::HDR_FORMAT;
/// A picture's most over the scene's size: glass no larger on the screen is drawn pixel for pixel.
const SCALE: f32 = 0.7;
/// A picture reaches this far past the sight's edge, for an eye turning while it is kept.
pub(crate) const PAST: (f32, f32) = (1.06, 1.25);
/// Pixels: no picture is smaller.
const LEAST: u32 = 8;
/// The first mirror is drawn but each so many frames, when another's turn comes.
const TURN: u64 = 4;
/// With no picture over this share of the scene's pixels, one is drawn every other frame.
pub(crate) const SMALL: f32 = 0.04;
/// Metres in front of the glass its picture starts: the glass and its backing are not in it.
const CLIP: f32 = 0.02;
/// How steeply depth falls with the metres past the glass; under the cosine of any view's corner.
const DEPTH_FALL: f32 = 0.3;
/// Metres: nearer its plane than this the eye's image is too close to draw from.
const EYE_LEAST: f32 = 0.05;
/// The glass's box on the screen is drawn this much wider, for a picture kept some frames.
const MARGIN: f32 = 1.1;
/// The sun's shadows are drawn for a ball this share of the reach wide, and so many metres more.
const SHADOWED: (f32, f32) = (0.75, 4.0);
/// Past a window: how far the ball's middle is, and its radius; further off the sun lights all.
const SHADOWED_PAST: (f32, f32) = (16.0, 24.0);
/// Its levels of detail chosen as for a picture this much smaller: a reflection is looked at less.
pub(crate) const DETAIL: f32 = 0.5;
/// What is narrower in the picture, in the screen's pixels, is left out of it.
pub(crate) const LEAST_SHOWN: f32 = 8.0;
/// Glass on a plane each drawn through a window of its own; more share the whole picture.
pub(crate) const WINDOWS: usize = 8;
/// Pixels a window is wider each way: the frame's jitter and the sampler's reach.
const WINDOW_PAD: f32 = 2.0;

/// How many pictures a frame draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pace {
    One,
    /// One every other frame.
    Halved,
    All,
}

/// What is smooth, on its plane and turned as `normal` shows the scene mirrored.
#[derive(Clone, Debug, PartialEq)]
pub struct Mirror {
    /// The same from frame to frame: its picture is kept by it.
    pub id: u64,
    pub point: Vec3,
    /// Out of the glass, into the room.
    pub normal: Vec3,
    /// Each glass on the plane, as a middle and half its diagonal: its picture holds them.
    pub glass: Vec<(Vec3, f32)>,
    /// Metres before the glass its picture reaches: its room and a little past its doors.
    pub reach: f32,
    /// For panes seen through (ADR 0564): their picture starts so many metres past them.
    pub through: Option<f32>,
}

/// The eye's image behind the glass, looking back through it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Behind {
    pub position: Vec3,
    pub view: Mat4,
    /// Its near plane laid on the glass, cut to the part of the eye's sight the glass is in.
    pub proj: Mat4,
    /// That part's middle and half size, in the eye's whole sight from -1 to 1.
    pub part: (Vec2, Vec2),
    /// Its picture's pixels: the part's on the screen, or the most a picture holds.
    pub size: (u32, u32),
    /// The plane its picture ends at, its normal toward the glass.
    pub far: Vec4,
    /// A ball holding what it shows: past the sun's shadows a room's far wall would be sunlit.
    pub shadowed: (Vec3, f32),
    /// Layers that throw no shadow in it: past a window, what is inside her shades nothing seen.
    pub shadeless: u32,
    /// Each glass's box in the picture, -1 to 1: nothing is drawn outside them; none: all of it.
    windows: ([(Vec2, Vec2); WINDOWS], usize),
}

impl Behind {
    /// The eye's whole sight in the picture's pixels, and where the picture starts in it.
    pub fn whole(&self) -> ((u32, u32), (f32, f32)) {
        let ((middle, half), size) = (self.part, self.size);
        let whole = Vec2::new(size.0 as f32, size.1 as f32) / half;
        let from = Vec2::new(middle.x - half.x + 1.0, 1.0 - middle.y - half.y) * 0.5 * whole;
        (
            (whole.x.ceil() as u32, whole.y.ceil() as u32),
            (from.x, from.y),
        )
    }

    fn windows(&self) -> &[(Vec2, Vec2)] {
        &self.windows.0[..self.windows.1]
    }

    /// Each window's four sides as planes of the world: what shows through it is inside all.
    pub fn sides(&self) -> Vec<[Vec4; 4]> {
        let vp = self.proj * self.view;
        let (x, y, w) = (vp.row(0), vp.row(1), vp.row(3));
        let unit = |p: Vec4| p / p.truncate().length().max(1e-20);
        (self.windows().iter())
            .map(|&(low, high)| [x - low.x * w, high.x * w - x, y - low.y * w, high.y * w - y])
            .map(|sides| sides.map(unit))
            .collect()
    }

    /// Each window in the picture's pixels, from its top left: x, y, width, height.
    pub fn rects(&self) -> Vec<[u32; 4]> {
        let size = Vec2::new(self.size.0 as f32, self.size.1 as f32);
        let pixels = |at: Vec2| (Vec2::new(at.x, -at.y) * 0.5 + 0.5) * size;
        (self.windows().iter())
            .map(|&(low, high)| {
                let (a, b) = (pixels(low), pixels(high));
                let from = (a.min(b) - WINDOW_PAD).floor().max(Vec2::ZERO);
                let to = (a.max(b) + WINDOW_PAD).ceil().min(size);
                let span = (to - from).max(Vec2::ONE);
                [from.x as u32, from.y as u32, span.x as u32, span.y as u32]
            })
            .collect()
    }
}

/// A glass in an eye's sight.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
    /// All of it behind the eye.
    Not,
    /// Reaching beside or behind the eye: its box is all of the sight.
    Wide,
    In(Vec2, Vec2),
}

fn across(v: Vec3, n: Vec3) -> Vec3 {
    v - 2.0 * v.dot(n) * n
}

/// Each glass in the sight of `vp`, by the square round it on its plane.
fn shown(mirror: &Mirror, n: Vec3, vp: Mat4) -> Vec<Shown> {
    let side = n.any_orthonormal_vector();
    let (a, b) = (side, n.cross(side));
    let glass = |&(middle, radius): &(Vec3, f32)| {
        let on = middle - n * (middle - mirror.point).dot(n);
        let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        let mut before = 0;
        for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let c = vp * (on + (a * i + b * j) * radius).extend(1.0);
            if c.w > 1e-3 {
                before += 1;
                let at = c.truncate().truncate() / c.w;
                low = low.min(at);
                high = high.max(at);
            }
        }
        match before {
            0 => Shown::Not,
            4 => Shown::In(low, high),
            _ => Shown::Wide,
        }
    };
    mirror.glass.iter().map(glass).collect()
}

/// The glass's box in the sight, -1 to 1 and `past` it; none where none of it shows.
fn boxed(shown: &[Shown], past: f32) -> Option<(Vec2, Vec2)> {
    let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for glass in shown {
        if let Shown::In(from, to) = *glass {
            low = low.min(from);
            high = high.max(to);
        }
    }
    // A corner beside or behind the eye, with others before it: all of its sight.
    let beside = shown.iter().any(|glass| !matches!(glass, Shown::In(..)));
    let before = shown.iter().any(|glass| *glass != Shown::Not);
    let (low, high) = match beside {
        true => (Vec2::splat(-past), Vec2::splat(past)),
        false => (low.max(Vec2::splat(-past)), high.min(Vec2::splat(past))),
    };
    let shows = low.max(Vec2::NEG_ONE).cmplt(high.min(Vec2::ONE)).all();
    (before && shows).then_some((low, high))
}

/// Each glass's box in a picture cut to `middle` and `half` of the sight; none: all of it.
fn windows(shown: &[Shown], (middle, half): (Vec2, Vec2)) -> ([(Vec2, Vec2); WINDOWS], usize) {
    let mut windows = ([(Vec2::ZERO, Vec2::ZERO); WINDOWS], 0);
    if shown.len() > WINDOWS {
        return windows;
    }
    for glass in shown {
        let Shown::In(low, high) = *glass else {
            windows.1 = 0;
            return windows;
        };
        let low = ((low - middle) / half).max(Vec2::NEG_ONE);
        let high = ((high - middle) / half).min(Vec2::ONE);
        if low.cmplt(high).all() {
            windows.0[windows.1] = (low, high);
            windows.1 += 1;
        }
    }
    windows
}

/// None with the eye behind the glass or in it, or none of its glass in sight.
pub(crate) fn behind(
    mirror: &Mirror,
    cam: &Camera,
    (aspect, past): (f32, f32),
    (scene, most): ((u32, u32), (u32, u32)),
) -> Option<Behind> {
    let n = mirror.normal.normalize_or_zero();
    let off = (cam.position - mirror.point).dot(n);
    if n == Vec3::ZERO || off < EYE_LEAST {
        return None;
    }
    // A proper camera, so faces keep their winding: its picture is the mirror's, left for right.
    let image = cam.position - 2.0 * off * n;
    let (position, view) = match mirror.through {
        Some(_) => (cam.position, cam.view()),
        None => (
            image,
            look_to_mat4(image, across(cam.forward(), n), across(cam.right_up().1, n)),
        ),
    };
    // Toward what it shows, from the glass.
    let to = if mirror.through.is_some() { -n } else { n };
    let world = to.extend(-to.dot(mirror.point) - mirror.through.unwrap_or(CLIP));
    let plane: Vec4 = view.inverse().transpose() * world;
    let mut proj = directx::perspective_infinite_reverse(cam.fov_y, aspect, cam.near);
    let shown = shown(mirror, n, proj * view);
    let (low, high) = boxed(&shown, past)?;
    let half = ((high - low) * 0.5 * MARGIN).min(Vec2::splat(past));
    let middle = ((low + high) * 0.5).clamp(half - past, past - half);
    let windows = windows(&shown, (middle, half));
    // As many pixels as the part has on the screen, so the picture is never finer than it.
    let side = |half: f32, scene: u32, most: u32| {
        ((half * scene as f32).ceil() as u32).clamp(LEAST.min(most), most)
    };
    let size = (side(half.x, scene.0, most.0), side(half.y, scene.1, most.1));
    // Lengyel's oblique near plane, for depth 1 at the near plane and 0 far off.
    let depth = Vec4::new(0.0, 0.0, -1.0, 0.0) - DEPTH_FALL * plane;
    let rows = [
        (proj.row(0) - middle.x * proj.row(3)) / half.x,
        (proj.row(1) - middle.y * proj.row(3)) / half.y,
        depth,
        proj.row(3),
    ];
    proj = Mat4::from_cols(rows[0], rows[1], rows[2], rows[3]).transpose();
    Some(Behind {
        position,
        view,
        proj,
        part: (middle, half),
        size,
        far: (-to).extend(to.dot(mirror.point) + mirror.reach),
        shadeless: mirror.through.map_or(0, |_| crate::LAYER_INSIDE),
        shadowed: match mirror.through {
            Some(_) => (mirror.point + to * SHADOWED_PAST.0, SHADOWED_PAST.1),
            None => (
                cam.position + n * (mirror.reach * 0.5 - off),
                mirror.reach * SHADOWED.0 + SHADOWED.1,
            ),
        },
        windows,
    })
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MirrorU {
    view_proj: [[f32; 4]; 4],
    /// Its normal, and minus its normal's dot with a point of it.
    plane: [f32; 4],
    /// x: 1 with a picture drawn; yz: the share of the texture it fills; w: 1 for a window's.
    on: [f32; 4],
}

/// Where the uniform says which slot's picture is being drawn, after the slots.
const NOW: u64 = (std::mem::size_of::<MirrorU>() * MIRRORS) as u64;

#[derive(Clone, Copy, Default)]
struct Slot {
    id: Option<u64>,
    /// The one its picture was drawn by, and its pixels.
    picture: Option<(Mat4, (u32, u32))>,
    drawn: u64,
}

/// Which picture is whose, and when each was drawn.
#[derive(Default)]
pub(crate) struct Slots {
    slots: [Slot; MIRRORS],
    turn: u64,
    /// Pictures drawn since it was made.
    pub pictures: u64,
}

impl Slots {
    /// Each id its slot, kept from frame to frame; then which to draw now, as (mirror, slot).
    pub fn plan(&mut self, ids: &[u64], seen: &[bool], pace: Pace) -> Vec<(usize, usize)> {
        self.turn += 1;
        let wanted = &ids[..ids.len().min(MIRRORS)];
        for slot in &mut self.slots {
            if slot.id.is_some_and(|id| !wanted.contains(&id)) {
                *slot = Slot::default();
            }
        }
        let mut of = Vec::with_capacity(wanted.len());
        for &id in wanted {
            let held = self.slots.iter().position(|s| s.id == Some(id));
            let slot = held.or_else(|| self.slots.iter().position(|s| s.id.is_none()));
            let slot = slot.expect("as many slots as mirrors wanted");
            self.slots[slot].id = Some(id);
            of.push(slot);
        }
        let in_sight = |k: &usize| seen.get(*k).copied().unwrap_or(false);
        let mut order: Vec<usize> = (0..of.len()).filter(in_sight).collect();
        let slots = &self.slots;
        let new = |k: usize| slots[of[k]].picture.is_none();
        // Halved, the frames between draw none, and a turn is two of those that draw.
        let (rests, turns) = match pace {
            Pace::Halved => (self.turn % 2 == 1, TURN * 2),
            _ => (false, TURN),
        };
        // One a frame: a glass never drawn, else the first, but each turn the longest kept.
        let turn = self.turn.is_multiple_of(turns) || order.first().is_some_and(|&k| k != 0);
        order.sort_by_key(|&k| {
            let late = if k == 0 { !turn } else { turn };
            (!new(k), !late, slots[of[k]].drawn, k)
        });
        let count = match pace {
            Pace::All => order.len(),
            _ if rests && !order.first().is_some_and(|&k| new(k)) => 0,
            _ => 1,
        };
        order.truncate(count);
        if pace == Pace::All {
            order.sort_unstable();
        }
        order.into_iter().map(|k| (k, of[k])).collect()
    }

    pub fn kept(&mut self, slot: usize, view_proj: Mat4, size: (u32, u32)) {
        self.slots[slot].picture = Some((view_proj, size));
        self.slots[slot].drawn = self.turn;
        self.pictures += 1;
    }

    /// The slot of `id`, the eye its picture was drawn by and its pixels.
    fn drawn(&self, id: u64) -> Option<(usize, Mat4, (u32, u32))> {
        let slot = self.slots.iter().position(|s| s.id == Some(id))?;
        let (view_proj, size) = self.slots[slot].picture?;
        Some((slot, view_proj, size))
    }
}

pub(crate) struct MirrorGpu {
    pub mirrors: Vec<Mirror>,
    pub slots: Slots,
    pub size: (u32, u32),
    drawn: wgpu::Texture,
    pub drawn_view: wgpu::TextureView,
    /// Copies: the passes that draw a picture bind the pictures they read.
    seen: wgpu::Texture,
    pub seen_view: wgpu::TextureView,
    pub depth_view: wgpu::TextureView,
    pub mask_view: wgpu::TextureView,
    pub normal_view: wgpu::TextureView,
    pub velocity_view: wgpu::TextureView,
    pub uniform: wgpu::Buffer,
    /// Writes the far depth over a window: all else of a picture stays at the nearest.
    opens: wgpu::RenderPipeline,
}

struct Sized {
    drawn: wgpu::Texture,
    seen: wgpu::Texture,
    depth_view: wgpu::TextureView,
    mask_view: wgpu::TextureView,
    normal_view: wgpu::TextureView,
    velocity_view: wgpu::TextureView,
}

fn sized(device: &wgpu::Device, (width, height): (u32, u32)) -> Sized {
    let texture = |label, format, usage, layers| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let target = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let view = |label, format| texture(label, format, target, 1).create_view(&Default::default());
    Sized {
        drawn: texture(
            "mirror drawn",
            FORMAT,
            target | wgpu::TextureUsages::COPY_SRC,
            1,
        ),
        seen: texture(
            "mirrors",
            FORMAT,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            MIRRORS as u32,
        ),
        depth_view: view("mirror depth", crate::DEPTH_FORMAT),
        mask_view: view("mirror sea mask", crate::SEA_MASK_FORMAT),
        normal_view: view("mirror normals", crate::screen::NORMAL_FORMAT),
        velocity_view: view("mirror velocity", crate::taa::VELOCITY_FORMAT),
    }
}

fn pictures(seen: &wgpu::Texture) -> wgpu::TextureView {
    seen.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// A picture's size for a scene's.
pub(crate) fn picture_size(scene: (u32, u32)) -> (u32, u32) {
    let side = |s: u32| ((s as f32 * SCALE).round() as u32).max(1);
    (side(scene.0), side(scene.1))
}

impl MirrorGpu {
    pub fn new(device: &wgpu::Device, scene: (u32, u32)) -> Self {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mirrors"),
            size: NOW + 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let size = picture_size(scene);
        let s = sized(device, size);
        let opens = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mirror windows"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &crate::shader(device, "mirror windows", "fullscreen"),
                entry_point: Some("vs_full"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });
        Self {
            opens,
            mirrors: Vec::new(),
            slots: Slots::default(),
            size,
            drawn_view: s.drawn.create_view(&Default::default()),
            seen_view: pictures(&s.seen),
            drawn: s.drawn,
            seen: s.seen,
            depth_view: s.depth_view,
            mask_view: s.mask_view,
            normal_view: s.normal_view,
            velocity_view: s.velocity_view,
            uniform,
        }
    }

    /// Its pictures too, at the next `resize`: glass seen in glass shows the last one drawn.
    pub fn forget(&mut self, queue: &wgpu::Queue) {
        self.size = (0, 0);
        queue.write_buffer(&self.uniform, 0, &[0; NOW as usize + 16]);
    }

    /// The frame's bind group is to be remade after it.
    pub fn resize(&mut self, device: &wgpu::Device, scene: (u32, u32)) {
        let size = picture_size(scene);
        if size == self.size {
            return;
        }
        let s = sized(device, size);
        self.size = size;
        self.slots = Slots {
            pictures: self.slots.pictures,
            ..Default::default()
        };
        self.drawn_view = s.drawn.create_view(&Default::default());
        self.seen_view = pictures(&s.seen);
        self.drawn = s.drawn;
        self.seen = s.seen;
        self.depth_view = s.depth_view;
        self.mask_view = s.mask_view;
        self.normal_view = s.normal_view;
        self.velocity_view = s.velocity_view;
    }

    /// The picture's depth shut (the nearest) but for `rects`, opened to the farthest.
    pub fn open(&self, enc: &mut wgpu::CommandEncoder, rects: &[[u32; 4]], size: (u32, u32)) {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("mirror windows"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.opens);
        pass.set_viewport(0.0, 0.0, size.0 as f32, size.1 as f32, 0.0, 1.0);
        for &[x, y, w, h] in rects {
            pass.set_scissor_rect(x, y, w.min(size.0 - x), h.min(size.1 - y));
            pass.draw(0..3, 0..1);
        }
    }

    /// The drawn picture, `size` from the targets' corner, kept as `slot`'s; drawn by `view_proj`.
    pub fn keep(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        slot: usize,
        view_proj: Mat4,
        size: (u32, u32),
    ) {
        enc.copy_texture_to_texture(
            self.drawn.as_image_copy(),
            wgpu::TexelCopyTextureInfo {
                texture: &self.seen,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: slot as u32,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
        );
        self.slots.kept(slot, view_proj, size);
    }

    /// Each slot's plane as it lies now and the eye its picture was drawn by; `seen` as `plan`'s.
    pub fn write(&self, queue: &wgpu::Queue, seen: &[bool], pictured: bool) {
        let mut u = [MirrorU::zeroed(); MIRRORS];
        for (k, m) in self.mirrors.iter().take(MIRRORS).enumerate() {
            let (Some((slot, view_proj, size)), Some(true)) = (self.slots.drawn(m.id), seen.get(k))
            else {
                continue;
            };
            let n = m.normal.normalize_or_zero();
            u[slot] = MirrorU {
                view_proj: view_proj.to_cols_array_2d(),
                plane: n.extend(-n.dot(m.point)).into(),
                on: [
                    1.0,
                    size.0 as f32 / self.size.0 as f32,
                    size.1 as f32 / self.size.1 as f32,
                    f32::from(m.through.is_some()),
                ],
            };
        }
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&u));
        let now = [0.0, f32::from(!pictured), 0.0, 0.0];
        queue.write_buffer(&self.uniform, NOW, bytemuck::cast_slice(&now));
    }

    /// The passes after it draw `slot`'s picture: glass with none of its own takes of its last.
    pub fn drawing(&self, queue: &wgpu::Queue, slot: usize) {
        let now = [slot as f32 + 1.0, 0.0, 0.0, 0.0];
        queue.write_buffer(&self.uniform, NOW, bytemuck::cast_slice(&now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cull::Frustum;

    const WIDE: f32 = 16.0 / 9.0;
    /// A scene's size and the most a picture holds of it.
    const SIZES: ((u32, u32), (u32, u32)) = ((1920, 1080), (1344, 756));

    fn wall() -> (Mirror, Camera) {
        let point = Vec3::new(0.0, 1.5, -3.0);
        let mirror = Mirror {
            id: 7,
            point,
            normal: Vec3::Z,
            glass: vec![(point, 0.75)],
            reach: 12.0,
            through: None,
        };
        let cam = Camera::look_at(Vec3::new(0.8, 1.6, 0.0), Vec3::new(-0.2, 1.4, -3.0));
        (mirror, cam)
    }

    fn ndc(m: Mat4, p: Vec3) -> Vec3 {
        let c = m * p.extend(1.0);
        c.truncate() / c.w
    }

    /// Where the eye's whole sight has a point of the picture.
    fn whole(eye: &Behind, p: Vec3) -> Vec3 {
        let at = ndc(eye.proj * eye.view, p);
        let (middle, half) = eye.part;
        (at.truncate() * half + middle).extend(at.z)
    }

    #[test]
    fn a_windows_picture_is_the_eyes_own_of_what_lies_past_its_panes() {
        let (mut pane, cam) = wall();
        pane.through = Some(0.4);
        pane.reach = 100.0;
        let own = cam.proj(WIDE) * cam.view();
        let eye = behind(&pane, &cam, (WIDE, 1.0), SIZES).expect("in front of it");
        assert_eq!(eye.position, cam.position);
        let sees = Frustum::new(&(eye.proj * eye.view), true)
            .cut(Some(eye.far))
            .through(eye.sides());
        for (at, seen) in [
            (Vec3::new(-0.4, 1.4, -6.0), true),
            (Vec3::new(-6.0, 1.0, -40.0), true),
            (Vec3::new(0.2, 1.5, -2.0), false),
            (Vec3::new(-0.1, 1.45, -3.2), false),
            (Vec3::new(-20.0, 1.4, -110.0), false),
        ] {
            assert_eq!(sees.sees(at.extend(0.05)), seen, "{at}");
            if !seen {
                continue;
            }
            let (a, b) = (ndc(own, at), whole(&eye, at));
            assert!((a - b).truncate().abs().max_element() < 1e-4, "{a} {b}");
            assert!((0.0..=1.0).contains(&b.z), "{at}: {}", b.z);
        }
        let without = Camera::look_at(Vec3::new(0.0, 1.5, -5.0), Vec3::new(0.0, 1.5, 0.0));
        assert!(behind(&pane, &without, (WIDE, 1.0), SIZES).is_none());
    }

    #[test]
    fn a_point_of_the_glass_lies_where_the_eye_sees_it_left_for_right() {
        let (mirror, cam) = wall();
        let own = cam.proj(WIDE) * cam.view();
        let eye = behind(&mirror, &cam, (WIDE, 1.0), SIZES).expect("in front of it");
        for at in [
            Vec3::new(0.0, 1.5, -3.0),
            Vec3::new(-0.7, 1.9, -3.0),
            Vec3::new(0.6, 1.1, -3.0),
        ] {
            let (a, b) = (ndc(own, at), whole(&eye, at));
            assert!(
                (a.x + b.x).abs() < 1e-4 && (a.y - b.y).abs() < 1e-4,
                "{a} {b}"
            );
        }
    }

    #[test]
    fn what_stands_before_the_glass_is_drawn_where_its_image_is_seen() {
        let (mirror, cam) = wall();
        let eye = behind(&mirror, &cam, (WIDE, 1.0), SIZES).expect("in front of it");
        let own = cam.proj(WIDE) * cam.view();
        let thing = Vec3::new(-0.4, 1.2, -1.0);
        let image = thing - 2.0 * (thing - mirror.point).dot(mirror.normal) * mirror.normal;
        let (a, b) = (ndc(own, image), whole(&eye, thing));
        assert!(
            (a.x + b.x).abs() < 1e-4 && (a.y - b.y).abs() < 1e-4,
            "{a} {b}"
        );
        assert!(b.z > 0.0 && b.z < 1.0, "in its depth: {}", b.z);
    }

    #[test]
    fn what_lies_behind_the_glass_is_cut_and_nearer_is_nearer() {
        let (mirror, cam) = wall();
        let eye = behind(&mirror, &cam, (WIDE, 1.0), SIZES).expect("in front of it");
        let vp = eye.proj * eye.view;
        let frustum = Frustum::new(&vp, true);
        assert!(
            !frustum.sees(Vec4::new(0.0, 1.5, -4.0, 0.5)),
            "the next room"
        );
        assert!(frustum.sees(Vec4::new(0.0, 1.5, -1.0, 0.5)), "this room");
        let ends = Frustum::new(&vp, true).cut(Some(eye.far));
        assert!(ends.sees(Vec4::new(0.0, 1.5, 8.0, 0.5)), "in its reach");
        assert!(!ends.sees(Vec4::new(0.0, 1.5, 10.0, 0.5)), "past its reach");
        assert!(
            ends.sees(Vec4::new(0.0, 1.5, 10.0, 2.0)),
            "standing into it"
        );
        assert!(ndc(vp, Vec3::new(0.0, 1.5, -3.5)).z > 1.0);
        let near = ndc(vp, Vec3::new(0.0, 1.5, -2.5)).z;
        let far = ndc(vp, Vec3::new(0.0, 1.5, 6.0)).z;
        assert!(near < 1.0 && far > 0.0 && near > far, "{near} {far}");
    }

    #[test]
    fn the_picture_is_cut_to_the_glass_holds_all_of_it_and_is_as_fine_as_the_screen() {
        let (mirror, cam) = wall();
        let eye = behind(&mirror, &cam, (WIDE, 1.0), SIZES).expect("in front of it");
        let (_, half) = eye.part;
        assert!(half.x < 0.6 && half.y < 0.8, "a part of the sight: {half}");
        let vp = eye.proj * eye.view;
        for (i, j) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
            let at = ndc(vp, mirror.point + Vec3::new(i, j, 0.0));
            assert!(at.x.abs() <= 1.0 && at.y.abs() <= 1.0, "{at}");
        }
        let (scene, most) = SIZES;
        let (w, h) = eye.size;
        assert!(w < most.0 && h < most.1, "less than a whole picture");
        assert!((w as f32 - half.x * scene.0 as f32).abs() <= 1.0, "{w}");
        assert!((h as f32 - half.y * scene.1 as f32).abs() <= 1.0, "{h}");
        let ((whole_w, whole_h), (x, y)) = eye.whole();
        assert!(whole_w.abs_diff(scene.0) <= 4 && whole_h.abs_diff(scene.1) <= 4);
        assert!(x + w as f32 <= whole_w as f32 + 1.0 && y + h as f32 <= whole_h as f32 + 1.0);
        // Up against the glass it fills the sight: the most a picture holds, coarser.
        let close = Camera::look_at(Vec3::new(0.0, 1.5, -2.6), mirror.point);
        let eye = behind(&mirror, &close, (WIDE, 1.0), SIZES).expect("in front of it");
        assert_eq!(eye.size, most);
        // Its glass over the sight's edge: a kept picture holds some of what an eye turns to.
        let turned = Camera::look_at(cam.position, cam.position + Vec3::new(2.2, 0.0, -3.0));
        let reach = |past: f32| {
            let eye = behind(&mirror, &turned, (WIDE, past), SIZES).expect("at its edge");
            eye.part.0.x.abs() + eye.part.1.x
        };
        assert!(
            reach(1.0) <= 1.0001 && reach(1.25) > 1.05,
            "{}",
            reach(1.25)
        );
    }

    #[test]
    fn only_what_shows_through_a_glass_is_drawn() {
        let (mut mirror, cam) = wall();
        let other = mirror.point + Vec3::new(-4.0, 0.0, 0.0);
        mirror.glass.push((other, 0.75));
        let eye = behind(&mirror, &cam, (WIDE, 1.0), SIZES).expect("in front of it");
        let (sides, rects) = (eye.sides(), eye.rects());
        assert_eq!((sides.len(), rects.len()), (2, 2), "a window a glass");
        let vp = eye.proj * eye.view;
        let through = Frustum::new(&vp, true).through(sides);
        let whole = Frustum::new(&vp, true);
        // Seen from the image behind the wall: a thing on the line through a glass, and one between.
        let on_line = |glass: Vec3, far: f32| {
            let from = eye.position;
            (from + (glass - from) * far).extend(0.2)
        };
        for glass in [mirror.point, other] {
            assert!(through.sees(on_line(glass, 2.0)), "through its glass");
        }
        let between = on_line((mirror.point + other) * 0.5, 2.0);
        assert!(
            whole.sees(between) && !through.sees(between),
            "the wall between"
        );
        // The picture's pixels: each glass's own corner of it, the wall between left shut.
        let (w, h) = eye.size;
        let area: u32 = rects.iter().map(|r| r[2] * r[3]).sum();
        assert!(area * 2 < w * h, "{area} of {}", w * h);
        for (k, glass) in [mirror.point, other].into_iter().enumerate() {
            let at = ndc(vp, glass);
            let px = ((at.x * 0.5 + 0.5) * w as f32, (0.5 - at.y * 0.5) * h as f32);
            let [x, y, rw, rh] = rects[k];
            let inside = px.0 >= x as f32
                && px.0 <= (x + rw) as f32
                && px.1 >= y as f32
                && px.1 <= (y + rh) as f32;
            assert!(inside, "{px:?} in {:?}", rects[k]);
        }
        // More glass than windows, or one reaching beside the eye: the whole picture.
        for k in 0..WINDOWS {
            mirror
                .glass
                .push((mirror.point + Vec3::Y * 0.01 * k as f32, 0.75));
        }
        let many = behind(&mirror, &cam, (WIDE, 1.0), SIZES).expect("in front of it");
        assert!(many.sides().is_empty() && many.rects().is_empty());
    }

    #[test]
    fn no_picture_from_behind_the_glass_or_with_it_out_of_sight() {
        let (mirror, mut cam) = wall();
        cam.position.z = -3.5;
        assert!(behind(&mirror, &cam, (1.0, 1.0), SIZES).is_none());
        cam.position.z = -2.99;
        assert!(
            behind(&mirror, &cam, (1.0, 1.0), SIZES).is_none(),
            "in the glass"
        );
        let away = Camera::look_at(Vec3::new(0.8, 1.6, 0.0), Vec3::new(0.8, 1.6, 3.0));
        assert!(
            behind(&mirror, &away, (1.0, 1.0), SIZES).is_none(),
            "behind it"
        );
    }

    #[test]
    fn one_mirror_is_drawn_a_frame_the_first_most_often_a_new_one_at_once() {
        let mut slots = Slots::default();
        let mut frame = |ids: &[u64], seen: &[bool], pace: Pace| -> Vec<u64> {
            let drawn = slots.plan(ids, seen, pace);
            for &(_, slot) in &drawn {
                slots.kept(slot, Mat4::IDENTITY, (8, 8));
            }
            drawn.iter().map(|&(k, _)| ids[k]).collect()
        };
        let all = [true; 3];
        let mut drawn = Vec::new();
        for _ in 0..11 {
            drawn.extend(frame(&[1, 2, 3], &all, Pace::One));
        }
        assert_eq!(
            drawn,
            [1, 2, 3, 2, 1, 1, 1, 3, 1, 1, 1],
            "new first, then turns"
        );
        assert_eq!(frame(&[1, 2, 3], &[true, false, true], Pace::One), [3]);
        assert_eq!(frame(&[1, 4, 3], &all, Pace::One), [4], "a new one at once");
        assert_eq!(frame(&[3, 1, 4], &[false, true, true], Pace::One).len(), 1);
        assert_eq!(
            frame(&[3, 1, 4], &all, Pace::All),
            [3, 1, 4],
            "a still: all"
        );
        let mut halved = Vec::new();
        for _ in 0..16 {
            halved.push(frame(&[3, 1, 4], &all, Pace::Halved));
        }
        let none = Vec::<u64>::new();
        for pair in halved.windows(2) {
            assert!(
                pair[0].is_empty() != pair[1].is_empty(),
                "every other frame"
            );
        }
        let drawn = halved.concat();
        let first = drawn.iter().filter(|&&id| id == 3).count();
        assert_eq!((drawn.len(), first), (8, 6), "the rest in turn: {drawn:?}");
        assert_eq!(
            frame(&[3, 1, 9], &all, Pace::Halved),
            [9],
            "a new one at once"
        );
        assert_eq!(frame(&[], &[], Pace::One), none);
    }
}
