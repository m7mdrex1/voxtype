# VoxType project guidance

- Build and run commands start in `app/`. The desktop frontend is plain TypeScript and CSS under `app/src/`, with Settings and overlay HTML entry points. The Rust controller, audio, hotkeys, clipboard, settings, history, and Gemini client live under `app/src-tauri/src/`.
- Use `npm ci` before frontend work. Run `npm run build` for the frontend type check and production bundle. Build the frontend before running Cargo checks that embed `dist/`. Run `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` and `cargo test --locked --manifest-path src-tauri/Cargo.toml`.
- Use `npm run tauri dev` for native development. Run `npm run tauri build -- --bundles nsis` for the Windows setup executable. See [the handoff](handoff/HANDOFF.md) for artifact staging, local data, and the Windows smoke checks.
- Reuse the existing Tauri commands and native platform modules. Keep the dark Settings and pill design, clear status feedback, visible keyboard focus, and usability across supported window sizes.
- Keep the npm, Cargo, and Tauri versions synchronized for releases. Keep credentials, application history, dependencies, and build output out of Git. Preserve both dependency lockfiles.
- Stable version tags build draft Windows releases in GitHub Actions. Keep the updater public key and feed URL compatible with installed clients, and keep the private signing credentials outside the checkout. See the GitHub release procedure in the handoff.
- For every project change, append a dated entry to [handoff/HANDOFF.md](handoff/HANDOFF.md) with the changed behavior and files, verification results, and anything still open. Update [releases/README.md](releases/README.md) when artifacts are added or replaced.
