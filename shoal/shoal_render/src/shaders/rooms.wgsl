// Daylight through her rooms' openings, and each room's bounce (ADR 0045, rooms.rs).

#import common

struct RoomU {
    // World to the box's own space (centred), by rows.
    rows: array<vec4<f32>, 3>,
    // w: 1 where it is apart from the boxes it stands in.
    half: vec4<f32>,
    // First opening, how many.
    span: vec4<u32>,
    // Nine weights over air_sh, a colour of its own.
    bounce: array<vec4<f32>, 3>,
};
struct ApertureU {
    // w: metres either side over which its two rooms' light runs together (a seam's; else 0).
    corner: vec4<f32>,
    // w: the room beyond.
    along: vec4<f32>,
    // w: 1 onto the open air.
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
// rooms.rs's IN_BY: this far past a box's face a point is still in it, not in its margin.
const ROOM_IN_BY: f32 = 0.05;
// A deckhead sees the lit floor: radiosity times 1 - BOUNCE_LEAN n.up.
const BOUNCE_LEAN: f32 = 0.3;
// Strengths for tuning: through the openings, and the bounce.
const ROOM_DAYLIGHT: f32 = 1.0;
const ROOM_BOUNCE: f32 = 0.5;
// The sky's light once off wood and cream paint, of the same luminance: less blue than it came.
const BOUNCE_HUE: vec3<f32> = vec3<f32>(1.17, 1.0, 0.64);
// Past a seam's ends a metre counts this many: a wall in its line keeps its room's light.
const SEAM_ASIDE: f32 = 3.0;
// From beside it: metres it stands before a face, and its slant, at which it is wholly seen.
const SEAM_SEEN: f32 = 0.3;
// Metres a deck round a well is thick, and more.
const SEAM_THICK: f32 = 0.12;
// Metres a doorway's rooms run together over, for a face that lies through it unbroken: water's.
var<private> doors_blend: f32 = 0.0;
// How far a face tells her lining's low walls from its deckhead, for one that mirrors: water's.
var<private> lining_told: f32 = 0.0;
// Its light low on a wall, high on it, and overhead; between which metres over its floor it rises.
const LINING: vec3<f32> = vec3<f32>(0.45, 1.1, 1.5);
const LINING_RISES: vec2<f32> = vec2<f32>(0.5, 1.5);

struct RoomLit {
    // Irradiance on the face, and the radiance a rough mirror of it sees.
    irr: vec3<f32>,
    env: vec3<f32>,
    // 0 in no room, rising to 1 within ROOM_FADE of its box's margin.
    w: f32,
};

// How light her lining is where a look `r` from `world` meets it, of its mean.
fn lining_met(at: u32, world: vec3<f32>, r: vec3<f32>) -> f32 {
    let box = rooms.room[at];
    let p = vec4<f32>(world, 1.0);
    let q = vec3<f32>(dot(box.rows[0], p), dot(box.rows[1], p), dot(box.rows[2], p));
    let way = vec3<f32>(dot(box.rows[0].xyz, r), dot(box.rows[1].xyz, r), dot(box.rows[2].xyz, r));
    let far = max(box.half.xyz - q * sign(way), vec3<f32>(0.0)) / max(abs(way), vec3<f32>(1e-4));
    let wall = min(far.x, far.z);
    let high = q.y + way.y * wall + box.half.y;
    let on_wall = mix(LINING.x, LINING.y, smoothstep(LINING_RISES.x, LINING_RISES.y, high));
    return mix(on_wall, LINING.z, smoothstep(-0.4, 0.4, high - 2.0 * box.half.y));
}

// Nine weights over the sky's SH coefficients, of a hue, and a colour of its own.
fn room_radiance(b0: vec4<f32>, b1: vec4<f32>, b2: vec4<f32>, hue: vec3<f32>) -> vec3<f32> {
    var c = b2.yzw / hue;
    c += air_sh[0].rgb * b0.x + air_sh[1].rgb * b0.y + air_sh[2].rgb * b0.z + air_sh[3].rgb * b0.w;
    c += air_sh[4].rgb * b1.x + air_sh[5].rgb * b1.y + air_sh[6].rgb * b1.z + air_sh[7].rgb * b1.w;
    c += air_sh[8].rgb * b2.x;
    return max(c * hue, vec3<f32>(0.0));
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

// 1 on a seam, falling to 0 at its blend from it, and beside it on a face it stands nowhere before.
fn room_seam(p: vec3<f32>, geo: vec3<f32>, a: u32) -> f32 {
    let reach = max(rooms.aperture[a].corner.w, select(0.0, doors_blend, rooms.aperture[a].up.w < 0.5));
    if (reach <= 0.0) {
        return 0.0;
    }
    let along = rooms.aperture[a].along.xyz;
    let up = rooms.aperture[a].up.xyz;
    let d = p - rooms.aperture[a].corner.xyz;
    let across = along + up;
    if (length(d - 0.5 * across) > 0.5 * length(across) + reach) {
        return 0.0;
    }
    let la = max(length(along), 1e-4);
    let lu = max(length(up), 1e-4);
    let x = dot(d, along) / la;
    let y = dot(d, up) / lu;
    let off = dot(d, normalize(cross(along, up)));
    let aside = vec2<f32>(max(max(-x, x - la), 0.0), max(max(-y, y - lu), 0.0));
    let share = 1.0 - smoothstep(0.0, reach, length(vec3<f32>(aside * SEAM_ASIDE, off)));
    // Its farthest corner before the face: a deckhead round a well sees nothing up it.
    let before = max(dot(along, geo), 0.0) + max(dot(up, geo), 0.0) - dot(d, geo);
    // Edge on, as from a beam's side beside a well, it shows no more.
    let beside = length(aside);
    let clear_of = max(abs(off) - SEAM_THICK, 0.0) / max(beside, 1e-3);
    let seen = smoothstep(0.0, SEAM_SEEN, before) * smoothstep(0.0, SEAM_SEEN, clear_of);
    return share * mix(1.0, seen, smoothstep(0.0, SEAM_THICK, beside));
}

// A room's middle in the world (the rows of a rigid motion's inverse).
fn room_centre(k: u32) -> vec3<f32> {
    let rows = rooms.room[k].rows;
    return -(rows[0].xyz * rows[0].w + rows[1].xyz * rows[1].w + rows[2].xyz * rows[2].w);
}

// A room's lining's radiosity.
fn room_bounce(k: u32) -> vec3<f32> {
    let b = rooms.room[k].bounce;
    return room_radiance(b[0], b[1], b[2], BOUNCE_HUE) * ROOM_BOUNCE;
}

struct Through {
    irr: vec3<f32>,
    env: vec3<f32>,
};

// What an opening sends a face at `world`: `n` its normal, `r` its reflection.
fn room_through(world: vec3<f32>, n: vec3<f32>, r: vec3<f32>, a: u32, centre: vec3<f32>) -> Through {
    var o: Through;
    o.irr = vec3<f32>(0.0);
    o.env = vec3<f32>(0.0);
    let f = room_rect(world, rooms.aperture[a].corner.xyz, rooms.aperture[a].along.xyz, rooms.aperture[a].up.xyz, centre);
    if (dot(f, f) <= 0.0) {
        return o;
    }
    let hue = select(BOUNCE_HUE, vec3<f32>(1.0), rooms.aperture[a].up.w > 0.5);
    let l = room_radiance(rooms.aperture[a].light[0], rooms.aperture[a].light[1], rooms.aperture[a].light[2], hue) * ROOM_DAYLIGHT;
    o.irr = l * max(dot(f, n), 0.0);
    o.env = l * (max(dot(f, r), 0.0) / PI);
    return o;
}

// rooms.rs's `before`: in its box, a floor stood on, the higher floor, else deeper by ROOM_TIE.
fn room_before(e: f32, h: f32, best: f32, best_h: f32) -> bool {
    let within = e > ROOM_MARGIN - ROOM_IN_BY;
    if (within != (best > ROOM_MARGIN - ROOM_IN_BY)) {
        return within;
    }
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
        if (rooms.room[k].half.w > 0.5) {
            if (e > ROOM_MARGIN - ROOM_IN_BY) {
                best = e;
                at = k;
                break;
            }
            continue;
        }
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
    let up = rooms.room[at].rows[1].xyz;
    let centre = room_centre(at);
    // The lining's radiosity, run together with the room's past each seam near.
    var m = room_bounce(at);
    var shares = 1.0;
    var irr = vec3<f32>(0.0);
    var env = vec3<f32>(0.0);
    let first = rooms.room[at].span.x;
    let last = min(first + rooms.room[at].span.y, 256u);
    var past = count;
    var left = 1.0;
    for (var a = first; a < last; a = a + 1u) {
        let on = room_seam(world, geo, a);
        let own = room_through(world, n, r, a, centre);
        irr += own.irr * (1.0 - on);
        env += own.env * (1.0 - on);
        if (on <= 0.0) {
            continue;
        }
        let other = min(u32(rooms.aperture[a].along.w), count - 1u);
        // One room past several stretches of a seam, given in a row, counts once.
        if (other != past) {
            past = other;
            left = 1.0;
        }
        let near = min(on, left);
        left -= near;
        m += room_bounce(other) * near;
        shares += near;
        // Its openings onto the open air light this side of the seam too.
        let middle = room_centre(other);
        let start = rooms.room[other].span.x;
        let end = min(start + rooms.room[other].span.y, 256u);
        for (var c = start; c < end; c = c + 1u) {
            if (rooms.aperture[c].up.w < 0.5) {
                continue;
            }
            let theirs = room_through(world, n, r, c, middle);
            irr += theirs.irr * near;
            env += theirs.env * near;
        }
    }
    m = m / shares;
    // The irradiance the lining sends a face, and over π its radiance.
    irr += m * (1.0 - BOUNCE_LEAN * dot(n, up));
    if (lining_told > 0.0) { m *= mix(1.0, lining_met(at, world, r), lining_told); }
    env += m * ((1.0 - BOUNCE_LEAN * dot(r, up)) / PI);
    o.irr = irr;
    // A rough mirror's light along r: what a face looking that way gets, over π.
    o.env = env;
    return o;
}
