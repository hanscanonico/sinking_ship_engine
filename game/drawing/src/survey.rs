//! What every family of her fittings reads of one layout, worked out once and shared.

use crate::casements::{self, Casement};
use crate::hull_shape::HullShape;
use crate::room_kind::RoomKind;
use crate::room_walls::RoomWalls;
use crate::wall_dresser::{self, Pane};
use glam::Vec3 as GVec3;
use sim::ship_layout::ShipLayout;
use std::sync::{Arc, OnceLock};

pub struct Survey {
    layout: Arc<ShipLayout>,
    walls: OnceLock<RoomWalls>,
    shell: OnceLock<Option<HullShape>>,
    windows: OnceLock<(Vec<Pane>, Vec<Casement>)>,
}

impl Survey {
    pub fn new(layout: &Arc<ShipLayout>) -> Survey {
        Survey {
            layout: Arc::clone(layout),
            walls: OnceLock::new(),
            shell: OnceLock::new(),
            windows: OnceLock::new(),
        }
    }

    pub fn layout(&self) -> &Arc<ShipLayout> {
        &self.layout
    }

    /// A copy of one's own to search with.
    pub fn walls(&self) -> RoomWalls {
        self.walls
            .get_or_init(|| RoomWalls::new(Arc::clone(&self.layout)))
            .clone()
    }

    /// The one classification her fittings read (RoomWalls::kinds).
    pub fn kinds(&self) -> &[RoomKind] {
        let walls = self
            .walls
            .get_or_init(|| RoomWalls::new(Arc::clone(&self.layout)));
        if let Some(kinds) = walls.worked_out_kinds() {
            return kinds;
        }
        walls.clone().kinds();
        walls.worked_out_kinds().unwrap_or_default()
    }

    /// None on a ship of one section or none.
    pub fn shell(&self) -> Option<&HullShape> {
        self.shell
            .get_or_init(|| {
                let sections = self.layout.structure.as_ref()?.sections.len();
                (sections > 1).then(|| HullShape::of(&self.layout))
            })
            .as_ref()
    }

    /// `indoors` is the layout's own, so the first asker's answer holds for all.
    fn windows(&self, indoors: Option<&dyn Fn(GVec3) -> bool>) -> &(Vec<Pane>, Vec<Casement>) {
        self.windows.get_or_init(|| {
            let mut walls = self.walls();
            let lights = wall_dresser::glass(&self.layout, &mut walls, indoors);
            casements::hang(&self.layout, &mut walls, lights)
        })
    }

    /// What of her rooms' walls is glass, a hall's lights as the windows hung before them.
    pub fn panes(&self, indoors: Option<&dyn Fn(GVec3) -> bool>) -> &[Pane] {
        &self.windows(indoors).0
    }

    pub fn casements(&self, indoors: Option<&dyn Fn(GVec3) -> bool>) -> &[Casement] {
        &self.windows(indoors).1
    }
}
