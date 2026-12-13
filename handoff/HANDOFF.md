# VoxType project handoff

VoxType is a Windows-first desktop app for Gemini-powered dictation and Voice Edit. This file is the ongoing record for maintainers. Append a dated entry for every project change with what changed, the affected files or workflows, the checks run, and any remaining issue. Keep credentials and personal transcription samples out of this file.

## Project map

| Location | Responsibility |
| --- | --- |
| `app/index.html`, `app/src/main.ts`, `app/src/styles/main.css` | Settings and history, including hotkey recording, microphone selection, model testing, and history actions |
| `app/pill.html`, `app/src/pill.ts`, `app/src/styles/pill.css` | Recording waveform, processing indicator, and overlay errors |
| `app/src/types.ts` | TypeScript IPC payloads and language presets |
| `app/src-tauri/src/lib.rs`, `main.rs` | Startup, tray, windows, Tauri commands, and recording lifecycle |
| `app/src-tauri/src/audio.rs`, `hotkeys.rs`, `clipboard.rs`, `platform.rs` | CPAL capture, WAV encoding, keyboard hooks, selected text, and paste |
| `app/src-tauri/src/gemini.rs`, `app/src-tauri/assets/connection-test.wav` | Gemini speech and text requests, model discovery, and synthetic audio for Test Key |
| `app/src-tauri/src/config.rs`, `history.rs` | Settings and transcription history on disk |
| `app/src-tauri/tauri.conf.json`, `capabilities/`, `gen/schemas/`, `icons/` | Window and bundle configuration, WebView permissions, generated schemas, and icon assets |
| `app/package*.json`, `app/tsconfig.json`, `app/vite.config.ts`, `app/src-tauri/Cargo.*`, `build.rs` | Build entry points, dependency locks, and packaging |
| `app/scripts/` | Optional source icon generation and local shortcut creation. Run these from `app/`. |
| [releases](../releases/README.md) | Staged versions, Windows binaries, and checksums |

## Build, verify, and stage

Run from `app/`. Windows builds use the x64 MSVC toolchain and WebView2. The reorganization used Node 26 and Rust 1.97. Both dependency lockfiles are kept with source.

```powershell
npm ci
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --all-targets --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --bundles nsis
```

Copy `app/src-tauri/target/release/voxtype.exe` and the setup executable from `app/src-tauri/target/release/bundle/nsis/` into `releases/<version>/windows-x64/`. Compute SHA-256 with `Get-FileHash -Algorithm SHA256` and update the release inventory. Generated `node_modules/`, `dist/`, `target/`, and release executables are excluded from Git.

For a Windows smoke test, launch the portable release and confirm the startup tab, tray, settings persistence, overlay preview, empty history, and missing-key feedback. With a working Gemini key and microphone, dictate into a disposable text field, edit a highlighted phrase, exercise both shortcut modes, cancel with Esc, and switch windows during processing to confirm fallback to History. Test the installer separately on a clean Windows profile for installation, launch, and uninstall.

## Publish a Windows update

1. Set the same new stable version in `app/package.json`, `app/package-lock.json`, `app/src-tauri/Cargo.toml`, and `app/src-tauri/tauri.conf.json`. Refresh Cargo.lock and run the verification commands.
2. Commit the change and push it to GitHub. Create and push a matching tag such as `v2.1.1`. The [Windows workflow](../.github/workflows/windows.yml) runs verification before it builds the NSIS installer and attaches its updater signature and `latest.json` to a draft release.
3. Review the draft under [GitHub Releases](https://github.com/m7mdrex1/voxtype/releases). Verify the Windows x64 setup executable, its `.sig` file, and the version and asset URL in `latest.json`. Test the installer on a test profile before publishing. Attach `SHA256SUMS.txt` and set the stable release as latest so installed clients can find its update manifest. Confirm that the installer and manifest download without signing in.
4. Users on 2.0.x install 2.1.0 or later once. On updater-enabled Windows installations, VoxType checks on startup and only installs when the user selects **Install Update**. Test the update using an older installed updater-enabled build and a newer published stable version.

GitHub Actions uses the repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The key and password backups are outside the checkout in `%LOCALAPPDATA%\VoxTypeReleaseSigning` on the maintainer’s current Windows account. Keep a secure backup of both. The public key embedded in the app verifies update signatures. Losing the matching private key prevents already-installed copies from accepting future updates signed with a different key. Tauri updater signing is separate from Windows Authenticode code signing. [Tauri updater](https://v2.tauri.app/plugin/updater/) · [GitHub release workflow](https://v2.tauri.app/distribute/pipelines/github/)

## Runtime and data

- Config and history normally live under `%LOCALAPPDATA%\VoxType` on Windows and `~/.local/share/VoxType` on Linux. Use an absolute `VOXTYPE_DATA_DIR` for isolated testing. An environment key or `.env` in the working directory or one of its parents can supply `GEMINI_API_KEY`.
- Gemini receives the captured audio and highlighted text for Voice Edit. Local history keeps up to 500 entries. The optional clipboard restore handles plain text. Windows checks the foreground window before injecting a paste. Focus changes within a single window are outside that check.
- Linux code is present. X11 uses an `rdev` listener and `xdotool`. Wayland clipboard and paste depend on installed helpers and compositor support. Global shortcuts on a native Wayland session need separate validation. Use the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) and the app’s platform warnings when working on Linux.

## Change history

### 2026-12-13 · Package the waveform update as 2.1.3

- Synchronized the npm, Cargo, and Tauri release versions. This patch contains the waveform branding and integrated Windows window controls from the preview below.
- Built and verified the signed Windows x64 setup, then installed it over 2.1.2. The installed app showed the waveform logo and frameless Settings window. The existing settings and history hashes matched across installation. Microsoft Defender found no threats in the setup, portable binary, or installed executable with real-time protection enabled. The frontend build, Rust formatting, and ten Rust tests passed.

### 2026-12-13 · Waveform app icon and Windows window controls

- Replaced the microphone icon with the five-bar waveform from Settings. The Settings header, tray, Windows executable, and NSIS installer assets use the same mark. Regenerate the PNG and multi-resolution ICO files with `node scripts/generate-icons.mjs` from `app/`.
- Hid the native Windows Settings title bar before creating the window. Added a drag area and keyboard-accessible minimize, maximize, restore, and close-to-tray controls in the app. The Windows permissions apply only to the Settings window.
- Built the Windows executable and a local NSIS preview. Microsoft Defender found no threats in the installer with real-time protection enabled. Verified the embedded executable and installer icons, and exercised the window controls and layout at 940, 620, and 390 CSS pixels in Windows WebView2. The existing installation was restarted after isolated testing. The preview was not installed or published.

### 2026-12-13 · Publish the public 2.1.2 release

- Added setup, usage, and troubleshooting documentation plus public screenshots captured with synthetic data. Added contributor instructions, private security reporting guidance, and a bug report form. Added strict Clippy to the Windows CI job.
- Published the Windows x64 installer, updater signature, manifest, and SHA-256 checksums. Windows CI passed the frontend build, Rust formatting, ten tests, strict Clippy, and signed NSIS packaging. Verified the package signature with the embedded public key and scanned the GitHub-built setup with Microsoft Defender while real-time protection was on. Verified the public Windows download and the updater download returned the same bytes, and checked the tagged source archive. A successful upgrade between two published versions remains unverified. [Release](https://github.com/m7mdrex1/voxtype/releases/tag/v2.1.2) · [Windows CI](https://github.com/m7mdrex1/voxtype/actions/runs/49047864090)

### 2026-12-13 · Build and install 2.1.2 on Windows

- Synchronized the npm, Cargo, and Tauri versions. Built the signed Windows x64 NSIS installer, verified its Tauri signature against the embedded public key, and staged checksums. The frontend build, Rust formatting, ten Rust tests, and strict Clippy passed.
- Updated Microsoft Defender definitions from 1.465.62.0 to 1.465.69.0. The installer, portable binary, and installed executable passed targeted scans. Installed 2.1.2 with real-time protection enabled, verified the Desktop and Start shortcuts, and confirmed the app was still running with no new VoxType detection after three minutes. The earlier quarantine remains a historical detection.
- Opened the redesigned Dictation screen and confirmed Left Alt in Toggle mode. Settings and history hashes matched across the install. The installed overlay preview appeared. A controlled shortcut smoke check did not confirm the Listening label, so physical Left Alt dictation remains a manual check.

### 2026-12-13 · Desktop utility design review

- Replaced the decorative shortcut panel with aligned recording and paste controls. Shifted the palette to neutral graphite and slate blue, keeping recording emphasis in the floating overlay. Moved History next to Dictation in the sidebar.
- Reworked History into a searchable transcript list and a separate reader with Copy and Delete. The selected entry stays selected on refresh when available. The reader stacks below the list at narrow widths. Existing settings, search, and confirmation flows remain available.
- Created six editable Figma frames for the five desktop views and overlay states, plus a Canva review document covering layout, interaction, and visual choices. The public documentation includes implemented screenshots captured with synthetic data. [Dictation screenshot](../docs/images/dictation.png) · [History screenshot](../docs/images/history.png)
- Verified the frontend build and the Settings and History flows in Chromium with a simulated Tauri bridge across five viewport widths. Native Windows launch and release packaging remain pending after the prior Defender detection.

### 2026-12-12 · Desktop interface redesign

- Rebuilt Settings around Dictation, Speech & language, Dictionary, History, and Updates. The shortcut and recording mode lead the Dictation page. The interface uses Windows system typography, graphite surfaces and a warm waveform accent shared with the recording overlay.
- Added unsaved-change feedback and Ctrl+S, improved shortcut capture and accessible control labels, and made the history search, empty states, and permanent-clear confirmation part of the interface. Resizing the layout switches the sidebar to compact navigation.
- Passed the TypeScript/Vite build, ten Rust tests and strict Clippy. Exercised the frontend in Chromium with a simulated Tauri bridge at five widths from 320 to 940 CSS pixels. Checked navigation, keyboard focus, settings persistence calls, shortcut recording, dictionary, history, update states, and reduced-motion overlay behavior. Native launch remains pending because of the prior Defender detection. No installer was produced for this interface change.

### 2026-12-12 · Bound transcription latency in 2.1.1

- Reproduced the slow path with a synthetic WAV. Inline audio on the general-purpose generation endpoint reached 44 seconds in one test while a text-only request took 775 ms. The dedicated transcription endpoint returned the same test speech in about one second.
- Split audio transcription from text polishing and Voice Edit. Audio uses the dedicated Gemini Transcribe endpoint with interaction storage disabled. The configured model receives only the text. Transcription has a seven-second deadline covering one retry for temporary server errors. Text generation has a four-second deadline covering compatibility retries. Dictation pastes the raw transcript if polishing fails. Voice Edit requires a valid replacement.
- Added separate progress labels, readable timeout and microphone feedback, and cancellation during transcription and polishing. Moved history persistence off the async runtime and after paste. Windows now sends bounded copy and paste messages to recognized native edit controls, with keyboard shortcuts used for other editors. The Windows hook ignores VoxType’s own synthetic clipboard keys while accepting accessibility-generated shortcuts.
- Expanded Test Key to exercise speech and text. The embedded WAV is generated speech saying “Microphone test.” [Gemini audio transcription](https://ai.google.dev/gemini-api/docs/transcribe)
- Passed ten Rust tests, strict Clippy, the TypeScript/Vite build, and Windows runtime checks using synthetic audio routed through a virtual audio cable. From stopping recording through paste and history completion, verified approximately 1.7–2.3 seconds for native dictation and 1.6 seconds for Voice Edit. Verified Hold-to-Talk, Esc before and after stop, silence, raw-transcript fallback, live connection checks, model discovery, and the updater check.
- The Edge test produced a transcript in History but failed to paste into the browser field. During the test series, Defender real-time protection quarantined the installed executable under `Trojan:Win32/Bearfoos.A!ml` after an earlier on-demand scan reported no threats. The application is stopped. The user's configuration and history files remain present. Further Windows launch and browser paste verification are blocked pending review of the detection. [Microsoft file analysis](https://www.microsoft.com/en-us/wdsi/filesubmission)

### 2026-12-12 · Repair Windows shortcuts after moving the project

- Verified that legacy Desktop and Start menu shortcuts still pointed to the old Anti-Gravity checkout. Installed 2.1.0 for the current Windows user, repointed the shortcuts to the installed executable, and confirmed the app stayed running in the tray. Verified the installed build’s shortcut migration, microphone list, and recording overlay preview with isolated app data. The physical keypress remains a manual check.

### 2026-12-12 · Left Alt, open source, and signed updates in 2.1.0

- Changed the default dictation shortcut to Left Alt. Toggle triggers on a solo release and Hold-to-Talk uses press and release. Pressing another key interrupts a solo press. Right Alt remains available for ordinary key combinations. The first load migrates the old default and keeps custom shortcuts, including an explicit choice of Ctrl + Shift + Space after migration.
- Added a Windows App Updates card with automatic and manual checks and a user-initiated install. Installation checks the offered version again, waits for Tauri to verify the signed installer, and blocks dictation until the install starts or an error is returned.
- Prepared the MIT-licensed public GitHub repository, tagged Windows draft-release workflow, encrypted repository secrets, and signed release configuration. Kept the private signing material outside Git.
- Passed the frontend build, nine Rust tests, Clippy, and a Windows WebView2 smoke test of shortcut migration and recording, startup and manual update checks, and the Settings UI. Verified the local NSIS signature against the embedded public key. A private staging feed exercised the available update, manual download, manifest recheck, and rejection of an installer modified after signing. A successful upgrade between two published updater-enabled versions remains pending.
- GitHub Actions built the first 2.1.0 release draft. Downloaded all three draft assets and verified the manifest version, installer URL, matching signature, and signed installer bytes. The draft is available to maintainers for review and publishing. [GitHub Actions run](https://github.com/m7mdrex1/voxtype/actions/runs/48987055876)

### 2026-12-12 · Project reorganization and 2.0.1 fixes

- Inventoried all tracked project files and the existing generated directories. Moved the complete application and its generated directories under `app/`, preserved the original portable Windows executable under `releases/2.0.0/`, and added this handoff plus repository guidance for future updates.
- Updated the repository README and Windows build instructions. Synchronized the three app version declarations and both dependency lockfiles.
- Fixed a Windows source-startup crash by excluding the native Tauri directory from Vite’s watcher. Verified development startup and confirmed that the watcher change produced byte-identical production frontend assets. [Vite watcher options](https://v6.vite.dev/config/server-options#server-watch)
- Fixed startup tab selection, shortcut validation and recording feedback, microphone refresh behavior, and History search, copy, delete and clear feedback. Added keyboard focus styles, narrow-window layout handling, accessibility labels, and reduced-motion support.
- Fixed stale recording state after microphone open timeout and skipped silent audio uploads. Protected overlay previews and delayed errors from changing an active recording indicator. Kept processing active through paste, and fixed hold-to-talk release matching and selection capture timing.
- On Windows, replaced sentinel-based selection detection with clipboard change detection, waited for actual modifier release, and guarded against pasting into a different foreground window. Displayed paste and history write results.
- Sent Gemini keys in request headers, validated model IDs, kept the selected model when fetching candidates, and surfaced incomplete or blocked API responses. Switched settings and history writes to temporary-file replacement and surfaced write failures.
- Built and staged the unsigned Windows x64 installer and portable executable. The portable app passed a WebView2 smoke test covering the first-run AI tab, missing-key feedback, overlay transitions, microphone listing, settings creation and overwrite, older history entries, search and deletion, Clear All confirmation, and layout at 720, 620, and 390 CSS pixels. The WebView reported zero JavaScript errors. Gemini Test Key and Fetch Models passed against the live service with the existing local key. The test used an isolated local data directory.
- Passed the TypeScript/Vite production build, seven Rust tests, and Clippy. Still pending are microphone-to-paste and selected-text editing on physical input, installer install/uninstall on a clean Windows profile, and Linux runtime verification. Tauri warns that the existing `com.voxtype.app` identifier ends in `.app` on macOS. It was kept to preserve the app’s existing identity.

### 2026-12-06 · Imported Git history

| Commit | Change |
| --- | --- |
| `cf7396e` | Initial VoxType 1.0.0 release |
| `e7e8691` | Gemini default, live model fetching, and UI updates |
| `e072bf1` | VoxType 2.0.0 rewrite in Rust, Tauri, and TypeScript |
| `a7b9dec` | Windows hotkey dispatch, Gemini connection prewarming, and startup visibility |
| `0682ccf` | Embedded frontend, non-activating Windows overlay, and modifier-aware paste |
