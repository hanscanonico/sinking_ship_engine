//! What is known of each seat's body between its posing and its drawing.

use crate::bones::Marks;
use crate::worn_parts::worn_parts;
use drawing::figure_detail::Detail;
use drawing::figure_look::FigureLook;
use drawing::foot_hold::FootHolds;
use drawing::seat_figure::FigureFrame;
use glam::{Mat4, Vec3};
use shoal_asset::figure::Figure;

pub(super) fn figure_of(look: &FigureLook, figures: usize) -> usize {
    look.figure.min(figures - 1)
}

/// How a body was held off what is about it when last posed, all in its piece's space.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Poise {
    /// How far the figure is moved from a wall an upright back still passes.
    pub backed: Vec3,
    /// How far its back is held short of its bend by a wall (`Posture::hold_crown`).
    pub unbent: Vec3,
    /// Over its feet: its crown before it gives way to another's.
    pub crown: Option<Vec3>,
    /// Its hips, neck and crown as drawn, over its feet; `None` off them.
    pub trunk: Option<[Vec3; 3]>,
    /// How far its head gives way to others.
    pub given: Vec3,
    /// How far each hand is held short of its clip's place by a wall.
    pub arms: [Vec3; 2],
    pub holds: FootHolds,
}

/// What is kept of a seat from one frame to the next.
pub(super) struct Kept {
    pub look: FigureLook,
    /// The parts it wears, seen near and far.
    pub near: Vec<usize>,
    pub far: Vec<usize>,
    pub detail: Detail,
    pub standing: bool,
    /// Where the others look at it, in the world.
    pub head: Option<Vec3>,
    /// The share of its hold a climber's hands have taken since it began.
    pub climbing: f32,
    pub poise: Poise,
    pub marks: Option<Marks>,
    pub palette: Vec<Mat4>,
    /// World: feet, ahead +X, up +Y, right +Z; what its charge flies in (`seat_charge`).
    pub holder: Mat4,
}

impl Kept {
    pub fn new(seat: usize, figures: &[Figure]) -> Kept {
        let look = FigureLook::new(seat as i32);
        let (near, far) = worn_parts(&figures[figure_of(&look, figures.len())], &look);
        Kept {
            look,
            near,
            far,
            detail: Detail::Gone,
            standing: false,
            head: None,
            climbing: 0.0,
            poise: Poise::default(),
            marks: None,
            palette: Vec::new(),
            holder: Mat4::IDENTITY,
        }
    }
}

/// A seat that is drawn this frame.
pub(super) struct Shown {
    /// Its place among the stands.
    pub stand: usize,
    pub frame: FigureFrame,
    pub detail: Detail,
}
