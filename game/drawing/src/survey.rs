//! What every family of her fittings reads of one layout, worked out once and shared by them
//! all (as `BodyFrame` is by her body's workers): her rooms' walls and each room's kind, her
//! shell's shape, the panes in her rooms' sides. Each is worked out when first asked for, by
//! whichever family asks first, on whatever worker it runs.

use crate::hull_shape::HullShape;
use crate::room_kind::RoomKind;
use crate::room_walls::RoomWalls;
use crate::wall_dresser::{self, Pane};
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

    /// Her rooms' walls, a copy of one's own to search with.
    pub fn walls(&self) -> RoomWalls {
        self.walls
            .get_or_init(|| RoomWalls::new(Arc::clone(&self.layout)))
            .clone()
    }

    /// Every room's kind, a narrow room a passage or a cuddy by its doorways (RoomWalls::kinds):
    /// the one classification her fittings read.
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

    /// Her shell's shape, on a ship of more than one section; None on one of one or none.
    pub fn shell(&self) -> Option<&HullShape> {
        self.shell
            .get_or_init(|| {
                let sections = self.layout.structure.as_ref()?.sections.len();
                (sections > 1).then(|| HullShape::of(&self.layout))
            })
            .as_ref()
    }

    /// The panes of her portholes and windows, each in the room it looks into
    /// (`wall_dresser::glass`).
    pub fn panes(&self) -> &[Pane] {
        self.panes
            .get_or_init(|| wall_dresser::glass(&self.layout, &mut self.walls()))
    }
}
