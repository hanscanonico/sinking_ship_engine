//! The menus' sounds (the Unity game's UiSounds): a tick when a control is pointed at or
//! reached with the keys or a pad, a click when it is pressed.

use shoal_audio::{Bus, Controller, VoiceId, VoiceParams};

use crate::kit::{Clips, SoundKit};
use crate::mix::db_to_gain;

/// What happened to a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiEvent {
    /// Pointed at, or focused with the keys or a pad (PointerEnter, FocusIn).
    Selected,
    /// A button pressed, a toggle or a list changed.
    Pressed,
}

/// The sound of a control's event, by name.
pub fn sound_of(kit: &SoundKit, event: UiEvent) -> &str {
    match event {
        UiEvent::Selected => &kit.ui.select,
        UiEvent::Pressed => &kit.ui.click,
    }
}

/// Plays a control's sound in the head on the Ui bus.
pub fn play(
    ctl: &mut Controller,
    clips: &mut Clips,
    kit: &SoundKit,
    event: UiEvent,
) -> Option<VoiceId> {
    let clip = clips.load(sound_of(kit, event)).ok()?;
    Some(
        ctl.play(
            &clip,
            VoiceParams::on(Bus::Ui)
                .gain(db_to_gain(kit.ui.db))
                .priority(200),
        ),
    )
}
