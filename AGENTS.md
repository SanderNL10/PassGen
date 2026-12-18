# PassGen: notes for AI agents

Windows password generator and strength checker. Rust (edition 2024) + Slint, code in `app/`.

## Build, test, release
- Release builds only: `cd app; cargo build --release`, then copy `target/release/PassGen.exe` to `dist\PassGen.exe` (or run `build.bat`).
- Checks (never skip): `cargo fmt --check`, `cargo clippy --profile release-fast --all-targets -- -D warnings`, `cargo test --profile release-fast`. Headless renders: `PASSGEN_HEADLESS_OUT=<dir>`, `PASSGEN_HEADLESS_SCALE=2`.
- Release: bump `app/Cargo.toml`, update the changelog in `app/src/updater.rs` and `docs/release-notes.md`, commit, push, `.\release.ps1 vX.Y.Z`. No CI. SourceForge (`passgen-win`) mirrors GitHub releases.
- Every commit body, release note and in-app changelog lists all changes.

## Writing rules
- Privacy wording is fine but must be exact: the check runs locally; the only network call is the GitHub update check. Length range is 8 to 64 (`generator.rs`).
- Check every claim in the code first.
