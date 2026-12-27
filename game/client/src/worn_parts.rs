//! Which of a figure's parts its look wears, and its face.

use drawing::figure_look;
use drawing::figure_look::FigureLook;
use glam::Vec3;
use shoal_asset::figure::Figure;

/// Far: each part's PART_LOD1, else the part itself, a cap say (SeatFigure's LODGroup).
pub(crate) fn worn_parts(figure: &Figure, look: &FigureLook) -> (Vec<usize>, Vec<usize>) {
    let names: Vec<&str> = figure.parts.iter().map(|p| p.name.as_str()).collect();
    let mut near = Vec::new();
    let mut far = Vec::new();
    for (index, name) in names.iter().enumerate() {
        match name.strip_suffix(figure_look::FAR) {
            Some(part) => {
                if look.wears(part) {
                    far.push(index);
                }
            }
            None => {
                if !look.wears(name) {
                    continue;
                }
                near.push(index);
                let thinned = format!("{name}{}", figure_look::FAR);
                if !names.contains(&thinned.as_str()) {
                    far.push(index);
                }
            }
        }
    }
    (near, far)
}

/// None for a part the face (`FigureLook::face`) leaves as it is.
pub fn faced(
    part: &shoal_asset::figure::FigurePart,
    look: &FigureLook,
) -> Option<Vec<shoal_render::SkinnedVertex>> {
    let taken: Vec<_> = part
        .morphs
        .iter()
        .map(|morph| (morph, look.face(&morph.name)))
        .filter(|(_, weight)| *weight > 0.0)
        .collect();
    if taken.is_empty() {
        return None;
    }
    let mut vertices = part.vertices.clone();
    for (morph, weight) in taken {
        for (at, &vertex) in morph.vertices.iter().enumerate() {
            let base = &mut vertices[vertex as usize].base;
            let moved = Vec3::from(morph.positions[at]) * weight;
            base.pos = (Vec3::from(base.pos) + moved).into();
            if let Some(normal) = morph.normals.get(at) {
                base.normal = (Vec3::from(base.normal) + Vec3::from(*normal) * weight).into();
            }
        }
    }
    for vertex in &mut vertices {
        let normal = Vec3::from(vertex.base.normal).normalize_or(Vec3::Y);
        vertex.base.normal = normal.into();
    }
    Some(vertices)
}
