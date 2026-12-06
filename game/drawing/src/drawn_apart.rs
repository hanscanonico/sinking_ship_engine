//! The parts of her that move as she sinks, and so are drawn apart from her one body mesh
//! (Unity's `DrawnApart`, for `StructureView`): every deck the schedule collapses, and every
//! blocker a funnel of hers stands on (`FallenFunnels::stands_on`), the funnels that never
//! fall among them. A function of her layout and her schedule, the same at every tick.
//!
//! Unity held her objects by reference; here they are held by index in her layout (her
//! platforms, her blockers), as her body's drawing reads them.
//!
//! **Client glue.** Draw each platform in `platforms` as a node of its own, hidden as its
//! collapse (`collapses`) comes (`DeckWreck` breaks it up), and each blocker in `blockers`
//! under its funnel's node, which follows `ShipPose::falls`.

use sim::fallen_funnels::FallenFunnels;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::sink_event::EventKind;
use sim::sink_schedule::{Scheduled, SinkSchedule};
use sim::sinking::ship_fitting::{FittingKind, ShipFitting};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, Default)]
pub struct DrawnApart {
    /// Her platforms drawn apart, by index.
    pub platforms: HashSet<usize>,
    /// Her blockers drawn apart, by index.
    pub blockers: HashSet<usize>,
    /// Per funnel blocker drawn apart, the funnel standing on it.
    pub funnels: BTreeMap<usize, ShipFitting>,
    /// Per deck drawn apart, its collapse as the schedule has it.
    pub collapses: BTreeMap<usize, Scheduled>,
}

impl DrawnApart {
    pub fn of(layout: &ShipLayout, schedule: Option<&SinkSchedule>) -> DrawnApart {
        let mut apart = DrawnApart::default();
        let Some(structure) = layout.structure.as_ref() else {
            return apart;
        };

        for fitting in &structure.fittings {
            if fitting.kind != FittingKind::Funnel {
                continue;
            }

            for (index, blocker) in layout.blockers.iter().enumerate() {
                if blocker.shape == BlockerShape::Cylinder
                    && !apart.blockers.contains(&index)
                    && FallenFunnels::stands_on(fitting, blocker)
                {
                    apart.blockers.insert(index);
                    apart.funnels.insert(index, fitting.clone());
                    break;
                }
            }
        }

        let Some(schedule) = schedule else {
            return apart;
        };

        for scheduled in schedule.scheduled_events() {
            if scheduled.event.kind != EventKind::Collapse {
                continue;
            }

            let found = layout
                .platforms
                .iter()
                .position(|each| each.name == scheduled.event.platform);
            if let Some(platform) = found {
                if !apart.collapses.contains_key(&platform) {
                    apart.platforms.insert(platform);
                    apart.collapses.insert(platform, scheduled.clone());
                }
            }
        }

        apart
    }
}
