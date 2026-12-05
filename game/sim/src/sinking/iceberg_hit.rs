//! The iceberg scraping one side of her, once a match (§5b.1): when, which side, where the gash
//! starts and how far forward it runs, how far under her waterline each end of it is, how wide
//! it would be as one even slit, and how deep it bites inboard. A match's is drawn from the
//! sinking stream before anything else is (D4), so it is a pure function of (scenario, seed);
//! an explicit one — a ship's sure hit, a test's, a tool's HIT= — is data, and says itself
//! which doors jam and which openings were left open. HitMapper turns either into what it opens
//! on a ship. Ship-local metres (D6).
//!
//! Ported from the C# `Sinking/IcebergHit.cs`.

use crate::sim_math::SimMath;
use crate::sim_rng::SimRng;
use crate::sinking::hit_bands::HitBands;
use crate::vec2::Vec2;
use std::sync::Arc;

/// The iceberg scraping one side of her, once a match (§5b.1): when, which side, where the gash starts and how far forward it runs, how far under her waterline each end of it is, how wide it would be as one even slit, and how deep it bites inboard. A match's is drawn from the sinking stream before anything else is (D4), so it is a pure function of (scenario, seed); an explicit one — a ship's sure hit, a test's, a tool's HIT= — is data, and says itself which doors jam and which openings were left open. HitMapper turns either into what it opens on a ship. Ship-local metres (D6).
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
    /// An explicit hit's watertight doors that jam open and openings that were left open, by name; a drawn hit's are drawn (HitMapper).
    pub jammed: Vec<String>,
    pub left_open: Vec<String>,
}

impl Default for IcebergHit {
    /// The C# field initializers; C#'s own default where there is none.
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
        }
    }
}

impl IcebergHit {
    /// The stream's bits that make the width's place on its log scale.
    pub const WIDTH_BITS: i32 = 32;

    /// A hit drawn from some bands off the sinking stream, in a fixed order: moment, side, start, length, the depth at the start then at the end, width, bite.
    pub fn draw(bands: &Arc<HitBands>, sink_stream: &mut SimRng) -> IcebergHit {
        // One after another, in C#'s order: each draw is the stream's next.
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

    /// The value at some bits — WidthBits of them, read as a binary fraction u from the highest — of a scale even in the logarithm from the band's x to its y: x · (y / x)^u. The power is built bit by bit from the ratio's square root, its square root's, and so on, so only ×, ÷ and square roots run and every platform rounds it alike (D4, R21).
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

    /// Godot's duplicate(): another IcebergHit of the same numbers, its lists its own.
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
