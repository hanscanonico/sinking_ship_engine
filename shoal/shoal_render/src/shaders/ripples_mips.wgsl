// The ripples' coarser levels (ADR 0312): past the finest, x is their slopes' mean square.

@group(0) @binding(0) var finer: texture_2d<f32>;
@group(0) @binding(1) var coarser: texture_storage_2d<rgba16float, write>;

fn halved(id: vec2<u32>, first: bool) {
    let size = textureDimensions(coarser);
    if (id.x >= size.x || id.y >= size.y) { return; }
    let p = vec2<i32>(id) * 2;
    var sum = vec4<f32>(0.0);
    for (var k = 0; k < 4; k = k + 1) {
        var s = textureLoad(finer, p + vec2<i32>(k & 1, k >> 1u), 0);
        if (first) { s.x = dot(s.yz, s.yz); }
        sum += s;
    }
    textureStore(coarser, vec2<i32>(id), sum * 0.25);
}

@compute @workgroup_size(8, 8, 1)
fn from_finest(@builtin(global_invocation_id) id: vec3<u32>) {
    halved(id.xy, true);
}

@compute @workgroup_size(8, 8, 1)
fn downsample(@builtin(global_invocation_id) id: vec3<u32>) {
    halved(id.xy, false);
}
