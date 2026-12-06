# VoxType — Open-Source AI Voice Dictation & Speak-to-Edit

> A sleek, cross-platform desktop AI voice dictation app inspired by **Typeless**, powered by the official Google GenAI SDK (`gemini-3.8-flash`, with live model discovery). Speak naturally in any language—including multilingual code-switching—and have polished, ready-to-send text pasted straight at your cursor.

![License: MIT](https://img.shields.io/badge/License-MIT-6366F1.svg)
![Python 3.10+](https://img.shields.io/badge/Python-3.10%2B-3B82F6.svg)
![Gemini Flash](https://img.shields.io/badge/AI-Google%20Gemini-8B5CF6.svg)
![Platform: Windows & Linux](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20(X11%20%26%20Wayland)-10B981.svg)

---

## Key Features

- **Sleek Floating Pill Overlay & System Tray**
  - Runs silently in the background with a crisp System Tray icon (`Dictate`, `Voice Edit`, `Settings`, `History`, `Quit`).
  - Displays a modern, frameless, non-focus-stealing floating pill at the bottom-center of your screen with a **live 60 FPS audio waveform**, switches to a subtle **Polishing…** spinner while Gemini processes, and fades out smoothly as it pastes.
- **Global Hotkeys — Toggle Mode (Default) & Hold-to-Talk**
  - **Toggle Mode (Default):** Press `Ctrl + Shift + Space` once to start recording, press it again to stop, polish, and auto-paste at your active cursor in any app.
  - **Hold-to-Talk Mode:** Switch anytime in Settings to hold while speaking and release to paste.
  - Press `Esc` anytime during recording to cancel cleanly.
- **Intelligent AI Polishing (Not Raw Transcription)**
  - **Multilingual & Code-Switching Ready:** Built-in support for Arabic / Iraqi Arabic mixed naturally with English technical terms (English stays in English script, Arabic in Arabic script) — and fully customizable in Settings for any language.
  - **Smart Cleanup:** Strips filler words, stutters, and repetitions automatically.
  - **Self-Correction Resolution:** Say *"let's meet at 5… actually make it 6"* and VoxType outputs only the final intended meaning.
  - **Clean Auto-Formatting:** Punctuation, paragraphs, bullet points, and numbered lists formatted naturally with zero extra commentary.
- **"Speak-to-Edit" Selected Text Mode**
  - Highlight any text in any app and trigger dictation (auto-detected by default, or via the dedicated `Ctrl + Shift + E` Voice Edit hotkey).
  - Speak an instruction (*"translate to English"*, *"make this more formal"*, *"fix grammar"*, *"summarize into 3 bullets"*) and VoxType replaces your highlighted text with Gemini's edited output.
- **Full Settings, Custom Dictionary & History GUI**
  - **Interactive Hotkey Recorder:** Click **Change Hotkey** and press any shortcut directly inside the app.
  - **Mode / Tone Selector:** `Natural / Casual`, `Professional`, `Coding / Technical`, or `Verbatim`.
  - **Custom Dictionary:** Add names, brands, and technical jargon so Gemini spells them accurately every time.
  - **Local Transcription History:** Searchable local log with one-click copy.
- **Automatic OS & Display Server Detection**
  - Automatically detects **Windows (Win32)**, **Linux (Wayland & X11)**, and **macOS**, selecting the right clipboard and paste backend.

---

## Screenshots & Demo

> *Replace these placeholders with your own screenshots or screen-recorded GIFs before publishing.*

| Floating Pill (Recording Waveform) | Floating Pill (Processing) |
| :---: | :---: |
| `![Recording Pill](docs/assets/pill-recording.gif)` | `![Processing Pill](docs/assets/pill-processing.png)` |

| Settings & Hotkey Recorder | Transcription History |
| :---: | :---: |
| `![Settings Window](docs/assets/settings-ui.png)` | `![History Tab](docs/assets/history-ui.png)` |

---

## Tech Stack

- **AI Engine:** Official [`google-genai`](https://github.com/googleapis/python-genai) SDK (`gemini-3.8-flash` default, with built-in **Fetch Models** selector)
- **Desktop GUI & Overlay:** `PySide6` (Qt 6)
- **Audio Capture:** `sounddevice` + `numpy` (16 kHz mono 16-bit PCM WAV)
- **Global Hotkeys & Auto-Paste:** `pynput`, `pyperclip`, plus native Linux Wayland/X11 helpers (`wl-clipboard`, `wtype`/`ydotool`, `xdotool`)
- **Configuration & Storage:** `platformdirs` + `python-dotenv` (stored locally in your OS user config/data folder, never inside the repo)

---

## Installation

### Prerequisites
- **Python 3.10+**
- A free or paid **Google Gemini API Key** from [Google AI Studio](https://aistudio.google.com/apikey)

### Windows

```powershell
git clone https://github.com/<your-username>/voxtype.git
cd voxtype

python -m venv .venv
.\.venv\Scripts\Activate.ps1
pip install -r requirements.txt

# Optional: Create Desktop & Start Menu app shortcuts (no console window)
python scripts/install_shortcut.py
```

### Linux (Wayland & X11)

1. Install PortAudio and the clipboard/paste helpers for your display server:

```bash
# Ubuntu / Debian (Wayland)
sudo apt install libportaudio2 wl-clipboard wtype

# Ubuntu / Debian (X11)
sudo apt install libportaudio2 xclip xdotool

# Arch Linux (Wayland)
sudo pacman -S portaudio wl-clipboard wtype

# Fedora (Wayland)
sudo dnf install portaudio wl-clipboard wtype
```

2. Set up the virtual environment and desktop launcher:

```bash
git clone https://github.com/<your-username>/voxtype.git
cd voxtype

python3 -m venv .venv
source .venv/bin/activate
pip install -r requirements.txt

# Optional: Install application menu launcher (~/.local/share/applications/voxtype.desktop)
python scripts/install_shortcut.py
```

> **Linux Wayland Note:** Some Wayland compositors restrict global key listeners for non-focused apps. If global hotkeys don't trigger in your compositor, bind a custom desktop shortcut in your compositor settings or run under an XWayland-enabled session.

---

## Configuration

You can provide your `GEMINI_API_KEY` in either of two ways:

1. **Directly in the App (Recommended):** Launch VoxType, open **Settings → AI & Language**, paste your `GEMINI_API_KEY`, click **Test Key**, and click **Save Settings**. Your config is saved securely in your OS user directory:
   - **Windows:** `%APPDATA%\VoxType\config.json`
   - **Linux:** `~/.config/VoxType/config.json` (permissions `0600`)
2. **Via `.env` file:** Copy `.env.example` to `.env` and set `GEMINI_API_KEY=...`.

---

## Usage

### Running VoxType
- **Desktop / Start Menu:** Open **VoxType** from your Desktop or Start Menu (after running `scripts/install_shortcut.py`), or double-click `launch_voxtype.vbs` on Windows.
- **Command Line:**
  ```bash
  python run.py
  ```

### Everyday Workflow
1. Place your cursor in any app (VS Code, Chrome, Slack, Notion, Word, Terminal, etc.).
2. Press **`Ctrl + Shift + Space`** (default Toggle Mode) — the floating pill appears with a live waveform.
3. Speak naturally. Press **`Ctrl + Shift + Space`** again to finish.
4. VoxType polishes your speech with Gemini 2.5 Flash and pastes it right at your cursor.
5. **Speak-to-Edit:** Highlight any existing text, press **`Ctrl + Shift + Space`** (or **`Ctrl + Shift + E`**), say your edit instruction (e.g., *"make this concise and professional"*), and stop recording to replace the selection.

---

## Diagnostics & Testing

Run the unit test suite and hardware diagnostics anytime:

```bash
# Unit tests
pytest -v

# Live microphone, global hotkey, clipboard, and UI check
python scripts/test_hardware.py
```

---

## Project Structure

```text
voxtype/
├── run.py                          # Quick launch entry point
├── launch_voxtype.vbs              # Silent Windows launcher (no console window)
├── pyproject.toml                  # Project metadata & dependencies
├── requirements.txt                # Pip dependencies
├── .env.example                    # Environment variable template
├── LICENSE                         # MIT License
├── scripts/
│   ├── install_shortcut.py         # Creates Windows shortcuts / Linux .desktop entry
│   └── test_hardware.py            # Live mic, hotkey, clipboard & UI diagnostics
├── src/voxtype/
│   ├── main.py                     # Qt application bootstrap
│   ├── controller.py               # Orchestrates Hotkeys -> Audio -> Gemini -> Paste
│   ├── core/
│   │   ├── platform_info.py        # OS & Wayland/X11/Win32 auto-detection
│   │   ├── config.py               # Settings model & secure local storage
│   │   ├── history.py              # Local JSON transcription history store
│   │   ├── audio.py                # 16kHz WAV recorder + live RMS level telemetry
│   │   ├── gemini_client.py        # google-genai (gemini-2.5-flash) engine
│   │   ├── hotkeys.py              # Global hotkey manager (Toggle & Hold-to-Talk)
│   │   └── clipboard.py            # Cross-platform selection capture & auto-paste
│   └── ui/
│       ├── floating_pill.py        # Frameless animated waveform & spinner pill
│       ├── settings_window.py      # Tabbed Settings, Dictionary & History GUI
│       ├── hotkey_recorder.py      # Interactive 'Change Hotkey' widget
│       ├── tray.py                 # System Tray icon & menu
│       ├── icons.py                # Programmatic vector icons & .ico/.png export
│       └── styles.py               # Modern dark QSS theme
└── tests/                          # Pytest unit test suite
```

---

## License

This project is open-source and licensed under the [MIT License](LICENSE).
