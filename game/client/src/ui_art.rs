//! The HUD's pictures (`assets/ui`, made by `tools/hud_art.py`; ADR 0174).

use shoal_ui::ImageId;
use sim::bonus_kind::BonusKind;

/// Each `icon_NAME.png`: white, tinted where it is drawn.
const ICONS: [&str; 15] = [
    "anchor",
    "arm",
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

#[derive(Clone, Copy, Debug)]
pub struct UiArt {
    pub dial: ImageId,
    /// Over the hull: what the dial's glass throws back.
    pub glass: ImageId,
    /// White, her waterline through the middle.
    pub profile: ImageId,
    pub section: ImageId,
    /// 512 × 64, its ends 32 px round; open where the fill shows.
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
    icons: [ImageId; ICONS.len()],
}

struct Picture {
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

impl UiArt {
    /// `add` takes width, height and sRGB RGBA; it is given nothing unless every file is read.
    pub fn load(mut add: impl FnMut(u32, u32, &[u8]) -> ImageId) -> Result<UiArt, String> {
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
        ]
        .map(read);
        let icons = ICONS.map(|name| read(&format!("icon_{name}")));
        let whole = |pictures: Vec<Result<Picture, String>>| {
            pictures.into_iter().collect::<Result<Vec<_>, _>>()
        };
        let (shapes, icons) = (whole(shapes.into())?, whole(icons.into())?);
        let mut add = |p: &Picture| add(p.size.0, p.size.1, &p.rgba);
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
            icons: std::array::from_fn(|k| add(&icons[k])),
        })
    }

    pub fn load_or_none(add: impl FnMut(u32, u32, &[u8]) -> ImageId) -> Option<UiArt> {
        UiArt::load(add)
            .map_err(|e| log::warn!("the HUD drawn without its pictures: {e}"))
            .ok()
    }

    pub fn icon(&self, name: &str) -> Option<ImageId> {
        let at = ICONS.iter().position(|icon| *icon == name)?;
        Some(self.icons[at])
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
        .expect("assets/ui, from tools/hud_art.py");
        (art, made)
    }

    #[test]
    fn every_picture_is_there() {
        let (art, made) = loaded();
        assert_eq!(made as usize, 10 + ICONS.len());
        assert_eq!(art.icon("breath"), Some(ImageId(made - 1)));
        assert_eq!(art.icon("rudder"), None);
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
        assert!(seen.len() >= 11);
    }
}
