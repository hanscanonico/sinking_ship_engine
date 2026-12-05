//! Deterministic 30 Hz match simulation ported from the Godot game's core/, engine-free.
//!
//! A file-for-file translation of the Unity port's C# sim (docs/porting.md): one module per
//! C# file, the C# type names kept, members in snake_case. The C# `Data/` and `Sinking/`
//! folders are the `data` and `sinking` modules.

pub mod aabb;
pub mod basis;
pub mod exact_math;
pub mod geometry2d;
pub mod quat;
pub mod rect2;
pub mod sim_math;
pub mod sim_text;
pub mod transform3d;
pub mod vec2;
pub mod vec2i;
pub mod vec3;
pub mod vec4;

pub use aabb::Aabb;
pub use basis::Basis;
pub use exact_math::ExactMath;
pub use geometry2d::Geometry2D;
pub use quat::Quat;
pub use rect2::Rect2;
pub use sim_math::SimMath;
pub use sim_text::SimText;
pub use transform3d::Transform3D;
pub use vec2::Vec2;
pub use vec2i::Vec2i;
pub use vec3::Vec3;
pub use vec4::Vec4;
