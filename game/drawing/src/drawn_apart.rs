//! What of her is drawn apart (Unity's `DrawnApart`, package C4): a deck that collapses, a
//! funnel. Only the two sets her body's drawing reads are here, by index in her layout
//! (Unity held her objects by reference); C4 grows the rest (her funnels' fittings, her
//! collapses' schedule) and how they are found.

use std::collections::HashSet;

#[derive(Clone, Debug, Default)]
pub struct DrawnApart {
    /// Her platforms drawn apart, by index.
    pub platforms: HashSet<usize>,
    /// Her blockers drawn apart, by index.
    pub blockers: HashSet<usize>,
}
