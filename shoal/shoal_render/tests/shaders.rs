//! Every shader parses and validates on the CPU (naga), without opening a GPU.

use wgpu::naga;

fn check(name: &str, src: &str) {
    let module = naga::front::wgsl::parse_str(src)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(src)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{name}: {e:?}"));
}

/// The renderer prepends common.wgsl to these (see `shader` in lib.rs).
fn with_common(body: &str) -> String {
    format!("{}\n{}", include_str!("../src/shaders/common.wgsl"), body)
}

#[test]
fn shaders_validate() {
    let pbr = format!(
        "{}
{}
{}",
        include_str!("../src/shaders/pbr.wgsl"),
        include_str!("../src/shaders/lights.wgsl"),
        include_str!("../src/shaders/plating.wgsl")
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
