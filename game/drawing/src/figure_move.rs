//! Unity's `FigureMove`: the baked figure's clips are named for these, in this order (ADR 0003).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum FigureMove {
    #[default]
    Idle,
    Walk,
    Run,
    Jump,
    Fall,
    Land,
    Stagger,
    Windup,
    Shove,
    Brace,
    Crawl,
    Climb,
    Tread,
    Swim,
}

impl FigureMove {
    pub const COUNT: usize = 14;

    pub const ALL: [FigureMove; FigureMove::COUNT] = [
        FigureMove::Idle,
        FigureMove::Walk,
        FigureMove::Run,
        FigureMove::Jump,
        FigureMove::Fall,
        FigureMove::Land,
        FigureMove::Stagger,
        FigureMove::Windup,
        FigureMove::Shove,
        FigureMove::Brace,
        FigureMove::Crawl,
        FigureMove::Climb,
        FigureMove::Tread,
        FigureMove::Swim,
    ];

    pub fn from_index(index: usize) -> Option<FigureMove> {
        Self::ALL.get(index).copied()
    }

    /// As `assets/manifest.json` names the figures' animations.
    pub fn name(self) -> &'static str {
        match self {
            FigureMove::Idle => "Idle",
            FigureMove::Walk => "Walk",
            FigureMove::Run => "Run",
            FigureMove::Jump => "Jump",
            FigureMove::Fall => "Fall",
            FigureMove::Land => "Land",
            FigureMove::Stagger => "Stagger",
            FigureMove::Windup => "Windup",
            FigureMove::Shove => "Shove",
            FigureMove::Brace => "Brace",
            FigureMove::Crawl => "Crawl",
            FigureMove::Climb => "Climb",
            FigureMove::Tread => "Tread",
            FigureMove::Swim => "Swim",
        }
    }
}
