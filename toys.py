# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Spielzeug fuer die Katze: Wollknaeuel (werfen, ziehen, nachjagen) und roter Laserpunkt."""
from __future__ import annotations

import random
import time
from typing import Optional

from PyQt6.QtCore import QObject, QPointF, QRectF, Qt, QTimer, pyqtSignal
from PyQt6.QtGui import QBrush, QColor, QCursor, QPainter, QPainterPath, QPen, QRadialGradient
from PyQt6.QtWidgets import QApplication, QWidget

from fun import add_friendship_points
import sound_effects


class YarnBallWidget(QWidget):
    """Physikalischer Spielball, der geworfen werden kann und dem die Katze nachjagt."""

    kicked = pyqtSignal()
    cancel_requested = pyqtSignal()

    def __init__(self, parent: Optional[QWidget] = None):
        super().__init__(parent, Qt.WindowType.FramelessWindowHint | Qt.WindowType.Tool)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setCursor(Qt.CursorShape.OpenHandCursor)
        self.setWindowTitle("Yarn Ball")
        self.setFixedSize(50, 50)
        self.px = 400.0
        self.py = 400.0
        self.vx = 0.0
        self.vy = 0.0
        self._dragging = False
        self._drag_start = QPointF()
        self._samples: list[tuple[float, float, float]] = []
        self.play_geometry = None
        self._paused = False
        self.timer = QTimer(self)
        self.timer.timeout.connect(self._physics_step)
        self.timer.start(16)

    def launch(self, x: float, y: float, vx: float = 300.0, vy: float = -200.0) -> None:
        self.px, self.py = x, y
        self.vx, self.vy = vx, vy
        self.move(int(x), int(y))
        self.show()

    def kick(self, push_vx: float = 400.0, push_vy: float = -350.0) -> None:
        """Wird aufgerufen, wenn die Katze den Ball erreicht und wegstoesst."""
        self.vx = push_vx
        self.vy = push_vy
        sound_effects.play_sound("squeak")
        self.kicked.emit()

    def _physics_step(self) -> None:
        if self._dragging or self._paused:
            return
        dt = 0.016
        self.vy += 850.0 * dt           # Schwerkraft & Reibung
        self.vx *= (1.0 - 0.45 * dt)
        self.px += self.vx * dt
        self.py += self.vy * dt
        screen = QApplication.primaryScreen()
        if screen:
            geom = self.play_geometry if self.play_geometry is not None else screen.availableGeometry()
            ground = float(geom.bottom() + 1 - self.height())
            lo = float(geom.left())
            hi = float(geom.right() + 1 - self.width())
            if self.py < geom.top():
                self.py = float(geom.top())
                self.vy = abs(self.vy) * 0.7
            if self.py >= ground:           # Boden-Abprall
                self.py = ground
                if abs(self.vy) > 120:
                    self.vy = -self.vy * 0.65
                    self.vx *= 0.8
                    if abs(self.vy) > 220:
                        sound_effects.play_sound("squeak")
                else:
                    self.vy = 0.0
                    self.vx *= 0.85
            if self.px <= lo:               # Wand-Abprall
                self.px = lo
                self.vx = -self.vx * 0.7
            elif self.px >= hi:
                self.px = hi
                self.vx = -self.vx * 0.7
        self.move(int(self.px), int(self.py))

    def closeEvent(self, event) -> None:
        self.timer.stop()
        self.cancel_requested.emit()
        super().closeEvent(event)

    def keyPressEvent(self, event) -> None:
        if event.key() == Qt.Key.Key_Escape:
            self.cancel_requested.emit()
            event.accept()
        else:
            super().keyPressEvent(event)

    def mousePressEvent(self, e) -> None:
        if e.button() == Qt.MouseButton.LeftButton:
            self._dragging = True
            self.setCursor(Qt.CursorShape.ClosedHandCursor)
            self._drag_start = e.globalPosition() - QPointF(self.pos())
            self._samples = [(time.monotonic(), e.globalPosition().x(), e.globalPosition().y())]

    def mouseMoveEvent(self, e) -> None:
        if self._dragging:
            target = e.globalPosition() - self._drag_start
            self.px = float(target.x())
            self.py = float(target.y())
            self.move(int(self.px), int(self.py))
            self._samples.append((time.monotonic(), e.globalPosition().x(), e.globalPosition().y()))
            if len(self._samples) > 20:
                self._samples.pop(0)

    def mouseReleaseEvent(self, e) -> None:
        if e.button() == Qt.MouseButton.LeftButton and self._dragging:
            self._dragging = False
            self.setCursor(Qt.CursorShape.OpenHandCursor)
            now = time.monotonic()      # Schwung aus den letzten Mausbewegungen
            recent = [s for s in self._samples if now - s[0] < 0.12]
            if len(recent) >= 2:
                dt = max(0.01, recent[-1][0] - recent[0][0])
                self.vx = (recent[-1][1] - recent[0][1]) / dt
                self.vy = (recent[-1][2] - recent[0][2]) / dt
            sound_effects.play_sound("squeak")

    def paintEvent(self, _event) -> None:
        p = QPainter(self)
        p.setRenderHints(QPainter.RenderHint.Antialiasing | QPainter.RenderHint.SmoothPixmapTransform)
        w, h = float(self.width()), float(self.height())
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(0, 0, 0, 40))
        p.drawEllipse(QRectF(4, h - 10, w - 8, 8))
        grad = QRadialGradient(w * 0.38, h * 0.38, w * 0.45)
        grad.setColorAt(0.0, QColor(255, 120, 130))
        grad.setColorAt(0.7, QColor(230, 50, 70))
        grad.setColorAt(1.0, QColor(160, 20, 35))
        p.setBrush(QBrush(grad))
        p.setPen(QPen(QColor(140, 15, 30), 1.5))
        p.drawEllipse(QRectF(3, 3, w - 6, h - 6))
        p.setPen(QPen(QColor(255, 170, 180, 180), 2.0))
        p.drawArc(QRectF(8, 8, w - 16, h - 16), 30 * 16, 120 * 16)
        p.drawArc(QRectF(10, 12, w - 20, h - 22), 180 * 16, 110 * 16)
        p.drawArc(QRectF(14, 6, w - 26, h - 18), 270 * 16, 90 * 16)
        path = QPainterPath()
        path.moveTo(w - 8, h - 12)
        path.quadTo(w + 6, h - 4, w + 12, h - 16)
        p.setPen(QPen(QColor(230, 50, 70), 2.2, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
        p.drawPath(path)


class YarnToy(QObject):
    """Wirft ein Wollknaeuel auf den Boden; die Katze jagt es und stoesst es bei Beruehrung weg."""

    def __init__(self, pet, store=None):
        super().__init__()
        self.pet, self.store = pet, store
        self.ball: Optional[YarnBallWidget] = None
        self._touching = False
        self._timer = QTimer(self)
        self._timer.setInterval(30)
        self._timer.timeout.connect(self._tick)

    @property
    def active(self) -> bool:
        return self.ball is not None

    def start(self) -> None:
        self.stop()
        screen = self.pet.screen() or QApplication.primaryScreen()
        g = screen.availableGeometry()
        self.ball = YarnBallWidget()
        self.ball.play_geometry = g
        self.ball.kicked.connect(self._caught)
        self.ball.cancel_requested.connect(self.stop)
        self.pet.wake()
        self.pet.calm()
        x = max(g.left(), min(g.right() - 50, self.pet.x() + self.pet.width() / 2 + 120))
        right = x > self.pet.x() + self.pet.width() / 2
        self.ball.launch(x, g.bottom() - 150, -240 if right else 240, -260)
        self.pet.chase_ball(self.ball.geometry().center().x())
        self._timer.start()

    def stop(self) -> None:
        self._timer.stop()
        ball, self.ball = self.ball, None
        if ball is not None:
            self.pet.stop_ball_chase()
            ball.cancel_requested.disconnect()      # close() soll nicht erneut stop() ausloesen
            ball.close()
            ball.deleteLater()

    def _caught(self) -> None:
        self.pet.react_happy()
        if self.store is not None:
            try:
                add_friendship_points(self.store, "yarn")
            except Exception:
                pass

    def _tick(self) -> None:
        if self.ball is None:
            return
        center = self.ball.geometry().center()
        self.pet.chase_ball(center.x())
        # Nur die Fusspfoten zaehlen, nicht der ganze Koerper
        paw_x = self.pet.x() + self.pet.width() / 2
        paw_y = self.pet.y() + (148 + 24) * self.pet.scale
        touching = (not self.ball._dragging and abs(center.x() - paw_x) < self.ball.width() / 2 + 24 * self.pet.scale
                    and abs(center.y() - paw_y) < self.ball.height() / 2 + 18 * self.pet.scale)
        if touching and not self._touching:
            self.ball.kick((1 if center.x() >= paw_x else -1) * 320, -250)
        self._touching = touching


class LaserPointerWidget(QWidget):
    """32x32 rahmenloser, durchklickbarer Leuchtpunkt fuer den Laserpointer."""

    def __init__(self, parent: Optional[QWidget] = None):
        super().__init__(
            parent,
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.Tool
            | Qt.WindowType.WindowTransparentForInput,
        )
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setAttribute(Qt.WidgetAttribute.WA_TransparentForMouseEvents)
        self.setFixedSize(32, 32)

    def paintEvent(self, _event) -> None:
        p = QPainter(self)
        p.setRenderHints(QPainter.RenderHint.Antialiasing | QPainter.RenderHint.SmoothPixmapTransform)
        cx, cy = 16.0, 16.0
        halo = QRadialGradient(cx, cy, 14.0)
        halo.setColorAt(0.0, QColor(255, 50, 90, 230))
        halo.setColorAt(0.25, QColor(255, 30, 80, 160))
        halo.setColorAt(0.60, QColor(255, 20, 60, 60))
        halo.setColorAt(1.0, QColor(255, 10, 40, 0))
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QBrush(halo))
        p.drawEllipse(QPointF(cx, cy), 14.0, 14.0)
        core = QRadialGradient(cx, cy, 4.0)
        core.setColorAt(0.0, QColor(255, 255, 255, 255))
        core.setColorAt(0.55, QColor(255, 180, 200, 240))
        core.setColorAt(1.0, QColor(255, 40, 80, 0))
        p.setBrush(QBrush(core))
        p.drawEllipse(QPointF(cx, cy), 4.5, 4.5)


class LaserPointerManager(QObject):
    """Laserpointer-Spiel: roter Punkt folgt der Maus, die Katze jagt ihn."""

    def __init__(self, pet_window, cfg=None, store=None):
        super().__init__()
        self.pet_window, self.cfg, self.store = pet_window, cfg, store
        self._active: bool = False
        self._laser_widget: Optional[LaserPointerWidget] = None
        self._timer = QTimer(self)
        self._timer.setInterval(16)
        self._timer.timeout.connect(self._step)
        self._last_sound_t = 0.0
        self._end_time = 0.0

    @property
    def active(self) -> bool:
        return self._active

    def start(self, duration_s: float = 25.0) -> None:
        self._active = True
        self._end_time = time.monotonic() + duration_s
        self._last_sound_t = 0.0
        if self._laser_widget is None:
            self._laser_widget = LaserPointerWidget()
        pos = QCursor.pos()
        self._laser_widget.move(pos.x() - 16, pos.y() - 16)
        self._laser_widget.show()
        sound_effects.play_sound("chirp", self.cfg)
        self.pet_window._ball_target_x = pos.x()
        self.pet_window.chase_mouse(duration_s)
        self._timer.start(16)

    def stop(self) -> None:
        self._active = False
        self._timer.stop()
        if self._laser_widget is not None:
            self._laser_widget.hide()
            self._laser_widget.close()
            self._laser_widget.deleteLater()
            self._laser_widget = None
        self.pet_window._ball_target_x = None
        self.pet_window.stop_ball_chase()

    def toggle(self) -> bool:
        """Schaltet um; True, wenn der Laser jetzt laeuft."""
        if self._active:
            self.stop()
        else:
            self.start()
        return self._active

    def _step(self) -> None:
        if not self._active:
            return
        now = time.monotonic()
        if now >= self._end_time:
            self.stop()
            return
        pos = QCursor.pos()
        if self._laser_widget is not None:
            self._laser_widget.move(pos.x() - 16, pos.y() - 16)
        pw = self.pet_window
        pw._ball_target_x = pos.x()
        if abs(pw._px + pw.width() / 2.0 - pos.x()) <= 35.0:
            pw._hop_t = now         # niedlicher Pounce-Hopser
            if not pw._anim_timer.isActive():
                pw._anim_timer.start(16)
            if now - self._last_sound_t > 2.5:
                self._last_sound_t = now
                sound_effects.play_sound(random.choice(["squeak", "meow_purr"]), self.cfg)
                if self.store is not None:
                    try:
                        add_friendship_points(self.store, "laser_pounce")
                    except Exception:
                        pass
