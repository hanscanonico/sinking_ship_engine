//! Every shader parses and validates on the CPU (naga), without opening a GPU, put together
//! from its files as the renderer puts it together; and no file in `src/shaders` is left out.

use std::path::{Path, PathBuf};

use wgpu::naga;

/// Each module the renderer makes: its name and its files, in the order they are joined.
/// `common.wgsl` first where the renderer prepends it (see `shader` in lib.rs).
const MODULES: &[(&str, &[&str])] = &[
    (
        "pbr",
        &[
            "common",
            "pbr",
            "lights",
            "shading_models",
            "plating",
            "livery",
            "ice",
            "window",
            "screen",
            "indirect",
            "motion",
            "shadows",
            "rooms",
            "sea_contact",
        ],
    ),
    (
        "pbr skinned",
        &[
            "common",
            "pbr",
            "lights",
            "shading_models",
            "plating",
            "livery",
            "ice",
            "window",
            "screen",
            "indirect",
            "motion",
            "shadows",
            "rooms",
            "sea_contact",
            "skin_pbr",
        ],
    ),
    (
        "clear",
        &[
            "common",
            "pbr",
            "lights",
            "shading_models",
            "plating",
            "livery",
            "ice",
            "window",
            "screen",
            "indirect",
            "motion",
            "shadows",
            "rooms",
            "sea_contact",
            "clear",
        ],
    ),
    ("taa resolve", &["taa_common", "taa"]),
    ("taa finish", &["taa_common", "taa_finish"]),
    (
        "sprites",
        &["common", "sprites", "lights", "shading_models"],
    ),
    ("hiz", &["hiz"]),
    ("gtao", &["common", "screen", "screen_pass", "gtao"]),
    ("ssr", &["common", "screen", "screen_pass", "ssr"]),
    ("ssgi", &["common", "screen", "screen_pass", "ssgi"]),
    ("contact", &["common", "screen", "screen_pass", "contact"]),
    ("history", &["common", "screen", "screen_pass", "history"]),
    ("probe sh", &["probe_sh"]),
    ("sky", &["common", "sky"]),
    ("ocean", &["common", "sea_contact", "ocean"]),
    ("ocean sim", &["ocean_sim"]),
    ("ocean mips", &["ocean_mips"]),
    ("atmosphere", &["common", "atmosphere"]),
    (
        "fog volume",
        &["common", "lights", "shading_models", "fog_volume"],
    ),
    ("skin shadow", &["skin_shadow"]),
    ("clusters", &["clusters"]),
    ("exposure", &["exposure"]),
    ("shadow", &["shadow"]),
    ("tonemap", &["tonemap"]),
    ("fxaa", &["fxaa"]),
    ("bloom", &["bloom"]),
    ("probe filter", &["probe_filter"]),
];

fn shaders_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shaders")
}

fn check(name: &str, src: &str) {
    let module = naga::front::wgsl::parse_str(src)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(src)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(src)));
}

#[test]
fn shaders_validate() {
    for (name, files) in MODULES {
        let src: Vec<String> = files
            .iter()
            .map(|f| {
                let path = shaders_dir().join(format!("{f}.wgsl"));
                std::fs::read_to_string(&path)
                    .unwrap_or_else(|e| panic!("{name}: {}: {e}", path.display()))
            })
            .collect();
        check(name, &src.join("\n"));
    }
}

#[test]
fn every_shader_file_is_validated() {
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(shaders_dir()).expect("src/shaders") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "wgsl") {
            let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
            if !MODULES
                .iter()
                .any(|(_, files)| files.contains(&stem.as_str()))
            {
                missing.push(stem);
            }
        }
    }
    assert!(missing.is_empty(), "not in MODULES: {missing:?}");
}
