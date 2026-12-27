//! The camera and the sun's shadow cascades fitted to it.

use glam::camera::rh::{proj::directx, view::look_to_mat4};
use glam::{Mat4, Vec3, Vec4, Vec4Swizzles};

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
    let corners = slice_corners(cam, aspect, n, f);
    let centre = corners.iter().fold(Vec3::ZERO, |a, &c| a + c) / 8.0;
    let radius = corners
        .iter()
        .map(|c| (*c - centre).length())
        .fold(0.0f32, f32::max);
    sphere_shadow_matrix(centre, radius, sun_dir, size)
}

/// The view's corners `n` metres off, then `f`, each from the lower left round by the right.
fn slice_corners(cam: &Camera, aspect: f32, n: f32, f: f32) -> [Vec3; 8] {
    let view_inv = cam.view().inverse();
    let ty = (cam.fov_y * 0.5).tan();
    let tx = ty * aspect;
    let mut corners = [Vec3::ZERO; 8];
    for (k, &d) in [n, f].iter().enumerate() {
        for (j, (sx, sy)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .enumerate()
        {
            let p = Vec4::new(sx * tx * d, sy * ty * d, -d, 1.0);
            corners[k * 4 + j] = (view_inv * p).xyz();
        }
    }
    corners
}

/// `CASCADE_BLEND` in `shadows.wgsl`: a cascade is read from so far into the one before.
const CASCADE_BLEND: f32 = 0.12;
/// How far from what it shades a cascade is read: its filter, its offsets and a texel to spare.
const REACH_TEXELS: f32 = 20.0;
/// And metres: a wrapped face's lift, a sprite's offset, the fog's jitter.
const REACH_METRES: f32 = 0.25;

/// What may shade the view where each cascade is read: planes round its slice, swept sunward.
pub(crate) fn casters_reach(
    cam: &Camera,
    aspect: f32,
    splits: &[f32],
    mats: &[Mat4],
    sun: Vec3,
    size: u32,
) -> Vec<Vec<Vec4>> {
    let start = |c: usize| match c {
        0 => cam.near * 0.1,
        _ => {
            let before = if c > 1 { splits[c - 2] } else { 0.0 };
            splits[c - 1] - (splits[c - 1] - before) * CASCADE_BLEND
        }
    };
    (splits.iter().zip(mats).enumerate())
        .map(|(c, (&far, m))| {
            let texel = crate::lod::cascade_texel(m, size);
            let corners = slice_corners(cam, aspect, start(c), far);
            swept(&corners, sun, REACH_TEXELS * texel + REACH_METRES)
        })
        .collect()
}

/// Round `corners` grown by `margin` and swept along `toward`: each plane holds every corner.
fn swept(corners: &[Vec3; 8], toward: Vec3, margin: f32) -> Vec<Vec4> {
    // Near, far, left, right, bottom, top; then each edge's ends and the faces it parts.
    const FACES: [[usize; 4]; 6] = [
        [0, 1, 2, 3],
        [4, 5, 6, 7],
        [0, 3, 7, 4],
        [1, 2, 6, 5],
        [0, 1, 5, 4],
        [3, 2, 6, 7],
    ];
    const EDGES: [[usize; 4]; 12] = [
        [0, 1, 0, 4],
        [1, 2, 0, 3],
        [2, 3, 0, 5],
        [3, 0, 0, 2],
        [4, 5, 1, 4],
        [5, 6, 1, 3],
        [6, 7, 1, 5],
        [7, 4, 1, 2],
        [0, 4, 2, 4],
        [1, 5, 3, 4],
        [2, 6, 3, 5],
        [3, 7, 2, 5],
    ];
    let centre = corners.iter().sum::<Vec3>() / 8.0;
    let outward = |n: Vec3, on: Vec3| if n.dot(on - centre) < 0.0 { -n } else { n };
    let faces = FACES.map(|[a, b, c, d]| {
        let n = (corners[c] - corners[a]).cross(corners[d] - corners[b]);
        outward(n.normalize_or_zero(), corners[a])
    });
    let shut = faces.iter().filter(|n| n.dot(toward) <= 0.0).copied();
    let edges = EDGES.iter().filter_map(|&[a, b, f, g]| {
        let parted = (faces[f].dot(toward) <= 0.0) != (faces[g].dot(toward) <= 0.0);
        let along = (corners[b] - corners[a]).normalize_or_zero();
        let n = along.cross(toward);
        (parted && n.length() > 1e-3).then(|| outward(n.normalize(), corners[a]))
    });
    (shut.chain(edges).filter(|n| *n != Vec3::ZERO))
        .map(|n| {
            let furthest = corners.iter().map(|c| n.dot(*c)).fold(f32::MIN, f32::max);
            (-n).extend(furthest + margin)
        })
        .collect()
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
            // The filter looks past the deck's own height, so a face inside her looks from lower down.
            let filter = (shadows("SUN_MIN_TEXELS") + 0.5) * texel * up.cos();
            let lower = shadows("SUN_UNDER_DECK") * texel;
            assert!(lit + filter < lower, "{} m inside", lit + filter - lower);
            near = far;
        }
    }

    /// Of a floor's edge at her side, over the ranges a line of sun there is seen from (ADR 0576).
    #[test]
    fn a_floor_inside_her_makes_up_for_what_the_biases_see_past_her_side() {
        let caster = shadows("SUN_CASTER_MOST");
        assert_eq!(caster, crate::pipelines::SUN_CASTER_MOST);
        let sun = Vec3::new(0.0, 38f32.to_radians().sin(), 38f32.to_radians().cos());
        let cam = Camera::default();
        let splits = cascade_splits(cam.near, crate::SHADOW_DISTANCE, crate::CASCADES, 0.75);
        let mut near = cam.near;
        let made_up_for = splits.iter().take_while(|&&far| {
            let m = cascade_matrix(&cam, 16.0 / 9.0, near, far, sun, crate::SHADOW_SIZE);
            near = far;
            let texel = crate::lod::cascade_texel(&m, crate::SHADOW_SIZE);
            let depth = 1.0 / m.row(2).truncate().length();
            let texels = shadows("SUN_CONSTANT_BIAS") + shadows("SUN_MIN_TEXELS");
            let seen_past = texels * texel + shadows("SUN_MOST_LEAN") + caster * depth;
            seen_past < shadows("SUN_MOST_INWARD")
        });
        let reach = made_up_for.last().copied().unwrap_or(0.0);
        assert!(reach > 8.0, "only {reach} m from the eye");
    }

    /// Casters shade along a line to the sun: any met on one, from anywhere a cascade is read, is kept.
    #[test]
    fn a_cascade_keeps_every_caster_of_what_it_is_read_for() {
        assert_eq!(shadows("CASCADE_BLEND"), CASCADE_BLEND);
        let filter = shadows("SUN_MAX_TEXELS") + shadows("SUN_NORMAL_OFFSET") + 1.5;
        assert!(filter < REACH_TEXELS);
        let mut seed = 11u64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % 1_000_000) as f32 / 1_000_000.0
        };
        let (aspect, size) = (16.0 / 9.0, crate::SHADOW_SIZE);
        let (mut kept, mut left_out) = (0, 0);
        for _ in 0..400 {
            let cam = Camera {
                position: Vec3::new(rnd() * 200.0, rnd() * 30.0, rnd() * 20.0),
                yaw: rnd() * 6.3,
                pitch: (rnd() - 0.5) * 3.0,
                roll: (rnd() - 0.5) * 0.6,
                fov_y: 0.4 + rnd() * 1.4,
                near: 0.05,
            };
            let sun = Vec3::new(rnd() - 0.5, rnd() * 0.9 + 0.01, rnd() - 0.5).normalize();
            let splits = cascade_splits(cam.near, crate::SHADOW_DISTANCE, crate::CASCADES, 0.75);
            let mut near = cam.near;
            let mats: Vec<Mat4> = (splits.iter())
                .map(|&far| {
                    let m = cascade_matrix(&cam, aspect, near, far, sun, size);
                    near = far;
                    m
                })
                .collect();
            let reach = casters_reach(&cam, aspect, &splits, &mats, sun, size);
            let inverse = cam.view().inverse();
            for (c, planes) in reach.iter().enumerate() {
                assert!((4..=11).contains(&planes.len()), "{} planes", planes.len());
                let holds = |p: Vec3| planes.iter().all(|n| n.dot(p.extend(1.0)) >= 0.0);
                let from = if c == 0 { 0.0 } else { splits[c - 1] };
                let before = if c > 1 { splits[c - 2] } else { 0.0 };
                let from = from - (from - before) * CASCADE_BLEND;
                let texel = crate::lod::cascade_texel(&mats[c], size);
                for _ in 0..40 {
                    let z = from.max(cam.near) + rnd() * (splits[c] - from.max(cam.near));
                    let ty = (cam.fov_y * 0.5).tan();
                    let (x, y) = (rnd() * 2.0 - 1.0, rnd() * 2.0 - 1.0);
                    let shaded = inverse * Vec4::new(x * ty * aspect * z, y * ty * z, -z, 1.0);
                    let aside = Vec3::new(rnd() - 0.5, rnd() - 0.5, rnd() - 0.5).normalize();
                    let caster = shaded.xyz() + aside * filter * texel + sun * rnd() * 300.0;
                    assert!(holds(caster), "cascade {c} lost a caster of {shaded}");
                    let anywhere = shaded.xyz() + aside * splits[c];
                    kept += u32::from(holds(anywhere));
                    left_out += u32::from(!holds(anywhere));
                }
            }
        }
        assert!(left_out > kept, "{left_out} left out, {kept} kept");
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
