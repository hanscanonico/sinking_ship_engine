//! A railing in an oak-lined hall drawn as a balustrade (ADR 0203).

use crate::common;

use drawing::balustrade;
use drawing::mesh_builder::MeshBuilder;
use drawing::paint::ShipPaint;
use drawing::rails::Rails;
use drawing::ship_drawing;

fn painted(mesh: &MeshBuilder, paint: ShipPaint) -> usize {
    mesh.to_mesh().1[paint.index()].len()
}

#[test]
fn the_titanics_stairwells_are_balustraded_and_no_open_deck_is() {
    let layout = common::ship("titanic");
    let (mut halls, mut decks) = (0, 0);
    for railing in &layout.railings {
        if balustrade::is_one(&layout, railing) {
            halls += 1;
            let deck = layout.platforms[railing.platform as usize].height;
            let middle = (railing.from + railing.to) * 0.5;
            let named = layout.rooms.iter().any(|room| {
                (room.floor_height - deck).abs() < 0.3
                    && room.area.grow(0.2).has_point(middle)
                    && (room.name.contains("staircase") || room.name.contains("entrance"))
                    && !room.name.contains("third-class")
            });
            assert!(named, "a balustrade at {middle:?} in no such hall");
        } else {
            decks += 1;
        }
    }
    assert!(halls >= 60, "{halls} spans balustraded");
    assert!(decks > 1000, "{decks} spans left as pipe rail");
}

#[test]
fn no_stairwell_of_the_titanics_is_plated_as_a_bulwark() {
    let layout = common::ship("titanic");
    let rails = Rails::of(&layout);
    for (index, railing) in layout.railings.iter().enumerate() {
        if !balustrade::is_one(&layout, railing) {
            continue;
        }
        let mut mesh = MeshBuilder::new(ship_drawing::PAINTS);
        rails.standing(&mut mesh, &layout, index, 1.0);
        let plate = painted(&mesh, ShipPaint::House);
        assert_eq!(plate, 0, "span {index} from {:?}", railing.from);
    }
}

#[test]
fn no_other_ship_has_a_balustrade() {
    for name in common::FLEET {
        if name == "titanic" {
            continue;
        }
        let layout = common::load_ship(name);
        let found = layout
            .railings
            .iter()
            .any(|r| balustrade::is_one(&layout, r));
        assert!(!found, "{name}");
    }
}

#[test]
fn a_balustrade_is_oak_iron_and_gilt_and_its_remains_iron() {
    let layout = common::ship("titanic");
    let index = layout
        .railings
        .iter()
        .position(|r| balustrade::is_one(&layout, r) && (r.to - r.from).length() > 1.5)
        .expect("a balustraded span");
    let mut whole = MeshBuilder::new(ship_drawing::PAINTS);
    let rails = Rails::of(&layout);
    rails.standing(&mut whole, &layout, index, 1.0);
    for paint in [ShipPaint::Joinery, ShipPaint::Steel, ShipPaint::Gilt] {
        assert!(painted(&whole, paint) > 0, "{paint:?}");
    }
    assert_eq!(painted(&whole, ShipPaint::Rail), 0, "no pipe rail's white");

    let railing = &layout.railings[index];
    let deck = layout.platforms[railing.platform as usize].height as f32;
    let span = railing.to - railing.from;
    let length = span.length();
    let along = span / length;
    for vertex in whole.to_mesh().0 {
        let [x, y, z] = vertex.pos;
        assert!(y > deck - 0.001 && y < deck + 1.15, "a corner at {y}");
        let flat = sim::vec2::Vec2::new(x as f64, z as f64) - railing.from;
        let at = flat.dot(along);
        assert!(at > -0.1 && at < length + 0.1, "a corner {at} along");
        let off = (flat - along * at).length();
        assert!(off < 0.1, "a corner {off} off its span");
    }

    let mut broken = MeshBuilder::new(ship_drawing::PAINTS);
    rails.remains(&mut broken, &layout, index, 3, 1.0);
    assert!(painted(&broken, ShipPaint::Steel) > 0, "its remains");
    assert_eq!(painted(&broken, ShipPaint::Rail), 0, "none of them white");
}
