# Contributing to VoxType

Open an issue with your VoxType and Windows versions, reproduction steps, and what you expected to happen. For dictation bugs, note the target app, shortcut mode, and whether the transcript appeared in History. Use synthetic text or recordings in examples and redact keys and other personal data. [Issue tracker](https://github.com/m7mdrex1/voxtype/issues/new/choose)

Run the app from `app/` with `npm ci` and `npm run tauri dev`. See the [README](README.md) for system prerequisites and [maintainer handoff](handoff/HANDOFF.md) for the project map.

Before opening a pull request, run these checks from `app/`.

```powershell
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings
```

Describe the behavior change and verification in the pull request. For UI changes, include narrow- and wide-window screenshots and check keyboard navigation. Add a dated entry to the handoff for behavior, build, or release changes. Keep API keys, transcript history, signing credentials, and build artifacts out of Git.
