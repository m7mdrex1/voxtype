# VoxType — Ultra-Fast Native AI Voice Dictation & Speak-to-Edit

> A lightweight, zero-lag, open-source desktop AI voice dictation app inspired by **Typeless**, built in **Rust + Tauri v2 + TypeScript** and powered by **Google Gemini** (`gemini-3.5-flash-lite` / `gemini-3.8-flash`). Compiles to a single tiny native binary with ~20–30 MB idle RAM, sub-second dictation latency, and zero Python/Electron overhead.

![License: MIT](https://img.shields.io/badge/License-MIT-6366F1.svg)
![Rust + Tauri v2](https://img.shields.io/badge/Built%20with-Rust%20%2B%20Tauri%20v2-F97316.svg)
![TypeScript](https://img.shields.io/badge/UI-TypeScript%20%2B%20CSS-3B82F6.svg)
![Platform: Windows & Linux](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20(X11%20%26%20Wayland)-10B981.svg)

---

## Why Native Rust + Tauri v2?

- **Blistering Speed (Sub-Second Turnaround):**
  - Uses **`gemini-3.5-flash-lite`** by default with `thinkingLevel: "MINIMAL"` (and `thinkingLevel: "LOW"` for `gemini-3.8-flash`) so Gemini never wastes seconds on hidden reasoning tokens.
  - **Connection Pre-Warming:** Opens the HTTP/2 + TLS socket to Google's API the instant you start speaking, eliminating handshake delay when you finish.
  - **Silence Trimming:** Native Rust `cpal` audio engine automatically trims dead air before encoding compact 16 kHz mono WAV in memory.
- **Ultra-Lightweight Footprint:** Compiles to a standalone native binary (~10 MB) using your OS's built-in WebView (~20–30 MB idle RAM) instead of bundling Chromium or Python/Qt.
- **Native OS Hooks:** Direct Win32 `SetWindowsHookExW` global hotkeys and `SendInput` auto-paste on Windows, plus automatic **Linux Wayland** (`wl-clipboard` + `wtype`/`ydotool`) and **X11** (`xclip` + `xdotool`) support.

---

## Key Features

- **Sleek Floating Pill Overlay & System Tray:** Quiet tray app with a frameless, non-focus-stealing bottom-center pill featuring a live 60 FPS Canvas audio waveform and subtle processing spinner.
- **Global Hotkeys — Toggle Mode (Default) & Hold-to-Talk:** Press `Ctrl + Shift + Space` once to start, press again to stop, polish, and auto-paste at your active cursor. Switch to Hold-to-Talk anytime in Settings. Press `Esc` to cancel.
- **Intelligent AI Polishing (Multilingual & Code-Switching):**
  - Built-in support for **Arabic / Iraqi Arabic + English technical terms** (English stays in English script, Arabic in Arabic script) — fully customizable in Settings for any language.
  - Strips filler words & stutters, resolves mid-sentence self-corrections (*"meet at 5... actually 6"*), and formats punctuation & lists cleanly with zero extra commentary.
- **"Speak-to-Edit" Selected Text Mode:** Highlight text in any app and trigger dictation (auto-detected by default, or via `Ctrl + Shift + E`) to translate, rewrite, fix grammar, or summarize in place.
- **Full Settings, Custom Dictionary & History Window:**
  - Interactive **Change Hotkey** recorder.
  - Live **Test Key** (with latency readout) & **Fetch Models** button.
  - Tone selector (`Natural / Casual`, `Professional`, `Coding / Technical`, `Verbatim`).
  - Custom Dictionary for names & technical jargon.
  - Searchable local transcription History with latency badges and one-click copy.

---

## Screenshots & Demo

> *Replace these placeholders with your own screenshots or GIFs before publishing.*

| Floating Pill (Recording Waveform) | Floating Pill (Processing) |
| :---: | :---: |
| `![Recording Pill](docs/assets/pill-recording.gif)` | `![Processing Pill](docs/assets/pill-processing.png)` |

| Settings & Hotkey Recorder | Transcription History |
| :---: | :---: |
| `![Settings Window](docs/assets/settings-ui.png)` | `![History Tab](docs/assets/history-ui.png)` |

---

## Installation & Building from Source

### Prerequisites
- **Rust** (1.77+ via [rustup.rs](https://rustup.rs))
- **Node.js** (18+)
- A **Google Gemini API Key** from [Google AI Studio](https://aistudio.google.com/apikey)

### Windows

```powershell
git clone https://github.com/<your-username>/voxtype.git
cd voxtype

npm install
npm run build
cargo build --release --manifest-path src-tauri/Cargo.toml

# Optional: Create Desktop & Start Menu shortcuts pointing to the native voxtype.exe
node scripts/install-shortcut.mjs
```

### Linux (Wayland & X11)

1. Install Tauri v2 system libraries + audio/clipboard helpers:

```bash
# Ubuntu / Debian (Wayland)
sudo apt install libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev \
  libasound2-dev wl-clipboard wtype

# Ubuntu / Debian (X11)
sudo apt install libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev \
  libasound2-dev xclip xdotool
```

2. Build and install the launcher:

```bash
git clone https://github.com/<your-username>/voxtype.git
cd voxtype

npm install
npm run build
cargo build --release --manifest-path src-tauri/Cargo.toml

# Install ~/.local/share/applications/voxtype.desktop
node scripts/install-shortcut.mjs
```

---

## Configuration & Usage

1. Launch **VoxType** from your Desktop / Start Menu shortcut (or run `src-tauri/target/release/voxtype.exe`).
2. Open **Settings → AI & Language**, paste your `GEMINI_API_KEY`, click **Test Key**, and click **Save Settings**.
   - Saved locally outside the repository (`%LOCALAPPDATA%\VoxType\config.json` on Windows, `~/.local/share/VoxType/config.json` on Linux with `0600` permissions), or loaded from `.env`.
3. Press **`Ctrl + Shift + Space`** anywhere to dictate, and press again to stop and paste!
4. Highlight any text and press **`Ctrl + Shift + Space`** (or **`Ctrl + Shift + E`**) to **Speak-to-Edit** it in place.

---

## Project Structure

```text
voxtype/
├── index.html                  # Settings & History UI entry
├── pill.html                   # Frameless Floating Pill overlay entry
├── src/                        # Zero-framework TypeScript + CSS frontend (~10 KB gzipped)
│   ├── main.ts                 # Settings, Hotkey Recorder, Dictionary & History logic
│   ├── pill.ts                 # 60 FPS Canvas live waveform & spinner
│   ├── types.ts                # Shared TypeScript interfaces
│   └── styles/                 # Modern dark CSS themes
├── src-tauri/                  # Native Rust backend
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── src/
│       ├── lib.rs              # Tauri v2 controller, tray icon & IPC commands
│       ├── audio.rs            # Native cpal capture, resampling & silence trimming
│       ├── gemini.rs           # Persistent HTTP/2 Gemini client + TLS pre-warming
│       ├── hotkeys.rs          # Native Win32 WH_KEYBOARD_LL hook / Linux rdev listener
│       ├── clipboard.rs        # Win32 SendInput / Wayland wl-copy+wtype / X11 xdotool
│       ├── config.rs           # Local secure config persistence
│       ├── history.rs          # Local JSON history with latency tracking
│       └── platform.rs         # OS & Wayland/X11/Win32 auto-detection
├── scripts/
│   ├── generate-icons.mjs      # Generates RGBA PNG & ICO icons
│   └── install-shortcut.mjs    # Creates native Desktop & Start Menu / .desktop launchers
├── .env.example
├── LICENSE                     # MIT License
└── README.md
```

---

## License

Open-source under the [MIT License](LICENSE).
