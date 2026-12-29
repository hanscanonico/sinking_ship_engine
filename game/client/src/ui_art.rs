//! The HUD's pictures and the menus' (`tools/hud_art.py`, `tools/menu_art.py`; ADR 0174, 0177).

use crate::ahead::Ahead;
use shoal_ui::{ImageId, Skin, Slice};
use sim::bonus_kind::BonusKind;

/// Each `icon_NAME.png`: white, tinted where it is drawn.
const ICONS: [&str; 16] = [
    "anchor",
    "arm",
    "flask",
    "foot",
    "heart",
    "jump",
    "brace_kick",
    "finder",
    "heavy_hands",
    "slide_tackle",
    "sprint",
    "undertow",
    "seats",
    "stamina",
    "warmth",
    "breath",
];

/// Each `card_NAME.png`, by her data's name.
const CARDS: [&str; 7] = [
    "barque",
    "ferry",
    "freighter",
    "steamer",
    "titanic",
    "trawler",
    "tug",
];

#[derive(Clone, Copy, Debug)]
pub struct UiArt {
    pub dial: ImageId,
    /// Over the hull: what the dial's glass throws back.
    pub glass: ImageId,
    /// White, her waterline through the middle.
    pub profile: ImageId,
    pub section: ImageId,
    /// 512 × 64, 32 px of it each end; open where the fill shows (`hud::gauge_glass`).
    pub gauge: ImageId,
    /// The shine along a gauge's glass.
    pub tube: ImageId,
    /// Nine-sliced, 24 px in of 96.
    pub keycap: ImageId,
    /// White, whole in the middle and let go at both ends.
    pub ribbon: ImageId,
    /// White, nine-sliced, 48 px in of 128: its edges all let go.
    pub smoke: ImageId,
    /// White, from the screen's edge (its left) to a tip.
    pub wedge: ImageId,
    /// Its shadow 24 px of it, all round.
    pub plaque: Slice,
    /// A button, a tile or a box to tick.
    pub enamel: Skin,
    /// Black: the shade within a field's upper edge.
    pub well: Slice,
    /// 512 × 24.
    pub rule: ImageId,
    cards: [ImageId; CARDS.len()],
    icons: [ImageId; ICONS.len()],
}

pub struct Picture {
    size: (u32, u32),
    rgba: Vec<u8>,
}

fn read(name: &str) -> Result<Picture, String> {
    let path = crate::asset_path(&format!("ui/{name}.png"));
    let picture = image::open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .into_rgba8();
    Ok(Picture {
        size: picture.dimensions(),
        rgba: picture.into_raw(),
    })
}

/// Its shapes, cards and icons.
pub static PICTURES: Ahead<Result<[Vec<Picture>; 3], String>> =
    Ahead::new("the UI's pictures", || {
        let shapes = [
            "dial",
            "glass",
            "hull_profile",
            "hull_section",
            "gauge",
            "tube",
            "keycap",
            "ribbon",
            "smoke",
            "wedge",
            "plaque",
            "enamel",
            "rim",
            "well",
            "rule",
        ]
        .map(read);
        let cards = CARDS.map(|name| read(&format!("card_{name}")));
        let icons = ICONS.map(|name| read(&format!("icon_{name}")));
        let whole = |pictures: Vec<Result<Picture, String>>| {
            pictures.into_iter().collect::<Result<Vec<_>, _>>()
        };
        Ok([
            whole(shapes.into())?,
            whole(cards.into())?,
            whole(icons.into())?,
        ])
    });

impl UiArt {
    /// `add` takes width, height and sRGB RGBA; it is given nothing unless every file is read.
    pub fn load(mut add: impl FnMut(u32, u32, &[u8]) -> ImageId) -> Result<UiArt, String> {
        let [shapes, cards, icons] = PICTURES.take()?;
        let mut add = |p: &Picture| add(p.size.0, p.size.1, &p.rgba);
        let slice = |image, size: u32, border| Slice {
            image,
            size: [size; 2],
            border,
            scale: 0.5,
        };
        Ok(UiArt {
            dial: add(&shapes[0]),
            glass: add(&shapes[1]),
            profile: add(&shapes[2]),
            section: add(&shapes[3]),
            gauge: add(&shapes[4]),
            tube: add(&shapes[5]),
            keycap: add(&shapes[6]),
            ribbon: add(&shapes[7]),
            smoke: add(&shapes[8]),
            wedge: add(&shapes[9]),
            plaque: slice(add(&shapes[10]), 256, 88.0),
            enamel: Skin {
                body: slice(add(&shapes[11]), 96, 24.0),
                rim: slice(add(&shapes[12]), 96, 24.0),
            },
            well: slice(add(&shapes[13]), 96, 24.0),
            rule: add(&shapes[14]),
            cards: std::array::from_fn(|k| add(&cards[k])),
            icons: std::array::from_fn(|k| add(&icons[k])),
        })
    }

    pub fn load_or_none(add: impl FnMut(u32, u32, &[u8]) -> ImageId) -> Option<UiArt> {
        UiArt::load(add)
            .map_err(|e| log::warn!("the UI drawn without its pictures: {e}"))
            .ok()
    }

    pub fn icon(&self, name: &str) -> Option<ImageId> {
        let at = ICONS.iter().position(|icon| *icon == name)?;
        Some(self.icons[at])
    }

    pub fn card(&self, ship: &str) -> Option<ImageId> {
        let at = CARDS.iter().position(|card| *card == ship)?;
        Some(self.cards[at])
    }

    /// A kind's own picture by its title, else its data's icon, which several kinds share.
    pub fn bonus(&self, kind: &BonusKind) -> Option<ImageId> {
        self.icon(&own_icon(kind)).or_else(|| self.icon(&kind.icon))
    }
}

fn own_icon(kind: &BonusKind) -> String {
    kind.title.to_lowercase().replace(' ', "_")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded() -> (UiArt, u32) {
        let mut made = 0;
        let art = UiArt::load(|w, h, rgba| {
            assert_eq!(rgba.len(), (w * h * 4) as usize);
            made += 1;
            ImageId(made - 1)
        })
        .expect("assets/ui, from tools/hud_art.py and tools/menu_art.py");
        (art, made)
    }

    #[test]
    fn every_picture_is_there() {
        let (art, made) = loaded();
        assert_eq!(made as usize, 15 + CARDS.len() + ICONS.len());
        assert_eq!(art.icon("breath"), Some(ImageId(made - 1)));
        assert_eq!(art.icon("rudder"), None);
    }

    fn at(picture: &Picture, x: f32, y: f32) -> [u8; 4] {
        let from = ((y as u32 * picture.size.0 + x as u32) * 4) as usize;
        picture.rgba[from..from + 4].try_into().expect("a pixel")
    }

    #[test]
    fn a_gauge_is_open_where_its_fill_shows_and_shut_round_it() {
        let gauge = read("gauge").expect("the gauge");
        let bar = shoal_ui::Rect::new(0.0, 0.0, gauge.size.0 as f32, gauge.size.1 as f32);
        let glass = crate::hud::gauge_glass(bar);
        let middle = glass.center().y;
        for x in [glass.x + 2.0, glass.right() - 2.0] {
            assert_eq!(at(&gauge, x, middle)[3], 0, "open at {x}");
        }
        for x in [glass.x - 3.0, glass.right() + 3.0] {
            assert_eq!(at(&gauge, x, middle)[3], 255, "a cap at {x}");
        }
        for y in [glass.y - 1.0, glass.bottom() + 1.0] {
            assert_eq!(at(&gauge, 200.0, y)[3], 255, "a rail at {y}");
        }
    }

    #[test]
    fn the_dials_zones_are_the_rules_angles() {
        let dial = read("dial").expect("the dial");
        let rules = &bots::config("tug", 1, 6).rules;
        let half = dial.size.0 as f32 * 0.5;
        // tools/models/hud.py's band, its middle.
        let painted = |deg: f64| {
            let (up, along) = (deg as f32).to_radians().sin_cos();
            let [r, g, b, _] = at(&dial, half + along * half * 0.798, half - up * half * 0.798);
            let red = r > 120 && r / 2 > b;
            match (red, g > 80) {
                (true, true) => "amber",
                (true, false) => "red",
                _ => "bare",
            }
        };
        let (grip, stand) = (rules.grip_angle_deg, rules.stand_limit_deg);
        assert_eq!(
            [painted(grip - 2.0), painted(grip + 2.0)],
            ["bare", "amber"]
        );
        assert_eq!(
            [painted(stand - 2.0), painted(stand + 4.0)],
            ["amber", "red"]
        );
    }

    #[test]
    fn every_ship_of_the_fleet_has_a_card() {
        let (art, _) = loaded();
        let rules = sim::match_rules::MatchRules::load(
            &bots::data_root(),
            sim::match_rules::MatchRules::DEFAULT_PATH,
        )
        .expect("the match rules");
        let menu = shell::main_menu::MainMenu::new(
            std::path::Path::new(&bots::data_root()),
            &std::sync::Arc::new(rules),
            &sim::match_choices::MatchChoices::new(),
            drawing::dusk::TimeOfDay::Afternoon,
        );
        assert!(!menu.ship_names().is_empty());
        for ship in menu.ship_names() {
            assert!(art.card(ship).is_some(), "{ship}");
        }
    }

    #[test]
    fn every_kind_of_bonus_has_a_picture_no_other_has() {
        let (art, _) = loaded();
        let config = bots::config("tug", 1, 6);
        let rules = config.bonus_rules.as_ref().expect("the bonuses' rules");
        let mut seen = std::collections::HashMap::new();
        for kind in &rules.kinds {
            let icon = art.bonus(kind).expect("a picture");
            if let Some(other) = seen.insert(icon, kind.title.clone()) {
                panic!("{} and {other} look alike", kind.title);
            }
        }
        assert!(seen.len() >= 12);
    }
}
