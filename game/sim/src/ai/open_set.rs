//! The zones a search has still to look at, a binary heap: cheapest first, ties to the lower zone.

#[derive(Clone, Debug, Default)]
pub struct OpenSet {
    pub costs: Vec<f64>,
    pub zones: Vec<i32>,
}

impl OpenSet {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.zones.is_empty()
    }

    #[inline]
    pub fn push(&mut self, cost: f64, zone: i32) {
        let mut at = self.zones.len();
        self.costs.push(cost);
        self.zones.push(zone);
        while at > 0 {
            let parent = (at - 1) >> 1;
            let above = self.costs[parent];
            if above < cost || (above == cost && self.zones[parent] < zone) {
                break;
            }

            self.costs[at] = above;
            self.zones[at] = self.zones[parent];
            at = parent;
        }

        self.costs[at] = cost;
        self.zones[at] = zone;
    }

    #[inline]
    pub fn pop(&mut self) -> i32 {
        let top = self.zones[0];
        let last = self.zones.len() - 1;
        let cost = self.costs[last];
        let zone = self.zones[last];
        self.costs.truncate(last);
        self.zones.truncate(last);
        if last == 0 {
            return top;
        }

        let costs = &mut self.costs;
        let zones = &mut self.zones;
        let mut at = 0;
        loop {
            let mut child = (at * 2) + 1;
            if child >= last {
                break;
            }

            let right = child + 1;
            if right < last
                && (costs[right] < costs[child]
                    || (costs[right] == costs[child] && zones[right] < zones[child]))
            {
                child = right;
            }

            if cost < costs[child] || (cost == costs[child] && zone < zones[child]) {
                break;
            }

            costs[at] = costs[child];
            zones[at] = zones[child];
            at = child;
        }

        costs[at] = cost;
        zones[at] = zone;
        top
    }
}
