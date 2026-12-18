### Simple
- **Sliding tab indicator:** the active sidebar indicator now glides smoothly between Generator, History, Check, and Settings
- **Smooth open & close animation:** PassGen unfolds smoothly on open and folds away on close (toggleable via Effects)
- **Tactile UI effects:** toggles stretch smoothly on press, tab icons bounce softly on click, and the length slider thumb scales on hover
- **New animated trailer & cleaner repo:** redesigned README, new beat-matched 16s trailer, and a fork-friendly non-commercial license

### Advanced
- **Animations (`Fx.on`):** added `win-reveal` open/close unfold, animated sidebar indicator bar, pill-stretch `OptionToggle` knob, and springy `NavItem` icon feedback
- **Faster release builds:** `[profile.release]` switched to thin LTO + parallel incremental codegen
- **License & cleanup:** switched `LICENSE` to Source-Available Non-Commercial (fork/modify OK for personal/non-commercial use; no commercial use or reselling) and removed unused repo files
- **Verified locally:** `cargo fmt --check`, `cargo clippy --profile release-fast --all-targets -- -D warnings`, 20/20 tests, and release build
