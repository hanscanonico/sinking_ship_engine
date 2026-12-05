//! How a funnel the sinking fells (SH31, FunnelFall) comes to rest on her, as her layout lays
//! out what is in its way (D6): where it breaks off — its foot, or where it rises out of a roof
//! it stands through — and how far over it goes, tipped over its rim there on the side it falls
//! until its underside meets a wall's top, a roof or a deck. One answer for the two that ask:
//! FallenFunnels, for what the funnel lying there holds back, and FunnelArt, which draws it — a
//! funnel propped on a deckhouse holds nobody inside the deckhouse under it (#790). Ship-local
//! metres.
//!
//! Ported from the C# `FunnelRest.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::funnel_fall::FunnelFall;
use crate::ship_layout::ShipLayout;
use crate::sinking::ship_fitting::ShipFitting;
use crate::vec3::Vec3;
use std::sync::Arc;

/// How a funnel the sinking fells (SH31, FunnelFall) comes to rest on her, as her layout lays out what is in its way (D6): where it breaks off — its foot, or where it rises out of a roof it stands through — and how far over it goes, tipped over its rim there on the side it falls until its underside meets a wall's top, a roof or a deck. One answer for the two that ask: FallenFunnels, for what the funnel lying there holds back, and FunnelArt, which draws it — a funnel propped on a deckhouse holds nobody inside the deckhouse under it (#790). Ship-local metres.
pub struct FunnelRest;

impl FunnelRest {
    /// How far over, in degrees, it lies with nothing in its way: flat on its deck.
    pub const DOWN_DEG: f64 = 90.0;

    /// How far apart, in metres, its path is sampled for what it lands on, and how far over a top must stand above its foot to hold it.
    pub const SAMPLE: f64 = 0.1;

    pub const CLEAR: f64 = 0.02;

    /// How high a fitting's funnel breaks off as it falls on a layout: at its foot, or where it rises out of a roof or a deck it stands through — a deck over its foot that holds it as it goes over, never one it falls into.
    pub fn breaks_at(layout: &Arc<ShipLayout>, fitting: &ShipFitting) -> f64 {
        todo!()
    }

    /// How far over, in degrees, a fall's funnel comes to rest on a layout, broken off so high (BreaksAt): tipped over the rim there, where its underside first meets the top of a blocker — a deckhouse's wall or roof — or a deck standing over its foot in its path, as the layout lays them out (D6); DownDeg, flat on what it broke off from, when nothing is in its way. Its path is its width wide, as long as it stands over its break.
    pub fn resting(layout: &Arc<ShipLayout>, fall: &FunnelFall, foot: f64) -> f64 {
        todo!()
    }

    /// The point it tips over of a fall's funnel broken off so high: its rim there on the side it falls.
    pub fn rim(fall: &FunnelFall, foot: f64) -> Vec3 {
        todo!()
    }
}
