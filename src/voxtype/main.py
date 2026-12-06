"""Application entry point for VoxType."""

from __future__ import annotations

import signal
import sys

from PySide6.QtCore import QTimer
from PySide6.QtWidgets import QApplication

from voxtype import __app_name__, __version__
from voxtype.controller import VoxTypeController
from voxtype.ui.icons import create_app_icon


def main() -> int:
    app = QApplication(sys.argv)
    app.setApplicationName(__app_name__)
    app.setApplicationVersion(__version__)
    app.setQuitOnLastWindowClosed(False)
    app.setWindowIcon(create_app_icon("idle"))

    controller = VoxTypeController()
    controller.tray.quit_requested.connect(app.quit)
    app.aboutToQuit.connect(controller.shutdown)

    # Allow clean Ctrl+C exit when launched from a terminal
    signal.signal(signal.SIGINT, lambda *_: app.quit())
    sig_timer = QTimer()
    sig_timer.start(250)
    sig_timer.timeout.connect(lambda: None)

    controller.start()
    return app.exec()


if __name__ == "__main__":
    raise SystemExit(main())
