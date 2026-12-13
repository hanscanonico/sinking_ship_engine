//! What moves as she sinks, drawn apart from her body mesh: collapsing decks, funnels' blockers.

use sim::fallen_funnels::FallenFunnels;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::sink_event::EventKind;
use sim::sink_schedule::{Scheduled, SinkSchedule};
use sim::sinking::ship_fitting::{FittingKind, ShipFitting};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, Default)]
pub struct DrawnApart {
    pub platforms: HashSet<usize>,
    pub blockers: HashSet<usize>,
    /// Funnel blocker's index to the funnel standing on it.
    pub funnels: BTreeMap<usize, ShipFitting>,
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
