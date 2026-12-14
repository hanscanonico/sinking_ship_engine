// The splash's loader, swept while the renderer is made (ADR 0147).

struct Bar {
    track: vec4<f32>,
    sweep: vec4<f32>,
    // How far through a sweep, 0 to 1.
    phase: vec4<f32>,
};

@group(0) @binding(0) var<uniform> bar: Bar;

#import fullscreen

// The lit share of the bar, and the soft width of its ends.
const LIT: f32 = 0.3;
const SOFT: f32 = 0.05;

@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    // Eased in and out, from wholly off its left end to wholly off its right.
    let p = bar.phase.x;
    let middle = mix(-LIT, 1.0 + LIT, p * p * (3.0 - 2.0 * p));
    let lit = 1.0 - smoothstep(-SOFT, SOFT, abs(i.uv.x - middle) - LIT * 0.5);
    return mix(bar.track, bar.sweep, lit);
}
