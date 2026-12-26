//! Shoal reads no environment of its own (ADR 0063); `from_env` reads `SHOAL_*` for a caller.

use crate::{GpuOptions, LodSettings, MaterialExtension, Profile};

/// A renderer's developer's switches. The defaults are the renderer as tuned.
#[derive(Clone, Debug, PartialEq)]
pub struct RendererConfig {
    pub record_jobs: usize,
    pub multi_draw: bool,
    pub pool_meshes: bool,
    pub lod_levels: bool,
    pub lod_reorder: bool,
    /// What stands behind what is drawn left out on the GPU: the same picture (ADR 0559).
    pub occlusion: bool,
    pub lod: LodSettings,
    /// `gpu` wants a context opened with [`GpuOptions::timestamps`].
    pub profile: Profile,
    /// Share of the window's size the scene is drawn at (1: the window's own).
    pub render_scale: f32,
    /// ADR 0066: its WGSL in the lit passes, and the size of a material's block for it.
    pub material_extension: Option<MaterialExtension>,
}

impl Default for RendererConfig {
    fn default() -> Self {
        RendererConfig {
            record_jobs: 0,
            multi_draw: true,
            pool_meshes: true,
            lod_levels: true,
            lod_reorder: false,
            occlusion: true,
            lod: LodSettings::default(),
            profile: Profile::default(),
            render_scale: 1.0,
            material_extension: None,
        }
    }
}

impl RendererConfig {
    /// Known before there is a renderer.
    pub fn lod_making(&self) -> crate::LodMaking {
        crate::LodMaking {
            levels: self.lod_levels,
            reorder: self.lod_reorder,
        }
    }

    pub fn from_env() -> RendererConfig {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> RendererConfig {
        let d = RendererConfig::default();
        let is = |name: &str, value: &str| var(name).is_some_and(|v| v == value);
        let record_jobs = if var("SHOAL_SERIAL_RECORD").is_some_and(|v| v != "0") {
            1
        } else {
            var("SHOAL_RECORD_JOBS")
                .and_then(|v| v.parse().ok())
                .unwrap_or(d.record_jobs)
        };
        let lod_off = is("SHOAL_LOD", "0");
        RendererConfig {
            record_jobs,
            multi_draw: !is("SHOAL_MULTI_DRAW", "0"),
            pool_meshes: !is("SHOAL_MESH_POOL", "0"),
            lod_levels: !lod_off,
            lod_reorder: is("SHOAL_LOD_REORDER", "1"),
            occlusion: !is("SHOAL_OCCLUSION", "0"),
            lod: if lod_off {
                LodSettings::OFF
            } else {
                lod_from_vars(&var)
            },
            profile: Profile::parse(var("SHOAL_PROFILE").as_deref()),
            render_scale: d.render_scale,
            material_extension: d.material_extension,
        }
    }
}

fn lod_from_vars(var: &impl Fn(&str) -> Option<String>) -> LodSettings {
    let number = |name: &str, or: f32| {
        var(name)
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(or)
    };
    let d = LodSettings::default();
    LodSettings {
        select: true,
        pixels: number("SHOAL_LOD_PIXELS", d.pixels),
        texels: number("SHOAL_LOD_TEXELS", d.texels),
        cull_texels: number("SHOAL_LOD_CULL_TEXELS", d.cull_texels),
        exact_cascades: number("SHOAL_LOD_EXACT_CASCADES", f32::from(d.exact_cascades))
            .min(crate::CASCADES as f32) as u8,
    }
}

impl GpuOptions {
    pub fn from_env() -> GpuOptions {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> GpuOptions {
        GpuOptions {
            fallback_adapter: var("SHOAL_FALLBACK_ADAPTER").is_some_and(|v| v != "0"),
            low_power: var("SHOAL_LOW_POWER").is_some_and(|v| v != "0"),
            timestamps: Profile::parse(var("SHOAL_PROFILE").as_deref()).gpu,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars<'a>(set: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            set.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn no_variables_are_the_defaults() {
        assert_eq!(
            RendererConfig::from_vars(vars(&[])),
            RendererConfig::default()
        );
        assert_eq!(GpuOptions::from_vars(vars(&[])), GpuOptions::default());
    }

    #[test]
    fn the_variables_read_as_the_renderer_read_them() {
        let c = RendererConfig::from_vars(vars(&[
            ("SHOAL_RECORD_JOBS", "3"),
            ("SHOAL_MULTI_DRAW", "0"),
            ("SHOAL_MESH_POOL", "1"),
            ("SHOAL_LOD_REORDER", "1"),
            ("SHOAL_LOD_PIXELS", "2"),
            ("SHOAL_LOD_EXACT_CASCADES", "9"),
            ("SHOAL_PROFILE", "gpu,passes"),
        ]));
        assert_eq!(c.record_jobs, 3);
        assert!(!c.multi_draw && c.pool_meshes && c.lod_levels && c.lod_reorder);
        assert_eq!(
            (c.lod.pixels, c.lod.exact_cascades),
            (2.0, crate::CASCADES as u8)
        );
        assert!(c.profile.gpu && c.profile.passes && c.profile.encode);
        let serial = RendererConfig::from_vars(vars(&[
            ("SHOAL_SERIAL_RECORD", "1"),
            ("SHOAL_RECORD_JOBS", "3"),
            ("SHOAL_LOD", "0"),
        ]));
        assert_eq!(serial.record_jobs, 1);
        assert!(!serial.lod_levels);
        assert_eq!(serial.lod, LodSettings::OFF);
        let gpu = GpuOptions::from_vars(vars(&[
            ("SHOAL_FALLBACK_ADAPTER", "1"),
            ("SHOAL_LOW_POWER", "1"),
            ("SHOAL_PROFILE", "gpu"),
        ]));
        assert!(gpu.fallback_adapter && gpu.low_power && gpu.timestamps);
    }
}
