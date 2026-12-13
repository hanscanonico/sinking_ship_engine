//! The cues of a deck giving way and of loose gear sliding at her lurches; presentation only.

use crate::fx_cue::{FxCue, Piece, What};
use crate::fx_pieces;
use crate::sea_planner::{self, LANDING_SPLINTERS};
use crate::sinking_fx::{whole, MachineryCues};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_pose::ShipPose;
use sim::sim_event::{EventKind, SimEvent};
use sim::sink_schedule::SinkSchedule;
use sim::vec3::Vec3;
use std::sync::Arc;

pub const SLIDE_TICKS: i32 = 75;
/// Metres.
pub(crate) const CLOUD_LIFT: f64 = 0.8;
pub const DEBRIS_REACH: f64 = 7.0;
/// Metres over the sea of a deck's highest corner below which nothing loose is left to slide.
pub const SLIDE_DRY: f64 = 0.3;
/// Each way.
pub const COLLAPSE_PIECES: i32 = 2;

pub struct CollapsePlanner {
    layout: Arc<ShipLayout>,
    schedule: Arc<SinkSchedule>,
}

impl CollapsePlanner {
    pub fn new(layout: Arc<ShipLayout>, schedule: Arc<SinkSchedule>) -> CollapsePlanner {
        CollapsePlanner { layout, schedule }
    }

    /// `machinery` is C2's `MachineryPlanner`, for the funnel's cough.
    pub fn plan(
        &self,
        from_tick: i32,
        tick: i32,
        events: &[SimEvent],
        machinery: Option<&dyn MachineryCues>,
        cues: &mut Vec<FxCue>,
    ) {
        let now = self.schedule.pose_at(tick);
        for told in events {
            match told.kind {
                EventKind::PlatformCollapsed => {
                    for platform in &self.layout.platforms {
                        if platform.name == told.platform {
                            self.collapse(platform, tick, cues);
                        }
                    }

                    if let Some(machinery) = machinery {
                        if let Some(funnel) = machinery.funnel() {
                            if machinery.standing(&now, tick) {
                                let mut belch = FxCue::new(What::Belch, tick, funnel);
                                belch.strength = 0.8;
                                cues.push(belch);
                            }
                        }
                    }
                }
                EventKind::ShipLurched => {
                    let low = ShipPose::low_side(told.heel_deg);
                    if low.y != 0.0 {
                        self.slides(Some(Vec3::new(0.0, 0.0, low.y)), &now, tick, cues);
                    }
                }
                EventKind::PlungeBegan => self.slides(None, &now, tick, cues),
                _ => {}
            }
        }

        let plunged = self.schedule.plunge_tick();
        if plunged >= 0 {
            for at in from_tick + 1..=tick {
                let since = at - plunged;
                if since > 0 && since % SLIDE_TICKS == 0 {
                    self.slides(None, &now, tick, cues);
                }
            }
        }
    }

    /// `way` in the ship plane, unit; None: down each piece's own slope.
    fn slides(&self, way: Option<Vec3>, pose: &Arc<ShipPose>, tick: i32, cues: &mut Vec<FxCue>) {
        let is_whole = whole(pose);
        let standing = &pose.standing;
        let places = if is_whole { 1 } else { standing.len() };
        for place in 0..places {
            let piece = if is_whole {
                Arc::clone(pose)
            } else {
                pose.of_piece(standing[place])
            };
            let downhill = way.unwrap_or_else(|| downhill(&piece));
            if downhill.length_squared() == 0.0 {
                continue;
            }

            let stretch = if is_whole {
                fx_pieces::everywhere()
            } else {
                fx_pieces::stretch(standing, &self.schedule, place)
            };
            for platform in &self.layout.platforms {
                if pose.collapsed.contains(&platform.name) {
                    continue;
                }

                let Some(area) = fx_pieces::cut(platform.area, stretch) else {
                    continue;
                };
                if highest(area, platform.height, &piece) < SLIDE_DRY {
                    continue;
                }

                let middle = area.get_center();
                let mut slide = FxCue::new(
                    What::Slide,
                    tick,
                    Vec3::new(middle.x, platform.height, middle.y),
                );
                slide.end = Vec3::new(area.size.x * 0.5, 0.0, area.size.y * 0.5);
                slide.toward = downhill;
                slide.on = if is_whole { -1 } else { standing[place] };
                cues.push(slide);
            }
        }
    }

    fn collapse(&self, platform: &ShipPlatform, tick: i32, cues: &mut Vec<FxCue>) {
        let middle = platform.area.get_center();
        let at = Vec3::new(middle.x, platform.height, middle.y);
        let mut cloud = FxCue::new(What::Cloud, tick, at + Vec3::UP * CLOUD_LIFT);
        cloud.radius = platform.area.size.length() * 0.5;
        cues.push(cloud);
        let mut splinters = FxCue::new(What::Splinters, tick, at);
        splinters.strength = LANDING_SPLINTERS;
        cues.push(splinters);
        let mut planks = FxCue::new(What::Planks, tick, at);
        planks.radius = DEBRIS_REACH;
        cues.push(planks);
        let mut chunks = FxCue::new(What::Chunks, tick, at);
        chunks.end = Vec3::new(platform.area.size.x * 0.5, 0.0, platform.area.size.y * 0.5);
        chunks.radius = platform.height - self.floor_beneath(platform);
        cues.push(chunks);
        let area = platform.area;
        for way in 0..2 {
            let side = if way == 0 { -1.0 } else { 1.0 };
            let z = if side < 0.0 {
                area.position.y
            } else {
                area.end().y
            };
            for index in 0..COLLAPSE_PIECES {
                let x = area.position.x
                    + (area.end().x - area.position.x) * ((index as f64 + 0.5) / 2.0);
                let piece = if index == 0 {
                    Piece::Plank
                } else {
                    Piece::Chair
                };
                sea_planner::throw(
                    &self.layout,
                    piece,
                    Vec3::new(x, platform.height, z),
                    Vec3::new(0.0, 0.0, side),
                    tick,
                    cues,
                );
            }
        }
    }

    /// Where its deck lands if it gives way; its own height when none (ShipSpace.floor_beneath).
    pub fn floor_beneath(&self, platform: &ShipPlatform) -> f64 {
        let middle = platform.area.get_center();
        let beneath = self
            .layout
            .platforms
            .iter()
            .filter(|other| other.height < platform.height && other.contains(middle.x, middle.y))
            .map(|other| other.height)
            .fold(f64::NEG_INFINITY, f64::max);
        if beneath == f64::NEG_INFINITY {
            platform.height
        } else {
            beneath
        }
    }
}

/// In the ship plane, unit.
pub fn downhill(pose: &ShipPose) -> Vec3 {
    let downhill = pose.ship_gravity(1.0);
    Vec3::new(downhill.x, 0.0, downhill.z).normalized()
}

/// Over the sea.
fn highest(area: Rect2, height: f64, pose: &ShipPose) -> f64 {
    let mut highest = f64::NEG_INFINITY;
    for corner in 0..4 {
        let x = if corner == 1 || corner == 2 {
            area.end().x
        } else {
            area.position.x
        };
        let z = if corner >= 2 {
            area.end().y
        } else {
            area.position.y
        };
        highest = highest.max(pose.world_height(Vec3::new(x, height, z)));
    }

    highest
}
