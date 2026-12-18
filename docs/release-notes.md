### Simple
- **Local timestamps:** History now shows your PC's local time instead of UTC
- **Smarter Check tab:** stopped flagging random 2-character coincidences (like `ab` or `22`) as sequential patterns; only real 3+ character runs (`abc`, `123`, `aaa`) are flagged
- **All v0.4.3 improvements included:** Apple-style obsidian glass key icon, clean `PassGen` Task Manager name, strict Effects gating, tab/history/preset sounds, and update restart fix

### Advanced
- **Win32 `GetLocalTime`:** local clock timestamps with zero extra crate dependencies
- **Checker refinement:** `chars.windows(3)` consecutive run detection in `app/src/checker.rs`
- **Verified locally:** `cargo fmt --check`, `cargo clippy --profile release-fast --all-targets -- -D warnings`, 20/20 tests, and release build (`PassGen.exe` in repo root)
