### Simple
- **Apple-style icon & Task Manager name:** new obsidian glass key icon across the app and clean `PassGen` name in Windows Task Manager
- **Polished effects & sounds:** Effects switch now strictly controls every animation; tab hover smoothly slides icon + text; tab switches, presets, and history copies play subtle sounds; Check input reacts smoothly on focus
- **Usability fixes:** fixed update restart hang, fixed slider-to-preset sync, restored live entropy readout & character syntax coloring, fixed `Ctrl+C` focus, and added placeholder + Clear button on the Check tab

### Advanced
- **Hydrogen UX audit fixes:** quit cleanly after spawning staged update helper, avoid overwriting `LengthSlider.value` binding on drag, gate `gen_flash` and `NavItem` hover/press offsets strictly on `Fx.on`, match close timer (`220ms`) to `win-reveal`, and render `entropy-sub` + `HistoryRow.entropy-label`
- **Faster builds & root binary:** `[profile.release]` uses `opt-level = 1` on app crate with `opt-level = 3` on dependencies, and `build.bat` outputs `PassGen.exe` directly in the repository root
- **Verified locally:** `cargo fmt --check`, `cargo clippy --profile release-fast --all-targets -- -D warnings`, 20/20 tests, and release build
