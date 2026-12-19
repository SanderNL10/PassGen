<div align="center">
  <img src="app/assets/logo.svg" width="80" height="80" alt="PassGen icon" />
  <h1>PassGen</h1>
  <p><strong>Offline password generator and strength checker for Windows 10 &amp; 11.</strong><br />
  Single ~8.9 MB <code>PassGen.exe</code>. Zero telemetry, zero accounts, no passwords sent anywhere.</p>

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

---

## Why people pick PassGen

You shouldn't have to paste passwords into a random website or open a heavy password manager just to generate a strong login. PassGen is a small native Windows tool that generates unbiased passwords with Windows' OS CSPRNG and checks weak patterns locally.

- **One portable file (~8.9 MB):** Opens immediately with no installer or admin prompt.
- **No cloud, no ads, no telemetry:** Your passwords never leave your PC and are never written to disk. Only UI settings live in `%APPDATA%\Passgen\`. The only network request is the optional `SHA-256`-verified GitHub Releases update check.
- **Auditable randomness:** Open Rust source using Windows `ProcessPrng` (`getrandom`) with rejection sampling to eliminate modulo bias.

---

## Features

| Feature | What it does |
| :--- | :--- |
| **3 Generator Modes** | **Random** (8–64 chars with customizable character sets), **Passphrase** (3–8 words from an embedded 1,296-word offline wordlist with custom separator, capitalize, and number options), and **PIN** (numeric codes). |
| **Bulk Generator** | Generate `1`, `5`, `10`, or `25` passwords in one batch with per-row **Copy** and **Copy all**. |
| **Offline Strength Checker** | Paste or type any password to see estimated brute-force crack time, safety tier, and concrete fix suggestions. Catches **leetspeak**, **keyboard walks** (`qwerty`, `asdf`), **repeated patterns**, and **years** with zero internet. |
| **Live Entropy Readout** | Subtle color coding for letters, digits, and symbols with live bit-strength up to `392 bits`. |
| **Local Session History** | Keeps generated passwords with entropy and timestamps in memory during your session. Wiped automatically when you close the app. |
| **Native UI** | Fast Rust + Slint interface with keyboard copy (`Ctrl+C`), click-to-copy, and toggleable Effects and Sounds in Settings. |

---

## How Randomness Works

Every generated password goes through four stages in [`app/src/generator.rs`](app/src/generator.rs):

1. **OS entropy:** Reads 64-bit random words from Windows `ProcessPrng` via `getrandom`.
2. **Rejection sampling:** Drops values above `u64::MAX - (u64::MAX % pool_size)` so every character in the pool has equal probability.
3. **Class guarantee and shuffle:** Picks one character from each enabled set (lowercase, uppercase, digits, symbols), fills the rest uniformly, and runs an unbiased Fisher-Yates shuffle.
4. **Entropy math:** Calculates exact bit strength (`length × log₂(pool_size)`), reaching `392 bits` at 64 characters with all character sets enabled.

---

## Quick Start

1. Download `PassGen.exe` from **[GitHub Releases](https://github.com/SanderNL10/PassGen/releases/latest)** or **[SourceForge](https://sourceforge.net/projects/passgen-win/)**.
2. Run `PassGen.exe` (no installer or admin rights needed).
3. Pick **Random**, **Passphrase**, or **PIN**, press `Ctrl+C` (or click) to copy, or switch to **Check** to test an existing password offline.

> Windows SmartScreen may warn on unsigned executables (*More info → Run anyway*). Full source code is in `app/src/` if you want to inspect it or build it yourself.

---

## Project Layout &amp; Building

```text
├── app/
│   ├── src/          # Rust engine (generator, checker, storage, sfx, updater, wordlist.txt)
│   ├── ui/           # Slint UI (generator_tab, history_tab, check_tab, settings_tab)
│   └── assets/       # Icon and trailer media
├── build.bat         # Runs fmt, clippy, 25 tests, and builds PassGen.exe in repo root
└── LICENSE           # Source-Available Non-Commercial License
```

Requires Windows 10/11 (`x64`) and stable [Rust](https://rustup.rs/) (MSVC toolchain):

```bat
build.bat
```

---

## License

Copyright © 2026 SanderNL10. **Source-Available Non-Commercial License.** You may fork, modify, and share non-commercial builds with attribution. Commercial use, reselling, or paid redistribution requires written permission. See [LICENSE](LICENSE).
