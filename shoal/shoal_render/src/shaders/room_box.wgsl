// Her rooms and openings as rooms.rs packs them, and how far past its box one is looked for.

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

// Metres: reach past the box, and how far off its face a point is looked for.
const ROOM_MARGIN: f32 = 0.3;
const ROOM_PUSH: f32 = 0.1;
