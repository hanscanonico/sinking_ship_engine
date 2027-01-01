//! The passes' shader modules, made from the built-in files or from others in their place.

use crate::made;
use crate::wgsl::Sources;

/// The module whose root is the shader file `name`, its imports put in.
pub(crate) fn shader(device: &wgpu::Device, label: &str, name: &str) -> wgpu::ShaderModule {
    module(device, label, crate::wgsl::source(name))
}

/// As `shader`, from `sources`, which hold the material extension too (ADR 0066).
pub(crate) fn shader_of(
    device: &wgpu::Device,
    label: &str,
    name: &str,
    sources: &Sources,
) -> wgpu::ShaderModule {
    module(device, label, sources.source(name))
}

fn module(device: &wgpu::Device, label: &str, mut source: String) -> wgpu::ShaderModule {
    if cfg!(target_family = "wasm") {
        // A browser refuses a slope taken in a branch, which naga lets by: drawn as on a desktop.
        source.insert_str(0, "diagnostic(off, derivative_uniformity);\n");
    }
    let desc = wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    };
    // On Metal a counter kept in every loop is dear (ADR 0606).
    let checks = wgpu::ShaderRuntimeChecks {
        force_loop_bounding: !made::pays(device),
        ..wgpu::ShaderRuntimeChecks::checked()
    };
    // SAFETY: every loop in our shaders ends, by a count or a value stepped towards its end.
    unsafe { device.create_shader_module_trusted(desc, checks) }
}
