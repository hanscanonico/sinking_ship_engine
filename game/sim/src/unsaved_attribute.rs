//! Stands for C#'s `[Unsaved]`: with no reflection, each data class's hash walk is written out
//! (docs/sim-architecture.md, "The data hash") and leaves out `ShipLayout.ResourceName`,
//! `BonusKind.ResourcePath` and `ShipProp.Kinds`, which no data file holds.
