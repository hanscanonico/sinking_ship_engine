//! The first-person arms' moves (Unity's `ArmMove`; Godot's FirstPersonArms.POSES).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ArmMove {
    #[default]
    AtRest,

    /// A jump and a fall.
    Spread,

    Windup,

    /// A charged shove held.
    Charge,

    Shove,

    Brace,

    Stagger,

    Swim,

    /// Hauled up out of the sea.
    Climb,

    /// Open hands on a wall it walks at.
    Press,

    /// Both hands on the lifebuoy it holds.
    Carry,
}

impl ArmMove {
    pub const ALL: [ArmMove; 11] = [
        ArmMove::AtRest,
        ArmMove::Spread,
        ArmMove::Windup,
        ArmMove::Charge,
        ArmMove::Shove,
        ArmMove::Brace,
        ArmMove::Stagger,
        ArmMove::Swim,
        ArmMove::Climb,
        ArmMove::Press,
        ArmMove::Carry,
    ];
}
