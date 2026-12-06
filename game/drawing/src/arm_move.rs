//! What the arms of the seat looked out of are drawn doing, framed for its own eye (Unity's
//! `ArmMove`; `first_person_arms`): the Godot game's FirstPersonArms.POSES, by the move they
//! stand for.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ArmMove {
    /// Fists low at the bottom edge: standing, walking, running, easing out of a shove.
    #[default]
    AtRest,

    /// Open hands thrown up either side: a jump and a fall.
    Spread,

    /// Fists drawn up close: a shove's wind-up.
    Windup,

    /// Fists drawn up closer: a charged shove held.
    Charge,

    /// Palms thrust out ahead: the shove.
    Shove,

    /// A raised guard, the backs of the fists to the eye.
    Brace,

    /// Knocked aside: the left arm flung down out of view, the right fist out to the edge.
    Stagger,

    /// A breaststroke: both hands out together under the crosshair, then apart and down.
    Swim,

    /// One hand reaching high, the other gripping low: hauled up out of the sea.
    Climb,
}

impl ArmMove {
    /// Every move, for what tries them all.
    pub const ALL: [ArmMove; 9] = [
        ArmMove::AtRest,
        ArmMove::Spread,
        ArmMove::Windup,
        ArmMove::Charge,
        ArmMove::Shove,
        ArmMove::Brace,
        ArmMove::Stagger,
        ArmMove::Swim,
        ArmMove::Climb,
    ];
}
