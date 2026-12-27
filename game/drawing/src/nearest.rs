use std::cmp::Ordering;

/// What a search over her boxes has reached: which of them, and in how many metres.
pub(crate) trait Reached {
    fn reached(&self) -> (f32, usize);
}

/// In a `BinaryHeap` the nearest is the greatest, a tie the lower box's.
pub(crate) struct Nearest<T>(pub T);

impl<T: Reached> Ord for Nearest<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        let ((far, at), (its_far, its_at)) = (self.0.reached(), other.0.reached());
        its_far.total_cmp(&far).then(its_at.cmp(&at))
    }
}

impl<T: Reached> PartialOrd for Nearest<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T: Reached> PartialEq for Nearest<T> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<T: Reached> Eq for Nearest<T> {}
