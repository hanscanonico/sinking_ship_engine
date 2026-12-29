// Light clusters: one invocation per froxel lists the lights whose spheres touch it, and the rooms.

#import room_box

struct ClusterParams {
    grid: vec4<u32>,     // tiles x, tiles y, slices, light count
    depth: vec4<f32>,    // near, far, log(far / near), max lights per cluster
    proj: vec4<f32>,     // tan(fov_x / 2), tan(fov_y / 2), metres a pixel may lie past its froxel for each it is off, -
    to_world: array<vec4<f32>, 3>, // the eye's space to the world, by rows
};
@group(0) @binding(0) var<uniform> cp: ClusterParams;
@group(0) @binding(1) var<storage, read> spheres: array<vec4<f32>>;   // view-space centre, range
@group(0) @binding(2) var<storage, read_write> cluster_items: array<u32>;
@group(0) @binding(3) var<uniform> rooms: RoomsU;

// Every room `room_lit` could find a face in that is seen between `lo` and `hi`, a bit each.
fn rooms_in(lo: vec3<f32>, hi: vec3<f32>, far: f32) -> vec2<u32> {
    let middle = vec4<f32>(0.5 * (lo + hi), 1.0);
    let p = vec4<f32>(dot(cp.to_world[0], middle), dot(cp.to_world[1], middle), dot(cp.to_world[2], middle), 1.0);
    let reach = 0.5 * distance(lo, hi) + cp.proj.z * far + ROOM_PUSH + ROOM_MARGIN;
    var about = vec2<u32>(0u);
    for (var k = 0u; k < min(rooms.head.x, 64u); k = k + 1u) {
        let q = vec3<f32>(dot(rooms.room[k].rows[0], p), dot(rooms.room[k].rows[1], p), dot(rooms.room[k].rows[2], p));
        if (all(abs(q) <= rooms.room[k].half.xyz + reach)) {
            let bit = 1u << (k % 32u);
            about |= select(vec2<u32>(bit, 0u), vec2<u32>(0u, bit), k >= 32u);
        }
    }
    return about;
}

fn slice_depth(s: u32) -> f32 {
    if (s == 0u) { return 0.0; }
    if (s >= cp.grid.z) { return 1e6; }
    return cp.depth.x * exp(f32(s) / f32(cp.grid.z) * cp.depth.z);
}

@compute @workgroup_size(4, 4, 4)
fn build(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= cp.grid.x || id.y >= cp.grid.y || id.z >= cp.grid.z) { return; }
    let stride = u32(cp.depth.w) + 1u;
    let cluster = (id.z * cp.grid.y + id.y) * cp.grid.x + id.x;
    let x0 = f32(id.x) / f32(cp.grid.x) * 2.0 - 1.0;
    let x1 = f32(id.x + 1u) / f32(cp.grid.x) * 2.0 - 1.0;
    let y0 = 1.0 - f32(id.y + 1u) / f32(cp.grid.y) * 2.0;
    let y1 = 1.0 - f32(id.y) / f32(cp.grid.y) * 2.0;
    let zn = slice_depth(id.z);
    let zf = slice_depth(id.z + 1u);
    var lo = vec3<f32>(1e9);
    var hi = vec3<f32>(-1e9);
    for (var k = 0u; k < 8u; k = k + 1u) {
        let z = select(zn, zf, (k & 4u) != 0u);
        let nx = select(x0, x1, (k & 1u) != 0u);
        let ny = select(y0, y1, (k & 2u) != 0u);
        let p = vec3<f32>(nx * cp.proj.x * z, ny * cp.proj.y * z, -z);
        lo = min(lo, p);
        hi = max(hi, p);
    }
    var n = 0u;
    let max_n = u32(cp.depth.w);
    for (var i = 0u; i < cp.grid.w; i = i + 1u) {
        let s = spheres[i];
        let q = clamp(s.xyz, lo, hi) - s.xyz;
        if (dot(q, q) <= s.w * s.w) {
            if (n < max_n) {
                cluster_items[cluster * stride + 1u + n] = i;
                n = n + 1u;
            }
        }
    }
    cluster_items[cluster * stride] = n;
    let about = rooms_in(lo, hi, zf);
    let told = cp.grid.x * cp.grid.y * cp.grid.z * stride + 2u * cluster;
    cluster_items[told] = about.x;
    cluster_items[told + 1u] = about.y;
}
