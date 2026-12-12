# VoxType

VoxType is a desktop voice dictation and selected-text editing app built with Rust, Tauri 2, TypeScript, and Google Gemini. It supports toggle and hold-to-talk shortcuts, a microphone overlay, language and tone preferences, a custom dictionary, and local transcription history.

| Folder | Contents |
| --- | --- |
| [app](app/) | Application source, assets, dependency locks, and build scripts |
| [releases](releases/README.md) | Windows downloads, checksums, and release inventory |
| [handoff](handoff/HANDOFF.md) | Maintainer guide, verification record, and ongoing change history |

## Run on Windows

1. Download and run the Windows x64 setup executable from [GitHub Releases](https://github.com/m7mdrex1/voxtype/releases). For locally built copies, see the [release inventory](releases/README.md).
2. In **AI & Language**, enter a Gemini API key, use **Test Key**, then choose **Save Settings**. VoxType starts with Gemini 3.5 Flash-Lite, which accepts audio and returns text. [Key setup](https://aistudio.google.com/apikey) · [Default model](https://ai.google.dev/gemini-api/docs/models/gemini-3.5-flash-lite)
3. In a text field, tap **Left Alt** to start dictation. Tap it again to transcribe and paste. Press **Esc** while recording to cancel. With Hold-to-Talk enabled, hold **Left Alt** while speaking and release it to transcribe.
4. Highlight text and press **Ctrl + Shift + E** to speak an edit. Change the shortcuts or enable Hold-to-Talk in **General & Hotkeys**. Use **History** to search and copy past results.

The app sends recorded audio and, for Voice Edit, the selected text to Gemini. The key and transcription history are stored locally in the current user’s data folder. On Windows that is normally `%LOCALAPPDATA%\VoxType`. Closing Settings hides the app in the system tray. Use **Quit VoxType** in the tray menu to exit.

## Updates

Start with the Windows installer from [GitHub Releases](https://github.com/m7mdrex1/voxtype/releases). Starting with 2.1.0, VoxType checks for signed updates at startup. You can also open **General & Hotkeys → App Updates** to check manually and choose when to install. Users on 2.0.x need to install a version with the updater once.

## Build from source

Install Node.js and Rust. On Windows install the MSVC C++ build tools and WebView2. [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

```powershell
cd app
npm ci
npm run tauri dev
```

For a Windows setup executable, run `npm run tauri build -- --bundles nsis` from `app/`. See the [handoff guide](handoff/HANDOFF.md) for verification commands, release staging, and Linux support status. [Tauri Windows installer documentation](https://v2.tauri.app/distribute/windows-installer/)

## Contributing

For a bug report, include your VoxType version, Windows version, and steps to reproduce. Remove API keys and personal transcriptions from screenshots and logs. For a pull request, run the checks in the handoff and add an entry to the change log. [GitHub Issues](https://github.com/m7mdrex1/voxtype/issues) · [Maintainer handoff](handoff/HANDOFF.md)

[MIT license](LICENSE)
