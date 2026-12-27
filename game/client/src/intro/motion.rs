/// Smooth noise along a line of its own, -1 to 1.
pub fn wander(t: f32, line: f32) -> f32 {
    let cell = t.floor();
    let slope = |cell: f32| {
        let x = (cell * 127.1 + line * 311.7).sin() * 43_758.547;
        (x - x.floor()) * 2.0 - 1.0
    };
    let (a, b) = (t - cell, t - cell - 1.0);
    let ease = a * a * a * (a * (a * 6.0 - 15.0) + 10.0);
    let (from, to) = (slope(cell) * a, slope(cell + 1.0) * b);
    (from + (to - from) * ease) * 2.0
}

pub fn eased(share: f64) -> f32 {
    let share = share.clamp(0.0, 1.0) as f32;
    drawing::maths::ease(share)
}
