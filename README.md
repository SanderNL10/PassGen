<div align="center">
  <img src="app/assets/logo.svg" width="64" height="64" alt="PassGen icon" />
  <h1>PassGen Password Generator</h1>
  <p><strong>Free password generator and password strength checker for Windows 10 &amp; 11.</strong><br />
  Generate random 8–64 character passwords with Windows' OS CSPRNG, check crack time and what to fix locally on your PC.<br />
  No account, no ads, no telemetry — the only network call checks GitHub Releases for updates. One portable <code>PassGen.exe</code>.</p>

  <p>
    <img src="https://img.shields.io/badge/Rust-Pure_Native-18181B?style=flat-square&logo=rust&logoColor=white" alt="Pure Rust Native" />
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-18181B?style=flat-square&logo=windows11&logoColor=white" alt="Windows 10/11 x64" />
    <img src="https://img.shields.io/badge/License-MIT-18181B?style=flat-square" alt="MIT License" />
    <a href="https://sourceforge.net/projects/passgen-win/"><img src="https://img.shields.io/badge/Download-SourceForge-18181B?style=flat-square&logo=sourceforge&logoColor=white" alt="Download on SourceForge" /></a>
  </p>

  <br />
  <a href="https://github.com/SanderNL10/PassGen/raw/main/docs/trailer.mp4">
    <img src="docs/trailer.gif" width="800" alt="PassGen v0.4 trailer: generate, check and keep passwords on your PC" />
  </a>
  <p><sub><a href="https://github.com/SanderNL10/PassGen/raw/main/docs/trailer.mp4">Watch with sound (15 s, 1080p MP4)</a></sub></p>
</div>

---

## Why PassGen?

Most desktop password generators are either bloated browser wrappers (Electron / WebView2 consuming hundreds of megabytes of RAM), slow web pages that require an internet connection, or cluttered tools full of unrequested features. **PassGen** is a single native Rust executable that opens instantly, generates cryptographically unbiased passwords, and gets out of your way.

| | | |
| :---: | :--- | :--- |
| <img src="app/assets/icons/bolt.svg" width="18" height="18" alt="" /> | **Pure Rust, zero runtime bloat** | Built with Slint (`renderer-software`) — no Electron, no WebView2, no .NET, no Node, no background services. |
| <img src="app/assets/icons/shield.svg" width="18" height="18" alt="" /> | **Cryptographically unbiased** | Backed directly by Windows' hardware-seeded RNG (`ProcessPrng` via `getrandom`) with rejection sampling to eliminate modulo bias. |
| <img src="app/assets/icons/sliders.svg" width="18" height="18" alt="" /> | **Readable by default** | Defaults to clean 16-character alphanumeric strings (`a–z` + `0–9`, ~83 bits of entropy), plus one-click toggles for uppercase, symbols, and excluding ambiguous characters (`0 O 1 l I`). |
| <img src="app/assets/icons/shield.svg" width="18" height="18" alt="" /> | **Password check** | Type any password to see how fast it could be cracked, its safety tier, and a plain list of what makes it weak or strong. Runs locally on your PC — nothing you type is stored or sent anywhere. |
| <img src="app/assets/icons/history.svg" width="18" height="18" alt="" /> | **Safe session history** | Keeps the last 50 generated passwords in memory with entropy and timestamps so you never lose a password if a signup form resets — wiped on exit and never written to disk. |
| <img src="app/assets/icons/window.svg" width="18" height="18" alt="" /> | **Real Windows 10 &amp; 11 app** | Frameless obsidian titlebar, rounded DWM corners, embedded icon, `Ctrl+C` keyboard copy, saved preferences, and automatic per-user Start Menu + Settings &gt; Installed Apps registration. |
| <img src="app/assets/icons/lock.svg" width="18" height="18" alt="" /> | **Private** | No telemetry, no ads, no account. The only network call checks GitHub Releases for a new version; updates install only after you click. Only your UI preferences (length and toggles) are saved locally in `%APPDATA%\Passgen\config.json`. |

---

## How It Works

Every password passes through a four-stage cryptographic pipeline inside [`app/src/generator.rs`](app/src/generator.rs):

1. **OS entropy source:** Reads 64-bit random words from Windows' kernel cryptographic RNG (`getrandom` → `ProcessPrng`). No weak PRNGs, no timestamp seeds.
2. **Rejection sampling:** Maps each 64-bit value into `0..pool_size` by rejecting values above the largest multiple of `pool_size` (`u64::MAX - (u64::MAX % pool_size)`), guaranteeing an exact uniform distribution with zero modulo bias.
3. **Class guarantee + Fisher-Yates shuffle:** Picks one character from each enabled class (lowercase, uppercase, digits, symbols), fills the remaining length uniformly from the combined pool, then runs an unbiased CSPRNG Fisher-Yates shuffle so no character position is predictable.
4. **Live entropy calculation:** Computes real bit strength (`length × log₂(pool_size)`) and classifies it into four tiers (`Weak` &lt; 50 bits, `Fair` 50–71, `Strong` 72–99, `Maximum` ≥ 100).

---

## When It's Useful

- **Fast account signups:** Open PassGen from the Start Menu (`Win` → `PassGen`), press `Ctrl+C` (or click the password), and paste — without opening a browser tab or trusting a third-party website.
- **Recovering rejected forms:** If a website rejects a password or refreshes the page, open the **History** tab to copy any password generated during your current session in one click.
- **Typing on another device:** Enable **Exclude ambiguous** (`0 O 1 l I`) and keep lowercase + numbers for clean, unmistakable passwords like `xl8nuvea2cerx0hp` when entering credentials on a phone, TV, or console.
- **High-entropy secrets:** Slide up to 64 characters with all four character sets enabled for up to **392 bits** of entropy for API keys, encryption passphrases, and database credentials.

---

## Quick Start

1. Download `PassGen.exe` from [Releases](https://github.com/SanderNL10/PassGen/releases/latest) or [SourceForge](https://sourceforge.net/projects/passgen-win/) (or build it yourself below).
2. Run `PassGen.exe` — no installer wizard or administrator privileges required.
3. On first launch, PassGen registers itself in **Windows Search**, **Start Menu**, `Win+R` (`passgen`), and **Settings → Apps → Installed apps** (clean one-click uninstall included).

> Windows SmartScreen may display a prompt for unsigned executables (*More info → Run anyway*). The entire source code is auditable in `app/src/` and builds reproducibly in one command.

---

## Project Structure & Building

```text
├── build.bat                     # Runs fmt, clippy, unit tests, and release build (dist\PassGen.exe)
├── release.ps1                   # Uploads dist\PassGen.exe to GitHub Releases with its SHA-256
├── docs/                         # Release notes
├── LICENSE                       # MIT License
└── app/
    ├── Cargo.toml                # Strict clippy pedantic/nursery/no-unwrap lints
    ├── build.rs                  # Compiles Slint UI and embeds Windows icon
    ├── assets/                   # passgen.ico, logo.svg, icons/
    ├── ui/app.slint              # Native frameless Slint UI
    └── src/
        ├── main.rs               # App controller, Slint callbacks, session history
        ├── generator.rs          # OS CSPRNG engine, rejection sampling, unit tests
        ├── storage.rs            # %APPDATA%\Passgen\config.json persistence
        └── win_app.rs            # Win32 COM Start Menu + Registry self-registration
```

Requires Windows 10/11 (`x64`) and stable [Rust](https://rustup.rs/) (MSVC toolchain):

```bat
build.bat
```

`build.bat` enforces `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and produces an LTO-optimized `dist\PassGen.exe`. `release.ps1 vX.Y.Z` uploads it to GitHub Releases with its SHA-256.

---

## License

MIT — see [LICENSE](LICENSE).
