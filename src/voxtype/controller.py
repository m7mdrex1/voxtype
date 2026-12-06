"""Main application controller wiring Hotkeys, Audio, Gemini AI, Clipboard, and UI."""

from __future__ import annotations

import threading
from typing import Literal

from PySide6.QtCore import QObject, Signal

from voxtype.core.audio import AudioRecorder
from voxtype.core.clipboard import ClipboardPaster
from voxtype.core.config import AppConfig, load_config, save_config
from voxtype.core.gemini_client import GeminiVoiceEngine
from voxtype.core.history import HistoryStore
from voxtype.core.hotkeys import GlobalHotkeyManager
from voxtype.core.platform_info import PlatformInfo, detect_platform
from voxtype.ui.floating_pill import FloatingPillOverlay
from voxtype.ui.settings_window import SettingsWindow
from voxtype.ui.tray import VoxTypeTray

AppState = Literal["idle", "recording", "processing"]


class VoxTypeController(QObject):
    """Orchestrates the full voice dictation & Speak-to-Edit lifecycle safely on Qt's thread."""

    # Thread-safe Qt signals bridged from background hotkey/audio/API threads
    _sig_dictate_press = Signal()
    _sig_dictate_release = Signal()
    _sig_edit_press = Signal()
    _sig_edit_release = Signal()
    _sig_cancel = Signal()
    _sig_audio_level = Signal(float)
    _sig_processing_done = Signal(str, str, str)  # (output_text, kind, selected_source)
    _sig_processing_error = Signal(str)

    def __init__(self) -> None:
        super().__init__()
        self.platform: PlatformInfo = detect_platform()
        self.config: AppConfig = load_config()
        self.history = HistoryStore()
        self.recorder = AudioRecorder()
        self.paster = ClipboardPaster(self.platform)
        self.gemini = GeminiVoiceEngine(self.config)

        self._state: AppState = "idle"
        self._active_is_edit: bool = False
        self._captured_selection: str = ""

        # UI components
        self.pill = FloatingPillOverlay()
        self.tray = VoxTypeTray(self.config)
        self.settings_window = SettingsWindow(self.config, self.history, self.platform)

        # Connect internal thread-safe signals
        self._sig_dictate_press.connect(self._on_dictate_press)
        self._sig_dictate_release.connect(self._on_dictate_release)
        self._sig_edit_press.connect(self._on_edit_press)
        self._sig_edit_release.connect(self._on_edit_release)
        self._sig_cancel.connect(self._on_cancel)
        self._sig_audio_level.connect(self.pill.set_audio_level)
        self._sig_processing_done.connect(self._on_processing_done)
        self._sig_processing_error.connect(self._on_processing_error)

        # Wire UI signals
        self.tray.dictate_triggered.connect(lambda: self._trigger_toggle(force_edit=False))
        self.tray.voice_edit_triggered.connect(lambda: self._trigger_toggle(force_edit=True))
        self.tray.settings_requested.connect(lambda: self.settings_window.open_tab(0))
        self.tray.history_requested.connect(lambda: self.settings_window.open_tab(3))
        self.settings_window.config_saved.connect(self._on_config_saved)

        # Global Hotkey listener
        self.hotkeys = GlobalHotkeyManager(
            dictate_hotkey=self.config.dictate_hotkey,
            edit_hotkey=self.config.edit_hotkey,
            on_dictate_press=self._sig_dictate_press.emit,
            on_dictate_release=self._sig_dictate_release.emit,
            on_edit_press=self._sig_edit_press.emit,
            on_edit_release=self._sig_edit_release.emit,
            on_cancel=self._sig_cancel.emit,
        )
        self.settings_window.hotkey_recording_changed.connect(self.hotkeys.set_suspended)

    def start(self) -> None:
        self.tray.show()
        self.hotkeys.start()
        if not self.config.resolved_api_key():
            # Prompt first-time users cleanly by opening Settings on AI tab
            self.settings_window.open_tab(1)

    def shutdown(self) -> None:
        self.hotkeys.stop()
        if self.recorder.is_recording:
            self.recorder.cancel()
        self.pill.hide()
        self.tray.hide()

    # ------------------------------------------------------------------
    # Hotkey Handlers (runs on Qt main thread)
    # ------------------------------------------------------------------
    def _on_dictate_press(self) -> None:
        if self.config.trigger_mode == "toggle":
            self._trigger_toggle(force_edit=False)
        else:
            if self._state == "idle":
                self._begin_recording(force_edit=False)

    def _on_dictate_release(self) -> None:
        if self.config.trigger_mode == "hold" and self._state == "recording":
            self._finish_recording_and_process()

    def _on_edit_press(self) -> None:
        if self.config.trigger_mode == "toggle":
            self._trigger_toggle(force_edit=True)
        else:
            if self._state == "idle":
                self._begin_recording(force_edit=True)

    def _on_edit_release(self) -> None:
        if self.config.trigger_mode == "hold" and self._state == "recording":
            self._finish_recording_and_process()

    def _trigger_toggle(self, force_edit: bool) -> None:
        if self._state == "idle":
            self._begin_recording(force_edit=force_edit)
        elif self._state == "recording":
            self._finish_recording_and_process()

    def _on_cancel(self) -> None:
        if self._state == "recording":
            self.recorder.cancel()
            self._state = "idle"
            self._captured_selection = ""
            self.pill.hide_pill()
            self.tray.set_state("idle")

    # ------------------------------------------------------------------
    # Recording & Processing Lifecycle
    # ------------------------------------------------------------------
    def _begin_recording(self, force_edit: bool) -> None:
        if not self.config.resolved_api_key():
            self.pill.show_error("Set GEMINI_API_KEY in Settings")
            self.settings_window.open_tab(1)
            return

        selected_text = ""
        if force_edit or self.config.auto_detect_selection:
            selected_text = self.paster.capture_selected_text().strip()

        if force_edit and not selected_text:
            self.pill.show_error("Highlight text first for Voice Edit")
            return

        self._captured_selection = selected_text
        self._active_is_edit = bool(selected_text)

        try:
            self.recorder.start(
                device_index=self.config.input_device_index,
                on_level=self._sig_audio_level.emit,
            )
        except Exception as exc:
            self._state = "idle"
            self.pill.show_error(f"Mic error: {exc}")
            return

        self._state = "recording"
        self.tray.set_state("editing" if self._active_is_edit else "recording")
        self.pill.show_recording(is_voice_edit=self._active_is_edit)

    def _finish_recording_and_process(self) -> None:
        if self._state != "recording":
            return

        wav_bytes, duration = self.recorder.stop()
        if not wav_bytes or duration < 0.15:
            self._state = "idle"
            self.tray.set_state("idle")
            self.pill.hide_pill()
            return

        self._state = "processing"
        is_edit = self._active_is_edit
        selected_source = self._captured_selection
        self._captured_selection = ""

        self.tray.set_state("processing")
        self.pill.show_processing(is_voice_edit=is_edit)

        def _worker() -> None:
            try:
                if is_edit and selected_source:
                    result = self.gemini.edit_selected_text(selected_source, wav_bytes)
                    kind = "edit"
                else:
                    result = self.gemini.polish_dictation(wav_bytes)
                    kind = "dictate"
                self._sig_processing_done.emit(result, kind, selected_source)
            except Exception as exc:
                self._sig_processing_error.emit(str(exc))

        threading.Thread(target=_worker, daemon=True).start()

    def _on_processing_done(self, text: str, kind: str, selected_source: str) -> None:
        self._state = "idle"
        self.tray.set_state("idle")
        self.pill.hide_pill()

        cleaned = text.strip()
        if not cleaned:
            return

        # Persist to local history
        self.history.add(
            text=cleaned,
            kind="edit" if kind == "edit" else "dictate",
            tone=self.config.tone_mode,
            selected_source=selected_source,
        )
        if self.settings_window.isVisible():
            self.settings_window.refresh_history()

        # Auto-paste at active cursor position on a short background thread so UI stays snappy
        restore = self.config.restore_clipboard
        threading.Thread(
            target=lambda: self.paster.paste_text(cleaned, restore_clipboard=restore),
            daemon=True,
        ).start()

    def _on_processing_error(self, message: str) -> None:
        self._state = "idle"
        self.tray.set_state("idle")
        self.pill.show_error(message)

    def _on_config_saved(self, new_config: AppConfig) -> None:
        self.config = new_config
        save_config(new_config)
        self.gemini = GeminiVoiceEngine(new_config)
        self.hotkeys.update_hotkeys(new_config.dictate_hotkey, new_config.edit_hotkey)
        self.tray.update_config_labels(new_config)
