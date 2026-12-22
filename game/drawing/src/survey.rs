//! What every family of her fittings reads of one layout, worked out once and shared.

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
    panes: OnceLock<Vec<Pane>>,
}

impl Survey {
    pub fn new(layout: &Arc<ShipLayout>) -> Survey {
        Survey {
            layout: Arc::clone(layout),
            walls: OnceLock::new(),
            shell: OnceLock::new(),
            panes: OnceLock::new(),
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
    pub fn panes(&self, indoors: Option<&dyn Fn(GVec3) -> bool>) -> &[Pane] {
        self.panes
            .get_or_init(|| wall_dresser::glass(&self.layout, &mut self.walls(), indoors))
    }
}
