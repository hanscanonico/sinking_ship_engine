//! The renderer's tables of meshes, materials and textures (ADR 0016, 0063): a handle is a
//! slot's number and the slot's generation then, a freed slot is taken again by the next thing
//! added under a new generation, and a mesh's buffers know how much they hold so a mesh
//! rewritten every frame is written in place while it fits. Plain bookkeeping, no device: the
//! tests run on the CPU.

/// A slot and its generation when its thing was put there: names that thing only, never one
/// put in the same slot after it was removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Key {
    pub(crate) index: u32,
    pub(crate) generation: u32,
}

impl Key {
    /// The generation no slot ever reaches: a key with it names nothing.
    pub(crate) const DETACHED: u32 = u32::MAX;
}

/// A public handle over a [`Key`]: its fields private, so a game holds only what a renderer
/// gave it (or [`placeholder`](MeshHandle::placeholder)s, which name nothing).
macro_rules! handle {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name {
            index: u32,
            generation: u32,
        }

        impl $name {
            /// A handle no renderer gave and none will take: for tests of code that only
            /// carries handles. Drawn, it is a stale handle (skipped and counted).
            pub const fn placeholder(index: u32) -> Self {
                Self {
                    index,
                    generation: $crate::slots::Key::DETACHED,
                }
            }

            /// Its slot's number: unique among the things held at one time, taken again after.
            pub const fn index(self) -> u32 {
                self.index
            }

            pub(crate) const fn key(self) -> $crate::slots::Key {
                $crate::slots::Key {
                    index: self.index,
                    generation: self.generation,
                }
            }

            pub(crate) const fn of(key: $crate::slots::Key) -> Self {
                Self {
                    index: key.index,
                    generation: key.generation,
                }
            }
        }
    };
}
pub(crate) use handle;

/// Things by slot: a removed thing leaves its slot free, its generation moved on, and the next
/// added takes the slot freed last.
pub(crate) struct Slots<T> {
    items: Vec<Option<T>>,
    /// Each slot's generation: what its thing's key holds, one more once it is removed.
    generations: Vec<u32>,
    free: Vec<u32>,
    held: usize,
    /// While recording, the keys given since, less those removed since.
    recorded: Option<Vec<Key>>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Slots {
            items: Vec::new(),
            generations: Vec::new(),
            free: Vec::new(),
            held: 0,
            recorded: None,
        }
    }
}

impl<T> Slots<T> {
    /// Puts a thing in a free slot, or a new one: its key.
    pub fn insert(&mut self, item: T) -> Key {
        let key = self.place(item);
        if let Some(recorded) = &mut self.recorded {
            recorded.push(key);
        }
        key
    }

    fn place(&mut self, item: T) -> Key {
        self.held += 1;
        let index = match self.free.pop() {
            Some(index) => {
                debug_assert!(self.items[index as usize].is_none());
                self.items[index as usize] = Some(item);
                index
            }
            None => {
                self.items.push(Some(item));
                self.generations.push(0);
                self.items.len() as u32 - 1
            }
        };
        Key {
            index,
            generation: self.generations[index as usize],
        }
    }

    /// Takes a thing out, freeing its slot; nothing for a key stale or never given. A slot
    /// whose generations are spent (4 billion removals) is never given again.
    pub fn remove(&mut self, key: Key) -> Option<T> {
        if !self.live(key) {
            return None;
        }
        let i = key.index as usize;
        let item = self.items[i].take();
        self.held -= 1;
        self.generations[i] += 1;
        if self.generations[i] != Key::DETACHED {
            self.free.push(key.index);
        }
        if let Some(recorded) = &mut self.recorded {
            recorded.retain(|&k| k != key);
        }
        item
    }

    /// Starts noting the keys given (a recording already going starts again).
    pub fn record(&mut self) {
        self.recorded = Some(Vec::new());
    }

    /// The keys given since `record`, and still held: the recording stops.
    pub fn take_recorded(&mut self) -> Vec<Key> {
        self.recorded.take().unwrap_or_default()
    }

    pub fn get(&self, key: Key) -> Option<&T> {
        if self.generation(key.index) != Some(key.generation) {
            return None;
        }
        self.items[key.index as usize].as_ref()
    }

    pub fn get_mut(&mut self, key: Key) -> Option<&mut T> {
        if self.generation(key.index) != Some(key.generation) {
            return None;
        }
        self.items[key.index as usize].as_mut()
    }

    /// Whether a key names a thing held: not removed, its slot not taken again since.
    pub fn live(&self, key: Key) -> bool {
        self.get(key).is_some()
    }

    /// A slot's generation now: a key of it with another is stale.
    pub fn generation(&self, index: u32) -> Option<u32> {
        self.generations.get(index as usize).copied()
    }

    /// How many things are held.
    pub fn count(&self) -> usize {
        self.held
    }

    /// Each slot's generation and thing, or none where it is free, by slot.
    pub fn each(&self) -> impl Iterator<Item = (u32, Option<&T>)> {
        self.generations
            .iter()
            .copied()
            .zip(self.items.iter().map(Option::as_ref))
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
    fn a_freed_slot_is_taken_again_last_freed_first_under_a_new_generation() {
        let mut slots = Slots::default();
        let [a, b, c] = ["a", "b", "c"].map(|s| slots.insert(s));
        assert_eq!([a.index, b.index, c.index], [0, 1, 2]);
        assert_eq!(slots.remove(b), Some("b"));
        assert_eq!(slots.remove(a), Some("a"));
        assert!(!slots.live(a) && !slots.live(b) && slots.live(c));
        assert_eq!(slots.count(), 1);
        assert_eq!(slots.each().count(), 3);
        let d = slots.insert("d");
        let e = slots.insert("e");
        assert_eq!((d.index, e.index), (a.index, b.index));
        assert_eq!((d.generation, e.generation), (1, 1));
        assert_eq!(slots.insert("f").index, 3);
        assert_eq!(slots.get(d), Some(&"d"));
        assert_eq!(slots.count(), 4);
    }

    #[test]
    fn a_stale_key_names_nothing_once_its_slot_is_taken_again() {
        let mut slots = Slots::default();
        let old = slots.insert(1);
        slots.remove(old);
        let new = slots.insert(2);
        assert_eq!(old.index, new.index);
        assert_eq!(slots.get(old), None);
        assert!(!slots.live(old));
        assert_eq!(slots.get_mut(old), None);
        // Removing by the stale key leaves the new holder be.
        assert_eq!(slots.remove(old), None);
        assert_eq!(slots.get(new), Some(&2));
        assert_eq!(slots.generation(new.index), Some(new.generation));
        let detached = Key {
            index: new.index,
            generation: Key::DETACHED,
        };
        assert!(!slots.live(detached));
    }

    #[test]
    fn removing_twice_or_out_of_range_frees_nothing() {
        let mut slots = Slots::default();
        let a = slots.insert(1);
        assert_eq!(slots.remove(a), Some(1));
        assert_eq!(slots.remove(a), None);
        let never = Key {
            index: 7,
            generation: 0,
        };
        assert_eq!(slots.remove(never), None);
        // The slot was freed once, so it is given once.
        assert_eq!(slots.insert(2).index, a.index);
        assert_eq!(slots.insert(3).index, 1);
        let each: Vec<_> = slots.each().map(|(_, s)| s.copied()).collect();
        assert_eq!(each, [Some(2), Some(3)]);
    }

    #[test]
    fn a_slot_whose_generations_are_spent_is_not_given_again() {
        let mut slots = Slots::default();
        let a = slots.insert(1);
        slots.generations[0] = Key::DETACHED - 1;
        let worn = Key {
            index: a.index,
            generation: Key::DETACHED - 1,
        };
        assert_eq!(slots.remove(worn), Some(1));
        assert_eq!(slots.insert(2).index, 1);
        assert_eq!(slots.count(), 1);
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
        assert_eq!(b.index, gone.index);
        let c = slots.insert(4);
        slots.remove(c);
        assert_eq!(slots.take_recorded(), [a, b]);
        assert!(slots.take_recorded().is_empty());
        for key in [a, b] {
            slots.remove(key);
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
