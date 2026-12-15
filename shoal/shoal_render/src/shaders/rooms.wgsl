// Daylight through her rooms' openings, and each room's bounce (ADR 0045, rooms.rs).

#import common

struct RoomU {
    // World to the box's own space (centred), by rows.
    rows: array<vec4<f32>, 3>,
    half: vec4<f32>,
    // First opening, how many.
    span: vec4<u32>,
    // Nine weights over air_sh, a colour of its own.
    bounce: array<vec4<f32>, 3>,
};
struct ApertureU {
    corner: vec4<f32>,
    along: vec4<f32>,
    up: vec4<f32>,
    // Radiance into the room, given as the bounce is.
    light: array<vec4<f32>, 3>,
};
struct RoomsU {
    // Rooms, openings.
    head: vec4<u32>,
    room: array<RoomU, 64>,
    aperture: array<ApertureU, 256>,
};
@group(0) @binding(33) var<uniform> rooms: RoomsU;

// Metres: reach past the box, fade-in width, how far off its face a point is looked for.
const ROOM_MARGIN: f32 = 0.3;
const ROOM_FADE: f32 = 0.2;
const ROOM_PUSH: f32 = 0.1;
// rooms.rs's FLOOR_OVER: a box may reach up through the deck over it.
const ROOM_OVER: f32 = 1.0;
// rooms.rs's DEPTH_TIE.
const ROOM_TIE: f32 = 0.001;
// A deckhead sees the lit floor: radiosity times 1 - BOUNCE_LEAN n.up.
const BOUNCE_LEAN: f32 = 0.3;
// Strengths for tuning: through the openings, and the bounce.
const ROOM_DAYLIGHT: f32 = 1.0;
const ROOM_BOUNCE: f32 = 0.5;

struct RoomLit {
    // Irradiance on the face, and the radiance a rough mirror of it sees.
    irr: vec3<f32>,
    env: vec3<f32>,
    // 0 in no room, rising to 1 within ROOM_FADE of its box's margin.
    w: f32,
};

// Nine weights over the sky's SH coefficients and a colour of its own.
fn room_radiance(b0: vec4<f32>, b1: vec4<f32>, b2: vec4<f32>) -> vec3<f32> {
    var c = b2.yzw;
    c += air_sh[0].rgb * b0.x + air_sh[1].rgb * b0.y + air_sh[2].rgb * b0.z + air_sh[3].rgb * b0.w;
    c += air_sh[4].rgb * b1.x + air_sh[5].rgb * b1.y + air_sh[6].rgb * b1.z + air_sh[7].rgb * b1.w;
    c += air_sh[8].rgb * b2.x;
    return max(c, vec3<f32>(0.0));
}

// An edge's angle along its plane's normal (Hill and Heitz's fit of θ / sin θ).
fn room_edge(v1: vec3<f32>, v2: vec3<f32>) -> vec3<f32> {
    let x = dot(v1, v2);
    let y = abs(x);
    let a = 0.8543985 + (0.4965155 + 0.0145206 * y) * y;
    let b = 3.4175940 + (4.1616724 + y) * y;
    let v = a / b;
    let ts = select(0.5 * inverseSqrt(max(1.0 - x * x, 1e-7)) - v, v, x > 0.0);
    return cross(v1, v2) * ts;
}

// Lambert's formula per unit radiance: a face of normal n gets dot(f, n); zero from behind.
fn room_rect(p: vec3<f32>, corner: vec3<f32>, along: vec3<f32>, up: vec3<f32>, centre: vec3<f32>) -> vec3<f32> {
    let middle = corner + 0.5 * (along + up);
    let to = middle - p;
    let plane = cross(along, up);
    // The room's side of it is the one its box's middle (`centre`) is on.
    if (dot(plane, to) * dot(plane, middle - centre) <= 0.0) {
        return vec3<f32>(0.0);
    }
    let d0 = corner - p;
    let d1 = d0 + along;
    let d2 = d1 + up;
    let d3 = d0 + up;
    let v0 = d0 * inverseSqrt(max(dot(d0, d0), 1e-8));
    let v1 = d1 * inverseSqrt(max(dot(d1, d1), 1e-8));
    let v2 = d2 * inverseSqrt(max(dot(d2, d2), 1e-8));
    let v3 = d3 * inverseSqrt(max(dot(d3, d3), 1e-8));
    var f = 0.5 * (room_edge(v0, v1) + room_edge(v1, v2) + room_edge(v2, v3) + room_edge(v3, v0));
    // Toward the rectangle, whichever way it was wound.
    if (dot(f, to) < 0.0) {
        f = -f;
    }
    return f;
}

// rooms.rs's `before`: a floor stood on, then the higher floor, else deeper by ROOM_TIE.
fn room_before(e: f32, h: f32, best: f32, best_h: f32) -> bool {
    let on = h >= 0.0;
    if (on != (best_h >= 0.0)) {
        return on;
    }
    if (on && abs(h - best_h) > ROOM_OVER) {
        return h < best_h;
    }
    return e > best + ROOM_TIE;
}

// `geo` its own normal, `n` the ambient lookup normal, `r` its reflection.
fn room_lit(world: vec3<f32>, geo: vec3<f32>, n: vec3<f32>, r: vec3<f32>) -> RoomLit {
    var o: RoomLit;
    o.irr = vec3<f32>(0.0);
    o.env = vec3<f32>(0.0);
    o.w = 0.0;
    let count = min(rooms.head.x, 64u);
    if (count == 0u) {
        return o;
    }
    // Looked for a little off its face, as rooms.rs's `room_of` does.
    let p = vec4<f32>(world + geo * ROOM_PUSH, 1.0);
    var best = -1.0;
    var best_h = 0.0;
    var at = 0u;
    for (var k = 0u; k < count; k = k + 1u) {
        let q = vec3<f32>(dot(rooms.room[k].rows[0], p), dot(rooms.room[k].rows[1], p), dot(rooms.room[k].rows[2], p));
        let d = rooms.room[k].half.xyz + vec3<f32>(ROOM_MARGIN) - abs(q);
        let e = min(min(d.x, d.y), d.z);
        if (e <= 0.0) {
            continue;
        }
        let h = q.y + rooms.room[k].half.y;
        if (best <= 0.0 || room_before(e, h, best, best_h)) {
            best = e;
            best_h = h;
            at = k;
        }
    }
    if (best <= 0.0) {
        return o;
    }
    o.w = clamp(best / ROOM_FADE, 0.0, 1.0);
    let rows = rooms.room[at].rows;
    // The box's own up and middle, in the world (the rows of a rigid motion's inverse).
    let up = rows[1].xyz;
    let centre = -(rows[0].xyz * rows[0].w + rows[1].xyz * rows[1].w + rows[2].xyz * rows[2].w);
    let b = rooms.room[at].bounce;
    // The lining's radiosity: the irradiance it sends a face, and over π its radiance.
    let m = room_radiance(b[0], b[1], b[2]) * ROOM_BOUNCE;
    var irr = m * (1.0 - BOUNCE_LEAN * dot(n, up));
    var env = m * ((1.0 - BOUNCE_LEAN * dot(r, up)) / PI);
    let first = rooms.room[at].span.x;
    let last = min(first + rooms.room[at].span.y, 256u);
    for (var a = first; a < last; a = a + 1u) {
        let corner = rooms.aperture[a].corner.xyz;
        let along = rooms.aperture[a].along.xyz;
        let side = rooms.aperture[a].up.xyz;
        let f = room_rect(world, corner, along, side, centre);
        if (dot(f, f) <= 0.0) {
            continue;
        }
        let l = room_radiance(rooms.aperture[a].light[0], rooms.aperture[a].light[1], rooms.aperture[a].light[2]) * ROOM_DAYLIGHT;
        irr += l * max(dot(f, n), 0.0);
        env += l * (max(dot(f, r), 0.0) / PI);
    }
    o.irr = irr;
    // A rough mirror's light along r: what a face looking that way gets, over π.
    o.env = env;
    return o;
}
