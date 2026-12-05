//! Her funnels as Surfaces meets them once they have come down (SH31, FunnelFall): the upright
//! blocker each stood as holds nothing over where it broke off any more, and the funnel lying
//! along the strip it fell across holds a body back as a wall does — from where it broke off to
//! its girth over that — and stops and hides a shove's line there. It lies as her layout has it
//! come to rest (FunnelRest): flat along its whole strip with nothing in its way; propped on a
//! deckhouse it fell onto, only as far along as its underside is still under what is asked
//! about — a body's head, a line's top — so it holds nobody in the room under it, between
//! itself and the room's walls (#790). As far down as the pose says (ShipPose.Felled); the
//! strip's way is the schedule's. Ship-local metres (D6).
//!
//! Ported from the C# `FallenFunnels.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::funnel_fall::FunnelFall;
use crate::ship_blocker::ShipBlocker;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::sinking::ship_fitting::ShipFitting;
use crate::surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Her funnels as Surfaces meets them once they have come down (SH31, FunnelFall): the upright blocker each stood as holds nothing over where it broke off any more, and the funnel lying along the strip it fell across holds a body back as a wall does — from where it broke off to its girth over that — and stops and hides a shove's line there. It lies as her layout has it come to rest (FunnelRest): flat along its whole strip with nothing in its way; propped on a deckhouse it fell onto, only as far along as its underside is still under what is asked about — a body's head, a line's top — so it holds nobody in the room under it, between itself and the room's walls (#790). As far down as the pose says (ShipPose.Felled); the strip's way is the schedule's. Ship-local metres (D6).
#[derive(Clone, Debug)]
pub struct FallenFunnels {
    /// Per funnel of the layout's structure, the layout's blocker it stands on, -1 for none; and the falls the pose last honoured has landed. Per fall landed: its foot, as high as it broke off (FunnelRest.BreaksAt); and how far along it lies for each metre over that — infinity lying flat, less propped (FunnelRest.Resting).
    layout: Arc<ShipLayout>,
    funnels: Vec<ShipFitting>,
    blockers: Vec<i32>,
    down: Vec<FunnelFall>,
    feet: Vec<Vec3>,
    runs: Vec<f64>,
}

impl FallenFunnels {
    /// How far, in metres, a funnel's foot may sit under the bottom of the blocker it stands on, and must sit under its top: its foot is single precision, the blocker's heights double — the trawler's stack stands at 2.3 m, its foot at 2.2999999523 (#142) — and a foot that close to a blocker's top stands on it, not in it.
    pub const FOOT_SLACK: f64 = 0.001;

    pub fn new(layout: Arc<ShipLayout>) -> Self {
        todo!()
    }

    /// Whether a fitting — a funnel — stands on a blocker: its foot within the blocker's round and its height, FootSlack lower at both ends.
    pub fn stands_on(fitting: &ShipFitting, blocker: &ShipBlocker) -> bool {
        todo!()
    }

    /// Takes the falls a pose has landed of its funnels — a piece of her has its own (Pieces, SH33) —; whether they differ from those it had.
    pub fn honour(&mut self, pose: &Arc<ShipPose>) -> bool {
        todo!()
    }

    /// Whether any of her funnels is down: none, and every blocker stands to its own top.
    pub fn any_down(&self) -> bool {
        todo!()
    }

    /// The top a blocker of the layout stands to now: a fallen funnel's, where it broke off — its foot, or the roof it stood through, its casing standing on in the room under that —; any other's, its own.
    pub fn top_of(&self, blocker: i32, top: f64) -> f64 {
        todo!()
    }

    /// What the funnels lying down hold back a circle of a radius at a point (x/z) with its feet able to step to a height and its head at another: per one it reaches — as far along as it lies under that head (Lies) —, out of its strip by the least way.
    pub fn contacts(
        &self,
        point: Vec2,
        reach_up: f64,
        head: f64,
        radius: f64,
    ) -> Vec<surfaces::Contact> {
        todo!()
    }

    /// Contacts(...) added onto the end of a list of the asker's, in their order: what an asker gathering every contact a body meets hands in (ObstacleContacts).
    pub fn add_contacts(
        &self,
        point: Vec2,
        reach_up: f64,
        head: f64,
        radius: f64,
        into: &[surfaces::Contact],
    ) {
        todo!()
    }

    /// Whether a funnel lying down holds that circle back at all: Contacts(...).Count != 0.
    pub fn holds(&self, point: Vec2, reach_up: f64, head: f64, radius: f64) -> bool {
        todo!()
    }

    /// Whether a funnel lying down stands across the line from a start to an end (x/z) anywhere between a low and a high, as far along as it lies under the high (Lies).
    pub fn crossed(&self, start: Vec2, end: Vec2, low: f64, high: f64) -> bool {
        todo!()
    }
}
