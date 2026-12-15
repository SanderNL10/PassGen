# Passgen

Minimalist, cryptographically secure password generator written in Rust for Windows 10 and 11.

## Features

- **OS CSPRNG** via `getrandom` (Windows `ProcessPrng`) with rejection sampling (zero modulo bias) and Fisher-Yates shuffling.
- **Clean alphanumeric default** (`a-z` + `0-9`, 16 characters, ~83 bits of entropy — e.g. `dj2jdu248f9jf7k2`) with one-click toggles for uppercase, symbols, and excluding ambiguous characters (`0 O 1 l I`).
- **Session password history**: click any previous password in Recent to copy it; cleared on exit and never written to disk.
- **Saved preferences**: length and character-set choices persist in `%APPDATA%\Passgen\config.json`.
- **Standard keyboard copy**: press `Ctrl+C` anywhere in the window (or click the password / Copy button).
- **Optional CLI flags**: generate directly from PowerShell or `cmd` without opening the window.
- **Windows 10 & 11 native**: dark titlebar via DWM, custom icon, AppUserModelID, WebView2 shell, single ~520 KB binary.

## CLI Usage

```powershell
passgen                       # Launch desktop app
passgen -l 20                 # 20-char password in terminal
passgen -l 24 -u -s -c        # 24-char with uppercase + symbols, copy to clipboard
passgen -n 5                  # Print 5 passwords
passgen --help                # Show all flags
```

## Build & Lint

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

## Install on Windows 10 / 11

Registers Passgen in the Start Menu, `Win+R` (`passgen`), and Settings > Installed Apps (per-user, no admin prompt):

```powershell
.\scripts\install.ps1
```

To uninstall:

```powershell
.\scripts\uninstall.ps1
```

## License

MIT
