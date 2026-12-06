//! Every shader parses and validates on the CPU (naga), without opening a GPU.

use wgpu::naga;

fn check(name: &str, src: &str) {
    if let Err(e) = validate(src) {
        panic!("{name}: {e}");
    }
}

/// Whether `src` parses and validates; the error as naga writes it if not.
fn validate(src: &str) -> Result<(), String> {
    let module = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .map_err(|e| e.emit_to_string(src))?;
    Ok(())
}

/// Shaders the renderer joins to others before building them (`pbr_source`, the skinned
/// and sprite pipelines): checked so in `shaders_validate`.
const JOINED: [&str; 4] = ["pbr.wgsl", "lights.wgsl", "skin_pbr.wgsl", "sprites.wgsl"];

/// Every other shader in the folder, a new one too, validates on its own or after
/// common.wgsl, as the renderer builds it: none is left out by being missed from a list.
#[test]
fn every_shader_in_the_folder_validates() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shaders");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).expect("the shaders folder") {
        let path = entry.expect("a shader").path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.extension().is_none_or(|e| e != "wgsl") || JOINED.contains(&name.as_str()) {
            continue;
        }
        let src = std::fs::read_to_string(&path).expect("a shader's text");
        if name != "common.wgsl" && validate(&src).is_err() {
            check(&name, &with_common(&src));
        } else {
            check(&name, &src);
        }
        seen += 1;
    }
    assert!(seen >= 10, "only {seen} shaders found in {}", dir.display());
}

/// The renderer prepends common.wgsl to these (see `shader` in lib.rs).
fn with_common(body: &str) -> String {
    format!("{}\n{}", include_str!("../src/shaders/common.wgsl"), body)
}

#[test]
fn shaders_validate() {
    let pbr = format!(
        "{}
{}",
        include_str!("../src/shaders/pbr.wgsl"),
        include_str!("../src/shaders/lights.wgsl")
    );
    check("pbr", &with_common(&pbr));
    check(
        "pbr skinned",
        &with_common(&format!(
            "{pbr}
{}",
            include_str!("../src/shaders/skin_pbr.wgsl")
        )),
    );
    check(
        "sprites",
        &with_common(&format!(
            "{}
{}",
            include_str!("../src/shaders/sprites.wgsl"),
            include_str!("../src/shaders/lights.wgsl")
        )),
    );
    check(
        "ssao",
        &with_common(include_str!("../src/shaders/ssao.wgsl")),
    );
    check(
        "skin shadow",
        include_str!("../src/shaders/skin_shadow.wgsl"),
    );
    check("clusters", include_str!("../src/shaders/clusters.wgsl"));
    check("exposure", include_str!("../src/shaders/exposure.wgsl"));
    check("sky", &with_common(include_str!("../src/shaders/sky.wgsl")));
    check(
        "ocean",
        &with_common(include_str!("../src/shaders/ocean.wgsl")),
    );
    check("shadow", include_str!("../src/shaders/shadow.wgsl"));
    check("tonemap", include_str!("../src/shaders/tonemap.wgsl"));
    check("bloom", include_str!("../src/shaders/bloom.wgsl"));
    check(
        "probe filter",
        include_str!("../src/shaders/probe_filter.wgsl"),
    );
}
