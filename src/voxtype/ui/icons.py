"""Programmatic crisp vector icons for System Tray, window titlebar, and OS shortcuts."""

from __future__ import annotations

from pathlib import Path
from typing import Literal

from PySide6.QtCore import QRectF, Qt
from PySide6.QtGui import QColor, QIcon, QLinearGradient, QPainter, QPen, QPixmap

IconState = Literal["idle", "recording", "editing", "processing"]


def create_app_pixmap(state: IconState = "idle", size: int = 64) -> QPixmap:
    """Render a crisp, high-DPI vector icon for the given app state."""
    pixmap = QPixmap(size, size)
    pixmap.fill(Qt.GlobalColor.transparent)

    painter = QPainter(pixmap)
    painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)

    margin = size * 0.06
    rect = QRectF(margin, margin, size - 2 * margin, size - 2 * margin)

    # Background badge gradient
    grad = QLinearGradient(0, 0, size, size)
    if state == "recording":
        grad.setColorAt(0.0, QColor("#EF4444"))
        grad.setColorAt(1.0, QColor("#DC2626"))
    elif state == "editing":
        grad.setColorAt(0.0, QColor("#8B5CF6"))
        grad.setColorAt(1.0, QColor("#6366F1"))
    elif state == "processing":
        grad.setColorAt(0.0, QColor("#3B82F6"))
        grad.setColorAt(1.0, QColor("#06B6D4"))
    else:
        grad.setColorAt(0.0, QColor("#6366F1"))
        grad.setColorAt(1.0, QColor("#4338CA"))

    painter.setPen(Qt.PenStyle.NoPen)
    painter.setBrush(grad)
    painter.drawRoundedRect(rect, size * 0.28, size * 0.28)

    # Microphone capsule glyph in crisp white
    white = QColor("#FFFFFF")
    cx = size * 0.5
    mic_w = size * 0.22
    mic_h = size * 0.34
    mic_rect = QRectF(cx - mic_w / 2, size * 0.21, mic_w, mic_h)

    painter.setBrush(white)
    painter.drawRoundedRect(mic_rect, mic_w / 2, mic_w / 2)

    # Microphone cradle arc & stem
    pen = QPen(white, max(2.0, size * 0.065), Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap)
    painter.setPen(pen)
    painter.setBrush(Qt.BrushStyle.NoBrush)

    arc_w = size * 0.40
    arc_h = size * 0.30
    arc_rect = QRectF(cx - arc_w / 2, size * 0.34, arc_w, arc_h)
    painter.drawArc(arc_rect, 195 * 16, 150 * 16)

    stem_top = size * 0.65
    stem_bottom = size * 0.77
    painter.drawLine(int(cx), int(stem_top), int(cx), int(stem_bottom))
    painter.drawLine(int(cx - size * 0.13), int(stem_bottom), int(cx + size * 0.13), int(stem_bottom))

    painter.end()
    return pixmap


def create_app_icon(state: IconState = "idle") -> QIcon:
    """Create a multi-resolution QIcon for system tray and windows."""
    icon = QIcon()
    for sz in (16, 24, 32, 48, 64, 128):
        icon.addPixmap(create_app_pixmap(state=state, size=sz))
    return icon


def export_icon_file(output_path: Path) -> Path:
    """Export the app icon to PNG or ICO for desktop launchers/shortcuts."""
    output_path.parent.mkdir(parents=True, exist_ok=True)
    pixmap = create_app_pixmap(state="idle", size=256)
    fmt = "ICO" if output_path.suffix.lower() == ".ico" else "PNG"
    pixmap.save(str(output_path), fmt)
    return output_path
