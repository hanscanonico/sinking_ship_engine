//! A single-channel texture atlas packed in shelves, filled on demand.
//!
//! Glyphs land on shelves (rows of one height bucket). When the page is full it doubles, up
//! to `max_size`; past that the least recently used shelf that nothing drew this frame is
//! emptied and reused. Pixels live on the CPU; the GPU side copies the rows that changed.

/// Space left between entries so linear filtering never reads a neighbour.
pub const PADDING: u32 = 1;

/// Where an entry was put, in atlas pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub shelf: u32,
}

#[derive(Debug)]
struct Shelf<K> {
    y: u32,
    h: u32,
    cursor: u32,
    last_used: u64,
    keys: Vec<K>,
}

/// What [`Atlas::take_upload`] hands the GPU.
#[derive(Debug, PartialEq, Eq)]
pub enum Upload {
    /// Nothing changed.
    None,
    /// The page was (re)made at this size: create the texture and copy all of it.
    Full { size: u32 },
    /// Rows `y0..y1` changed (full width).
    Rows { y0: u32, y1: u32 },
}

#[derive(Debug)]
pub struct Atlas<K> {
    size: u32,
    max_size: u32,
    pixels: Vec<u8>,
    shelves: Vec<Shelf<K>>,
    next_y: u32,
    frame: u64,
    dirty: Option<(u32, u32)>,
    remade: bool,
    evictions: u64,
}

impl<K: Clone> Atlas<K> {
    pub fn new(size: u32, max_size: u32) -> Self {
        let size = size.max(16);
        Self {
            size,
            max_size: max_size.max(size),
            pixels: vec![0; (size * size) as usize],
            shelves: Vec::new(),
            next_y: 0,
            frame: 1,
            dirty: None,
            remade: true,
            evictions: 0,
        }
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// How many shelves have been emptied to make room so far.
    pub fn evictions(&self) -> u64 {
        self.evictions
    }

    pub fn frame(&self) -> u64 {
        self.frame
    }

    /// Start a new frame: entries touched from now on are this frame's.
    pub fn next_frame(&mut self) {
        self.frame += 1;
    }

    /// Mark a shelf used this frame (it will not be evicted before the next one).
    pub fn touch(&mut self, shelf: u32) {
        if let Some(s) = self.shelves.get_mut(shelf as usize) {
            s.last_used = self.frame;
        }
    }

    fn bucket(h: u32) -> u32 {
        // Heights rounded up to a multiple of 4 (8 at least) so similar glyphs share shelves.
        (h.max(8) + 3) & !3
    }

    /// Find room for a `w` × `h` entry for `key`. Returns the slot and the keys of entries
    /// evicted to make room (their slots are no longer valid), or `None` when even an
    /// emptied page cannot hold it.
    pub fn alloc(&mut self, key: K, w: u32, h: u32) -> Option<(Slot, Vec<K>)> {
        let (pw, ph) = (w + PADDING, h + PADDING);
        if pw > self.max_size || ph > self.max_size {
            return None;
        }
        let bh = Self::bucket(ph);
        loop {
            // An open shelf of a close height with room.
            let fit = self
                .shelves
                .iter()
                .enumerate()
                .filter(|(_, s)| s.h >= bh && s.h <= bh + bh / 2 + 4 && s.cursor + pw <= self.size)
                .min_by_key(|(_, s)| s.h)
                .map(|(i, _)| i);
            if let Some(i) = fit {
                return Some((self.place(i, key, pw, ph), Vec::new()));
            }
            // A new shelf at the bottom.
            if self.next_y + bh <= self.size && pw <= self.size {
                self.shelves.push(Shelf {
                    y: self.next_y,
                    h: bh,
                    cursor: 0,
                    last_used: self.frame,
                    keys: Vec::new(),
                });
                self.next_y += bh;
                let i = self.shelves.len() - 1;
                return Some((self.place(i, key, pw, ph), Vec::new()));
            }
            // A bigger page.
            if self.size < self.max_size {
                self.grow();
                continue;
            }
            // The least recently used shelf not drawn from this frame, tall enough.
            let victim = self
                .shelves
                .iter()
                .enumerate()
                .filter(|(_, s)| s.last_used < self.frame && s.h >= bh)
                .min_by_key(|(_, s)| (s.last_used, s.h))
                .map(|(i, _)| i)?;
            let s = &mut self.shelves[victim];
            let evicted = std::mem::take(&mut s.keys);
            s.cursor = 0;
            s.last_used = self.frame;
            self.evictions += 1;
            let slot = self.place(victim, key, pw, ph);
            return Some((slot, evicted));
        }
    }

    fn place(&mut self, shelf: usize, key: K, pw: u32, ph: u32) -> Slot {
        let s = &mut self.shelves[shelf];
        let slot = Slot {
            x: s.cursor,
            y: s.y,
            w: pw - PADDING,
            h: ph - PADDING,
            shelf: shelf as u32,
        };
        s.cursor += pw;
        s.last_used = self.frame;
        s.keys.push(key);
        slot
    }

    fn grow(&mut self) {
        let old = self.size;
        let new = (old * 2).min(self.max_size);
        let mut pixels = vec![0u8; (new * new) as usize];
        for y in 0..old {
            let src = &self.pixels[(y * old) as usize..((y + 1) * old) as usize];
            pixels[(y * new) as usize..(y * new + old) as usize].copy_from_slice(src);
        }
        self.pixels = pixels;
        self.size = new;
        self.remade = true;
        self.dirty = None;
    }

    /// Copy a `slot.w` × `slot.h` coverage image into the slot, and clear its padding.
    pub fn write(&mut self, slot: &Slot, data: &[u8]) {
        assert_eq!(data.len(), (slot.w * slot.h) as usize);
        let size = self.size as usize;
        let pw = (slot.w + PADDING).min(self.size - slot.x) as usize;
        for row in 0..(slot.h + PADDING).min(self.size - slot.y) {
            let at = (slot.y + row) as usize * size + slot.x as usize;
            let line = &mut self.pixels[at..at + pw];
            if row < slot.h {
                let src = &data[(row * slot.w) as usize..((row + 1) * slot.w) as usize];
                line[..slot.w as usize].copy_from_slice(src);
                line[slot.w as usize..].fill(0);
            } else {
                line.fill(0);
            }
        }
        let (y0, y1) = (slot.y, (slot.y + slot.h + PADDING).min(self.size));
        self.dirty = Some(match self.dirty {
            Some((a, b)) => (a.min(y0), b.max(y1)),
            None => (y0, y1),
        });
    }

    /// What changed since the last call, for the GPU copy.
    pub fn take_upload(&mut self) -> Upload {
        if std::mem::take(&mut self.remade) {
            self.dirty = None;
            return Upload::Full { size: self.size };
        }
        match self.dirty.take() {
            Some((y0, y1)) => Upload::Rows { y0, y1 },
            None => Upload::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlaps(a: &Slot, b: &Slot) -> bool {
        a.x < b.x + b.w + PADDING
            && b.x < a.x + a.w + PADDING
            && a.y < b.y + b.h + PADDING
            && b.y < a.y + a.h + PADDING
    }

    #[test]
    fn packs_without_overlap() {
        let mut atlas: Atlas<u32> = Atlas::new(128, 128);
        let mut slots = Vec::new();
        for i in 0..60u32 {
            let (w, h) = (5 + i % 11, 6 + (i * 7) % 13);
            let (s, ev) = atlas.alloc(i, w, h).expect("room");
            assert!(ev.is_empty());
            assert!(s.x + s.w <= 128 && s.y + s.h <= 128);
            slots.push(s);
        }
        for (i, a) in slots.iter().enumerate() {
            for b in &slots[i + 1..] {
                assert!(!overlaps(a, b), "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn grows_and_keeps_pixels() {
        let mut atlas: Atlas<u32> = Atlas::new(32, 128);
        assert_eq!(atlas.take_upload(), Upload::Full { size: 32 });
        let (s, _) = atlas.alloc(0, 4, 4).unwrap();
        atlas.write(&s, &[200; 16]);
        assert_eq!(atlas.take_upload(), Upload::Rows { y0: 0, y1: 5 });
        // Fill past the first page.
        for i in 1..40 {
            atlas.alloc(i, 14, 14).unwrap();
        }
        assert!(atlas.size() > 32);
        assert_eq!(atlas.pixels()[(s.y * atlas.size() + s.x) as usize], 200);
        assert_eq!(atlas.take_upload(), Upload::Full { size: atlas.size() });
    }

    #[test]
    fn evicts_the_least_recently_used_shelf_not_used_this_frame() {
        let mut atlas: Atlas<u32> = Atlas::new(64, 64);
        // Eight shelves of 8 px, four 15-px entries each.
        let mut first = Vec::new();
        for i in 0..32u32 {
            let (s, ev) = atlas.alloc(i, 15, 7).unwrap();
            assert!(ev.is_empty());
            first.push(s);
            if i % 4 == 3 {
                atlas.next_frame();
            }
        }
        // Everything is full; touch every shelf but the third this frame.
        for s in &first {
            if s.shelf != 2 {
                atlas.touch(s.shelf);
            }
        }
        let (slot, evicted) = atlas.alloc(99, 15, 7).unwrap();
        assert_eq!(slot.shelf, 2);
        assert_eq!(evicted, vec![8, 9, 10, 11]);
        assert_eq!(atlas.evictions(), 1);
        // Touch the reused shelf too: now nothing may be evicted this frame.
        for s in &first {
            atlas.touch(s.shelf);
        }
        let _ = atlas.alloc(100, 15, 7);
        let _ = atlas.alloc(101, 15, 7);
        let _ = atlas.alloc(102, 15, 7);
        assert!(atlas.alloc(103, 15, 7).is_none());
        atlas.next_frame();
        assert!(atlas.alloc(103, 15, 7).is_some());
    }

    #[test]
    fn refuses_what_cannot_fit() {
        let mut atlas: Atlas<u32> = Atlas::new(32, 64);
        assert!(atlas.alloc(0, 64, 4).is_none());
        assert!(atlas.alloc(1, 63, 63).is_some());
    }
}
