//! The C# `UnsavedAttribute.cs`: marks a public field of a data class that no data file
//! holds, which `MatchConfig.DataHash`'s reflective walk leaves out.
//!
//! Rust has no reflection, so there is no attribute: the data hash's walk is written out by
//! hand for each data class (docs/sim-architecture.md, "The data hash"), and a field C#
//! marks `[Unsaved]` is simply not in that class's walk. The C# marks these fields:
//! `ShipLayout.ResourceName`, `BonusKind.ResourcePath` and `ShipProp.Kinds`.
