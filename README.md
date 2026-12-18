<div align="center">
  <img src="app/assets/logo.svg" width="72" height="72" alt="PassGen icon" />
  <h1>PassGen Password Generator</h1>
  <p><strong>Free password generator and local password strength checker for Windows 10 &amp; 11.</strong><br />
  Generate unbiased 8–64 character passwords with Windows' OS CSPRNG, check crack time and what to fix locally on your PC.<br />
  No account, no ads, no telemetry — the only network call checks GitHub Releases for updates. One portable <code>PassGen.exe</code>.</p>

  <p>
    <a href="https://github.com/SanderNL10/PassGen/releases/latest"><img src="https://img.shields.io/badge/Download-GitHub_Releases-111111?style=flat-square&logo=github&logoColor=white" alt="Download on GitHub" /></a>
    <a href="https://sourceforge.net/projects/passgen-win/"><img src="https://img.shields.io/badge/Download-SourceForge-111111?style=flat-square&logo=sourceforge&logoColor=white" alt="Download on SourceForge" /></a>
    <a href="https://github.com/SanderNL10/PassGen/releases/latest"><img src="https://img.shields.io/github/v/release/SanderNL10/PassGen?style=flat-square&color=222222&label=Release" alt="Latest Release" /></a>
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-222222?style=flat-square" alt="Windows 10/11 x64" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-Non--Commercial-222222?style=flat-square" alt="Non-Commercial License" /></a>
  </p>

  <br />
  <a href="https://github.com/SanderNL10/PassGen/raw/main/docs/trailer.mp4">
    <img src="docs/trailer.gif" width="840" alt="PassGen Password Generator trailer" />
  </a>
  <p><sub><a href="https://github.com/SanderNL10/PassGen/raw/main/docs/trailer.mp4">Watch with sound (16 s, 1080p MP4)</a></sub></p>
</div>

---

## Highlights

| Feature | What it does |
| :--- | :--- |
| **OS CSPRNG (8–64 chars)** | Backed by Windows' hardware-seeded `ProcessPrng` (`getrandom`) with rejection sampling and Fisher-Yates shuffling — zero modulo bias. |
| **Local Password Check** | Type any password to see estimated brute-force crack time, safety tier, and plain fix tips. Runs locally on your PC — nothing typed is stored or sent. |
| **Readable Controls** | One-click toggles for lowercase, uppercase, digits, symbols, and excluding ambiguous characters (`0 O 1 l I`), plus `Ctrl+C` copy. |
| **Safe Session History** | Keeps the last 50 generated passwords in memory with entropy and timestamps — wiped on exit and never written to disk. |
| **Private by Design** | No account, no ads, no telemetry. The only network connection checks GitHub Releases for updates, installing only when you click (`SHA-256` verified). |
| **Portable Windows App** | Single `PassGen.exe` with optional Start Menu and Windows Search registration, smooth UI effects, and optional subtle sounds. |

---

## Cryptographic Pipeline

Every generated password goes through four steps in [`app/src/generator.rs`](app/src/generator.rs):

1. **OS Entropy:** 64-bit random words from Windows `ProcessPrng` via `getrandom`.
2. **Rejection Sampling:** Eliminates modulo bias across any character pool size.
3. **Class Guarantee & Shuffle:** Includes at least one character from each enabled set, then applies an unbiased CSPRNG Fisher-Yates shuffle.
4. **Live Entropy:** Computes exact bit strength (`length × log₂(pool_size)`) up to **392 bits** at 64 characters.

---

## Quick Start

1. Download `PassGen.exe` from [GitHub Releases](https://github.com/SanderNL10/PassGen/releases/latest) or [SourceForge](https://sourceforge.net/projects/passgen-win/).
2. Run `PassGen.exe` — no installer or admin rights needed.
3. Press `Ctrl+C` to copy, or switch to **Check** to test any existing password locally.

> Windows SmartScreen may warn on unsigned executables (*More info → Run anyway*). You can audit `app/src/` or build `PassGen.exe` yourself below.

---

## Building from Source

Requires Windows 10/11 (`x64`) and stable [Rust](https://rustup.rs/) (MSVC toolchain):

```bat
build.bat
```

`build.bat` runs `cargo fmt --check`, `cargo clippy --profile release-fast --all-targets -- -D warnings`, `cargo test --profile release-fast`, and builds `dist\PassGen.exe` in release mode.

---

## License

Copyright © 2026 SanderNL10. **Source-Available Non-Commercial License** — you may fork, modify, and share non-commercial builds with attribution. Commercial use, reselling, or paid redistribution requires written permission. See [LICENSE](LICENSE).
