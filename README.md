# PassGen

Pure Rust minimalist, cryptographically secure password generator for Windows 10 and 11. Zero WebView, zero browser runtime, single native executable.

![PassGen preview](app/assets/preview.png)

## Features

- **100% pure Rust native UI** built with Slint (`backend-winit`, `renderer-software`) — zero WebView2, zero HTML/JS, instant native launch.
- **OS CSPRNG** via `getrandom` (Windows `ProcessPrng`) with rejection sampling (zero modulo bias) and Fisher-Yates shuffling.
- **Clean alphanumeric default** (`a-z` + `0-9`, 16 characters, ~83 bits of entropy — e.g. `dj2jdu248f9jf7k2`) with one-click toggles for uppercase, symbols, and excluding ambiguous characters (`0 O 1 l I`).
- **Session password history**: dedicated `History` view storing up to 50 previous passwords in memory with timestamps, entropy bits, click-to-copy, and `Clear all` (cleared on exit, never written to disk).
- **Standard keyboard copy**: `Ctrl+C` copies the active password with zero custom single-key shortcuts.
- **Saved preferences**: length and character-set settings persist in `%APPDATA%\Passgen\config.json`.
- **Native Windows 10 & 11 app**: custom frameless titlebar, rounded DWM corners (with Windows 10 region fallback), embedded icon, `AppUserModelID`, and automatic per-user registration in Start Menu, `Win+R` (`passgen`), and Settings > Installed Apps.

## Project Structure

```text
├── Build.bat                 # Formats, lints, tests, builds release, copies PassGen.exe
├── PassGen.exe               # Built pure Rust native Windows 10/11 binary
└── app/
    ├── Cargo.toml
    ├── build.rs
    ├── assets/               # passgen.ico, passgen_icon.png, logo.svg, preview.png
    ├── ui/app.slint          # Pure Rust Slint UI (frameless, minimalist obsidian)
    └── src/
        ├── main.rs           # Slint callbacks, controller, session history, unit tests
        ├── generator.rs      # OS CSPRNG password engine + unit tests
        ├── storage.rs        # %APPDATA%\Passgen\config.json persistence
        └── win_app.rs        # Win32 COM Start Menu + Registry self-registration
```

## Build

Run `Build.bat` from the repository root (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo build --release`, and copy `PassGen.exe`):

```powershell
.\Build.bat
```

## License

MIT
