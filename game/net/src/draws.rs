//! Where a server's numbers come from (SH12; the Unity port's `Draws`): its room codes'
//! letters and its matches' seeds, each from draws of their own. `SeededDraws` repeats for
//! tests; a server others play on draws its codes from the operating system's generator.

/// A source of numbers. The defaults are the C# base class's: nothing but zeros.
pub trait Draws {
    /// A number in [0, count), each as likely as the others; -1 when nothing can be drawn.
    fn below(&mut self, count: i32) -> i32 {
        let _ = count;
        0
    }

    /// A number in [0, 2^32); -1 when nothing can be drawn.
    fn u32(&mut self) -> i64 {
        0
    }
}
