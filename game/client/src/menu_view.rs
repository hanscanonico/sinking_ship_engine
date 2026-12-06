//! The ship behind the main menu (the Unity game's MainMenu.Update): seen from a camera
//! drifting slowly about her quarter, framed in the room right of the menu's plate
//! (`shell::main_menu::eye_over`).

use glam::{Mat4, Vec3};
use shell::main_menu;
use shoal_render::Camera;
use sim::ship_layout::ShipLayout;

/// The menu's camera over her, `ship` her body's matrix (her own space to the world), at a
/// time in seconds (the drift's), for a vertical field of view (radians) and an aspect.
pub fn camera(layout: &ShipLayout, ship: Mat4, seconds: f32, fov_y: f32, aspect: f32) -> Camera {
    let (middle, length) = main_menu::frame(layout);
    let at = ship.transform_point3(Vec3::new(middle.x as f32, middle.y as f32, middle.z as f32));
    let middle = sim::Vec3::new(at.x as f64, at.y as f64, at.z as f64);
    let eye = main_menu::eye_over(middle, length, seconds, fov_y.to_degrees(), aspect);
    let (yaw, pitch) = (eye.yaw, eye.pitch);
    let look = Vec3::new(
        (yaw.cos() * pitch.cos()) as f32,
        pitch.sin() as f32,
        (yaw.sin() * pitch.cos()) as f32,
    );
    let from = Vec3::new(eye.eye.x as f32, eye.eye.y as f32, eye.eye.z as f32);
    let mut camera = Camera::look_at(from, from + look);
    camera.fov_y = fov_y;
    camera
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::fleet::Fleet;

    fn layout(name: &str) -> ShipLayout {
        Fleet::new(&bots::data_root(), None)
            .layout(name)
            .ok()
            .flatten()
            .unwrap_or_else(|| panic!("{name} in the fleet"))
    }

    /// Her middle seen right of the screen's middle (in the room right of the plate), whole
    /// in view, from above the sea; the camera drifts with time.
    #[test]
    fn she_stands_right_of_the_plate_in_view() {
        for name in ["tug", "titanic"] {
            let ship = layout(name);
            let at_sea = Mat4::from_translation(Vec3::new(0.0, -3.0, 0.0));
            let fov = 60f32.to_radians();
            let aspect = 16.0 / 9.0;
            let camera = camera(&ship, at_sea, 0.0, fov, aspect);
            assert!(
                camera.position.y > 0.5,
                "over the sea: {:?}",
                camera.position
            );
            assert_eq!(camera.fov_y, fov);
            let (middle, length) = main_menu::frame(&ship);
            let world = at_sea.transform_point3(Vec3::new(
                middle.x as f32,
                middle.y as f32,
                middle.z as f32,
            ));
            let clip = camera.proj(aspect) * camera.view();
            let seen = |p: Vec3| {
                let c = clip * p.extend(1.0);
                (c.x / c.w, c.y / c.w, c.w)
            };
            let (x, y, w) = seen(world);
            assert!(w > 0.0, "{name}: ahead of the eye");
            assert!(x > 0.0 && x < 1.0, "{name}: right of the middle, {x}");
            assert!(y.abs() < 1.0, "{name}: {y}");
            let half = length as f32 * 0.5;
            for end in [-half, half] {
                let (x, _, w) = seen(world + Vec3::new(end, 0.0, 0.0));
                assert!(
                    w > 0.0 && x.abs() <= 1.0,
                    "{name}: her end {end} in view at {x}"
                );
            }
            let later = super::camera(&ship, at_sea, 17.0, fov, aspect);
            assert_ne!(later.position, camera.position, "it drifts");
        }
    }
}
