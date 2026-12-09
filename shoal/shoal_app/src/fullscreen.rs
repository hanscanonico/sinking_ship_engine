//! The whole screen to a window: borderless over the desktop, or the monitor's own (exclusive).

use winit::monitor::{MonitorHandle, VideoModeHandle};
use winit::window::{Fullscreen, Window};

/// The monitor's own mode for `window`: the video mode of the monitor it is on (else the
/// primary) at that monitor's size, the fastest refresh and deepest colour of those, as
/// [`exclusive_mode`] picks it. Borderless on that monitor where it lists no mode.
pub fn exclusive(window: &Window) -> Fullscreen {
    let monitor = window
        .current_monitor()
        .or_else(|| window.primary_monitor());
    match monitor.as_ref().and_then(exclusive_mode) {
        Some(mode) => Fullscreen::Exclusive(mode),
        None => Fullscreen::Borderless(monitor),
    }
}

/// A monitor's mode for the whole screen: of its video modes at its size (the desktop's, so
/// nothing is stretched), the fastest refresh, then the deepest colour; any of its largest
/// where none is at its size.
pub fn exclusive_mode(monitor: &MonitorHandle) -> Option<VideoModeHandle> {
    let size = monitor.size();
    let modes: Vec<VideoModeHandle> = monitor.video_modes().collect();
    let rank = |mode: &VideoModeHandle| {
        let area = u64::from(mode.size().width) * u64::from(mode.size().height);
        (
            mode.size() == size,
            area,
            mode.refresh_rate_millihertz(),
            mode.bit_depth(),
        )
    };
    pick(modes, rank)
}

/// The best of some by a rank: the highest, the first of equals.
fn pick<T, K: Ord>(items: impl IntoIterator<Item = T>, rank: impl Fn(&T) -> K) -> Option<T> {
    let mut best: Option<(K, T)> = None;
    for item in items {
        let key = rank(&item);
        if best.as_ref().is_none_or(|(b, _)| key > *b) {
            best = Some((key, item));
        }
    }
    best.map(|(_, item)| item)
}

#[cfg(test)]
mod tests {
    use super::pick;

    /// (at the desktop's size, area, refresh in mHz, bit depth), as `exclusive_mode` ranks.
    #[test]
    fn the_desktops_size_first_then_the_fastest_then_the_deepest() {
        let modes = [
            (false, 3840 * 2160, 60_000, 32),
            (true, 2560 * 1440, 59_940, 32),
            (true, 2560 * 1440, 143_998, 16),
            (true, 2560 * 1440, 143_998, 32),
            (true, 2560 * 1440, 120_000, 32),
        ];
        assert_eq!(pick(modes, |m| *m), Some(modes[3]));
        let none_at_size = [
            (false, 1920 * 1080, 60_000, 32),
            (false, 3840 * 2160, 30_000, 32),
        ];
        assert_eq!(pick(none_at_size, |m| *m), Some(none_at_size[1]));
        assert_eq!(pick(Vec::<u8>::new(), |m| *m), None);
    }
}
