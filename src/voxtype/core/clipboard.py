"""Cross-platform clipboard, selected-text capture, and auto-paste engine."""

from __future__ import annotations

import subprocess
import time
import uuid

import pyperclip
from pynput.keyboard import Controller as KeyController
from pynput.keyboard import Key

from voxtype.core.platform_info import PlatformInfo, detect_platform


class ClipboardPaster:
    """Handles OS-aware clipboard read/write, selection capture, and Ctrl+V auto-paste."""

    def __init__(self, platform_info: PlatformInfo | None = None) -> None:
        self.platform = platform_info or detect_platform()
        self._kb = KeyController()

    def get_clipboard(self) -> str:
        """Read current text from the system clipboard."""
        if self.platform.is_wayland and self.platform.has_wl_clipboard:
            try:
                proc = subprocess.run(
                    ["wl-paste", "--no-newline"],
                    capture_output=True,
                    text=True,
                    timeout=1.0,
                    check=False,
                )
                if proc.returncode == 0:
                    return proc.stdout
            except Exception:
                pass
        try:
            return pyperclip.paste() or ""
        except Exception:
            return ""

    def set_clipboard(self, text: str) -> bool:
        """Write text to the system clipboard."""
        if self.platform.is_wayland and self.platform.has_wl_clipboard:
            try:
                subprocess.run(
                    ["wl-copy"],
                    input=text,
                    text=True,
                    timeout=1.0,
                    check=True,
                )
                return True
            except Exception:
                pass
        try:
            pyperclip.copy(text)
            return True
        except Exception:
            return False

    def _release_modifiers(self) -> None:
        """Ensure Shift/Alt/Ctrl/Cmd aren't held from the user's hotkey before sending C/V."""
        for mod in (
            Key.shift,
            Key.shift_l,
            Key.shift_r,
            Key.alt,
            Key.alt_l,
            Key.alt_r,
            Key.ctrl,
            Key.ctrl_l,
            Key.ctrl_r,
        ):
            try:
                self._kb.release(mod)
            except Exception:
                pass

    def _send_shortcut(self, key_char: str) -> None:
        """Simulate Ctrl+<key_char> (or Cmd+<key_char> on macOS) across Windows/X11/Wayland."""
        if self.platform.is_wayland:
            if self.platform.has_wtype:
                subprocess.run(
                    ["wtype", "-M", "ctrl", "-k", key_char, "-m", "ctrl"],
                    timeout=1.5,
                    check=False,
                )
                return
            if self.platform.has_ydotool:
                # 29 = KEY_LEFTCTRL, 46 = KEY_C, 47 = KEY_V
                code = 46 if key_char.lower() == "c" else 47
                subprocess.run(
                    ["ydotool", "key", f"29:1", f"{code}:1", f"{code}:0", "29:0"],
                    timeout=1.5,
                    check=False,
                )
                return

        if self.platform.is_x11 and self.platform.has_xdotool:
            subprocess.run(
                ["xdotool", "key", "--clearmodifiers", f"ctrl+{key_char}"],
                timeout=1.5,
                check=False,
            )
            return

        # Windows (Win32), macOS, and X11 fallback via pynput
        self._release_modifiers()
        modifier = Key.cmd if self.platform.is_macos else Key.ctrl
        with self._kb.pressed(modifier):
            self._kb.press(key_char)
            self._kb.release(key_char)

    def capture_selected_text(self) -> str:
        """Detect and return currently selected text in the active window without clobbering clipboard.

        Uses a unique sentinel value so we can distinguish genuine new selections from
        existing clipboard contents.
        """
        previous = self.get_clipboard()
        sentinel = f"__VOXTYPE_SENTINEL_{uuid.uuid4().hex}__"
        if not self.set_clipboard(sentinel):
            return ""

        try:
            time.sleep(0.05)
            self._send_shortcut("c")
            time.sleep(0.11)
            copied = self.get_clipboard()
        finally:
            # Always restore the user's previous clipboard
            self.set_clipboard(previous)

        if not copied or copied == sentinel:
            return ""
        return copied

    def paste_text(self, text: str, restore_clipboard: bool = True) -> bool:
        """Paste text at the active cursor position, optionally restoring the prior clipboard."""
        if not text:
            return False

        previous = self.get_clipboard() if restore_clipboard else ""
        if not self.set_clipboard(text):
            return False

        time.sleep(0.05)
        self._send_shortcut("v")

        if restore_clipboard:
            # Allow the target application time to consume the clipboard before restoring
            time.sleep(0.18)
            self.set_clipboard(previous)

        return True
