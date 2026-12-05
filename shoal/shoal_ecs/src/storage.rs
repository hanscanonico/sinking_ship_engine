//! Columnar archetype tables.

use std::alloc::{self, Layout};
use std::collections::HashMap;
use std::ptr::{self, NonNull};

use crate::component::{ComponentId, ComponentInfo, Components};
use crate::entity::Entity;

/// A type-erased `Vec` of one component type: the column of an archetype table.
///
/// Rows are kept in insertion order; removing a row shifts the later rows
/// down (an ordered remove), which is what keeps iteration in spawn order.
pub struct Column {
    data: NonNull<u8>,
    len: usize,
    cap: usize,
    item: Layout,
    drop: Option<unsafe fn(*mut u8)>,
}

// SAFETY: a column only ever holds values of one `Component` type, and
// `Component` requires `Send + Sync`; the raw pointer is uniquely owned.
unsafe impl Send for Column {}
// SAFETY: as above; shared access only hands out shared reads unless the
// owner (World/Query) proves exclusive access.
unsafe impl Sync for Column {}

impl Column {
    fn new(info: &ComponentInfo) -> Self {
        let item = info.layout;
        Column {
            // A well-aligned dangling pointer: valid for zero-sized accesses.
            data: NonNull::new(ptr::without_provenance_mut(item.align()))
                .expect("alignment is non-zero"),
            len: 0,
            cap: if item.size() == 0 { usize::MAX } else { 0 },
            item,
            drop: info.drop,
        }
    }

    /// Pointer to the first element (dangling but aligned if nothing is allocated).
    pub(crate) fn ptr(&self) -> *mut u8 {
        self.data.as_ptr()
    }

    /// Pointer to slot `row`.
    ///
    /// # Safety
    ///
    /// `row <= self.cap` (one past the end is allowed).
    pub(crate) unsafe fn at(&self, row: usize) -> *mut u8 {
        // SAFETY: `row * size` stays within (or one past) the allocation by
        // the caller's contract; for zero-sized items the offset is 0.
        unsafe { self.data.as_ptr().add(row * self.item.size()) }
    }

    /// Makes room for `additional` more elements.
    pub(crate) fn reserve(&mut self, additional: usize) {
        if self.cap - self.len >= additional {
            return; // always the case for zero-sized items (cap = usize::MAX)
        }
        let needed = self
            .len
            .checked_add(additional)
            .expect("column capacity overflow");
        let new_cap = needed.max(self.cap * 2).max(8);
        let new_layout = Layout::from_size_align(
            self.item
                .size()
                .checked_mul(new_cap)
                .expect("column capacity overflow"),
            self.item.align(),
        )
        .expect("column capacity overflow");
        let new = if self.cap == 0 {
            // SAFETY: `new_layout` has a non-zero size (item size > 0, new_cap >= 8).
            unsafe { alloc::alloc(new_layout) }
        } else {
            let old = Layout::from_size_align(self.item.size() * self.cap, self.item.align())
                .expect("existing layout is valid");
            // SAFETY: `data` was allocated with `old` by this allocator, and
            // the new size is non-zero and fits `isize` (checked by `Layout`).
            unsafe { alloc::realloc(self.data.as_ptr(), old, new_layout.size()) }
        };
        self.data = NonNull::new(new).unwrap_or_else(|| alloc::handle_alloc_error(new_layout));
        self.cap = new_cap;
    }

    /// Appends the value at `src`, moving it bitwise. Never panics if
    /// [`Column::reserve`] was called for it.
    ///
    /// # Safety
    ///
    /// `src` points to a valid value of this column's type, which the caller
    /// must not use or drop afterwards.
    pub(crate) unsafe fn push(&mut self, src: *const u8) {
        self.reserve(1);
        // SAFETY: `len < cap` after reserve, so slot `len` is in bounds and
        // uninitialised; `src` is valid for `size` bytes and cannot overlap
        // our spare capacity.
        unsafe { ptr::copy_nonoverlapping(src, self.at(self.len), self.item.size()) };
        self.len += 1;
    }

    /// Ordered removal: the value at `row` is moved to spare capacity and the
    /// later rows shift down. Returns the pointer to the removed value, which
    /// stays valid until the next push/reserve; the caller must read it or
    /// [`Column::drop_removed`] it. Never panics if `reserve(1)` was called first.
    ///
    /// # Safety
    ///
    /// `row < self.len`.
    pub(crate) unsafe fn remove_to_spare(&mut self, row: usize) -> *mut u8 {
        debug_assert!(row < self.len);
        self.reserve(1);
        let size = self.item.size();
        let old_len = self.len;
        // SAFETY: `old_len < cap` after reserve, so slot `old_len` is spare
        // and disjoint from `row`; the shifted range `row+1..old_len` is
        // initialised and `ptr::copy` handles the overlap.
        unsafe {
            ptr::copy_nonoverlapping(self.at(row), self.at(old_len), size);
            ptr::copy(self.at(row + 1), self.at(row), (old_len - row - 1) * size);
            self.len = old_len - 1;
            self.at(old_len)
        }
    }

    /// Drops the value left in spare capacity by the last [`Column::remove_to_spare`].
    ///
    /// # Safety
    ///
    /// Must follow `remove_to_spare` with no push/reserve in between, and the
    /// value must not have been read out.
    pub(crate) unsafe fn drop_removed(&mut self) {
        if let Some(drop) = self.drop {
            // SAFETY: the removed value sits at `len + 1` (see `remove_to_spare`)
            // and is still initialised and owned by nobody else.
            unsafe { drop(self.at(self.len + 1)) };
        }
    }

    /// Ordered removal of a value that was already moved out bitwise (e.g. by
    /// pushing it into another column): only shifts the later rows down.
    ///
    /// # Safety
    ///
    /// `row < self.len`, and the value at `row` must be treated as moved.
    pub(crate) unsafe fn remove_moved(&mut self, row: usize) {
        debug_assert!(row < self.len);
        let size = self.item.size();
        // SAFETY: both ranges lie within the initialised prefix; `ptr::copy`
        // handles the overlap.
        unsafe { ptr::copy(self.at(row + 1), self.at(row), (self.len - row - 1) * size) };
        self.len -= 1;
    }
}

impl Drop for Column {
    fn drop(&mut self) {
        // Set len to 0 first: if a destructor panics, the rest leak instead of
        // being dropped twice.
        let len = std::mem::replace(&mut self.len, 0);
        if let Some(drop) = self.drop {
            for row in 0..len {
                // SAFETY: rows `0..len` were initialised and are dropped once.
                unsafe { drop(self.at(row)) };
            }
        }
        if self.item.size() > 0 && self.cap > 0 {
            let layout = Layout::from_size_align(self.item.size() * self.cap, self.item.align())
                .expect("existing layout is valid");
            // SAFETY: allocated with exactly this layout in `reserve`.
            unsafe { alloc::dealloc(self.data.as_ptr(), layout) };
        }
    }
}

/// All entities that have exactly the same set of component types, stored as
/// one column per component (structure of arrays) plus the entity handles.
/// Row `r` of every column belongs to `entities[r]`.
pub struct Archetype {
    /// Component ids, sorted; parallel to `columns`.
    pub(crate) ids: Box<[ComponentId]>,
    pub(crate) columns: Box<[Column]>,
    pub(crate) entities: Vec<Entity>,
    /// Cached archetype reached by adding / removing a component.
    pub(crate) add_edges: HashMap<ComponentId, usize>,
    pub(crate) remove_edges: HashMap<ComponentId, usize>,
}

impl Archetype {
    pub(crate) fn new(ids: Box<[ComponentId]>, components: &Components) -> Self {
        let columns = ids
            .iter()
            .map(|&id| Column::new(components.info(id)))
            .collect();
        Archetype {
            ids,
            columns,
            entities: Vec::new(),
            add_edges: HashMap::new(),
            remove_edges: HashMap::new(),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.entities.len()
    }

    pub(crate) fn column_index(&self, id: ComponentId) -> Option<usize> {
        self.ids.binary_search(&id).ok()
    }

    pub(crate) fn has(&self, id: ComponentId) -> bool {
        self.column_index(id).is_some()
    }

    /// Base pointer of the column for `id`, if this archetype has it.
    pub(crate) fn column_ptr(&self, id: ComponentId) -> Option<*mut u8> {
        self.column_index(id).map(|c| self.columns[c].ptr())
    }
}
