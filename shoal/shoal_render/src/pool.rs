//! The mesh pool (ADR 0047): static meshes sub-allocated in a few large vertex and index
//! buffers, so that consecutive draws of different meshes bind no buffers between them and a
//! run of them can be one multi-draw. Each page is a vertex buffer and an index buffer; a mesh
//! (or every part of one `add_mesh_parts`) takes a range of each in one page, drawn by its base
//! vertex and first index. The ranges' bookkeeping is plain and runs on the CPU in the tests.

use crate::Vertex;

/// The first page's room, in corners and indices; each page after holds twice the last's, up to
/// [`PAGE_MOST_VERTICES`] and [`PAGE_MOST_INDICES`] (a mesh larger than that gets a page its size).
pub(crate) const PAGE_FIRST_VERTICES: u64 = 1 << 16;
pub(crate) const PAGE_FIRST_INDICES: u64 = 1 << 18;
/// 2^21 corners of 48 bytes: 96 MiB; 2^23 indices: 32 MiB.
pub(crate) const PAGE_MOST_VERTICES: u64 = 1 << 21;
pub(crate) const PAGE_MOST_INDICES: u64 = 1 << 23;

/// Free stretches of a buffer, in elements: first fit, freed stretches joined to their
/// neighbours.
#[derive(Debug)]
pub(crate) struct Ranges {
    /// (start, length), by start, none touching another.
    free: Vec<(u64, u64)>,
}

impl Ranges {
    /// A buffer of `capacity` elements, all free.
    pub fn new(capacity: u64) -> Ranges {
        Ranges {
            free: if capacity > 0 {
                vec![(0, capacity)]
            } else {
                Vec::new()
            },
        }
    }

    /// The start of `n` elements taken from the first stretch they fit, or none.
    pub fn take(&mut self, n: u64) -> Option<u64> {
        let k = self.free.iter().position(|&(_, len)| len >= n)?;
        let (start, len) = self.free[k];
        if len == n {
            self.free.remove(k);
        } else {
            self.free[k] = (start + n, len - n);
        }
        Some(start)
    }

    /// Whether `n` elements fit in one stretch.
    pub fn fits(&self, n: u64) -> bool {
        self.free.iter().any(|&(_, len)| len >= n)
    }

    /// Gives back `n` elements from `start`, joining the stretches either side.
    pub fn give(&mut self, start: u64, n: u64) {
        if n == 0 {
            return;
        }
        let k = self.free.partition_point(|&(s, _)| s < start);
        debug_assert!(
            k == 0 || self.free[k - 1].0 + self.free[k - 1].1 <= start,
            "a stretch given back twice"
        );
        debug_assert!(
            k == self.free.len() || start + n <= self.free[k].0,
            "a stretch given back twice"
        );
        let joins_before = k > 0 && self.free[k - 1].0 + self.free[k - 1].1 == start;
        let joins_after = k < self.free.len() && start + n == self.free[k].0;
        match (joins_before, joins_after) {
            (true, true) => {
                self.free[k - 1].1 += n + self.free[k].1;
                self.free.remove(k);
            }
            (true, false) => self.free[k - 1].1 += n,
            (false, true) => self.free[k] = (start, n + self.free[k].1),
            (false, false) => self.free.insert(k, (start, n)),
        }
    }

    /// Elements free in all.
    #[cfg(test)]
    pub fn free(&self) -> u64 {
        self.free.iter().map(|&(_, len)| len).sum()
    }
}

/// Where a pooled mesh's corners and indices are: its page, and the start and length of each
/// range there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub page: u32,
    pub vertices: (u64, u64),
    pub indices: (u64, u64),
}

/// The ranges of the pool's pages, without their buffers: where a mesh goes, and when a page
/// must be added.
#[derive(Debug, Default)]
pub(crate) struct Layout {
    /// Each page's free corners and indices, and its room.
    pages: Vec<(Ranges, Ranges, u64, u64)>,
}

impl Layout {
    /// Takes room for `v` corners and `i` indices in the first page that has both, or in a new
    /// page (its room returned beside the place: corners, indices).
    pub fn place(&mut self, v: u64, i: u64) -> (Place, Option<(u64, u64)>) {
        let found = self
            .pages
            .iter()
            .position(|(vf, inf, _, _)| vf.fits(v) && inf.fits(i));
        let (page, added) = match found {
            Some(page) => (page, None),
            None => {
                let k = self.pages.len().min(16) as u32;
                let rv = (PAGE_FIRST_VERTICES << k).min(PAGE_MOST_VERTICES).max(v);
                let ri = (PAGE_FIRST_INDICES << k).min(PAGE_MOST_INDICES).max(i);
                self.pages.push((Ranges::new(rv), Ranges::new(ri), rv, ri));
                (self.pages.len() - 1, Some((rv, ri)))
            }
        };
        let (vf, inf, _, _) = &mut self.pages[page];
        let vs = vf.take(v).expect("the corners fit the page found");
        let is = inf.take(i).expect("the indices fit the page found");
        (
            Place {
                page: page as u32,
                vertices: (vs, v),
                indices: (is, i),
            },
            added,
        )
    }

    /// Gives a place's ranges back to its page.
    pub fn free(&mut self, place: &Place) {
        let (vf, inf, _, _) = &mut self.pages[place.page as usize];
        vf.give(place.vertices.0, place.vertices.1);
        inf.give(place.indices.0, place.indices.1);
    }

    #[cfg(test)]
    fn free_in(&self, page: usize) -> (u64, u64) {
        let (vf, inf, _, _) = &self.pages[page];
        (vf.free(), inf.free())
    }
}

/// A place taken, and how many meshes (parts of one `add_mesh_parts`) still draw from it.
struct Taken {
    place: Place,
    users: u32,
}

/// The pool: its pages' buffers, their layout, and the places taken (by number, a mesh's
/// `MeshSlot::pooled`).
#[derive(Default)]
pub(crate) struct MeshPool {
    layout: Layout,
    /// Each page's vertex and index buffers.
    pages: Vec<(wgpu::Buffer, wgpu::Buffer)>,
    taken: crate::slots::Slots<Taken>,
}

/// A mesh's share of the pool: the buffers it draws from, where in them, and which place to
/// give back when it goes.
pub(crate) struct Pooled {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub base_vertex: i32,
    pub first_index: u32,
    pub taken: crate::slots::Key,
    pub page: u32,
}

impl MeshPool {
    /// Writes `vertices` and `indices` into the pool, for `users` meshes to draw from:
    /// the buffers and where they went, or none when either is empty or the corners are too
    /// many for a base vertex.
    pub fn add(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vertices: &[Vertex],
        indices: &[u32],
        users: u32,
    ) -> Option<Pooled> {
        let (v, i) = (vertices.len() as u64, indices.len() as u64);
        if v == 0 || i == 0 || users == 0 {
            return None;
        }
        let (place, added) = self.layout.place(v, i);
        if place.vertices.0 + v > i32::MAX as u64 {
            self.layout.free(&place);
            return None;
        }
        if let Some((rv, ri)) = added {
            let buffer = |label, size: u64, usage| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            self.pages.push((
                buffer(
                    "pooled vertices",
                    rv * std::mem::size_of::<Vertex>() as u64,
                    wgpu::BufferUsages::VERTEX,
                ),
                buffer("pooled indices", ri * 4, wgpu::BufferUsages::INDEX),
            ));
        }
        let (vb, ib) = &self.pages[place.page as usize];
        let vertex_size = std::mem::size_of::<Vertex>() as u64;
        queue.write_buffer(
            vb,
            place.vertices.0 * vertex_size,
            bytemuck::cast_slice(vertices),
        );
        queue.write_buffer(ib, place.indices.0 * 4, bytemuck::cast_slice(indices));
        let taken = self.taken.insert(Taken { place, users });
        Some(Pooled {
            vertices: vb.clone(),
            indices: ib.clone(),
            base_vertex: place.vertices.0 as i32,
            first_index: place.indices.0 as u32,
            taken,
            page: place.page,
        })
    }

    /// One mesh of place `taken` no longer draws from it: the last gives its ranges back.
    pub fn release(&mut self, taken: crate::slots::Key) {
        let Some(t) = self.taken.get_mut(taken) else {
            debug_assert!(false, "a pooled place released twice");
            return;
        };
        t.users -= 1;
        if t.users == 0 {
            let place = t.place;
            self.taken.remove(taken);
            self.layout.free(&place);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stretch_is_taken_first_fit_and_given_back_joined() {
        let mut r = Ranges::new(100);
        assert_eq!(r.take(30), Some(0));
        assert_eq!(r.take(30), Some(30));
        assert_eq!(r.take(30), Some(60));
        assert_eq!(r.take(30), None);
        assert!(r.fits(10) && !r.fits(11));
        r.give(30, 30);
        // The hole in the middle is taken before the tail.
        assert_eq!(r.take(5), Some(30));
        r.give(0, 30);
        r.give(60, 30);
        r.give(30, 5);
        // Everything joined again: one stretch of the whole.
        assert_eq!(r.free(), 100);
        assert_eq!(r.take(100), Some(0));
        assert_eq!(r.take(1), None);
    }

    #[test]
    fn a_stretch_given_back_between_two_joins_both() {
        let mut r = Ranges::new(9);
        for k in 0..3 {
            assert_eq!(r.take(3), Some(3 * k));
        }
        r.give(0, 3);
        r.give(6, 3);
        r.give(3, 3);
        assert_eq!(r.take(9), Some(0));
    }

    #[test]
    fn pages_double_and_a_large_mesh_gets_a_page_its_size() {
        let mut l = Layout::default();
        let (a, added) = l.place(10, 30);
        assert_eq!(added, Some((PAGE_FIRST_VERTICES, PAGE_FIRST_INDICES)));
        assert_eq!(a.page, 0);
        let (b, added) = l.place(10, 30);
        assert_eq!((b.page, added), (0, None));
        assert_eq!(b.vertices, (10, 10));
        assert_eq!(b.indices, (30, 30));
        // Too many corners for the first page: a second, twice its room.
        let (c, added) = l.place(PAGE_FIRST_VERTICES, 3);
        assert_eq!(c.page, 1);
        assert_eq!(
            added,
            Some((PAGE_FIRST_VERTICES * 2, PAGE_FIRST_INDICES * 2))
        );
        let huge = PAGE_MOST_VERTICES * 3;
        let (d, added) = l.place(huge, 6);
        assert_eq!(d.page, 2);
        assert_eq!(added.map(|a| a.0), Some(huge));
        // What is freed is taken again.
        l.free(&a);
        let (e, added) = l.place(10, 30);
        assert_eq!((e.page, e.vertices.0, e.indices.0, added), (0, 0, 0, None));
        l.free(&b);
        l.free(&e);
        assert_eq!(l.free_in(0), (PAGE_FIRST_VERTICES, PAGE_FIRST_INDICES));
    }
}
