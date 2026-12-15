# Passgen

Minimalist, cryptographically secure password generator in Rust for Windows 10 and 11.

![Passgen preview](app/assets/preview.png)

## Features

- **OS CSPRNG** via `getrandom` (Windows `ProcessPrng`) with rejection sampling (zero modulo bias) and Fisher-Yates shuffling.
- **Clean alphanumeric default** (`a-z` + `0-9`, 16 characters, ~83 bits of entropy — e.g. `cnlqbetdherus23d`) with one-click toggles for uppercase, symbols, and excluding ambiguous characters (`0 O 1 l I`).
- **Session password history**: dedicated `History` view storing up to 50 previous passwords in memory with timestamps, entropy bits, click-to-copy, and `Clear all` (cleared on exit, never written to disk).
- **Standard keyboard copy**: `Ctrl+C` copies the active password (or selection) with zero custom single-key shortcuts.
- **Saved preferences**: length and character-set settings persist in `%APPDATA%\Passgen\config.json`.
- **Native Windows 10 & 11 app**: custom frameless titlebar, rounded DWM corners, embedded icon, `AppUserModelID`, and automatic per-user registration in Start Menu, `Win+R` (`passgen`), and Settings > Installed Apps.

## Project Structure

```text
├── Build.bat                 # Formats, lints, tests, builds release, copies Passgen.exe
├── Passgen.exe               # Built native Windows 10/11 release binary (~575 KB)
└── app/
    ├── Cargo.toml
    ├── build.rs
    ├── assets/               # passgen.ico, passgen_icon.png, logo.svg, preview.png
    ├── ui/app.html           # Frameless minimalist UI
    └── src/
        ├── main.rs           # Window, custom titlebar, IPC, session history
        ├── generator.rs      # OS CSPRNG password engine + unit tests
        ├── storage.rs        # %APPDATA%\Passgen\config.json persistence
        └── win_app.rs        # Win32 COM Start Menu + Registry self-registration
```

## Build

Run `Build.bat` from the repository root (runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo build --release`, and outputs `Passgen.exe`):

```powershell
.\Build.bat
```

## License

MIT
