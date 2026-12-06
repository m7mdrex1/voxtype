"""Sleek frameless floating pill overlay with live waveform & processing spinner."""

from __future__ import annotations

import math
from typing import Literal

from PySide6.QtCore import QEasingCurve, QPropertyAnimation, QRectF, Qt, QTimer
from PySide6.QtGui import QColor, QFont, QGuiApplication, QPainter, QPen
from PySide6.QtWidgets import QWidget

PillState = Literal["hidden", "recording", "editing", "processing", "error"]


class FloatingPillOverlay(QWidget):
    """Frameless, non-focus-stealing bottom-center pill inspired by Typeless."""

    PILL_WIDTH = 248
    PILL_HEIGHT = 48
    BAR_COUNT = 13

    def __init__(self) -> None:
        super().__init__(
            None,
            Qt.WindowType.Tool
            | Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.WindowDoesNotAcceptFocus,
        )
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating, True)
        self.setFixedSize(self.PILL_WIDTH, self.PILL_HEIGHT)

        self._state: PillState = "hidden"
        self._status_text: str = ""
        self._target_level: float = 0.05
        self._bar_levels: list[float] = [0.08] * self.BAR_COUNT
        self._phase: float = 0.0
        self._spinner_angle: float = 0.0

        # 60 FPS smooth animation loop
        self._anim_timer = QTimer(self)
        self._anim_timer.setInterval(16)
        self._anim_timer.timeout.connect(self._tick_animation)

        # Auto-hide timer for transient error notices
        self._auto_hide_timer = QTimer(self)
        self._auto_hide_timer.setSingleShot(True)
        self._auto_hide_timer.timeout.connect(self.hide_pill)

        # Opacity fade animation
        self._fade_anim = QPropertyAnimation(self, b"windowOpacity", self)
        self._fade_anim.setDuration(160)
        self._fade_anim.setEasingCurve(QEasingCurve.Type.OutCubic)
        self._fade_anim.finished.connect(self._on_fade_finished)
        self._hiding = False

    def _reposition_bottom_center(self) -> None:
        screen = QGuiApplication.primaryScreen()
        if screen is None:
            return
        geo = screen.availableGeometry()
        x = geo.x() + (geo.width() - self.width()) // 2
        y = geo.y() + geo.height() - self.height() - 28
        self.move(x, y)

    def _show_animated(self) -> None:
        self._auto_hide_timer.stop()
        self._hiding = False
        self._reposition_bottom_center()
        if not self.isVisible():
            self.setWindowOpacity(0.0)
            self.show()
        self._fade_anim.stop()
        self._fade_anim.setStartValue(self.windowOpacity())
        self._fade_anim.setEndValue(1.0)
        self._fade_anim.start()
        if not self._anim_timer.isActive():
            self._anim_timer.start()

    def show_recording(self, is_voice_edit: bool = False) -> None:
        """Display the live audio waveform pill."""
        self._state = "editing" if is_voice_edit else "recording"
        self._status_text = "Voice Edit" if is_voice_edit else "Listening"
        self._target_level = 0.08
        self.setFixedWidth(self.PILL_WIDTH)
        self._show_animated()
        self.update()

    def show_processing(self, is_voice_edit: bool = False) -> None:
        """Switch pill to subtle processing spinner while Gemini works."""
        self._state = "processing"
        self._status_text = "Editing..." if is_voice_edit else "Polishing..."
        self.setFixedWidth(210)
        self._show_animated()
        self.update()

    def show_error(self, message: str, duration_ms: int = 2800) -> None:
        """Briefly display a compact error notice, then fade out."""
        self._state = "error"
        trimmed = message.strip()
        if len(trimmed) > 44:
            trimmed = trimmed[:41] + "..."
        self._status_text = trimmed or "Something went wrong"
        self.setFixedWidth(320)
        self._show_animated()
        self._auto_hide_timer.start(duration_ms)
        self.update()

    def hide_pill(self) -> None:
        """Smoothly fade out and hide the overlay."""
        self._auto_hide_timer.stop()
        if not self.isVisible():
            self._state = "hidden"
            self._anim_timer.stop()
            return
        self._hiding = True
        self._fade_anim.stop()
        self._fade_anim.setStartValue(self.windowOpacity())
        self._fade_anim.setEndValue(0.0)
        self._fade_anim.start()

    def _on_fade_finished(self) -> None:
        if self._hiding:
            self._hiding = False
            self._state = "hidden"
            self._anim_timer.stop()
            self.hide()

    def set_audio_level(self, level: float) -> None:
        """Update live microphone amplitude (0.0 to 1.0)."""
        self._target_level = max(0.04, min(1.0, float(level)))

    def _tick_animation(self) -> None:
        self._phase += 0.18
        if self._state in ("recording", "editing"):
            center = (self.BAR_COUNT - 1) / 2.0
            for i in range(self.BAR_COUNT):
                dist = abs(i - center) / max(1.0, center)
                envelope = max(0.25, 1.0 - dist * 0.65)
                wave_mod = 0.72 + 0.28 * math.sin(self._phase * 1.4 + i * 0.75)
                desired = max(0.08, min(1.0, self._target_level * envelope * wave_mod))
                # Smooth interpolation (fast attack, gentle decay)
                alpha = 0.42 if desired > self._bar_levels[i] else 0.18
                self._bar_levels[i] += (desired - self._bar_levels[i]) * alpha
            # Gentle decay toward baseline when silent
            self._target_level = max(0.05, self._target_level * 0.92)
        elif self._state == "processing":
            self._spinner_angle = (self._spinner_angle + 8.5) % 360.0

        self.update()

    def paintEvent(self, event: object) -> None:
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)

        w = float(self.width())
        h = float(self.height())
        radius = h / 2.0
        pill_rect = QRectF(1.5, 1.5, w - 3.0, h - 3.0)

        # Dark frosted capsule background
        painter.setBrush(QColor(15, 18, 26, 238))

        # Accent border color based on state
        if self._state == "recording":
            border_color = QColor(239, 68, 68, 130)
        elif self._state == "editing":
            border_color = QColor(139, 92, 246, 165)
        elif self._state == "processing":
            border_color = QColor(99, 102, 241, 145)
        elif self._state == "error":
            border_color = QColor(245, 158, 11, 175)
        else:
            border_color = QColor(255, 255, 255, 35)

        painter.setPen(QPen(border_color, 1.5))
        painter.drawRoundedRect(pill_rect, radius, radius)

        if self._state in ("recording", "editing"):
            self._paint_waveform(painter, w, h)
        elif self._state == "processing":
            self._paint_spinner(painter, w, h)
        elif self._state == "error":
            self._paint_error(painter, w, h)

        painter.end()

    def _paint_waveform(self, painter: QPainter, w: float, h: float) -> None:
        is_edit = self._state == "editing"
        dot_color = QColor("#A78BFA") if is_edit else QColor("#EF4444")
        bar_color = QColor("#8B5CF6") if is_edit else QColor("#F87171")

        # Pulsing live indicator dot
        pulse = 0.6 + 0.4 * math.sin(self._phase * 0.9)
        glow = QColor(dot_color)
        glow.setAlpha(int(85 * pulse))
        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(glow)
        painter.drawEllipse(QRectF(16 - 3, h / 2 - 7, 14, 14))

        painter.setBrush(dot_color)
        painter.drawEllipse(QRectF(16, h / 2 - 4, 8, 8))

        # Status text
        font = QFont("Segoe UI", 9, QFont.Weight.DemiBold)
        painter.setFont(font)
        painter.setPen(QColor("#E5E7EB"))
        painter.drawText(
            QRectF(32, 0, 74, h),
            Qt.AlignmentFlag.AlignVCenter | Qt.AlignmentFlag.AlignLeft,
            self._status_text,
        )

        # Live waveform bars
        bar_w = 3.2
        gap = 5.4
        total_bars_w = self.BAR_COUNT * bar_w + (self.BAR_COUNT - 1) * gap
        start_x = w - total_bars_w - 20.0
        max_bar_h = h - 18.0

        painter.setPen(Qt.PenStyle.NoPen)
        for i, level in enumerate(self._bar_levels):
            bh = max(4.0, level * max_bar_h)
            bx = start_x + i * (bar_w + gap)
            by = (h - bh) / 2.0
            c = QColor(bar_color)
            c.setAlpha(int(175 + 80 * level))
            painter.setBrush(c)
            painter.drawRoundedRect(QRectF(bx, by, bar_w, bh), bar_w / 2.0, bar_w / 2.0)

    def _paint_spinner(self, painter: QPainter, w: float, h: float) -> None:
        # Subtle animated arc spinner
        spinner_size = 18.0
        sx = 22.0
        sy = (h - spinner_size) / 2.0
        arc_rect = QRectF(sx, sy, spinner_size, spinner_size)

        # Track ring
        painter.setPen(QPen(QColor(255, 255, 255, 35), 2.2))
        painter.drawEllipse(arc_rect)

        # Active spinning arc
        pen = QPen(QColor("#818CF8"), 2.4, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap)
        painter.setPen(pen)
        painter.drawArc(arc_rect, int(-self._spinner_angle * 16), 110 * 16)

        font = QFont("Segoe UI", 10, QFont.Weight.DemiBold)
        painter.setFont(font)
        painter.setPen(QColor("#E5E7EB"))
        painter.drawText(
            QRectF(sx + spinner_size + 12, 0, w - (sx + spinner_size + 28), h),
            Qt.AlignmentFlag.AlignVCenter | Qt.AlignmentFlag.AlignLeft,
            self._status_text,
        )

    def _paint_error(self, painter: QPainter, w: float, h: float) -> None:
        painter.setPen(Qt.PenStyle.NoPen)
        painter.setBrush(QColor("#F59E0B"))
        painter.drawEllipse(QRectF(18, h / 2 - 4.5, 9, 9))

        font = QFont("Segoe UI", 9, QFont.Weight.Medium)
        painter.setFont(font)
        painter.setPen(QColor("#FDE68A"))
        painter.drawText(
            QRectF(36, 0, w - 50, h),
            Qt.AlignmentFlag.AlignVCenter | Qt.AlignmentFlag.AlignLeft,
            self._status_text,
        )
