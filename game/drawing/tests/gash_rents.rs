//! The rents the iceberg tears in her plating (Unity's GashTests; Godot's BreachFx rents test).

use drawing::fx_cue::{FxCue, What};
use drawing::gash_rents::{self, GashRents, Tear};
use sim::vec3::Vec3;

/// Its torn plate rings a smaller hole.
#[test]
fn a_rent_is_pinched_at_its_ends_and_faces_out() {
    let (bottom, top) = gash_rents::tear(0, 1.0);
    assert!(
        (top.y - bottom.y).abs() < 1e-12,
        "pinched to nothing at an end"
    );
    let (bottom, top) = gash_rents::tear(gash_rents::TEARS / 2, 1.0);
    assert!(
        (0.5..=1.0).contains(&(top.y - bottom.y)),
        "open at its middle"
    );
    let (grown_bottom, grown_top) = gash_rents::tear(gash_rents::TEARS / 2, gash_rents::LIP);
    assert!(
        grown_top.y - grown_bottom.y > top.y - bottom.y,
        "the lip rings the hole"
    );

    let tear = Tear {
        from: Vec3::new(0.0, 0.0, 5.0),
        to: Vec3::new(2.0, 0.0, 5.0),
        half: 0.5,
        toward: Vec3::new(0.0, 0.0, 1.0),
        inside: true,
        blown: false,
    };
    let (vertices, layers) = tear.mesh().to_mesh();
    let furthest = |tear: &Tear| {
        let (vertices, _) = tear.mesh().to_mesh();
        vertices.iter().fold(0.0f32, |far, at| far.max(at.pos[2]))
    };
    let blown = Tear {
        blown: true,
        ..tear
    };
    assert!(furthest(&blown) - 5.0 > 2.0 * (furthest(&tear) - 5.0));
    assert_eq!(layers.len(), 2, "plate and hole");
    let starboard = glam::Vec3::Z;
    let point = |index: u32| glam::Vec3::from(vertices[index as usize].pos);
    let normal = |index: u32| glam::Vec3::from(vertices[index as usize].normal);

    // Every face is drawn both ways, each wound toward its normal.
    for layer in [gash_rents::PLATE, gash_rents::HOLE] {
        let faces = &layers[layer];
        assert!(!faces.is_empty(), "layer {layer} drawn");
        let mut toward = 0;
        for face in faces.chunks(3) {
            let faced = (point(face[1]) - point(face[0])).cross(point(face[2]) - point(face[0]));
            assert!(faced.dot(normal(face[0])) > 0.0, "wound toward its normal");
            if normal(face[0]).dot(starboard) > 0.99 {
                toward += 1;
            }
        }

        assert!(toward > 0, "some of it looks the way it was told");
    }

    // Her plate is bent out of her side round the hole, the way it faces.
    let most = |layer: usize| {
        layers[layer]
            .iter()
            .map(|&index| point(index).dot(starboard))
            .fold(f32::MIN, f32::max)
    };
    assert!(
        most(gash_rents::PLATE) - most(gash_rents::HOLE) > 0.05,
        "its torn plate stands out of her side"
    );
}

fn rent(z: f64, toward: f64, inside: bool) -> FxCue {
    let mut cue = FxCue::new(What::Rent { blown: false }, 1, Vec3::new(0.0, 0.0, z));
    cue.end = Vec3::new(2.0, 0.0, z);
    cue.radius = 0.5;
    cue.toward = Vec3::new(0.0, 0.0, toward);
    cue.inside = inside;
    cue
}

/// Else the ocean shows through its hole; one on her hull is not, so the sea covers it.
#[test]
fn a_rent_inside_her_keeps_the_sea_out() {
    let mut rents = GashRents::new();
    assert_eq!(rents.lay(&rent(4.0, -1.0, true)), 0);
    assert_eq!(rents.lay(&rent(5.0, 1.0, false)), 1);
    assert!(
        rents.torn()[0].kept_from_sea(),
        "inside her: in the excluder"
    );
    assert!(!rents.torn()[1].kept_from_sea(), "on her hull: not");
    assert!(!rents.torn()[0].tear.mesh().is_empty(), "its own shape");
    assert_eq!(rents.torn()[0].x, 1.0, "where it lies along her");
}

#[test]
fn the_oldest_rent_goes_once_most_are_torn() {
    let mut rents = GashRents::new();
    for laid in 0..gash_rents::MOST + 2 {
        let slot = rents.lay(&rent(4.0 + laid as f64, 1.0, false));
        assert_eq!(slot, laid % gash_rents::MOST);
    }

    assert_eq!(rents.count(), gash_rents::MOST);
    assert_eq!(rents.torn().len(), gash_rents::MOST);
    rents.clear();
    assert_eq!(rents.count(), 0);
    assert!(rents.torn().iter().all(|rent| !rent.shown), "none shown");
}
