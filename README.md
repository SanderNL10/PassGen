# Passgen

Minimalist, cryptographically secure desktop password generator written in Rust for Windows.

## Features

- **OS CSPRNG** via `getrandom` (Windows `ProcessPrng`) with rejection sampling (zero modulo bias) and Fisher-Yates shuffling.
- **Clean alphanumeric default** (`a-z` + `0-9`, 16 characters, ~83 bits of entropy — e.g. `dj2jdu248f9jf7k2`) with one-click toggles for uppercase, symbols, and excluding ambiguous characters (`0 O 1 l I`).
- **Live entropy readout** in bits with 4-segment strength indicator and per-class character coloring.
- **Keyboard-first**: `Space` to regenerate, `C` to copy.
- **Single small binary**: native Windows WebView2 shell (`tao` + `wry`), dark titlebar via DWM, zero Node/Electron runtime bloat.

## Build & Lint

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

## Install on Windows

Registers Passgen in the Start Menu, `Win+R` (`passgen`), and Windows Settings > Installed Apps (per-user, no administrator prompt):

```powershell
.\scripts\install.ps1
```

To uninstall:

```powershell
.\scripts\uninstall.ps1
```

## License

MIT
