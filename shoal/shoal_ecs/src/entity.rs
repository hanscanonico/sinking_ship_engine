//! Entity handles and their allocator.

use std::fmt;

/// A handle to an entity: a slot index plus a generation that changes every
/// time the slot is reused, so a stale handle never reaches a new entity.
///
/// Handles are plain data (`Copy`, `Ord`, `Hash`); ordering is by index, then
/// generation. Indices are reused (most recently freed first), deterministically.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Entity {
    index: u32,
    generation: u32,
}

impl Entity {
    /// The slot index (dense, starting at 0).
    pub fn index(self) -> u32 {
        self.index
    }

    /// How many times the slot was freed before this entity took it (wrapping).
    pub fn generation(self) -> u32 {
        self.generation
    }

    /// Packs the handle into 64 bits: generation in the high half, index in the low.
    pub fn to_bits(self) -> u64 {
        (u64::from(self.generation) << 32) | u64::from(self.index)
    }

    /// Inverse of [`Entity::to_bits`].
    pub fn from_bits(bits: u64) -> Self {
        Entity {
            index: bits as u32,
            generation: (bits >> 32) as u32,
        }
    }
}

impl fmt::Debug for Entity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}v{}", self.index, self.generation)
    }
}

/// Where an entity's components live.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Location {
    pub archetype: usize,
    pub row: usize,
}

struct Slot {
    generation: u32,
    location: Option<Location>,
}

/// Slot allocator with a LIFO free list (deterministic reuse order).
#[derive(Default)]
pub(crate) struct Entities {
    slots: Vec<Slot>,
    free: Vec<u32>,
    alive: usize,
}

impl Entities {
    pub fn alloc(&mut self, location: Location) -> Entity {
        self.alive += 1;
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.location = Some(location);
            return Entity {
                index,
                generation: slot.generation,
            };
        }
        let index = u32::try_from(self.slots.len()).expect("more than u32::MAX entities");
        self.slots.push(Slot {
            generation: 0,
            location: Some(location),
        });
        Entity {
            index,
            generation: 0,
        }
    }

    /// Frees a live entity's slot.
    pub fn free(&mut self, entity: Entity) {
        let slot = &mut self.slots[entity.index as usize];
        debug_assert_eq!(slot.generation, entity.generation);
        slot.generation = slot.generation.wrapping_add(1);
        slot.location = None;
        self.free.push(entity.index);
        self.alive -= 1;
    }

    pub fn location(&self, entity: Entity) -> Option<Location> {
        let slot = self.slots.get(entity.index as usize)?;
        if slot.generation == entity.generation {
            slot.location
        } else {
            None
        }
    }

    /// Updates the location of a live entity (by slot index).
    pub fn set_location(&mut self, index: u32, location: Location) {
        self.slots[index as usize].location = Some(location);
    }

    pub fn alive(&self) -> usize {
        self.alive
    }
}
