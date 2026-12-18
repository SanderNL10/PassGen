<div align="center">
  <img src="app/assets/logo.svg" width="80" height="80" alt="PassGen icon" />
  <h1>PassGen Password Generator</h1>
  <p><strong>Free password generator and local password strength checker for Windows 10 &amp; 11.</strong><br />
  Generate unbiased 8–64 character passwords with Windows' OS CSPRNG, check crack time and what to fix locally on your PC.<br />
  No account, no ads, no telemetry — the only network call checks GitHub Releases for updates. One portable <code>PassGen.exe</code>.</p>

  <p>
    <a href="https://github.com/SanderNL10/PassGen/releases/latest"><img src="https://img.shields.io/badge/Download-GitHub_Releases-111111?style=flat-square&logo=github&logoColor=white" alt="Download on GitHub" /></a>
    <a href="https://sourceforge.net/projects/passgen-win/"><img src="https://img.shields.io/badge/Download-SourceForge-111111?style=flat-square&logo=sourceforge&logoColor=white" alt="Download on SourceForge" /></a>
    <a href="https://github.com/SanderNL10/PassGen/releases/latest"><img src="https://img.shields.io/github/v/release/SanderNL10/PassGen?style=flat-square&color=222222&label=Release" alt="Latest Release" /></a>
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-222222?style=flat-square" alt="Windows 10/11 x64" />
    <img src="https://img.shields.io/badge/Rust%20%2B%20Slint-Native-222222?style=flat-square&logo=rust&logoColor=white" alt="Rust + Slint" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-Non--Commercial-222222?style=flat-square" alt="Non-Commercial License" /></a>
  </p>

  <br />
  <a href="https://github.com/SanderNL10/PassGen/raw/main/docs/trailer.mp4">
    <img src="docs/trailer.gif" width="840" alt="PassGen Password Generator trailer" />
  </a>
  <p><sub><a href="https://github.com/SanderNL10/PassGen/raw/main/docs/trailer.mp4">Watch with sound (16 s, 1080p MP4)</a></sub></p>
</div>

---

## Why PassGen?

Creating strong passwords shouldn't mean trusting a website in your browser or waiting on a heavy desktop wrapper. **PassGen** opens instantly as a single portable Windows executable, generates cryptographically unbiased passwords using Windows' own kernel CSPRNG, and checks your existing passwords completely locally.

| Feature | Details |
| :--- | :--- |
| **OS CSPRNG (8–64 chars)** | Backed by Windows' hardware-seeded `ProcessPrng` (`getrandom`) with rejection sampling and Fisher-Yates shuffling — zero modulo bias. |
| **Live Entropy & Syntax Colors** | Distinct subtle tinting for letters, digits, and symbols with live bit-strength (`Weak`, `Fair`, `Strong`, `Maximum` — up to `392 bits`). |
| **Local Password Check** | Type or paste any password to see estimated brute-force crack time (10 billion guesses/sec), safety tier, and plain fix tips — nothing is stored or sent anywhere. |
| **Safe Session History** | Keeps the last 50 generated passwords in memory with entropy and timestamps so you never lose a signup password — wiped on exit and never written to disk. |
| **Private by Design** | No account, no ads, no telemetry. Only your UI preferences (length, toggles, effects, sounds) are stored in `%APPDATA%\Passgen\config.json`. The only network call checks GitHub Releases for updates (`SHA-256` verified, installs only when you click). |
| **Tactile Native UI** | Smooth paper-unfold open/close, sliding tab indicator, spring toggles, subtle sound feedback, and `Ctrl+C` copy — toggle **Effects** or **Sounds** anytime in Settings. |

---

## Cryptographic Pipeline

Every generated password goes through four verifiable stages in [`app/src/generator.rs`](app/src/generator.rs):

1. **OS Entropy:** Reads 64-bit random words from Windows `ProcessPrng` via `getrandom`.
2. **Rejection Sampling:** Maps each value into `0..pool_size` by rejecting values above `u64::MAX - (u64::MAX % pool_size)`, eliminating modulo bias completely.
3. **Class Guarantee & Shuffle:** Picks one character from each enabled set (lowercase, uppercase, digits, symbols), fills the remaining length uniformly, then runs an unbiased CSPRNG Fisher-Yates shuffle.
4. **Live Entropy:** Computes exact bit strength (`length × log₂(pool_size)`), reaching **392 bits** at 64 characters with all sets enabled.

---

## Quick Start

1. Download `PassGen.exe` from [GitHub Releases](https://github.com/SanderNL10/PassGen/releases/latest) or [SourceForge](https://sourceforge.net/projects/passgen-win/).
2. Run `PassGen.exe` — no installer or admin privileges required.
3. Press `Ctrl+C` (or click the password) to copy, or open **Check** to test any existing password locally.

> Windows SmartScreen may warn on unsigned executables (*More info → Run anyway*). You can audit every line under `app/src/` or build `PassGen.exe` yourself below.

---

## Project Layout & Building

```text
├── app/
│   ├── src/          # Rust engine (generator, local checker, storage, sfx, updater, win_app)
│   ├── ui/           # Modular Slint UI (theme, widgets, generator/history/check/settings tabs)
│   └── assets/       # Apple-style obsidian icons (passgen.ico, passgen_icon.png, logo.svg)
├── docs/             # Release notes & 1080p trailer media
├── build.bat         # Runs fmt, clippy, 20 tests, and builds PassGen.exe in repo root
└── LICENSE           # Source-Available Non-Commercial License
```

Requires Windows 10/11 (`x64`) and stable [Rust](https://rustup.rs/) (MSVC toolchain):

```bat
build.bat
```

---

## License

Copyright © 2026 SanderNL10. **Source-Available Non-Commercial License** — you may fork, modify, and share non-commercial builds with attribution. Commercial use, reselling, or paid redistribution requires written permission. See [LICENSE](LICENSE).
