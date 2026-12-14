//! Drawn first from the sinking stream, so a pure function of (scenario, seed); explicit is data.

use crate::sim_math::SimMath;
use crate::sim_rng::SimRng;
use crate::sinking::hit_bands::{HitBands, WoundCause};
use crate::vec2::Vec2;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct IcebergHit {
    /// Seconds after the scenario's start.
    pub moment: f64,
    /// 1 for her starboard side (+z), -1 for her port side.
    pub side: i32,
    pub start_x: f64,
    pub length: f64,
    /// Metres under her waterline at the gash's start and at its end; below 0, above it.
    pub depth_start: f64,
    pub depth_end: f64,
    /// Metres: the gash as one even slit.
    pub width: f64,
    /// Metres inboard from her shell.
    pub bite: f64,
    /// An explicit hit's, by name; a drawn hit's are drawn (HitMapper).
    pub jammed: Vec<String>,
    pub left_open: Vec<String>,
    /// A drawn wound's WoundCause, by name; empty for a lone hit.
    pub cause: String,
    /// The cause's words, for the results.
    pub told: String,
    pub breach: bool,
}

impl Default for IcebergHit {
    fn default() -> Self {
        IcebergHit {
            moment: 0.0,
            side: 1,
            start_x: 0.0,
            length: 0.0,
            depth_start: 0.0,
            depth_end: 0.0,
            width: 0.0,
            bite: 0.0,
            jammed: Default::default(),
            left_open: Default::default(),
            cause: String::new(),
            told: String::new(),
            breach: true,
        }
    }
}

impl IcebergHit {
    pub const WIDTH_BITS: i32 = 32;

    pub fn draw(bands: &Arc<HitBands>, sink_stream: &mut SimRng) -> IcebergHit {
        // In C#'s order, fixed: each draw is the stream's next.
        let moment = sink_stream.randf_range(bands.moment.x, bands.moment.y);
        let side = if sink_stream.randf() < bands.starboard {
            1
        } else {
            -1
        };
        let start_x = sink_stream.randf_range(bands.start_x.x, bands.start_x.y);
        let length = sink_stream.randf_range(bands.length.x, bands.length.y);
        let depth_start = sink_stream.randf_range(bands.depth.x, bands.depth.y);
        let depth_end = sink_stream.randf_range(bands.depth.x, bands.depth.y);
        let width = Self::log_even(bands.width, i64::from(sink_stream.randi()));
        let bite = sink_stream.randf_range(bands.bite.x, bands.bite.y);
        IcebergHit {
            moment,
            side,
            start_x,
            length,
            depth_start,
            depth_end,
            width,
            bite,
            ..Default::default()
        }
    }

    /// One moment, the count, then each wound's cause and gash; a mirrored cause gives two.
    pub fn draw_wounds(bands: &HitBands, sink_stream: &mut SimRng) -> Vec<Arc<IcebergHit>> {
        let moment = sink_stream.randf_range(bands.moment.x, bands.moment.y);
        let spread = bands.wounds.y - bands.wounds.x + 1.0;
        let count = SimMath::min(
            bands.wounds.x + SimMath::floor(sink_stream.randf() * spread),
            bands.wounds.y,
        ) as usize;
        let mut hits = Vec::new();
        let mut first: Option<&Arc<WoundCause>> = None;
        for _ in 0..count {
            let pick = sink_stream.randf();
            let cause = match first {
                None => Self::pick(bands.causes.iter(), |cause| cause.weight, pick),
                Some(first) => Self::pick(
                    first.with.iter().filter_map(|name| bands.cause(name)),
                    |_| 1.0,
                    pick,
                ),
            };
            let Some(cause) = cause else {
                break;
            };

            first = first.or(Some(cause));
            let hit = Self::draw_cause(cause, moment, sink_stream);
            if cause.mirrored {
                let mut other = hit.clone();
                other.side = -hit.side;
                hits.push(Arc::new(hit));
                hits.push(Arc::new(other));
            } else {
                hits.push(Arc::new(hit));
            }
        }

        hits
    }

    /// `at` in 0…1 along the weights, in their order; none when they weigh nothing.
    fn pick<'a>(
        causes: impl Iterator<Item = &'a Arc<WoundCause>> + Clone,
        weight: impl Fn(&WoundCause) -> f64,
        at: f64,
    ) -> Option<&'a Arc<WoundCause>> {
        let total: f64 = causes.clone().map(|cause| weight(cause)).sum();
        if total <= 0.0 {
            return None;
        }

        let mut left = at * total;
        let mut last = None;
        for cause in causes {
            if weight(cause) <= 0.0 {
                continue;
            }

            left -= weight(cause);
            last = Some(cause);
            if left < 0.0 {
                break;
            }
        }

        last
    }

    fn draw_cause(cause: &WoundCause, moment: f64, sink_stream: &mut SimRng) -> IcebergHit {
        let side = if sink_stream.randf() < cause.starboard {
            1
        } else {
            -1
        };
        let start_x = sink_stream.randf_range(cause.start_x.x, cause.start_x.y);
        let length = sink_stream.randf_range(cause.length.x, cause.length.y);
        let depth_start = sink_stream.randf_range(cause.depth.x, cause.depth.y);
        let depth_end = sink_stream.randf_range(cause.depth.x, cause.depth.y);
        let width = Self::log_even(cause.width, i64::from(sink_stream.randi()));
        let bite = sink_stream.randf_range(cause.bite.x, cause.bite.y);
        IcebergHit {
            moment,
            side,
            start_x,
            length,
            depth_start,
            depth_end,
            width,
            bite,
            cause: cause.name.clone(),
            told: cause.told.clone(),
            breach: cause.breach,
            ..Default::default()
        }
    }

    /// x · (y/x)^u, u the binary fraction `bits`, by square roots so every platform rounds alike.
    pub fn log_even(band: Vec2, bits: i64) -> f64 {
        let mut value = band.x;
        let mut root = band.y / band.x;
        for place in 0..Self::WIDTH_BITS {
            root = SimMath::sqrt(root);
            if (bits & (1i64 << (Self::WIDTH_BITS - 1 - place))) != 0 {
                value *= root;
            }
        }

        value
    }

    /// Godot's duplicate().
    pub fn copy(&self) -> Arc<IcebergHit> {
        Arc::new(self.clone())
    }

    pub fn end_x(&self) -> f64 {
        self.start_x + self.length
    }

    /// Metres under her waterline at an x, along the gash's straight line.
    pub fn depth_at(&self, x: f64) -> f64 {
        self.depth_start + ((self.depth_end - self.depth_start) * (x - self.start_x) / self.length)
    }

    pub fn side_name(&self) -> String {
        if self.side == 1 { "starboard" } else { "port" }.to_string()
    }
}
