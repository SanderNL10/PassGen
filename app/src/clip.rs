//! Clipboard copies that stay out of Windows clipboard history and cloud sync.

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

/// Copies text and leaves it there until something else is copied.
pub fn copy(text: &str) -> bool {
    !text.is_empty() && set_private(text).is_ok()
}
