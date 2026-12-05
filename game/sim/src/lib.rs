//! Deterministic 30 Hz match simulation ported from the Godot game's core/, engine-free.
//!
//! A file-for-file translation of the Unity port's C# sim (docs/porting.md): one module per
//! C# file, the C# type names kept, members in snake_case. The C# `Data/` and `Sinking/`
//! folders are the `data` and `sinking` modules.

pub mod exact_math;
pub mod sim_math;
pub mod sim_text;

pub use exact_math::ExactMath;
pub use sim_math::SimMath;
pub use sim_text::SimText;
