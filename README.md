# VoxType

VoxType is a Windows tray app for dictating into a text field and editing highlighted text by voice. It uses your own Google Gemini API key and keeps a searchable history on your device.

[Download for Windows x64](https://github.com/m7mdrex1/voxtype/releases/latest) · [Report an issue](https://github.com/m7mdrex1/voxtype/issues/new/choose)

![VoxType Dictation settings showing the Left Alt shortcut and microphone controls](docs/images/dictation.png)

## Install

1. Open the latest release and download `VoxType_<version>_x64-setup.exe` under **Assets**.
2. Run the installer and open **VoxType** from Start. The release targets Windows 10/11 x64 with WebView2. You’ll need a microphone and an internet connection. [Windows installer and WebView2](https://v2.tauri.app/distribute/windows-installer/)
3. In **Speech & language**, enter your Gemini API key, select **Test key**, then **Save changes**. Test key uses a short built-in speech sample. Gemini usage follows your Google account’s quota and billing. [Get a Gemini API key](https://aistudio.google.com/apikey) · [Gemini API pricing](https://ai.google.dev/gemini-api/docs/pricing)

The release includes a SHA-256 checksum file. You can compare the installer’s hash with PowerShell.

```powershell
Get-FileHash -Algorithm SHA256 .\VoxType_*_x64-setup.exe
```

## Use VoxType

| Task | Default control |
| --- | --- |
| Dictate into a text field | Tap **Left Alt**, speak, then tap **Left Alt** again |
| Edit a selection | Select text, press **Ctrl + Shift + E**, speak the edit, then press the shortcut again |
| Cancel before pasting | Press **Esc** during recording or processing |
| Use hold-to-talk | Enable **Hold to talk** in Dictation, then hold the shortcut while speaking |
| Retrieve a result | Open **History**, select a transcript, then choose **Copy** |

The floating indicator shows when VoxType is listening or processing. Change the microphone, shortcuts, automatic selection detection, and clipboard behavior in **Dictation**. Use **Speech & language** to set the writing tone or language and **Dictionary** for names and technical terms. Closing Settings leaves VoxType in the system tray. Select **Quit VoxType** in the tray menu to exit.

[View the History screen](docs/images/history.png)

## Data and troubleshooting

- Recorded audio goes to Gemini’s transcription service. The transcript goes to the selected text model, and Voice Edit also sends the selected text. VoxType stores the API key and transcript history locally under `%LOCALAPPDATA%\VoxType` on Windows. Delete transcripts in **History**. [Gemini audio transcription](https://ai.google.dev/gemini-api/docs/transcribe)
- If the shortcut produces no indicator, check that VoxType is running in the tray and verify the shortcut and microphone in **Dictation**. Use **Preview** to check the overlay.
- If a transcript is generated but the target app rejects automatic paste, copy the result from **History**. Some target apps and focus changes can prevent automatic paste.
- If Windows Security flags the application, leave protection enabled and report the installer version and exact detection name. Tauri update signatures verify the publisher’s update files inside VoxType. Windows Authenticode signing is a separate mechanism. [Report a security concern](SECURITY.md)

## Updates

VoxType checks GitHub for signed updates at startup. Open **Updates** to check manually and choose when to install. Users of builds earlier than 2.1.0 need to install the current release once.

## Build from source

Install Node.js 24, stable Rust, and the platform dependencies. The packaged release and current test workflow target Windows x64. [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

```powershell
git clone https://github.com/m7mdrex1/voxtype.git
cd voxtype
cd app
npm ci
npm run tauri dev
```

For a Windows setup executable, run `npm run tauri build -- --bundles nsis` from `app/`. See the [handoff guide](handoff/HANDOFF.md) for verification commands, release staging, and Linux support status. [Tauri Windows installer documentation](https://v2.tauri.app/distribute/windows-installer/)

## Contributing

The app uses Rust, Tauri 2, and TypeScript. Start with the [contributing guide](CONTRIBUTING.md) for local checks and reporting guidance, the [handoff](handoff/HANDOFF.md) for architecture and release procedures, and the [release inventory](releases/README.md) for local build checksums.

[MIT license](LICENSE)
