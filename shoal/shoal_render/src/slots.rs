//! The renderer's tables of meshes, materials and textures (ADR 0012): a handle is a slot's
//! number, a freed slot is taken again by the next thing added, and a mesh's buffers know how
//! much they hold so a mesh rewritten every frame is written in place while it fits. Plain
//! bookkeeping, no device: the tests run on the CPU.

/// Things by slot: a removed thing leaves its slot free, and the next added takes the slot
/// freed last.
pub(crate) struct Slots<T> {
    items: Vec<Option<T>>,
    free: Vec<u32>,
    /// While recording, the slots taken since, less those removed since.
    recorded: Option<Vec<u32>>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Slots {
            items: Vec::new(),
            free: Vec::new(),
            recorded: None,
        }
    }
}

impl<T> Slots<T> {
    /// Puts a thing in a free slot, or a new one: its slot.
    pub fn insert(&mut self, item: T) -> u32 {
        let slot = self.place(item);
        if let Some(recorded) = &mut self.recorded {
            recorded.push(slot);
        }
        slot
    }

    fn place(&mut self, item: T) -> u32 {
        match self.free.pop() {
            Some(slot) => {
                debug_assert!(self.items[slot as usize].is_none());
                self.items[slot as usize] = Some(item);
                slot
            }
            None => {
                self.items.push(Some(item));
                self.items.len() as u32 - 1
            }
        }
    }

    /// Takes a thing out, freeing its slot; nothing for a slot already free or never given.
    pub fn remove(&mut self, slot: u32) -> Option<T> {
        let item = self.items.get_mut(slot as usize)?.take()?;
        self.free.push(slot);
        if let Some(recorded) = &mut self.recorded {
            recorded.retain(|&s| s != slot);
        }
        Some(item)
    }

    /// Starts noting the slots taken (a recording already going starts again).
    pub fn record(&mut self) {
        self.recorded = Some(Vec::new());
    }

    /// The slots taken since `record`, and still held: the recording stops.
    pub fn take_recorded(&mut self) -> Vec<u32> {
        self.recorded.take().unwrap_or_default()
    }

    pub fn get(&self, slot: u32) -> Option<&T> {
        self.items.get(slot as usize)?.as_ref()
    }

    pub fn get_mut(&mut self, slot: u32) -> Option<&mut T> {
        self.items.get_mut(slot as usize)?.as_mut()
    }

    /// Whether a slot holds a thing.
    pub fn live(&self, slot: u32) -> bool {
        self.get(slot).is_some()
    }

    /// How many things are held.
    pub fn count(&self) -> usize {
        self.items.len() - self.free.len()
    }

    /// Each slot's thing, or none where it is free, by slot.
    pub fn each(&self) -> impl Iterator<Item = Option<&T>> {
        self.items.iter().map(Option::as_ref)
    }
}

/// How many corners and indices a mesh's buffers hold, and whether they are shared with other
/// parts (`add_mesh_parts`), so not the mesh's own to rewrite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Room {
    pub vertices: u64,
    pub indices: u64,
    pub shared: bool,
}

/// What rewriting a mesh takes: for its corners and its indices each, new buffers of so many
/// (`Some`) or a write into the old (`None`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rewrite {
    pub vertices: Option<u64>,
    pub indices: Option<u64>,
}

/// The least a mesh's buffers are made to hold once it is rewritten.
pub(crate) const LEAST_ROOM: u64 = 64;

impl Room {
    /// What rewriting the mesh with so many corners and indices takes: in place where they fit
    /// its own buffers; else buffers grown to the next power of two (a mesh redrawn every frame
    /// that grows a little does not reallocate every frame). A shared part always gets buffers
    /// of its own.
    pub fn rewrite(&self, vertices: u64, indices: u64) -> Rewrite {
        let grow = |had: u64, need: u64| {
            (self.shared || need > had).then(|| need.max(LEAST_ROOM).next_power_of_two())
        };
        Rewrite {
            vertices: grow(self.vertices, vertices),
            indices: grow(self.indices, indices),
        }
    }

    /// The room after a rewrite.
    pub fn after(&self, rewrite: Rewrite) -> Room {
        Room {
            vertices: rewrite.vertices.unwrap_or(self.vertices),
            indices: rewrite.indices.unwrap_or(self.indices),
            shared: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_freed_slot_is_taken_again_last_freed_first() {
        let mut slots = Slots::default();
        let [a, b, c] = ["a", "b", "c"].map(|s| slots.insert(s));
        assert_eq!([a, b, c], [0, 1, 2]);
        assert_eq!(slots.remove(b), Some("b"));
        assert_eq!(slots.remove(a), Some("a"));
        assert!(!slots.live(a) && !slots.live(b) && slots.live(c));
        assert_eq!(slots.count(), 1);
        assert_eq!(slots.each().count(), 3);
        assert_eq!(slots.insert("d"), a);
        assert_eq!(slots.insert("e"), b);
        assert_eq!(slots.insert("f"), 3);
        assert_eq!(slots.get(a), Some(&"d"));
        assert_eq!(slots.count(), 4);
    }

    #[test]
    fn removing_twice_or_out_of_range_frees_nothing() {
        let mut slots = Slots::default();
        let a = slots.insert(1);
        assert_eq!(slots.remove(a), Some(1));
        assert_eq!(slots.remove(a), None);
        assert_eq!(slots.remove(7), None);
        // The slot was freed once, so it is given once.
        assert_eq!(slots.insert(2), a);
        assert_eq!(slots.insert(3), 1);
        let each: Vec<_> = slots.each().map(|s| s.copied()).collect();
        assert_eq!(each, [Some(2), Some(3)]);
    }

    #[test]
    fn a_recording_keeps_what_was_added_and_not_removed_since() {
        let mut slots = Slots::default();
        let kept = slots.insert(0);
        let gone = slots.insert(1);
        slots.record();
        let a = slots.insert(2);
        slots.remove(gone);
        let b = slots.insert(3);
        assert_eq!(b, gone);
        let c = slots.insert(4);
        slots.remove(c);
        assert_eq!(slots.take_recorded(), [a, b]);
        assert!(slots.take_recorded().is_empty());
        for slot in [a, b] {
            slots.remove(slot);
        }
        assert_eq!(slots.count(), 1);
        assert!(slots.live(kept));
    }

    #[test]
    fn a_rewrite_that_fits_is_in_place_and_one_that_does_not_grows() {
        let room = Room {
            vertices: 100,
            indices: 300,
            shared: false,
        };
        let fits = room.rewrite(100, 120);
        assert_eq!(
            fits,
            Rewrite {
                vertices: None,
                indices: None
            }
        );
        assert_eq!(room.after(fits), room);
        let grows = room.rewrite(101, 120);
        assert_eq!(grows.vertices, Some(128));
        assert_eq!(grows.indices, None);
        assert_eq!(
            room.after(grows),
            Room {
                vertices: 128,
                indices: 300,
                shared: false
            }
        );
        // Small meshes get room to grow into.
        let tiny = Room {
            vertices: 0,
            indices: 0,
            shared: false,
        };
        assert_eq!(tiny.rewrite(4, 6).vertices, Some(LEAST_ROOM));
    }

    #[test]
    fn a_shared_part_rewritten_gets_buffers_of_its_own() {
        let part = Room {
            vertices: 1000,
            indices: 1000,
            shared: true,
        };
        let rewrite = part.rewrite(10, 12);
        assert_eq!(rewrite.vertices, Some(LEAST_ROOM));
        assert_eq!(rewrite.indices, Some(LEAST_ROOM));
        assert!(!part.after(rewrite).shared);
    }
}
