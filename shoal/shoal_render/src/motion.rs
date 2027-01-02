//! Motion vectors' inputs (ADR 0037): a thing's last model is its own though others come and go.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec4};

pub(crate) type Model = [[f32; 4]; 4];

/// The place of what was nowhere in last frame's order.
pub(crate) const NEW: u32 = u32::MAX;
/// Metres a thing may have gone in a frame and still be the same one.
const REACH: f32 = 1.5;
/// Of one mesh and material, at most as many as are told apart by where they were.
const FEW: usize = 64;
const PLACES_PER_JOB: usize = 4096;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MotionU {
    view_proj: [[f32; 4]; 4],
    prev_view_proj: [[f32; 4]; 4],
    sea_went: [f32; 4],
}

pub(crate) struct MotionGpu {
    pub uniform: wgpu::Buffer,
    /// By instance index, as many as the instance buffer holds.
    pub prev_models: wgpu::Buffer,
    capacity: u64,
    /// The shadows turn their discs by it.
    pub noise_view: wgpu::TextureView,
    /// Unjittered.
    prev_view_proj: Option<Mat4>,
    /// How far the sea had gone by.
    sea_gone: Option<Vec2>,
    /// Last frame's list hash and length; its models the renderer keeps.
    items: Option<(u64, usize)>,
}

/// Last frame's at the place it had in that order, else its own.
pub(crate) fn prev_model(last: &[Model], now: Model, place: u32) -> Model {
    last.get(place as usize).copied().unwrap_or(now)
}

fn apart(one: &Model, other: &Model) -> f32 {
    let along = |axis: usize| one[3][axis] - other[3][axis];
    along(0).hypot(along(1)).hypot(along(2))
}

/// None on the first frame, or where it jumped (a replay sought, a new match).
fn went_by(before: Option<Vec2>, gone: Vec2) -> Vec2 {
    let went = gone - before.unwrap_or(gone);
    if went.length() < REACH {
        went
    } else {
        Vec2::ZERO
    }
}

/// Each place's in last frame's order where the lists differ: names (material, mesh) rise in both.
pub(crate) fn places_before(
    jobs: &shoal_jobs::JobPool,
    (names, models): (&[u32], &[Model]),
    last: (&[u32], &[Model]),
    before: &mut Vec<u32>,
) {
    before.clear();
    before.resize(names.len(), NEW);
    jobs.scope(|s| {
        let (mut from, mut rest) = (0, &mut before[..]);
        while from < names.len() {
            // Cut between two runs of a name.
            let cut = (from + PLACES_PER_JOB).min(names.len());
            let name = names[cut - 1];
            let to = cut + names[cut..].iter().take_while(|n| **n == name).count();
            let (stretch, after) = std::mem::take(&mut rest).split_at_mut(to - from);
            let these = (&names[from..to], &models[from..to]);
            s.spawn(move |_| stretch_before(these, last, stretch));
            (from, rest) = (to, after);
        }
    });
}

fn stretch_before(
    (names, models): (&[u32], &[Model]),
    (last_names, last_models): (&[u32], &[Model]),
    before: &mut [u32],
) {
    let (mut first, mut from) = (0, last_names.partition_point(|n| *n < names[0]));
    for run in names.chunk_by(|a, b| a == b) {
        let is_before = |name: &&u32| **name < run[0];
        from += last_names[from..].iter().take_while(is_before).count();
        let is_same = |name: &&u32| **name == run[0];
        let many = last_names[from..].iter().take_while(is_same).count();
        let places = before[first..].iter_mut().zip(&models[first..]);
        for (k, (before, model)) in places.take(run.len()).enumerate() {
            let far = |place: usize| apart(model, &last_models[place]);
            *before = if many == run.len() && far(from + k) < REACH {
                (from + k) as u32
            } else if many > FEW {
                NEW
            } else {
                let near = (from..from + many).min_by(|&a, &b| far(a).total_cmp(&far(b)));
                near.filter(|&place| far(place) < REACH)
                    .map_or(NEW, |place| place as u32)
            };
        }
        first += run.len();
    }
}

impl MotionGpu {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, capacity: u64) -> Self {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("motion"),
            size: std::mem::size_of::<MotionU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        MotionGpu {
            uniform,
            prev_models: Self::models_buffer(device, capacity),
            capacity,
            noise_view: crate::noise::blue_noise_view(device, queue),
            prev_view_proj: None,
            sea_gone: None,
            items: None,
        }
    }

    fn models_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("last models"),
            size: capacity.max(1) * 64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// The frame's bind group must be made again after.
    pub fn grow(&mut self, device: &wgpu::Device, capacity: u64) {
        if capacity > self.capacity {
            self.capacity = capacity;
            self.prev_models = Self::models_buffer(device, capacity);
        }
    }

    /// Unjittered; returns last frame's (its own on the first frame, or after `forget`).
    pub fn write_camera(&mut self, queue: &wgpu::Queue, view_proj: Mat4, sea_went: Vec4) -> Mat4 {
        let prev = self.prev_view_proj.unwrap_or(view_proj);
        let u = MotionU {
            view_proj: view_proj.to_cols_array_2d(),
            prev_view_proj: prev.to_cols_array_2d(),
            sea_went: sea_went.to_array(),
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        self.prev_view_proj = Some(view_proj);
        prev
    }

    /// Metres it went by since the last frame.
    pub fn sea_went(&mut self, gone: Vec2) -> Vec2 {
        went_by(self.sea_gone.replace(gone), gone)
    }

    /// Nothing moved before the next frame: a cut, or a jump of the eye.
    pub fn forget(&mut self) {
        self.prev_view_proj = None;
        self.sea_gone = None;
        self.items = None;
    }

    pub fn knows_items(&self) -> bool {
        self.items.is_some()
    }

    pub fn same_items(&self, hash: u64, len: usize) -> bool {
        self.items == Some((hash, len))
    }

    pub fn keep_items(&mut self, hash: u64, len: usize) {
        self.items = Some((hash, len));
    }

    /// The first `count` models' staging memory; none for none.
    pub fn first_models(
        &self,
        queue: &wgpu::Queue,
        count: usize,
    ) -> Option<wgpu::QueueWriteBufferView> {
        let size = wgpu::BufferSize::new((count * size_of::<Model>()) as u64)?;
        queue.write_buffer_with(&self.prev_models, 0, size)
    }

    pub fn write_models(&self, queue: &wgpu::Queue, first: usize, models: &[[[f32; 4]; 4]]) {
        if !models.is_empty() {
            queue.write_buffer(
                &self.prev_models,
                (first * 64) as u64,
                bytemuck::cast_slice(models),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::taa::velocity_uv;
    use glam::Vec3;

    fn at(x: f32) -> Model {
        Mat4::from_translation(Vec3::X * x).to_cols_array_2d()
    }

    #[test]
    fn the_uniform_matches_the_wgsl_layout() {
        use std::mem::offset_of;
        let src = crate::wgsl::source("ocean");
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("ocean: {}", e.emit_to_string(&src)));
        let (_, ty) = (module.types.iter())
            .find(|(_, t)| t.name.as_deref() == Some("Motion"))
            .expect("struct Motion");
        assert_eq!(
            ty.inner.size(module.to_ctx()) as usize,
            std::mem::size_of::<MotionU>()
        );
        let naga::TypeInner::Struct { members, .. } = &ty.inner else {
            panic!("Motion is a struct");
        };
        let rust = [
            ("view_proj", offset_of!(MotionU, view_proj)),
            ("prev_view_proj", offset_of!(MotionU, prev_view_proj)),
            ("sea_went", offset_of!(MotionU, sea_went)),
        ];
        assert_eq!(members.len(), rust.len(), "a member on one side only");
        for (m, (name, offset)) in members.iter().zip(rust) {
            assert_eq!(m.name.as_deref(), Some(name));
            assert_eq!(m.offset as usize, offset, "{name}");
        }
    }

    #[test]
    fn what_is_new_has_no_motion_and_what_is_known_has_its_own() {
        assert_eq!(prev_model(&[at(2.0)], at(1.0), NEW), at(1.0));
        assert_eq!(prev_model(&[at(2.0)], at(1.0), 0), at(2.0));
    }

    #[test]
    fn the_sea_goes_by_a_step_at_a_time_and_never_by_a_jump() {
        let at = Vec2::new(40.0, -3.0);
        assert_eq!(went_by(None, at), Vec2::ZERO);
        let step = Vec2::new(0.1, -0.02);
        assert!((went_by(Some(at), at + step) - step).length() < 1e-4);
        assert_eq!(went_by(Some(at), Vec2::ZERO), Vec2::ZERO);
    }

    #[test]
    fn a_thing_keeps_its_motion_while_others_come_and_go() {
        // A berg (5), lumps of its ice (7), a crowd of rivets (9) and what is seen no more (3).
        let rivets = |count: usize| (0..count).map(|k| (9, 100.0 + k as f32 * 0.1));
        let of = |things: Vec<(u32, f32)>| -> (Vec<u32>, Vec<Model>) {
            things.into_iter().map(|(name, x)| (name, at(x))).unzip()
        };
        let known = [(3, 0.0), (5, 10.0), (7, 20.0), (7, 24.0), (7, 28.0)];
        let last = of(known.into_iter().chain(rivets(70)).collect());
        let known = [(5, 9.8), (7, 23.9), (7, 27.9), (8, 50.0), (9, 100.0)];
        let now = of(known.into_iter().chain(rivets(70)).collect());
        let jobs = shoal_jobs::JobPool::new(2);
        let mut before = Vec::new();
        places_before(&jobs, (&now.0, &now.1), (&last.0, &last.1), &mut before);
        assert_eq!(before[..5], [1, 3, 4, NEW, NEW]);
        assert!(before[5..].iter().all(|&place| place == NEW));
        // As many as there were, but not the same ones: none leaps across to another's place.
        let now = of(vec![(5, 9.8), (7, 23.9), (7, 27.9), (7, 40.0)]);
        places_before(&jobs, (&now.0, &now.1), (&last.0, &last.1), &mut before);
        assert_eq!(before, [1, 3, 4, NEW]);
        places_before(&jobs, (&now.0, &now.1), (&[], &[]), &mut before);
        assert_eq!(before, [NEW; 4]);
    }

    #[test]
    fn an_item_moving_under_a_still_camera_moves_by_its_own_motion() {
        // A box 5 m ahead steps 0.2 m right: its point's history lies to its left.
        let cam = crate::Camera::look_at(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 1.0, -5.0));
        let vp = cam.proj(16.0 / 9.0) * cam.view();
        let here = Vec3::new(0.3, 0.2, 0.1);
        let was = Mat4::from_translation(Vec3::new(0.0, 1.0, -5.0));
        let now = Mat4::from_translation(Vec3::new(0.2, 1.0, -5.0));
        let v = velocity_uv(
            vp,
            vp,
            now.transform_point3(here),
            was.transform_point3(here),
        );
        assert!(v.x < -1e-3 && v.y.abs() < 1e-4, "{v:?}");
    }
}
