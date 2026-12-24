//! The camera and the sun's shadow cascades fitted to it.

use glam::camera::rh::{proj::directx, view::look_to_mat4};
use glam::{Mat4, Vec3, Vec4Swizzles};

/// Infinite reverse-Z projection: depth 1 near, 0 at infinity.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub position: Vec3,
    /// Radians round +Y; 0 looks down -Z.
    pub yaw: f32,
    /// Radians up from the horizon.
    pub pitch: f32,
    /// Radians about the look; positive leans its top to the left.
    pub roll: f32,
    pub fov_y: f32,
    pub near: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 1.7, 5.0),
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov_y: 70f32.to_radians(),
            near: 0.05,
        }
    }
}

impl Camera {
    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(-sy * cp, sp, -cy * cp)
    }

    pub fn look_at(position: Vec3, target: Vec3) -> Self {
        let d = (target - position).normalize();
        Self {
            position,
            yaw: (-d.x).atan2(-d.z),
            pitch: d.y.asin(),
            ..Self::default()
        }
    }

    /// Right and up, square to the look and rolled.
    pub fn right_up(&self) -> (Vec3, Vec3) {
        let forward = self.forward();
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(forward);
        let (s, c) = self.roll.sin_cos();
        (right * c + up * s, up * c - right * s)
    }

    pub fn view(&self) -> Mat4 {
        if self.roll == 0.0 {
            return look_to_mat4(self.position, self.forward(), Vec3::Y);
        }
        look_to_mat4(self.position, self.forward(), self.right_up().1)
    }

    pub fn proj(&self, aspect: f32) -> Mat4 {
        directx::perspective_infinite_reverse(self.fov_y, aspect, self.near)
    }
}

/// Practical split scheme (log/uniform blend) over `[near, far]`.
pub fn cascade_splits(near: f32, far: f32, count: usize, lambda: f32) -> Vec<f32> {
    (1..=count)
        .map(|i| {
            let p = i as f32 / count as f32;
            let log = near * (far / near).powf(p);
            let uni = near + (far - near) * p;
            lambda * log + (1.0 - lambda) * uni
        })
        .collect()
}

/// Snapped to texels so it never shimmers; 0..1 depth, though the main pass is reverse-Z.
pub fn cascade_matrix(cam: &Camera, aspect: f32, n: f32, f: f32, sun_dir: Vec3, size: u32) -> Mat4 {
    let view_inv = cam.view().inverse();
    let ty = (cam.fov_y * 0.5).tan();
    let tx = ty * aspect;
    let mut corners = [Vec3::ZERO; 8];
    for (k, &d) in [n, f].iter().enumerate() {
        for (j, (sx, sy)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .enumerate()
        {
            let p = glam::Vec4::new(sx * tx * d, sy * ty * d, -d, 1.0);
            corners[k * 4 + j] = (view_inv * p).xyz();
        }
    }
    let centre = corners.iter().fold(Vec3::ZERO, |a, &c| a + c) / 8.0;
    let radius = corners
        .iter()
        .map(|c| (*c - centre).length())
        .fold(0.0f32, f32::max);
    sphere_shadow_matrix(centre, radius, sun_dir, size)
}

/// Snapped to texels, reaching up the light to catch tall casters.
pub fn sphere_shadow_matrix(centre: Vec3, radius: f32, sun_dir: Vec3, size: u32) -> Mat4 {
    let radius = (radius * 16.0).ceil() / 16.0;
    let l = sun_dir.normalize();
    let up = if l.y.abs() > 0.99 { Vec3::X } else { Vec3::Y };
    let light_view = look_to_mat4(Vec3::ZERO, -l, up);
    let texel = 2.0 * radius / size as f32;
    let mut c_ls = light_view.transform_point3(centre);
    c_ls.x = (c_ls.x / texel).floor() * texel;
    c_ls.y = (c_ls.y / texel).floor() * texel;
    let depth_range = radius * 2.0 + 400.0; // reach tall masts and funnels upwind of the slice
    let proj = directx::orthographic(
        c_ls.x - radius,
        c_ls.x + radius,
        c_ls.y - radius,
        c_ls.y + radius,
        -c_ls.z - depth_range * 0.5 - 200.0,
        -c_ls.z + radius,
    );
    proj * light_view
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A number of `shaders/shadows.wgsl`'s.
    fn shadows(name: &str) -> f32 {
        let src = crate::wgsl::source("shadows");
        let from = src
            .split_once(&format!("const {name}: f32 = "))
            .expect(name);
        let value = from.1.split_once(';').expect(name).0;
        value.parse().expect(name)
    }

    /// An afternoon's sun on a wall under a deck 10 cm thick; the last cascade's texels are 23 cm.
    #[test]
    fn the_sun_lights_no_line_under_a_thin_deck() {
        let up = 38f32.to_radians();
        let sun = Vec3::new(0.0, up.sin(), up.cos());
        let through = 0.1 / sun.y;
        let cam = Camera::default();
        let splits = cascade_splits(cam.near, crate::SHADOW_DISTANCE, crate::CASCADES, 0.75);
        let mut near = cam.near;
        for &far in &splits[..crate::CASCADES - 1] {
            let m = cascade_matrix(&cam, 16.0 / 9.0, near, far, sun, crate::SHADOW_SIZE);
            let texel = crate::lod::cascade_texel(&m, crate::SHADOW_SIZE);
            let depth = 1.0 / m.row(2).truncate().length();
            let held_off = |turned: f32| {
                let cos = (up.cos() * turned.cos()).max(0.05);
                let sin = (1.0 - cos * cos).sqrt();
                let slope = (sin / cos).min(shadows("SUN_MOST_SLOPE"));
                let lean =
                    (shadows("SUN_SLOPE_BIAS") * slope * texel).min(shadows("SUN_MOST_LEAN"));
                let out = shadows("SUN_NORMAL_OFFSET") * sin * cos * texel;
                shadows("SUN_CONSTANT_BIAS") * texel + lean + out
            };
            let caster = crate::pipelines::SUN_CASTER_MOST * depth;
            let angles = (0..=8).map(|step| held_off(step as f32 * 10f32.to_radians()));
            let lit = (angles.fold(0.0, f32::max) + caster - through) * sun.y;
            // The sun is bright enough for a line a third of a pixel high to be drawn in dots.
            assert!(lit < 0.0, "{lit} m lit from {near} m on");
            near = far;
        }
    }

    #[test]
    fn splits_increase_to_far() {
        let s = cascade_splits(0.1, 150.0, 4, 0.8);
        assert!(s.windows(2).all(|w| w[0] < w[1]));
        assert!((s[3] - 150.0).abs() < 1e-3);
    }

    #[test]
    fn look_at_faces_target() {
        let c = Camera::look_at(Vec3::new(3.0, 2.0, 1.0), Vec3::ZERO);
        let want = (Vec3::ZERO - c.position).normalize();
        assert!(c.forward().dot(want) > 0.9999);
    }

    #[test]
    fn a_rolled_camera_turns_the_picture_and_not_the_look() {
        let level = Camera::look_at(Vec3::new(3.0, 2.0, 1.0), Vec3::ZERO);
        let rolled = Camera { roll: 0.3, ..level };
        assert_eq!(level.forward(), rolled.forward());
        let (right, up) = rolled.right_up();
        assert!(right.dot(up).abs() < 1e-6 && up.dot(rolled.forward()).abs() < 1e-6);
        // Leaned left, the world turns right: what stood straight above is now up and right.
        let above = rolled
            .view()
            .transform_point3(rolled.position + level.right_up().1);
        assert!(
            (above - Vec3::new(0.3f32.sin(), 0.3f32.cos(), 0.0)).length() < 1e-5,
            "{above}"
        );
        let none = Camera {
            roll: 1e-7,
            ..level
        }
        .view();
        assert!(
            none.abs_diff_eq(level.view(), 1e-5),
            "no step as a roll begins"
        );
    }

    #[test]
    fn cascade_contains_the_slice_centre() {
        let cam = Camera::default();
        let m = cascade_matrix(&cam, 16.0 / 9.0, 0.1, 10.0, Vec3::new(0.3, 0.8, 0.2), 2048);
        let p = cam.position + cam.forward() * 5.0;
        let c = m * p.extend(1.0);
        assert!(
            c.x.abs() < 1.0 && c.y.abs() < 1.0 && (0.0..=1.0).contains(&c.z),
            "{c:?}"
        );
    }
}
