//! What of the light and the sea reaches a thing indoors, and one in the open.

use shoal_render::{LAYER_INSIDE, LAYER_NO_SEA, LAYER_OPEN_AIR};

/// ADR 0004.
pub fn layers(inside: bool) -> u32 {
    if inside {
        LAYER_INSIDE | LAYER_NO_SEA
    } else {
        LAYER_OPEN_AIR
    }
}
