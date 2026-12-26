use glam::{Mat4, Vec3, Vec4};

/// xyz centre, w radius.
pub(crate) fn mesh_sphere(positions: impl Iterator<Item = [f32; 3]>) -> Vec4 {
    let pts: Vec<Vec3> = positions.map(Vec3::from).collect();
    if pts.is_empty() {
        return Vec4::ZERO;
    }
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in &pts {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let c = (lo + hi) * 0.5;
    let r = pts
        .iter()
        .map(|p| (*p - c).length_squared())
        .fold(0.0, f32::max)
        .sqrt();
    c.extend(r)
}

/// Radius grown by the largest axis scale.
pub(crate) fn world_sphere(local: Vec4, m: &Mat4) -> Vec4 {
    let c = m.transform_point3(local.truncate());
    let s = m
        .x_axis
        .truncate()
        .length_squared()
        .max(m.y_axis.truncate().length_squared())
        .max(m.z_axis.truncate().length_squared())
        .sqrt();
    c.extend(local.w * s)
}

/// Four sides, near and far, and a cascade's slice's (`casters_reach`): five faces, six edges.
const MOST_PLANES: usize = 17;

/// Side planes, plus z = w (reverse-Z near) if `depth_near`: shadow casters sit anywhere.
#[derive(Clone, Debug)]
pub(crate) struct Frustum {
    planes: [Vec4; MOST_PLANES],
    count: usize,
    /// With any, only what shows through one: each four planes, inside all of them.
    windows: Vec<[Vec4; 4]>,
}

impl Frustum {
    pub fn new(vp: &Mat4, depth_near: bool) -> Self {
        let (r0, r1, r2, r3) = (vp.row(0), vp.row(1), vp.row(2), vp.row(3));
        let norm = |p: Vec4| p / p.truncate().length().max(1e-20);
        let sides = [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r3 - r2].map(norm);
        let count = if depth_near { 5 } else { 4 };
        let mut planes = [Vec4::ZERO; MOST_PLANES];
        planes[..count].copy_from_slice(&sides[..count]);
        Self {
            planes,
            count,
            windows: Vec::new(),
        }
    }

    /// And of it only what shows through one of `windows`, if any is given.
    pub fn through(mut self, windows: Vec<[Vec4; 4]>) -> Self {
        self.windows = windows;
        self
    }

    /// And nothing wholly behind any of `planes` (normals a unit's, pointing at what is kept).
    pub fn cut(mut self, planes: impl IntoIterator<Item = Vec4>) -> Self {
        for plane in planes {
            self.planes[self.count] = plane;
            self.count += 1;
        }
        self
    }

    pub fn sees(&self, s: Vec4) -> bool {
        let c = s.truncate().extend(1.0);
        let inside = |p: &Vec4| p.dot(c) >= -s.w;
        self.planes[..self.count].iter().all(inside)
            && (self.windows.is_empty() || self.windows.iter().any(|w| w.iter().all(inside)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Camera;

    #[test]
    fn camera_frustum_keeps_what_is_in_front() {
        let cam = Camera::look_at(Vec3::new(0.0, 0.0, 10.0), Vec3::ZERO);
        let f = Frustum::new(&(cam.proj(1.0) * cam.view()), true);
        assert!(f.sees(Vec4::new(0.0, 0.0, 0.0, 1.0)));
        assert!(f.sees(Vec4::new(0.0, 0.0, -5000.0, 1.0)), "no far plane");
        assert!(!f.sees(Vec4::new(0.0, 0.0, 20.0, 1.0)), "behind the camera");
        assert!(!f.sees(Vec4::new(100.0, 0.0, 0.0, 1.0)), "far to the side");
        assert!(
            f.sees(Vec4::new(100.0, 0.0, 0.0, 99.0)),
            "big enough to reach in"
        );
    }

    #[test]
    fn world_sphere_scales_radius() {
        let m = Mat4::from_scale_rotation_translation(
            Vec3::new(1.0, 3.0, 1.0),
            glam::Quat::IDENTITY,
            Vec3::X,
        );
        let s = world_sphere(Vec4::new(0.0, 1.0, 0.0, 2.0), &m);
        assert!((s - Vec4::new(1.0, 3.0, 0.0, 6.0)).length() < 1e-5);
    }
}
