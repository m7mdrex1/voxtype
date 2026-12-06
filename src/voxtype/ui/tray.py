"""System Tray icon and context menu for VoxType."""

from __future__ import annotations

from PySide6.QtCore import Signal
from PySide6.QtGui import QAction
from PySide6.QtWidgets import QMenu, QSystemTrayIcon

from voxtype.core.config import AppConfig
from voxtype.core.hotkeys import format_hotkey_display
from voxtype.ui.icons import IconState, create_app_icon


class VoxTypeTray(QSystemTrayIcon):
    """Background system tray icon with Settings, History, Dictate, and Quit actions."""

    dictate_triggered = Signal()
    voice_edit_triggered = Signal()
    settings_requested = Signal()
    history_requested = Signal()
    quit_requested = Signal()

    def __init__(self, config: AppConfig) -> None:
        super().__init__(create_app_icon("idle"))
        self.setToolTip("VoxType — AI Voice Dictation")

        self._menu = QMenu()

        self._status_action = QAction("VoxType Ready", self._menu)
        self._status_action.setEnabled(False)
        self._menu.addAction(self._status_action)
        self._menu.addSeparator()

        self._dictate_action = QAction("Start / Stop Dictation", self._menu)
        self._dictate_action.triggered.connect(self.dictate_triggered.emit)
        self._menu.addAction(self._dictate_action)

        self._edit_action = QAction("Speak-to-Edit Selected Text", self._menu)
        self._edit_action.triggered.connect(self.voice_edit_triggered.emit)
        self._menu.addAction(self._edit_action)
        self._menu.addSeparator()

        settings_action = QAction("Settings…", self._menu)
        settings_action.triggered.connect(self.settings_requested.emit)
        self._menu.addAction(settings_action)

        history_action = QAction("Transcription History…", self._menu)
        history_action.triggered.connect(self.history_requested.emit)
        self._menu.addAction(history_action)
        self._menu.addSeparator()

        quit_action = QAction("Quit VoxType", self._menu)
        quit_action.triggered.connect(self.quit_requested.emit)
        self._menu.addAction(quit_action)

        self.setContextMenu(self._menu)
        self.activated.connect(self._on_activated)
        self.update_config_labels(config)

    def _on_activated(self, reason: QSystemTrayIcon.ActivationReason) -> None:
        if reason in (
            QSystemTrayIcon.ActivationReason.Trigger,
            QSystemTrayIcon.ActivationReason.DoubleClick,
        ):
            self.settings_requested.emit()

    def set_state(self, state: IconState) -> None:
        self.setIcon(create_app_icon(state))
        labels = {
            "idle": "VoxType — Ready",
            "recording": "VoxType — Listening…",
            "editing": "VoxType — Voice Edit Listening…",
            "processing": "VoxType — Polishing with Gemini…",
        }
        self.setToolTip(labels.get(state, "VoxType"))

    def update_config_labels(self, config: AppConfig) -> None:
        mode_str = "Toggle" if config.trigger_mode == "toggle" else "Hold-to-Talk"
        dictate_hk = format_hotkey_display(config.dictate_hotkey)
        edit_hk = format_hotkey_display(config.edit_hotkey)
        self._status_action.setText(f"Mode: {mode_str}  •  {dictate_hk}")
        self._dictate_action.setText(f"Dictate ({dictate_hk})")
        self._edit_action.setText(f"Voice Edit ({edit_hk})")
