//! How a hull floats when nothing moves (§5b.1): a section or a box cut by the sea's plane at
//! any attitude — the volume under it, its centre and its waterplane — the height of the sea at
//! which she displaces a given volume, and the attitude at which her lift stands straight over
//! her weight. The sea is a plane in ship space, so a hull on her side or upside down is cut as
//! one upright. A section stands for its whole length at its middle (the strip method). Only +,
//! −, ×, ÷ and square roots on 64-bit floats run here — no Vec3, no sine or cosine (D4, R21).
//!
//! Ported from the C# `Sinking/Hydrostatics.cs`.

use crate::sim_math::SimMath;
use crate::sinking::hull_section::HullSection;
use crate::sinking::tilted_box::sort_doubles;

/// The sea in ship space: a ship point p is under it where up · p &lt; Height, up being the world's up in the ship's axes, a unit vector.
#[derive(Clone, Debug)]
pub struct Sea {
    pub up_x: f64,
    pub up_y: f64,
    pub up_z: f64,
    pub height: f64,
}

impl Sea {
    /// The world's up along (x, y, z) in the ship's axes — any length — and the sea so far up it from her origin.
    pub fn new(x: f64, y: f64, z: f64, at: f64) -> Self {
        let length = SimMath::sqrt((x * x) + (y * y) + (z * z));
        Sea {
            up_x: x / length,
            up_y: y / length,
            up_z: z / length,
            height: at,
        }
    }

    /// How far under the sea ship point (x, y, z) stands; negative above it.
    pub fn depth(&self, x: f64, y: f64, z: f64) -> f64 {
        self.height - ((self.up_x * x) + (self.up_y * y) + (self.up_z * z))
    }

    /// Her trim: the slope her length makes with the sea, positive bow down.
    pub fn trim(&self) -> f64 {
        -self.up_x / self.up_y
    }

    /// Her list: the slope her beam makes with the sea, positive starboard down.
    pub fn list(&self) -> f64 {
        -self.up_z / self.up_y
    }

    /// The same attitude with the sea so far up from her origin.
    pub fn at_height(&self, at: f64) -> Sea {
        Sea::new(self.up_x, self.up_y, self.up_z, at)
    }
}

/// What lies under the sea: its volume and centre, and the waterplane — its area, which the volume grows by per metre the sea rises, and its centre. Ship space.
#[derive(Clone, Debug, Default)]
pub struct Cut {
    pub volume: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub waterplane: f64,
    pub plane_x: f64,
    pub plane_y: f64,
    pub plane_z: f64,
}

impl Cut {
    /// Takes another in with this: volumes and areas added, centres weighed.
    pub fn add(&mut self, other: &Cut) {
        let volume_sum = self.volume + other.volume;
        if volume_sum > Hydrostatics::EPSILON {
            self.x = ((self.x * self.volume) + (other.x * other.volume)) / volume_sum;
            self.y = ((self.y * self.volume) + (other.y * other.volume)) / volume_sum;
            self.z = ((self.z * self.volume) + (other.z * other.volume)) / volume_sum;
        }

        self.volume = volume_sum;
        let area_sum = self.waterplane + other.waterplane;
        if area_sum > Hydrostatics::EPSILON {
            self.plane_x =
                ((self.plane_x * self.waterplane) + (other.plane_x * other.waterplane)) / area_sum;
            self.plane_y =
                ((self.plane_y * self.waterplane) + (other.plane_y * other.waterplane)) / area_sum;
            self.plane_z =
                ((self.plane_z * self.waterplane) + (other.plane_z * other.waterplane)) / area_sum;
        }

        self.waterplane = area_sum;
    }
}

/// How a hull floats when nothing moves (§5b.1): a section or a box cut by the sea's plane at any attitude — the volume under it, its centre and its waterplane — the height of the sea at which she displaces a given volume, and the attitude at which her lift stands straight over her weight. The sea is a plane in ship space, so a hull on her side or upside down is cut as one upright. A section stands for its whole length at its middle (the strip method). Only +, −, ×, ÷ and square roots on 64-bit floats run here — no Vec3, no sine or cosine (D4, R21).
pub struct Hydrostatics;

impl Hydrostatics {
    /// How near a solved height comes to the volume asked of it, in m³; how near a rest brings her lift over her weight, in metres; and the most steps either takes.
    pub const VOLUME_TOLERANCE: f64 = 1e-9;

    pub const LEVER_TOLERANCE: f64 = 1e-9;

    pub const SOLVE_STEPS: i32 = 60;

    /// The slope a rest's slopes are nudged by to learn how her lever turns with them, and the extra list her stability is measured at.
    pub const NUDGE: f64 = 1e-6;

    pub const HEEL: f64 = 0.01;

    /// Below this a length or an area is nothing.
    pub const EPSILON: f64 = 1e-12;

    /// The level sea standing at a height in ship space.
    pub fn level(at: f64) -> Sea {
        Sea::new(0.0, 1.0, 0.0, at)
    }

    /// The sea over a ship trimmed and listed — each a slope, positive bow down and starboard down — standing so far up from her origin.
    pub fn inclined(trim: f64, list: f64, at: f64) -> Sea {
        Sea::new(-trim, 1.0, -list, at)
    }

    /// A section under the sea: its outline cut by the sea's line at its x, times its length.
    pub fn cut_section(section: &HullSection, sea: &Sea) -> Cut {
        let mut cut = Cut::default();
        let outline = &section.outline;
        let count = outline.len();

        // In the section's plane the sea is the line up_z·z + up_y·y = level.
        let level_here = sea.height - (sea.up_x * section.x);
        let mut zs = Vec::new();
        let mut ys = Vec::new();
        let mut crossings = Vec::new();
        let across = SimMath::sqrt((sea.up_y * sea.up_y) + (sea.up_z * sea.up_z));
        for index in 0..count {
            let z0 = outline[index].x;
            let y0 = outline[index].y;
            let z1 = outline[(index + 1) % count].x;
            let y1 = outline[(index + 1) % count].y;
            let f0 = (sea.up_z * z0) + (sea.up_y * y0) - level_here;
            let f1 = (sea.up_z * z1) + (sea.up_y * y1) - level_here;
            if f0 <= 0.0 {
                zs.push(z0);
                ys.push(y0);
            }

            if (f0 <= 0.0) != (f1 <= 0.0) {
                let t = f0 / (f0 - f1);
                let z = z0 + ((z1 - z0) * t);
                let y = y0 + ((y1 - y0) * t);
                zs.push(z);
                ys.push(y);
                if across > Self::EPSILON {
                    crossings.push(((sea.up_z * y) - (sea.up_y * z)) / across);
                }
            }
        }

        let mut twice = 0.0;
        let mut moment_z = 0.0;
        let mut moment_y = 0.0;
        for index in 0..zs.len() {
            let next = (index + 1) % zs.len();
            let cross = (zs[index] * ys[next]) - (zs[next] * ys[index]);
            twice += cross;
            moment_z += (zs[index] + zs[next]) * cross;
            moment_y += (ys[index] + ys[next]) * cross;
        }

        if twice > Self::EPSILON {
            cut.volume = twice * 0.5 * section.length;
            cut.x = section.x;
            cut.z = moment_z / (3.0 * twice);
            cut.y = moment_y / (3.0 * twice);
        }

        Self::waterline(&mut cut, section, sea, &mut crossings, level_here, across);
        cut
    }

    /// Every section of some under the sea, together.
    pub fn cut_hull(sections: &[HullSection], sea: &Sea) -> Cut {
        let mut cut = Cut::default();
        for section in sections {
            cut.add(&Self::cut_section(section, sea));
        }

        cut
    }

    /// The box from (x0, y0, z0) to (x1, y1, z1) under the sea: each face clipped to the sea, the volume summed in tetrahedra from a point on the sea's plane, so the cut face adds nothing to it.
    pub fn cut_box(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64, sea: &Sea) -> Cut {
        let faces: [[f64; 12]; 6] = [
            [x0, y0, z0, x0, y0, z1, x0, y1, z1, x0, y1, z0],
            [x1, y0, z0, x1, y1, z0, x1, y1, z1, x1, y0, z1],
            [x0, y0, z0, x1, y0, z0, x1, y0, z1, x0, y0, z1],
            [x0, y1, z0, x0, y1, z1, x1, y1, z1, x1, y1, z0],
            [x0, y0, z0, x0, y1, z0, x1, y1, z0, x1, y0, z0],
            [x0, y0, z1, x1, y0, z1, x1, y1, z1, x0, y1, z1],
        ];

        // The box's middle dropped onto the sea's plane.
        let off = sea.depth((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5);
        let apex = [
            ((x0 + x1) * 0.5) + (sea.up_x * off),
            ((y0 + y1) * 0.5) + (sea.up_y * off),
            ((z0 + z1) * 0.5) + (sea.up_z * off),
        ];
        let mut cut = Cut::default();
        let mut moment = [0.0; 3];
        let mut plane_moment = [0.0; 3];
        let mut plane_area = 0.0;
        let mut kept: Vec<f64> = Vec::new();
        for face in &faces {
            kept.clear();

            // Where the face leaves the sea, then where it comes back under it.
            let mut edge = [0.0; 6];
            let mut crossed = 0;
            for corner in 0..4 {
                let at = corner * 3;
                let next = (corner + 1) % 4 * 3;
                let f0 = -sea.depth(face[at], face[at + 1], face[at + 2]);
                let f1 = -sea.depth(face[next], face[next + 1], face[next + 2]);
                if f0 <= 0.0 {
                    kept.push(face[at]);
                    kept.push(face[at + 1]);
                    kept.push(face[at + 2]);
                }

                if (f0 <= 0.0) != (f1 <= 0.0) {
                    let t = f0 / (f0 - f1);
                    let slot = if f0 <= 0.0 { 0 } else { 3 };
                    for axis in 0..3 {
                        edge[slot + axis] =
                            face[at + axis] + ((face[next + axis] - face[at + axis]) * t);
                    }

                    kept.push(edge[slot]);
                    kept.push(edge[slot + 1]);
                    kept.push(edge[slot + 2]);
                    crossed += 1;
                }
            }

            for corner in 1..(kept.len() / 3).saturating_sub(1) {
                let volume = tetrahedron(&apex, &kept, 0, corner * 3, (corner * 3) + 3);
                cut.volume += volume;
                for axis in 0..3 {
                    moment[axis] += volume
                        * (apex[axis]
                            + kept[axis]
                            + kept[(corner * 3) + axis]
                            + kept[(corner * 3) + 3 + axis])
                        * 0.25;
                }
            }

            if crossed == 2 {
                // The cut face shares this edge, running the other way along it.
                let area = facing_area(&apex, &edge, 3, 0, sea);
                plane_area += area;
                for axis in 0..3 {
                    plane_moment[axis] += area * (apex[axis] + edge[axis] + edge[3 + axis]) / 3.0;
                }
            }
        }

        if cut.volume > Self::EPSILON {
            cut.x = moment[0] / cut.volume;
            cut.y = moment[1] / cut.volume;
            cut.z = moment[2] / cut.volume;
        }

        if SimMath::abs(plane_area) > Self::EPSILON {
            cut.waterplane = SimMath::abs(plane_area);
            cut.plane_x = plane_moment[0] / plane_area;
            cut.plane_y = plane_moment[1] / plane_area;
            cut.plane_z = plane_moment[2] / plane_area;
        }

        cut
    }

    /// The sea at a sea's attitude, at the height where some sections displace a volume: the draught at which her lift is her weight. A volume more than the hull holds leaves the sea over all of her.
    pub fn float_at(sections: &[HullSection], sea: &Sea, volume: f64) -> Sea {
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for section in sections {
            for point in &section.outline {
                let up = (sea.up_x * section.x) + (sea.up_y * point.y) + (sea.up_z * point.x);
                low = SimMath::min(low, up);
                high = SimMath::max(high, up);
            }
        }

        let mut at = (low + high) * 0.5;
        for _ in 0..Self::SOLVE_STEPS {
            let cut = Self::cut_hull(sections, &sea.at_height(at));
            let off = cut.volume - volume;
            if SimMath::abs(off) <= Self::VOLUME_TOLERANCE {
                break;
            }

            if off > 0.0 {
                high = at;
            } else {
                low = at;
            }

            let next = if cut.waterplane > Self::EPSILON {
                at - (off / cut.waterplane)
            } else {
                f64::NAN
            };
            at = if next > low && next < high {
                next
            } else {
                (low + high) * 0.5
            };
        }

        sea.at_height(at)
    }

    /// How far her lift under the sea — a cut's centre — stands from the vertical through her weight's centre (x, y, z), resolved along her length and across her beam, level: 0, 0 at rest. Across, positive is to starboard, so on a list to starboard a positive lever rights her.
    pub fn lever(cut: &Cut, centre: &[f64], sea: &Sea) -> Vec<f64> {
        let dx = cut.x - centre[0];
        let dy = cut.y - centre[1];
        let dz = cut.z - centre[2];
        let up = (dx * sea.up_x) + (dy * sea.up_y) + (dz * sea.up_z);
        vec![
            (dx - (up * sea.up_x)) / SimMath::sqrt(1.0 - (sea.up_x * sea.up_x)),
            (dz - (up * sea.up_z)) / SimMath::sqrt(1.0 - (sea.up_z * sea.up_z)),
        ]
    }

    /// Where some sections rest displacing a volume with their weight's centre (x, y, z): the trim and list at which her lift stands straight over her weight, near upright, and the sea's height there.
    pub fn rest(sections: &[HullSection], volume: f64, centre: &[f64]) -> Sea {
        let mut trim = 0.0;
        let mut list = 0.0;
        let mut sea = Self::float_at(sections, &Self::inclined(trim, list, 0.0), volume);
        for _ in 0..Self::SOLVE_STEPS {
            let off = Self::lever(&Self::cut_hull(sections, &sea), centre, &sea);
            if SimMath::abs(off[0]) <= Self::LEVER_TOLERANCE
                && SimMath::abs(off[1]) <= Self::LEVER_TOLERANCE
            {
                break;
            }

            let by_trim = Self::lever_at(sections, volume, centre, trim + Self::NUDGE, list);
            let by_list = Self::lever_at(sections, volume, centre, trim, list + Self::NUDGE);
            let a = (by_trim[0] - off[0]) / Self::NUDGE;
            let b = (by_list[0] - off[0]) / Self::NUDGE;
            let c = (by_trim[1] - off[1]) / Self::NUDGE;
            let d = (by_list[1] - off[1]) / Self::NUDGE;
            let determinant = (a * d) - (b * c);
            if SimMath::abs(determinant) <= Self::EPSILON {
                break;
            }

            trim -= ((d * off[0]) - (b * off[1])) / determinant;
            list -= ((a * off[1]) - (c * off[0])) / determinant;
            sea = Self::float_at(sections, &Self::inclined(trim, list, sea.height), volume);
        }

        sea
    }

    /// Her metacentric height (GM) at a rest, in metres: how far her lift's lever grows per unit of list, listed a little further to starboard — positive when a list rights itself.
    pub fn metacentric_height(
        sections: &[HullSection],
        volume: f64,
        centre: &[f64],
        rest_at: &Sea,
    ) -> f64 {
        let list = rest_at.list() + Self::HEEL;
        let sea = Self::float_at(
            sections,
            &Self::inclined(rest_at.trim(), list, rest_at.height),
            volume,
        );
        let at_rest = Self::lever(&Self::cut_hull(sections, rest_at), centre, rest_at);
        let listed = Self::lever(&Self::cut_hull(sections, &sea), centre, &sea);

        // From upright, a list of slope HEEL has the sine HEEL / √(1 + HEEL²).
        (listed[1] - at_rest[1]) * SimMath::sqrt(1.0 + (Self::HEEL * Self::HEEL)) / Self::HEEL
    }

    /// The cut's waterplane: the chord of the sea's line across the section, and its middle.
    fn waterline(
        cut: &mut Cut,
        section: &HullSection,
        sea: &Sea,
        crossings: &mut [f64],
        level_here: f64,
        across: f64,
    ) {
        if crossings.len() < 2 {
            return;
        }

        sort_doubles(crossings);
        let mut chord = 0.0;
        let mut middle = 0.0;
        for pair in 0..crossings.len() / 2 {
            let from = crossings[pair * 2];
            let to = crossings[(pair * 2) + 1];
            chord += to - from;
            middle += (to - from) * (from + to) * 0.5;
        }

        if chord <= Self::EPSILON {
            return;
        }

        middle /= chord;

        // The line's nearest point to the section's origin, then along it.
        let base = level_here / (across * across);
        cut.waterplane = chord * section.length / across;
        cut.plane_x = section.x;
        cut.plane_z = (sea.up_z * base) - (sea.up_y * middle / across);
        cut.plane_y = (sea.up_y * base) + (sea.up_z * middle / across);
    }

    /// Her lever at a trim and list, floated to the volume.
    fn lever_at(
        sections: &[HullSection],
        volume: f64,
        centre: &[f64],
        trim: f64,
        list: f64,
    ) -> Vec<f64> {
        let sea = Self::float_at(sections, &Self::inclined(trim, list, 0.0), volume);
        Self::lever(&Self::cut_hull(sections, &sea), centre, &sea)
    }
}

/// Six times the volume of the tetrahedron from the apex to three points, over six.
fn tetrahedron(apex: &[f64; 3], points: &[f64], a: usize, b: usize, c: usize) -> f64 {
    let ax = points[a] - apex[0];
    let ay = points[a + 1] - apex[1];
    let az = points[a + 2] - apex[2];
    let bx = points[b] - apex[0];
    let by = points[b + 1] - apex[1];
    let bz = points[b + 2] - apex[2];
    let cx = points[c] - apex[0];
    let cy = points[c + 1] - apex[1];
    let cz = points[c + 2] - apex[2];
    ((ax * ((by * cz) - (bz * cy))) - (ay * ((bx * cz) - (bz * cx)))
        + (az * ((bx * cy) - (by * cx))))
        / 6.0
}

/// The area of the triangle from the apex to two points, as it faces the sea's up.
fn facing_area(apex: &[f64; 3], points: &[f64], a: usize, b: usize, sea: &Sea) -> f64 {
    let ax = points[a] - apex[0];
    let ay = points[a + 1] - apex[1];
    let az = points[a + 2] - apex[2];
    let bx = points[b] - apex[0];
    let by = points[b + 1] - apex[1];
    let bz = points[b + 2] - apex[2];
    let nx = (ay * bz) - (az * by);
    let ny = (az * bx) - (ax * bz);
    let nz = (ax * by) - (ay * bx);
    ((nx * sea.up_x) + (ny * sea.up_y) + (nz * sea.up_z)) * 0.5
}
