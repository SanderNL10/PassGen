<div align="center">
  <img src="app/assets/logo.svg" width="80" height="80" alt="PassGen icon" />
  <h1>PassGen</h1>
  <p><strong>Offline password generator and strength checker for Windows 10 &amp; 11.</strong><br />
  Single ~9.5 MB <code>PassGen.exe</code>. Zero telemetry, zero accounts, no passwords sent anywhere.</p>

  <p>
    <a href="https://github.com/SanderNL10/PassGen/releases/latest"><img src="https://img.shields.io/badge/Download-GitHub_Releases-111111?style=flat-square&logo=github&logoColor=white" alt="Download PassGen from GitHub Releases" /></a>
    <a href="https://sourceforge.net/projects/passgen-win/"><img src="https://img.shields.io/badge/Download-SourceForge-111111?style=flat-square&logo=sourceforge&logoColor=white" alt="Download PassGen from SourceForge" /></a>
    <a href="https://github.com/SanderNL10/PassGen/releases/latest"><img src="https://img.shields.io/github/v/release/SanderNL10/PassGen?style=flat-square&color=222222&label=Release" alt="Latest Release" /></a>
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-222222?style=flat-square" alt="Windows 10/11 x64" />
    <img src="https://img.shields.io/badge/Rust%20%2B%20Slint-Native-222222?style=flat-square&logo=rust&logoColor=white" alt="Rust + Slint" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-Non--Commercial-222222?style=flat-square" alt="Non-Commercial License" /></a>
  </p>

  <br />
  <a href="https://github.com/SanderNL10/PassGen/raw/main/app/assets/trailer.mp4">
    <img src="app/assets/trailer.gif" width="840" alt="PassGen offline password generator demo" />
  </a>
  <p><sub><a href="https://github.com/SanderNL10/PassGen/raw/main/app/assets/trailer.mp4">Watch with sound (16 s, 1080p MP4)</a></sub></p>
</div>

## Why people pick PassGen

You shouldn't have to paste passwords into a random website or open a heavy password manager just to generate a strong login. PassGen is a small native Windows tool that generates unbiased passwords with Windows' OS CSPRNG and checks weak patterns locally.

- One portable file of about 9.5 MB. It opens without an installer or admin prompt.
- No cloud, ads or telemetry. PassGen never sends your passwords anywhere and never writes them to disk. Only settings live in `%APPDATA%\Passgen\`. The only network traffic is the GitHub Releases update check at startup and the update itself when you ask for it. An update without a matching SHA-256 is not installed.
- Copied passwords stay on the clipboard until you copy something else, and are kept out of Windows clipboard history and cloud sync.
- The Rust source is open to read. It uses Windows `ProcessPrng` (`getrandom`) and a sampler that makes every password your rules allow equally likely.

## Features

| Feature | What it does |
| :--- | :--- |
| **3 generator modes** | **Random** (8 to 128 characters), **Passphrase** (3 to 8 words from an embedded 1,296-word list, with separator, capitals and a number) and **PIN** (4 to 12 digits, skipping ones people guess first such as `1234` or birth years). |
| **Site rules** | Choose the symbols a site accepts, characters to never use, the minimum numbers and symbols, and whether to start with a letter. Starting points for most sites, no symbols, Wi-Fi and older sites. |
| **Bulk** | Make `1`, `5`, `10` or `25` at once. Copy one row or all of them. |
| **Strength check** | Type or paste a password to see how long cracking could take and what to fix. It recognizes common passwords, words, names, **leetspeak**, **keyboard walks**, **repeats** and **years**, all on your PC. |
| **History** | Passwords you copied or replaced stay in memory until you close the app, with a Hide button. Nothing is saved. |
| **Keyboard and screen readers** | Tab reaches every control. `Ctrl+C` copies, `F5` makes a new password, `Ctrl+1` to `Ctrl+4` switch tabs. |
| **Window options** | Always on top, hide from screen capture, effects and sounds, each with a switch in Settings. |

## How Randomness Works

The code is in [`app/src/generator.rs`](app/src/generator.rs):

1. It reads 64-bit random numbers from Windows `ProcessPrng` via `getrandom`, and rejects the few that would make some characters more likely than others.
2. It counts how many passwords satisfy your rules, such as "at least one number" or "start with a letter".
3. It picks each character with those counts, so every allowed password is equally likely (up to the rounding of 64-bit floating point).
4. The bits shown are the base-2 logarithm of that count, rounded down. The default 20 characters give 124 bits.

## Quick Start

1. Download `PassGen.exe` from **[GitHub Releases](https://github.com/SanderNL10/PassGen/releases/latest)** or **[SourceForge](https://sourceforge.net/projects/passgen-win/)**.
2. Run `PassGen.exe` (no installer or admin rights needed).
3. Pick **Random**, **Passphrase**, or **PIN**, press `Ctrl+C` (or click) to copy, or switch to **Check** to test an existing password offline.

> Windows SmartScreen may warn on unsigned executables (*More info → Run anyway*). Full source code is in `app/src/` if you want to inspect it or build it yourself.

## Project Layout &amp; Building

```text
├── app/
│   ├── src/          # Rust engine (generator, checker, clipboard, storage, sfx, updater, word lists)
│   ├── ui/           # Slint UI (generator_tab, history_tab, check_tab, settings_tab)
│   └── assets/       # Icon and trailer media
├── build.bat         # Runs fmt, clippy, the tests, and builds PassGen.exe in repo root
└── LICENSE           # Source-Available Non-Commercial License
```

Requires Windows 10/11 (`x64`) and stable [Rust](https://rustup.rs/) (MSVC toolchain):

```bat
build.bat
```

## Community

Join the **[Kite Software Discord](https://discord.gg/AxVB3JEEbJ)** for updates, help and feedback (also in **Settings**).

## License

Copyright © 2026 SanderNL10. **Source-Available Non-Commercial License.** You may fork, modify, and share non-commercial builds with attribution. Commercial use, reselling, or paid redistribution requires written permission. See [LICENSE](LICENSE).
