# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Regressionstests fuer die Fehler aus dem Review von v2.3-v3.0 (Flug, Effekte, Sprache, Pflege)."""
import re
import tempfile
from pathlib import Path

from PyQt6.QtGui import QImage, QPainter

import pet_care
from config import Config

_REPO = Path(__file__).resolve().parent.parent




def test_water_and_crumbs_effects_paint_without_error():
    # Bugs: QColor("#hex", alpha) gibt es nicht; Kruemel-Schleife zeichnete nichts und rief restore() 5x
    from pet_sprites import PoseContext, compute_pose, draw_character
    pose = compute_pose(PoseContext(key="idle", t=1.0, age=1.0))
    pose.water = 0.4
    pose.crumbs = 0.3
    img = QImage(160, 160, QImage.Format.Format_ARGB32_Premultiplied)
    p = QPainter(img)
    draw_character(p, pose, "cat_mochi")
    assert p.end()






def test_room_mode_and_home_default_off():
    from config import DEFAULTS
    assert DEFAULTS["pet"]["room_mode"] is False and DEFAULTS["pet"]["is_at_home"] is False
    for f in ("pet_window.py", "main.py", "character_tree_dialog.py"):
        src = (_REPO / f).read_text(encoding="utf-8")
        assert not re.search(r'"pet\.(room_mode|is_at_home)", True\)', src), f


def test_care_decay_starts_on_fresh_install():
    with tempfile.TemporaryDirectory() as td:
        cfg = Config(Path(td) / "c.json")
        pet_care.get_care_stats(cfg)
        assert cfg.get("care.last_updated")
        cfg.set("care.last_updated", cfg.get("care.last_updated") - 10 * 3600)
        assert pet_care.get_care_stats(cfg)["hunger"] < 100


def test_feeding_does_not_award_points_twice():
    src = (_REPO / "main.py").read_text(encoding="utf-8")
    assert "pet_care.feed_pet(self.cfg, store)" not in src and "pet_care.wash_pet(self.cfg, store)" not in src
