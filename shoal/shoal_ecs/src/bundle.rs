//! Bundles: tuples of components spawned together.

use std::mem::ManuallyDrop;

use crate::component::{Component, ComponentId, Components};

/// A set of components spawned together: a tuple of up to 12 distinct
/// component types, e.g. `(Position, Velocity)` or `(Tag,)`; `()` spawns an
/// entity with no components.
///
/// Implemented for tuples only; spawning a tuple that names the same type
/// twice panics.
///
/// # Safety
///
/// Implemented by this crate only (its methods use crate-private types).
/// `take` must hand out exactly the components `register` listed, in that
/// order, each as a pointer to a valid value that is then forgotten.
pub unsafe trait Bundle: Send + 'static {
    /// Registers the component types, in tuple order.
    #[doc(hidden)]
    fn register(components: &mut Components, out: &mut Vec<ComponentId>);

    /// Passes a pointer to each component, in tuple order, to `f`, which
    /// takes ownership by copying the bytes.
    ///
    /// # Safety
    ///
    /// `f` must move every value out (the bundle forgets them).
    #[doc(hidden)]
    unsafe fn take(self, f: &mut dyn FnMut(usize, *const u8));
}

macro_rules! bundle_impl {
    ($($name:ident $idx:tt),*) => {
        // SAFETY: `take` passes each tuple field once, in `register` order,
        // and the tuple is wrapped in `ManuallyDrop` so nothing is dropped twice.
        unsafe impl<$($name: Component),*> Bundle for ($($name,)*) {
            #[allow(unused_variables)]
            fn register(components: &mut Components, out: &mut Vec<ComponentId>) {
                $( out.push(components.register::<$name>()); )*
            }

            #[allow(unused_variables)]
            unsafe fn take(self, f: &mut dyn FnMut(usize, *const u8)) {
                let this = ManuallyDrop::new(self);
                $( f($idx, &this.$idx as *const $name as *const u8); )*
            }
        }
    };
}

bundle_impl!();
bundle_impl!(A 0);
bundle_impl!(A 0, B 1);
bundle_impl!(A 0, B 1, C 2);
bundle_impl!(A 0, B 1, C 2, D 3);
bundle_impl!(A 0, B 1, C 2, D 3, E 4);
bundle_impl!(A 0, B 1, C 2, D 3, E 4, F 5);
bundle_impl!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
bundle_impl!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);
bundle_impl!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8);
bundle_impl!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9);
bundle_impl!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10);
bundle_impl!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11);
