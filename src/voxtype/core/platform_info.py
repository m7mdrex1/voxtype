"""Automatic OS and display server detection (Windows, Linux X11/Wayland, macOS)."""

from __future__ import annotations

import os
import platform
import shutil
import sys
from dataclasses import dataclass
from enum import Enum


class OSKind(str, Enum):
    WINDOWS = "windows"
    LINUX = "linux"
    MACOS = "macos"
    UNKNOWN = "unknown"


class DisplayServer(str, Enum):
    WIN32 = "win32"
    WAYLAND = "wayland"
    X11 = "x11"
    COCOA = "cocoa"
    UNKNOWN = "unknown"


@dataclass(frozen=True)
class PlatformInfo:
    """Detected operating system, display server, and available helper binaries."""

    os_kind: OSKind
    display_server: DisplayServer
    os_label: str
    has_wl_clipboard: bool = False
    has_wtype: bool = False
    has_ydotool: bool = False
    has_xclip: bool = False
    has_xsel: bool = False
    has_xdotool: bool = False

    @property
    def is_windows(self) -> bool:
        return self.os_kind == OSKind.WINDOWS

    @property
    def is_linux(self) -> bool:
        return self.os_kind == OSKind.LINUX

    @property
    def is_wayland(self) -> bool:
        return self.display_server == DisplayServer.WAYLAND

    @property
    def is_x11(self) -> bool:
        return self.display_server == DisplayServer.X11

    @property
    def is_macos(self) -> bool:
        return self.os_kind == OSKind.MACOS

    @property
    def summary(self) -> str:
        return f"{self.os_label} ({self.display_server.value})"

    def missing_linux_tools(self) -> list[str]:
        """Return recommended CLI tools missing on Linux for clipboard/paste."""
        if not self.is_linux:
            return []
        missing: list[str] = []
        if self.is_wayland:
            if not self.has_wl_clipboard:
                missing.append("wl-clipboard (wl-copy / wl-paste)")
            if not (self.has_wtype or self.has_ydotool):
                missing.append("wtype or ydotool")
        elif self.is_x11:
            if not (self.has_xclip or self.has_xsel):
                missing.append("xclip or xsel")
            if not self.has_xdotool:
                missing.append("xdotool (optional fallback)")
        return missing


def detect_platform() -> PlatformInfo:
    """Detect the current OS, display server, and Linux helper utilities."""
    system = sys.platform.lower()

    if system.startswith("win"):
        win_ver = platform.version()
        release = platform.release()
        return PlatformInfo(
            os_kind=OSKind.WINDOWS,
            display_server=DisplayServer.WIN32,
            os_label=f"Windows {release} ({win_ver})",
        )

    if system == "darwin":
        mac_ver = platform.mac_ver()[0] or "macOS"
        return PlatformInfo(
            os_kind=OSKind.MACOS,
            display_server=DisplayServer.COCOA,
            os_label=f"macOS {mac_ver}",
        )

    if system.startswith("linux"):
        session_type = os.environ.get("XDG_SESSION_TYPE", "").strip().lower()
        wayland_display = os.environ.get("WAYLAND_DISPLAY", "").strip()
        x11_display = os.environ.get("DISPLAY", "").strip()

        if session_type == "wayland" or wayland_display:
            display_server = DisplayServer.WAYLAND
        elif session_type == "x11" or x11_display:
            display_server = DisplayServer.X11
        else:
            display_server = DisplayServer.UNKNOWN

        return PlatformInfo(
            os_kind=OSKind.LINUX,
            display_server=display_server,
            os_label=f"Linux {platform.release()}",
            has_wl_clipboard=bool(shutil.which("wl-copy") and shutil.which("wl-paste")),
            has_wtype=bool(shutil.which("wtype")),
            has_ydotool=bool(shutil.which("ydotool")),
            has_xclip=bool(shutil.which("xclip")),
            has_xsel=bool(shutil.which("xsel")),
            has_xdotool=bool(shutil.which("xdotool")),
        )

    return PlatformInfo(
        os_kind=OSKind.UNKNOWN,
        display_server=DisplayServer.UNKNOWN,
        os_label=platform.platform(),
    )
