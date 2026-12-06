//! What the depth prepass works each pixel's motion from (ADR 0037, `shaders/motion.wgsl`):
//! this frame's and last frame's unjittered view-projections, and each instance's model last
//! frame. An item is known again by its place in the frame's list when the list holds the same
//! meshes and materials in the same order as last frame's (a hash of them, as the batch order's
//! cache keeps); otherwise last frame is taken to be this one and nothing moves for a frame.

use bytemuck::{Pod, Zeroable};
use glam::Mat4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MotionU {
    view_proj: [[f32; 4]; 4],
    prev_view_proj: [[f32; 4]; 4],
}

pub(crate) struct MotionGpu {
    pub uniform: wgpu::Buffer,
    /// Each instance's model last frame, by instance index (the instance buffer's capacity).
    pub prev_models: wgpu::Buffer,
    capacity: u64,
    /// The blue noise tile the shadows turn their discs by (noise.rs).
    pub noise_view: wgpu::TextureView,
    /// Last frame's unjittered view-projection, once a frame is drawn.
    prev_view_proj: Option<Mat4>,
    /// Last frame's list: the hash of its meshes and materials, and each item's model.
    items_hash: u64,
    models: Vec<[[f32; 4]; 4]>,
}

/// The model each item had last frame, by its place in this frame's list: last frame's where
/// the lists are the same (`same`), else its own.
pub(crate) fn prev_model(
    same: bool,
    last: &[[[f32; 4]; 4]],
    now: [[f32; 4]; 4],
    i: usize,
) -> [[f32; 4]; 4] {
    if same {
        last[i]
    } else {
        now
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
            items_hash: 0,
            models: Vec::new(),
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

    /// Grown with the instance buffer (the frame's bind group is made again after).
    pub fn grow(&mut self, device: &wgpu::Device, capacity: u64) {
        if capacity > self.capacity {
            self.capacity = capacity;
            self.prev_models = Self::models_buffer(device, capacity);
        }
    }

    /// A frame's view-projection, unjittered: written with last frame's (its own on the first
    /// frame, or after `forget`), which is returned, and kept as the next frame's last.
    pub fn write_camera(&mut self, queue: &wgpu::Queue, view_proj: Mat4) -> Mat4 {
        let prev = self.prev_view_proj.unwrap_or(view_proj);
        let u = MotionU {
            view_proj: view_proj.to_cols_array_2d(),
            prev_view_proj: prev.to_cols_array_2d(),
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        self.prev_view_proj = Some(view_proj);
        prev
    }

    /// Nothing moved before the next frame: a cut, or a jump of the eye.
    pub fn forget(&mut self) {
        self.prev_view_proj = None;
        self.models.clear();
    }

    /// Whether this frame's list (`hash` of its meshes and materials, `len` items) is last
    /// frame's.
    pub fn same_items(&self, hash: u64, len: usize) -> bool {
        self.items_hash == hash && self.models.len() == len
    }

    /// Last frame's models by place in the list.
    pub fn last_models(&self) -> &[[[f32; 4]; 4]] {
        &self.models
    }

    /// This frame's list kept as the next frame's last.
    pub fn keep_items(&mut self, hash: u64, models: Vec<[[f32; 4]; 4]>) {
        self.items_hash = hash;
        self.models = models;
    }

    /// Last frame's models of the instances `first..`, written where the instances are.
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

    #[test]
    fn a_new_list_has_no_motion_and_a_known_one_has_its_items() {
        let a = Mat4::from_translation(Vec3::X).to_cols_array_2d();
        let b = Mat4::from_translation(Vec3::Y).to_cols_array_2d();
        assert_eq!(prev_model(false, &[], a, 0), a);
        assert_eq!(prev_model(true, &[b], a, 0), b);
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
