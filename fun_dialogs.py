# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Freundschafts-Fenster: Level, Punkte, Belohnungen."""
from __future__ import annotations

from typing import Optional

from PyQt6.QtCore import Qt, QTimer, pyqtSignal
from PyQt6.QtWidgets import (
    QDialog, QGroupBox, QHBoxLayout, QLabel, QProgressBar, QPushButton, QVBoxLayout, QWidget,
)

from fun import LEVEL_THRESHOLDS, get_level_name, get_level_reward, level_for
import i18n
from i18n import tr
from settings_dialog import STYLE


# ======================================================================================
#  1. Freundschafts-Dialog
# ======================================================================================
class FriendshipDialog(QDialog):
    """Live friendship progress without rebuilding controls or losing keyboard focus."""

    accessory_changed = pyqtSignal(str)

    def __init__(self, store, cfg, char_info: dict, parent: Optional[QWidget] = None):
        super().__init__(parent)
        self.store, self.cfg, self.char_info = store, cfg, char_info
        self.setWindowTitle(tr('friendship.title', name=char_info.get('name', 'Kylie')))
        self.setFixedSize(480, 560)
        self.setStyleSheet(STYLE + 'QGroupBox{color:#DCE0E7;} '
                          'QProgressBar{background:#25282f;border:1px solid #858a96;border-radius:5px;} '
                          'QProgressBar::chunk{background:#ff8fb1;border-radius:4px;}')
        self._last_progress = None
        self.reward_buttons = {}
        self._reward_labels = {}
        self._reward_locks = {}
        layout = QVBoxLayout(self)
        layout.setContentsMargins(20,20,20,20)
        layout.setSpacing(14)
        header = QHBoxLayout()
        avatar = QLabel(char_info.get('emoji', '🐱'))
        avatar.setStyleSheet('font-size:40px;')
        header.addWidget(avatar)
        labels = QVBoxLayout()
        title = QLabel(tr('friendship.header', name=char_info.get('name', 'Kylie')))
        title.setObjectName('title')
        labels.addWidget(title)
        self.level_label = QLabel()
        labels.addWidget(self.level_label)
        header.addLayout(labels, 1)
        layout.addLayout(header)
        progress_box = QGroupBox(tr('friendship.progress_title'))
        progress_layout = QVBoxLayout(progress_box)
        self.bar = QProgressBar()
        self.bar.setRange(0,100)
        self.bar.setFixedHeight(18)
        self.bar.setTextVisible(False)
        progress_layout.addWidget(self.bar)
        self.points_label = QLabel()
        self.points_label.setWordWrap(True)
        self.points_label.setStyleSheet('color:#AEB3BE;font-size:9pt;')
        progress_layout.addWidget(self.points_label)
        layout.addWidget(progress_box)
        rewards = QGroupBox(tr('friendship.rewards_box').replace('&','&&'))
        rows = QVBoxLayout(rewards)
        rows.setSpacing(8)
        for level in range(2,9):
            row = QHBoxLayout()
            label = QLabel()
            row.addWidget(label,1)
            lock = QLabel(tr('friendship.unlock_at', pts=LEVEL_THRESHOLDS[level-1]))
            lock.setStyleSheet('color:#AEB3BE;font-size:9pt;')
            row.addWidget(lock)
            button = QPushButton()
            button.setFixedWidth(90)
            button.setCursor(Qt.CursorShape.PointingHandCursor)
            _, key = get_level_reward(level)
            button.clicked.connect(lambda checked=False, k=key: self._set_worn('' if self.cfg.get('fun.worn','') == k else k))
            row.addWidget(button)
            rows.addLayout(row)
            self.reward_buttons[level] = button
            self._reward_labels[level] = label
            self._reward_locks[level] = lock
        layout.addWidget(rewards,1)
        close = QPushButton(tr('common.close'))
        close.setObjectName('primary')
        close.setFixedHeight(34)
        close.clicked.connect(self.accept)
        layout.addWidget(close)
        self.refresh_timer = QTimer(self)
        self.refresh_timer.setInterval(500)
        self.refresh_timer.timeout.connect(self.refresh_progress)
        self.refresh_progress()

    def refresh_progress(self):
        try:
            points = self.store.get_friendship_points() if self.store else 0
        except Exception:
            return  # Retain the last good snapshot during a temporary database error.
        worn = str(self.cfg.get('fun.worn','')).strip()
        snapshot = (points, worn, i18n.lang())
        if snapshot == self._last_progress:
            return
        level, progress = level_for(points)
        self.level_label.setText(tr('friendship.level_header', lvl=level, title=get_level_name(level)))
        self.bar.setValue(int(progress*100))
        if level < len(LEVEL_THRESHOLDS):
            next_points = LEVEL_THRESHOLDS[level]
            self.points_label.setText(tr('friendship.points_info', pts=points, next_pts=next_points,
                pct=int(progress*100), remain=next_points-points, next_lvl=level+1))
        else:
            self.points_label.setText(tr('friendship.max_level', pts=points))
        for required, button in self.reward_buttons.items():
            title, key = get_level_reward(required)
            unlocked = level >= required
            self._reward_labels[required].setText(f"{'✨' if unlocked else '🔒'} Level {required}: <b>{title}</b>")
            self._reward_locks[required].setVisible(not unlocked)
            button.setVisible(unlocked and bool(key))
            button.setEnabled(unlocked)
            button.setText(tr('friendship.unequip' if worn == key else 'friendship.equip'))
        self._last_progress = snapshot

    def showEvent(self, event):
        self.refresh_progress()
        self.refresh_timer.start()
        super().showEvent(event)

    def hideEvent(self, event):
        self.refresh_timer.stop()
        super().hideEvent(event)

    def _set_worn(self, key: str) -> None:
        self.cfg.set('fun.worn', key)
        self.cfg.save()
        self.accessory_changed.emit(key)
        self.accept()
