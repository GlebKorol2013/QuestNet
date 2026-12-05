//! Focus policy for the extension popup.
//!
//! Why this is not driven by `WindowEvent::Focused`: when the popup is shown,
//! the host HWND first receives focus and wry then moves it into the WebView2
//! child window. The host therefore gets `WM_KILLFOCUS` right away and tao
//! reports `Focused(false)` although the popup is still the foreground window.
//! Closing on that event closed every popup immediately after creation.
//! Instead the popup is polled: it closes only when the foreground window has
//! stopped belonging to it for several consecutive polls.
use std::time::Duration;

pub const POLL: Duration = Duration::from_millis(50);
/// Consecutive "not foreground" polls (after focus was obtained) before closing.
const MISSES_TO_CLOSE: u32 = 3;
/// If the popup never becomes foreground, give up after this long.
const NEVER_FOCUSED_TIMEOUT: Duration = Duration::from_secs(4);
/// A click on the toolbar icon that deactivates the popup arrives slightly after
/// the popup was closed by focus loss; within this time it must act as "close".
pub const REOPEN_SUPPRESS: Duration = Duration::from_millis(600);

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Verdict { Keep, Close }

#[derive(Default)]
pub struct FocusWatch { had_focus: bool, misses: u32, waited: Duration }

impl FocusWatch {
    /// `active` = the foreground window is the popup or one owned by it.
    pub fn tick(&mut self, active: bool) -> Verdict {
        self.waited += POLL;
        if active { self.had_focus = true; self.misses = 0; return Verdict::Keep }
        if self.had_focus {
            self.misses += 1;
            if self.misses >= MISSES_TO_CLOSE { Verdict::Close } else { Verdict::Keep }
        } else if self.waited >= NEVER_FOCUSED_TIMEOUT { Verdict::Close } else { Verdict::Keep }
    }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn startup_without_focus_does_not_close_quickly() {
        let mut w = FocusWatch::default();
        for _ in 0..20 { assert_eq!(w.tick(false), Verdict::Keep); } // 1 s without focus
    }
    #[test] fn never_focused_popup_is_eventually_closed() {
        let mut w = FocusWatch::default();
        let mut closed = false;
        for _ in 0..200 { if w.tick(false) == Verdict::Close { closed = true; break } }
        assert!(closed);
    }
    #[test] fn transient_focus_gap_inside_popup_does_not_close() {
        let mut w = FocusWatch::default();
        assert_eq!(w.tick(true), Verdict::Keep);
        assert_eq!(w.tick(false), Verdict::Keep);
        assert_eq!(w.tick(false), Verdict::Keep);
        assert_eq!(w.tick(true), Verdict::Keep); // focus moved to the WebView child and back
        assert_eq!(w.tick(false), Verdict::Keep);
        assert_eq!(w.tick(false), Verdict::Keep);
    }
    #[test] fn real_focus_loss_closes() {
        let mut w = FocusWatch::default();
        assert_eq!(w.tick(true), Verdict::Keep);
        assert_eq!(w.tick(false), Verdict::Keep);
        assert_eq!(w.tick(false), Verdict::Keep);
        assert_eq!(w.tick(false), Verdict::Close);
    }
}
