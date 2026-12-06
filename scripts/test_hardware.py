"""Hardware & OS diagnostic test script for VoxType.

Verifies:
1. OS & Display Server auto-detection
2. Microphone enumeration & live 0.6s WAV audio capture + RMS telemetry
3. Global hotkey listener startup & clean teardown
4. Clipboard round-trip & auto-paste controller initialization
5. PySide6 Floating Pill & Settings UI smoke test
"""

from __future__ import annotations

import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "src"
if str(SRC) not in sys.path:
    sys.path.insert(0, str(SRC))

from voxtype.core.audio import AudioRecorder, list_input_devices  # noqa: E402
from voxtype.core.clipboard import ClipboardPaster  # noqa: E402
from voxtype.core.hotkeys import GlobalHotkeyManager  # noqa: E402
from voxtype.core.platform_info import detect_platform  # noqa: E402


def main() -> int:
    print("=== VoxType Hardware & OS Diagnostics ===")

    # 1. Platform
    plat = detect_platform()
    print(f"[OK] Platform detected: {plat.summary}")
    missing = plat.missing_linux_tools()
    if missing:
        print(f"[WARN] Missing Linux tools: {', '.join(missing)}")

    # 2. Microphone & Audio Capture
    devices = list_input_devices()
    print(f"[OK] Input audio devices found: {len(devices)}")
    for d in devices[:5]:
        print(f"     - [{d.index}] {d.name} ({d.channels}ch @ {int(d.default_samplerate)}Hz)")

    levels: list[float] = []
    recorder = AudioRecorder()
    try:
        recorder.start(on_level=levels.append)
        time.sleep(0.65)
        wav_bytes, duration = recorder.stop()
        assert wav_bytes.startswith(b"RIFF"), "WAV header missing!"
        assert duration >= 0.4, f"Unexpectedly short capture: {duration:.2f}s"
        peak = max(levels) if levels else 0.0
        print(
            f"[OK] Live mic capture succeeded: {duration:.2f}s, {len(wav_bytes)} bytes WAV, "
            f"{len(levels)} RMS frames (peak={peak:.3f})"
        )
    except Exception as exc:
        print(f"[FAIL] Microphone capture failed: {exc}")
        return 1

    # 3. Global Hotkey Listener
    hk = GlobalHotkeyManager(
        dictate_hotkey="ctrl+shift+space",
        edit_hotkey="ctrl+shift+e",
        on_dictate_press=lambda: None,
        on_dictate_release=lambda: None,
        on_edit_press=lambda: None,
        on_edit_release=lambda: None,
    )
    hk.start()
    time.sleep(0.2)
    running = hk.is_running
    hk.stop()
    if not running:
        print("[FAIL] Global hotkey listener failed to start.")
        return 1
    print("[OK] Global hotkey listener started & stopped cleanly.")

    # 4. Clipboard & Auto-Paste Readiness
    paster = ClipboardPaster(plat)
    original = paster.get_clipboard()
    probe = "VoxType clipboard test ✓ مرحبا"
    ok_set = paster.set_clipboard(probe)
    read_back = paster.get_clipboard()
    paster.set_clipboard(original)
    if not ok_set or read_back != probe:
        print(f"[FAIL] Clipboard round-trip mismatch: got {read_back!r}")
        return 1
    print("[OK] Unicode clipboard read/write & restore succeeded (Arabic + English).")

    # 5. PySide6 UI Instantiation Smoke Test
    from PySide6.QtWidgets import QApplication  # noqa: E402
    from voxtype.core.config import AppConfig  # noqa: E402
    from voxtype.core.history import HistoryStore  # noqa: E402
    from voxtype.ui.floating_pill import FloatingPillOverlay  # noqa: E402
    from voxtype.ui.settings_window import SettingsWindow  # noqa: E402
    from voxtype.ui.tray import VoxTypeTray  # noqa: E402

    app = QApplication.instance() or QApplication([])
    pill = FloatingPillOverlay()
    pill.set_audio_level(0.45)
    tray = VoxTypeTray(AppConfig())
    win = SettingsWindow(AppConfig(), HistoryStore(), plat)
    assert pill is not None and tray is not None and win is not None
    print("[OK] PySide6 FloatingPillOverlay, VoxTypeTray, and SettingsWindow initialized cleanly.")

    print("=== All hardware & OS checks PASSED ===")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
