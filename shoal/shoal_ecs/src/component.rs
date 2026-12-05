//! Component types and their runtime registry.

use std::alloc::Layout;
use std::any::{type_name, TypeId};
use std::collections::HashMap;

/// Anything that can be stored on an entity: every `'static + Send + Sync` type.
///
/// Implemented automatically; there is nothing to derive. Note that a tuple is
/// a component too: [`crate::World::insert`] stores a tuple as *one*
/// component, whereas [`crate::World::spawn`] treats a tuple as a bundle.
pub trait Component: Send + Sync + 'static {}

impl<T: Send + Sync + 'static> Component for T {}

/// Dense per-world id of a component type, in registration order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ComponentId(u32);

impl ComponentId {
    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }
}

/// What a type-erased column needs to know about its element type.
pub struct ComponentInfo {
    pub(crate) name: &'static str,
    pub(crate) layout: Layout,
    pub(crate) drop: Option<unsafe fn(*mut u8)>,
}

/// # Safety
///
/// `ptr` must point to a valid, initialised `T` that is never used again.
unsafe fn drop_ptr<T>(ptr: *mut u8) {
    // SAFETY: guaranteed by the caller.
    unsafe { ptr.cast::<T>().drop_in_place() }
}

/// Maps Rust types to [`ComponentId`]s.
#[derive(Default)]
pub struct Components {
    ids: HashMap<TypeId, ComponentId>,
    infos: Vec<ComponentInfo>,
}

impl Components {
    pub(crate) fn register<T: super::Component>(&mut self) -> ComponentId {
        let infos = &mut self.infos;
        *self.ids.entry(TypeId::of::<T>()).or_insert_with(|| {
            let id = ComponentId(u32::try_from(infos.len()).expect("too many component types"));
            infos.push(ComponentInfo {
                name: type_name::<T>(),
                layout: Layout::new::<T>(),
                drop: std::mem::needs_drop::<T>().then_some(drop_ptr::<T> as unsafe fn(*mut u8)),
            });
            id
        })
    }

    pub(crate) fn id<T: 'static>(&self) -> Option<ComponentId> {
        self.ids.get(&TypeId::of::<T>()).copied()
    }

    pub(crate) fn info(&self, id: ComponentId) -> &ComponentInfo {
        &self.infos[id.index()]
    }
}
