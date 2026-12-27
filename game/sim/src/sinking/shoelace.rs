/// Twice an outline's area and that by the sums of its corners' z and y, summed edge by edge.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shoelace {
    pub twice: f64,
    pub z: f64,
    pub y: f64,
}

impl Shoelace {
    #[inline]
    pub fn edge(z0: f64, y0: f64, z1: f64, y1: f64) -> [f64; 3] {
        let cross = (z0 * y1) - (z1 * y0);
        [cross, (z0 + z1) * cross, (y0 + y1) * cross]
    }

    #[inline]
    pub fn add(&mut self, edge: &[f64]) {
        self.twice += edge[0];
        self.z += edge[1];
        self.y += edge[2];
    }
}
