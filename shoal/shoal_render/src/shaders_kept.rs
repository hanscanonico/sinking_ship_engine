//! Compiled shaders kept on disk from run to run, as DX12 and wgpu keep none (ADR 0334).

#[cfg(windows)]
mod dxc;
#[cfg(any(windows, test))]
mod folder;

#[cfg(windows)]
pub use dxc::keep_shaders;
#[cfg(windows)]
pub(crate) use dxc::{in_use, log_counts, stand_in};

#[cfg(not(windows))]
mod elsewhere {
    /// Only DX12 needs it: the other backends' drivers keep their own.
    pub fn keep_shaders(_folder: std::path::PathBuf) {}

    pub(crate) fn in_use() -> bool {
        false
    }

    pub(crate) fn log_counts() {}
}
#[cfg(not(windows))]
pub use elsewhere::keep_shaders;
#[cfg(not(windows))]
pub(crate) use elsewhere::{in_use, log_counts};
