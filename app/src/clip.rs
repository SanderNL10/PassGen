//! Clipboard copies that stay out of Windows clipboard history and cloud sync, and expire.
use std::time::{Duration, Instant};

pub struct Clip {
    /// Seconds before a copy is cleared; 0 keeps it.
    pub clear_after: u32,
    pending: Option<Pending>,
}

/// A password of ours that is still on the clipboard.
struct Pending {
    deadline: Instant,
    sequence: u32,
}

/// Changes whenever any program changes the clipboard, so ownership is known without reading it.
#[cfg(windows)]
#[allow(unsafe_code)]
fn sequence() -> u32 {
    // SAFETY: Takes no arguments and only reads a system counter.
    unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

#[cfg(not(windows))]
const fn sequence() -> u32 {
    0
}

fn set_private(text: &str) -> Result<(), arboard::Error> {
    let mut clipboard = arboard::Clipboard::new()?;
    let set = clipboard.set();
    #[cfg(windows)]
    let set = {
        use arboard::SetExtWindows;
        set.exclude_from_monitoring()
            .exclude_from_cloud()
            .exclude_from_history()
    };
    set.text(text)
}

impl Clip {
    pub const fn new(clear_after: u32) -> Self {
        Self {
            clear_after,
            pending: None,
        }
    }

    pub fn copy(&mut self, text: &str) -> bool {
        if text.is_empty() || set_private(text).is_err() {
            return false;
        }
        self.pending = (self.clear_after > 0).then(|| Pending {
            deadline: Instant::now() + Duration::from_secs(self.clear_after.into()),
            sequence: sequence(),
        });
        true
    }

    /// Applies a new clear time, also to a password that is on the clipboard now.
    pub fn set_clear_after(&mut self, secs: u32) {
        if secs == self.clear_after {
            return;
        }
        self.clear_after = secs;
        if secs == 0 {
            self.pending = None;
        } else if let Some(p) = &mut self.pending {
            p.deadline = Instant::now() + Duration::from_secs(secs.into());
        }
    }

    /// Seconds left before the clear, or 0 when nothing of ours is waiting. Clears when due.
    pub fn tick(&mut self) -> u32 {
        let Some(p) = &self.pending else { return 0 };
        if p.sequence != sequence() {
            self.pending = None;
            return 0;
        }
        let left = p.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            self.clear_now();
            // A busy clipboard keeps `pending`, so the next tick tries again.
            return u32::from(self.pending.is_some());
        }
        u32::try_from(left.as_millis().div_ceil(1000)).unwrap_or(u32::MAX)
    }

    /// Clears the clipboard if it still holds our password.
    pub fn clear_now(&mut self) {
        let Some(p) = &self.pending else { return };
        if p.sequence != sequence()
            || arboard::Clipboard::new()
                .and_then(|mut c| c.clear())
                .is_ok()
        {
            self.pending = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_clear_time_restarts_the_countdown() {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut clip = Clip::new(30);
        clip.pending = Some(Pending {
            deadline,
            sequence: sequence(),
        });
        clip.set_clear_after(30);
        assert!(
            clip.pending
                .as_ref()
                .is_some_and(|p| p.deadline == deadline)
        );
        clip.set_clear_after(60);
        assert!(clip.pending.as_ref().is_some_and(|p| p.deadline > deadline));
        clip.set_clear_after(0);
        assert!(clip.pending.is_none());
    }
}
