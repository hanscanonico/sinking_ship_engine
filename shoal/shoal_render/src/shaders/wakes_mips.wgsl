// The disturbed sea's coarser levels (ADR 0167), so far off it is its mean and never shimmers.

@group(0) @binding(0) var finer: texture_2d<f32>;
@group(0) @binding(1) var coarser: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn downsample(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(coarser);
    if (id.x >= size.x || id.y >= size.y) { return; }
    let p = vec2<i32>(id.xy) * 2;
    var sum = vec4<f32>(0.0);
    for (var k = 0; k < 4; k = k + 1) {
        sum += textureLoad(finer, p + vec2<i32>(k & 1, k >> 1u), 0);
    }
    textureStore(coarser, vec2<i32>(id.xy), sum * 0.25);
}
