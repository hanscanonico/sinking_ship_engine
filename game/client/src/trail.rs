//! The free eye kept beside the seat it follows (the Unity game's `FreeCamera.ToggleFollow`).

use glam::Vec3;

/// How fast it closes on its place beside the seat, per second.
const RATE: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Trail {
    /// From the seat's head to the eye as it locked on, in the world.
    off: Option<Vec3>,
}

impl Trail {
    pub fn follows(&self) -> bool {
        self.off.is_some()
    }

    /// Following already, it lets go.
    pub fn toggle(&mut self, eye: Vec3, head: Vec3) {
        self.off = self.off.is_none().then_some(eye - head);
    }

    pub fn let_go(&mut self) {
        self.off = None;
    }

    pub fn step(&self, eye: Vec3, head: Vec3, dt: f32) -> Vec3 {
        self.off
            .map_or(eye, |off| eye.lerp(head + off, (RATE * dt).clamp(0.0, 1.0)))
    }
}
