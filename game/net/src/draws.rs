//! A server's numbers (SH12; the Unity port's `Draws`): the defaults are C#'s, all zeros.

pub trait Draws {
    /// In [0, count); -1 when nothing can be drawn.
    fn below(&mut self, count: i32) -> i32 {
        let _ = count;
        0
    }

    /// In [0, 2^32); -1 when nothing can be drawn.
    fn u32(&mut self) -> i64 {
        0
    }
}
