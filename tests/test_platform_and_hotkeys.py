"""Unit tests for OS detection and global hotkey normalization/parsing."""

from __future__ import annotations

from pynput import keyboard

from voxtype.core.hotkeys import (
    canonicalize_hotkey,
    format_hotkey_display,
    normalize_pynput_key,
    parse_hotkey,
)
from voxtype.core.platform_info import OSKind, detect_platform


def test_detect_platform_returns_valid_os() -> None:
    info = detect_platform()
    assert info.os_kind in (OSKind.WINDOWS, OSKind.LINUX, OSKind.MACOS, OSKind.UNKNOWN)
    assert info.summary


def test_hotkey_parsing_and_formatting() -> None:
    keys = parse_hotkey("Ctrl + Shift + Space")
    assert keys == frozenset({"ctrl", "shift", "space"})
    assert canonicalize_hotkey(keys) == "ctrl+shift+space"
    assert format_hotkey_display("ctrl+shift+space") == "Ctrl + Shift + Space"
    assert format_hotkey_display("ctrl+shift+e") == "Ctrl + Shift + E"


def test_windows_control_char_normalization() -> None:
    # On Windows, holding Ctrl+E produces char '\x05' and vk 69
    kc = keyboard.KeyCode(vk=69, char="\x05")
    assert normalize_pynput_key(kc) == "e"

    # Control char without vk should still normalize to 'e'
    kc_no_vk = keyboard.KeyCode(char="\x05")
    assert normalize_pynput_key(kc_no_vk) == "e"

    assert normalize_pynput_key(keyboard.Key.space) == "space"
    assert normalize_pynput_key(keyboard.Key.ctrl_l) == "ctrl"
