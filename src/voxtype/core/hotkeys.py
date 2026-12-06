"""Cross-platform global hotkey manager supporting Toggle and Hold-to-Talk modes."""

from __future__ import annotations

import threading
from typing import Callable

from pynput import keyboard

MODIFIER_ORDER = ("ctrl", "alt", "shift", "cmd")

_SPECIAL_KEY_MAP: dict[keyboard.Key, str] = {
    keyboard.Key.ctrl: "ctrl",
    keyboard.Key.ctrl_l: "ctrl",
    keyboard.Key.ctrl_r: "ctrl",
    keyboard.Key.alt: "alt",
    keyboard.Key.alt_l: "alt",
    keyboard.Key.alt_r: "alt",
    keyboard.Key.alt_gr: "alt",
    keyboard.Key.shift: "shift",
    keyboard.Key.shift_l: "shift",
    keyboard.Key.shift_r: "shift",
    keyboard.Key.cmd: "cmd",
    keyboard.Key.cmd_l: "cmd",
    keyboard.Key.cmd_r: "cmd",
    keyboard.Key.space: "space",
    keyboard.Key.enter: "enter",
    keyboard.Key.tab: "tab",
    keyboard.Key.esc: "esc",
    keyboard.Key.backspace: "backspace",
    keyboard.Key.delete: "delete",
    keyboard.Key.insert: "insert",
    keyboard.Key.home: "home",
    keyboard.Key.end: "end",
    keyboard.Key.page_up: "page_up",
    keyboard.Key.page_down: "page_down",
    keyboard.Key.up: "up",
    keyboard.Key.down: "down",
    keyboard.Key.left: "left",
    keyboard.Key.right: "right",
    keyboard.Key.caps_lock: "caps_lock",
    keyboard.Key.pause: "pause",
}

for _f_num in range(1, 21):
    _f_key = getattr(keyboard.Key, f"f{_f_num}", None)
    if _f_key is not None:
        _SPECIAL_KEY_MAP[_f_key] = f"f{_f_num}"


def normalize_pynput_key(key: keyboard.Key | keyboard.KeyCode | None) -> str | None:
    """Normalize a pynput key event into a canonical lowercase token.

    Handles Windows virtual-key codes (vk) so combos like Ctrl+E or Ctrl+Shift+Space
    resolve reliably even when Windows sends control characters (e.g. '\\x05').
    """
    if key is None:
        return None

    if isinstance(key, keyboard.Key):
        return _SPECIAL_KEY_MAP.get(key)

    if isinstance(key, keyboard.KeyCode):
        # Prefer virtual key code for A-Z, 0-9, Space, F1-F12 on Windows/X11
        vk = getattr(key, "vk", None)
        if isinstance(vk, int):
            if 65 <= vk <= 90:  # A-Z
                return chr(vk).lower()
            if 48 <= vk <= 57:  # 0-9
                return chr(vk)
            if vk == 32:
                return "space"
            if 112 <= vk <= 131:  # F1-F20 on Windows
                return f"f{vk - 111}"

        if key.char:
            ch = key.char
            # Control character fallback (Ctrl+A = 1 .. Ctrl+Z = 26)
            if len(ch) == 1 and 1 <= ord(ch) <= 26:
                return chr(ord(ch) + 96)
            if ch == " ":
                return "space"
            return ch.lower()

    return None


def parse_hotkey(combo: str) -> frozenset[str]:
    """Parse a normalized hotkey string like 'ctrl+shift+space' into a frozenset."""
    if not combo:
        return frozenset()
    parts = [p.strip().lower() for p in combo.split("+") if p.strip()]
    aliases = {
        "control": "ctrl",
        "win": "cmd",
        "super": "cmd",
        "meta": "cmd",
        "return": "enter",
        "escape": "esc",
    }
    return frozenset(aliases.get(p, p) for p in parts)


def canonicalize_hotkey(keys: set[str] | frozenset[str] | list[str]) -> str:
    """Format a set of normalized key tokens into a deterministic canonical string."""
    unique = {k.strip().lower() for k in keys if k and k.strip()}
    mods = [m for m in MODIFIER_ORDER if m in unique]
    others = sorted(k for k in unique if k not in MODIFIER_ORDER)
    return "+".join(mods + others)


def format_hotkey_display(combo: str) -> str:
    """Format a canonical hotkey string for user-facing display (e.g. 'Ctrl + Shift + Space')."""
    if not combo:
        return "Not set"
    labels = {
        "ctrl": "Ctrl",
        "alt": "Alt",
        "shift": "Shift",
        "cmd": "Super",
        "space": "Space",
        "esc": "Esc",
        "enter": "Enter",
        "tab": "Tab",
        "backspace": "Backspace",
        "delete": "Delete",
        "page_up": "PageUp",
        "page_down": "PageDown",
        "caps_lock": "CapsLock",
    }
    parts = [p.strip().lower() for p in combo.split("+") if p.strip()]
    return " + ".join(labels.get(p, p.upper() if len(p) == 1 or p.startswith("f") else p.title()) for p in parts)


class GlobalHotkeyManager:
    """Listens globally for Dictate, Voice Edit, and Cancel (Esc) hotkeys.

    Fires press/release callbacks cleanly with key-repeat debouncing so both
    Toggle Mode and Hold-to-Talk Mode work smoothly.
    """

    def __init__(
        self,
        dictate_hotkey: str,
        edit_hotkey: str,
        on_dictate_press: Callable[[], None],
        on_dictate_release: Callable[[], None],
        on_edit_press: Callable[[], None],
        on_edit_release: Callable[[], None],
        on_cancel: Callable[[], None] | None = None,
    ) -> None:
        self._dictate_keys = parse_hotkey(dictate_hotkey)
        self._edit_keys = parse_hotkey(edit_hotkey)
        self._on_dictate_press = on_dictate_press
        self._on_dictate_release = on_dictate_release
        self._on_edit_press = on_edit_press
        self._on_edit_release = on_edit_release
        self._on_cancel = on_cancel

        self._pressed: set[str] = set()
        self._dictate_active = False
        self._edit_active = False
        self._suspended = False
        self._lock = threading.Lock()
        self._listener: keyboard.Listener | None = None

    @property
    def is_running(self) -> bool:
        return self._listener is not None and self._listener.running

    def update_hotkeys(self, dictate_hotkey: str, edit_hotkey: str) -> None:
        with self._lock:
            self._dictate_keys = parse_hotkey(dictate_hotkey)
            self._edit_keys = parse_hotkey(edit_hotkey)
            self._dictate_active = False
            self._edit_active = False

    def set_suspended(self, suspended: bool) -> None:
        """Temporarily pause hotkey triggers (e.g. while recording a new hotkey in Settings)."""
        with self._lock:
            self._suspended = suspended
            if suspended:
                self._pressed.clear()
                self._dictate_active = False
                self._edit_active = False

    def start(self) -> None:
        if self._listener is not None:
            return
        self._listener = keyboard.Listener(
            on_press=self._handle_press,
            on_release=self._handle_release,
        )
        self._listener.daemon = True
        self._listener.start()

    def stop(self) -> None:
        listener = self._listener
        self._listener = None
        if listener is not None:
            try:
                listener.stop()
            except Exception:
                pass

    def _handle_press(self, key: keyboard.Key | keyboard.KeyCode | None) -> None:
        token = normalize_pynput_key(key)
        if not token:
            return

        fire_dictate = False
        fire_edit = False
        fire_cancel = False

        with self._lock:
            if self._suspended:
                return

            if token == "esc" and self._on_cancel is not None:
                fire_cancel = True

            self._pressed.add(token)

            # Check the more specific combo first if both overlap
            if (
                self._edit_keys
                and not self._edit_active
                and self._edit_keys.issubset(self._pressed)
            ):
                self._edit_active = True
                fire_edit = True
            elif (
                self._dictate_keys
                and not self._dictate_active
                and self._dictate_keys.issubset(self._pressed)
            ):
                self._dictate_active = True
                fire_dictate = True

        if fire_cancel and self._on_cancel is not None:
            self._on_cancel()
        if fire_edit:
            self._on_edit_press()
        elif fire_dictate:
            self._on_dictate_press()

    def _handle_release(self, key: keyboard.Key | keyboard.KeyCode | None) -> None:
        token = normalize_pynput_key(key)
        if not token:
            return

        fire_dictate_release = False
        fire_edit_release = False

        with self._lock:
            self._pressed.discard(token)

            if self._edit_active and not self._edit_keys.issubset(self._pressed):
                self._edit_active = False
                fire_edit_release = True

            if self._dictate_active and not self._dictate_keys.issubset(self._pressed):
                self._dictate_active = False
                fire_dictate_release = True

        if fire_edit_release:
            self._on_edit_release()
        if fire_dictate_release:
            self._on_dictate_release()
