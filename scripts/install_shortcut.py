"""Creates a native Desktop & Start Menu / Application launcher for VoxType.

- Windows: Exports voxtype.ico and creates Desktop & Start Menu .lnk shortcuts
  launching VoxType silently via pythonw.exe (no console window).
- Linux: Exports voxtype.png and creates ~/.local/share/applications/voxtype.desktop.
"""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "src"
if str(SRC) not in sys.path:
    sys.path.insert(0, str(SRC))

from PySide6.QtWidgets import QApplication  # noqa: E402
from voxtype.core.config import get_data_dir  # noqa: E402
from voxtype.ui.icons import export_icon_file  # noqa: E402


def _create_windows_shortcuts() -> list[Path]:
    app = QApplication.instance() or QApplication([])
    _ = app

    icon_path = export_icon_file(get_data_dir() / "voxtype.ico")
    pythonw = ROOT / ".venv" / "Scripts" / "pythonw.exe"
    if not pythonw.exists():
        pythonw = Path(sys.executable).with_name("pythonw.exe")
    run_script = ROOT / "run.py"

    desktop = Path(os.environ.get("USERPROFILE", str(Path.home()))) / "Desktop"
    start_menu = (
        Path(os.environ.get("APPDATA", str(Path.home())))
        / "Microsoft"
        / "Windows"
        / "Start Menu"
        / "Programs"
    )

    created: list[Path] = []
    for folder in (desktop, start_menu):
        if not folder.exists():
            continue
        lnk_path = folder / "VoxType.lnk"
        ps_cmd = (
            "$ws = New-Object -ComObject WScript.Shell; "
            f"$s = $ws.CreateShortcut('{lnk_path}'); "
            f"$s.TargetPath = '{pythonw}'; "
            f"$s.Arguments = '\"{run_script}\"'; "
            f"$s.WorkingDirectory = '{ROOT}'; "
            f"$s.IconLocation = '{icon_path}'; "
            "$s.Description = 'VoxType — AI Voice Dictation & Speak-to-Edit'; "
            "$s.Save()"
        )
        subprocess.run(
            ["powershell", "-NoProfile", "-Command", ps_cmd],
            check=True,
            capture_output=True,
            text=True,
        )
        created.append(lnk_path)
    return created


def _create_linux_desktop_entry() -> list[Path]:
    app = QApplication.instance() or QApplication([])
    _ = app

    icon_path = export_icon_file(get_data_dir() / "voxtype.png")
    venv_python = ROOT / ".venv" / "bin" / "python"
    python_bin = venv_python if venv_python.exists() else Path(sys.executable)
    run_script = ROOT / "run.py"

    apps_dir = Path.home() / ".local" / "share" / "applications"
    apps_dir.mkdir(parents=True, exist_ok=True)
    desktop_file = apps_dir / "voxtype.desktop"
    desktop_file.write_text(
        "[Desktop Entry]\n"
        "Type=Application\n"
        "Name=VoxType\n"
        "Comment=AI Voice Dictation & Speak-to-Edit powered by Gemini\n"
        f'Exec="{python_bin}" "{run_script}"\n'
        f"Path={ROOT}\n"
        f"Icon={icon_path}\n"
        "Terminal=false\n"
        "Categories=Utility;AudioVideo;\n",
        encoding="utf-8",
    )
    os.chmod(desktop_file, 0o755)
    return [desktop_file]


def main() -> int:
    if sys.platform.startswith("win"):
        paths = _create_windows_shortcuts()
    elif sys.platform.startswith("linux"):
        paths = _create_linux_desktop_entry()
    else:
        print(f"Shortcut installer not configured for {sys.platform}; launch via run.py.")
        return 0

    for p in paths:
        print(f"[OK] Created launcher: {p}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
