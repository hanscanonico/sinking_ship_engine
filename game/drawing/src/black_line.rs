//! How high her black runs.

use crate::ship_looks::scheme;
use sim::ship_layout::ShipLayout;

/// How high her black runs at `x`: to her white line's gilt, else to `black_top`.
pub fn black_at(layout: &ShipLayout, x: f64) -> f64 {
    let line = scheme(&layout.resource_name).white_line;
    match (line, layout.structure.as_deref()) {
        (Some(line), Some(structure)) => structure.waterline_y + line.over_water(x) - line.gilt,
        _ => black_top(layout),
    }
}

/// Its lowest under a white line, else her `white_above`, else her longest section top.
pub(crate) fn black_top(layout: &ShipLayout) -> f64 {
    if let Some(line) = scheme(&layout.resource_name).white_line {
        return black_at(layout, line.low[0]);
    }
    if layout.white_above.is_finite() {
        return layout.white_above;
    }
    let Some(structure) = layout.structure.as_deref() else {
        return layout.freeboard;
    };
    let mut runs: Vec<(f64, f64)> = Vec::new();
    for section in &structure.sections {
        let top = section
            .outline
            .iter()
            .map(|p| p.y)
            .fold(f64::NEG_INFINITY, f64::max);
        match runs
            .iter_mut()
            .find(|(height, _)| (height - top).abs() < 0.01)
        {
            Some(run) => run.1 += section.length,
            None => runs.push((top, section.length)),
        }
    }
    runs.iter()
        .fold((0.0, f64::NEG_INFINITY), |best, &(height, long)| {
            if long > best.1 + 1e-9 {
                (height, long)
            } else {
                best
            }
        })
        .0
}
