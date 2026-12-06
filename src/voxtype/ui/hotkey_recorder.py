"""Interactive 'Change Hotkey' recorder widget for VoxType Settings."""

from __future__ import annotations

from PySide6.QtCore import Qt, Signal
from PySide6.QtGui import QKeyEvent
from PySide6.QtWidgets import QHBoxLayout, QLabel, QPushButton, QWidget

from voxtype.core.hotkeys import canonicalize_hotkey, format_hotkey_display

_QT_KEY_MAP: dict[int, str] = {
    int(Qt.Key.Key_Space): "space",
    int(Qt.Key.Key_Return): "enter",
    int(Qt.Key.Key_Enter): "enter",
    int(Qt.Key.Key_Tab): "tab",
    int(Qt.Key.Key_Backspace): "backspace",
    int(Qt.Key.Key_Delete): "delete",
    int(Qt.Key.Key_Insert): "insert",
    int(Qt.Key.Key_Home): "home",
    int(Qt.Key.Key_End): "end",
    int(Qt.Key.Key_PageUp): "page_up",
    int(Qt.Key.Key_PageDown): "page_down",
    int(Qt.Key.Key_Up): "up",
    int(Qt.Key.Key_Down): "down",
    int(Qt.Key.Key_Left): "left",
    int(Qt.Key.Key_Right): "right",
    int(Qt.Key.Key_Pause): "pause",
}

for _f in range(1, 21):
    _qt_f = getattr(Qt.Key, f"Key_F{_f}", None)
    if _qt_f is not None:
        _QT_KEY_MAP[int(_qt_f)] = f"f{_f}"

_MODIFIER_ONLY_KEYS = {
    int(Qt.Key.Key_Control),
    int(Qt.Key.Key_Shift),
    int(Qt.Key.Key_Alt),
    int(Qt.Key.Key_AltGr),
    int(Qt.Key.Key_Meta),
}


class HotkeyRecorderWidget(QWidget):
    """Lets users click 'Change Hotkey' and press any shortcut directly in the UI."""

    hotkey_changed = Signal(str)
    recording_state_changed = Signal(bool)

    def __init__(self, initial_hotkey: str = "", parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self._hotkey = initial_hotkey
        self._recording = False

        layout = QHBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(8)

        self._display = QLabel(format_hotkey_display(initial_hotkey))
        self._display.setMinimumWidth(175)
        self._display.setStyleSheet(
            "background-color: #0F1117; border: 1px solid #2A3142; "
            "border-radius: 8px; padding: 7px 12px; font-weight: 600; color: #C7D2FE;"
        )

        self._btn = QPushButton("Change Hotkey")
        self._btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self._btn.clicked.connect(self._toggle_recording)

        layout.addWidget(self._display, 1)
        layout.addWidget(self._btn)

    def hotkey(self) -> str:
        return self._hotkey

    def set_hotkey(self, combo: str) -> None:
        self._hotkey = combo
        self._display.setText(format_hotkey_display(combo))

    def _toggle_recording(self) -> None:
        if self._recording:
            self._stop_recording()
        else:
            self._start_recording()

    def _start_recording(self) -> None:
        self._recording = True
        self._btn.setProperty("recording", True)
        self._btn.style().unpolish(self._btn)
        self._btn.style().polish(self._btn)
        self._btn.setText("Press keys… (Esc)")
        self._display.setText("Listening for shortcut…")
        self.setFocusPolicy(Qt.FocusPolicy.StrongFocus)
        self.setFocus(Qt.FocusReason.MouseFocusReason)
        self.grabKeyboard()
        self.recording_state_changed.emit(True)

    def _stop_recording(self) -> None:
        if not self._recording:
            return
        self._recording = False
        self.releaseKeyboard()
        self._btn.setProperty("recording", False)
        self._btn.style().unpolish(self._btn)
        self._btn.style().polish(self._btn)
        self._btn.setText("Change Hotkey")
        self._display.setText(format_hotkey_display(self._hotkey))
        self.recording_state_changed.emit(False)

    def keyPressEvent(self, event: QKeyEvent) -> None:
        if not self._recording:
            super().keyPressEvent(event)
            return

        key = int(event.key())
        if key == int(Qt.Key.Key_Escape):
            self._stop_recording()
            event.accept()
            return

        # Wait until a non-modifier key is pressed (or a standalone function key)
        if key in _MODIFIER_ONLY_KEYS:
            event.accept()
            return

        tokens: list[str] = []
        mods = event.modifiers()
        if mods & Qt.KeyboardModifier.ControlModifier:
            tokens.append("ctrl")
        if mods & Qt.KeyboardModifier.AltModifier:
            tokens.append("alt")
        if mods & Qt.KeyboardModifier.ShiftModifier:
            tokens.append("shift")
        if mods & Qt.KeyboardModifier.MetaModifier:
            tokens.append("cmd")

        main_key = _QT_KEY_MAP.get(key)
        if main_key is None:
            if Qt.Key.Key_A <= key <= Qt.Key.Key_Z:
                main_key = chr(key).lower()
            elif Qt.Key.Key_0 <= key <= Qt.Key.Key_9:
                main_key = chr(key)
            else:
                text = event.text().strip().lower()
                if len(text) == 1 and text.isprintable():
                    main_key = text

        if not main_key:
            event.accept()
            return

        tokens.append(main_key)
        combo = canonicalize_hotkey(tokens)
        self._hotkey = combo
        self._stop_recording()
        self.hotkey_changed.emit(combo)
        event.accept()
