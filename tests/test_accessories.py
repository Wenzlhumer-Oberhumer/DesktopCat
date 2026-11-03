# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Unit-Tests fuer Phase 4 (Accessoires, Anker, Wetter, Saison, PC-Fieber und Fliegen)."""
from __future__ import annotations

import datetime
from pathlib import Path

from PyQt6.QtGui import QImage, QPainter
from PyQt6.QtWidgets import QApplication

from accessories import (
    ACC_ALLOW,
    ACCESSORY_NAMES,
    allowed_accessories,
    calculate_cpu_percent,
    fly_position,
    seasonal_accessory,
    weather_accessories,
    weather_accessory,
)
from pet_sprites import (
    BASE,
    CHARACTERS,
    PAD,
    PoseContext,
    compute_pose,
    draw_character,
)
from pet_window import PetState, PetWindow


def _ensure_app():
    return QApplication.instance() or QApplication([])


SIDE = int(BASE + 2 * PAD)      # 208: Zeichenflaeche + transparenter Rand
_CAT_HEADS = ("cat_mochi", "cat_luna", "dog_shiba", "dog_balu", "fantasy_drago", "fantasy_byte",
              "fantasy_axolotl", "animal_penguin")      # Figuren mit gedrehtem Kopf (Kopfmitte 80,76 / Drehpunkt 80,113)


def _render(char_id, accs, key="idle", t=0.5, flip=False, pose_hook=None):
    """Rendert wie das Fenster (PAD-Rand, optional gespiegelt); gibt (Bild, Pose) zurueck."""
    img = QImage(SIDE, SIDE, QImage.Format.Format_ARGB32_Premultiplied)
    img.fill(0)
    p = QPainter(img)
    try:
        p.translate(PAD, PAD)
        if flip:
            p.translate(BASE, 0)
            p.scale(-1, 1)
        pose = compute_pose(PoseContext(key=key, t=t, age=t))
        pose.accessories = tuple(accs)
        if pose_hook:
            pose_hook(pose)
        draw_character(p, pose, char_id)
    finally:
        p.end()
    return img, pose


def _edge_alpha(img, margin=2):
    """Hoechstes Alpha in den aeussersten `margin` Pixeln (muss 0 sein: nichts stoesst an die Fensterkante)."""
    worst = 0
    for i in range(SIDE):
        for k in range(margin):
            for x, y in ((i, k), (i, SIDE - 1 - k), (k, i), (SIDE - 1 - k, i)):
                worst = max(worst, img.pixelColor(x, y).alpha())
    return worst


def test_every_character_draws_every_allowed_accessory_inside_the_window():
    """Smoke/Golden: Figur x erlaubtes Accessoire x Pose rendert ohne Exception, aendert das Bild, nichts am Rand."""
    _ensure_app()
    for char_id in CHARACTERS:
        plain = _render(char_id, ())[0]
        for acc in allowed_accessories(char_id):
            for key in ("idle", "sleep", "dance"):
                img, _ = _render(char_id, (acc,), key)
                assert _edge_alpha(img) == 0, (char_id, acc, key)
                if key == "idle":
                    assert img != plain, f"{char_id}/{acc} ist unsichtbar"
        # Alles Erlaubte gleichzeitig (Slot-Filterung, feste Zeichenreihenfolge)
        img, _ = _render(char_id, allowed_accessories(char_id), "idle")
        assert _edge_alpha(img) == 0, (char_id, "alles")


def test_disallowed_accessories_are_ignored():
    _ensure_app()
    for char_id in CHARACTERS:
        plain, _ = _render(char_id, ())
        for acc in set(ACCESSORY_NAMES) - set(allowed_accessories(char_id)):
            assert _render(char_id, (acc,))[0] == plain, (char_id, acc)


def test_allowed_accessories_matrix_is_consistent():
    assert len(ACCESSORY_NAMES) == len(set(ACCESSORY_NAMES))           # earmuffs nicht doppelt
    assert set(ACC_ALLOW) == set(CHARACTERS)
    for char_id in CHARACTERS:
        allowed = allowed_accessories(char_id)
        assert set(allowed) <= set(ACCESSORY_NAMES) and "cloud" in allowed
        assert allowed == tuple(a for a in ACCESSORY_NAMES if a in ACC_ALLOW[char_id])
    assert allowed_accessories("unbekannt") == allowed_accessories("cat_mochi")
    assert not {"party_hat", "wizard_hat"} & set(allowed_accessories("fantasy_spooky"))   # eigener Hut
    assert "nightcap" not in allowed_accessories("fantasy_drago")                         # Hoerner
    assert "scarf" not in allowed_accessories("fantasy_byte")                             # Hals = Gelenk
    for acc in ("flower_crown", "headphones", "tail_bow", "bell_collar", "mini_backpack",
                "strawberry_hat", "heart_glasses", "bat_wings", "teacup", "wizard_hat"):
        assert acc in ACCESSORY_NAMES and acc in allowed_accessories("cat_mochi")


def test_single_head_slot_priority():
    import accessories
    import pet_sprites
    assert pet_sprites.HEAD_SLOT_PRIORITY is accessories.HEAD_SLOT_PRIORITY


def test_tail_bow_allowed_exactly_for_figures_with_tail_path():
    _ensure_app()
    for char_id in CHARACTERS:
        _, pose = _render(char_id, ())
        assert (pose.tail_path is not None) == ("tail_bow" in allowed_accessories(char_id)), char_id


def test_head_xform_follows_each_figures_real_head():
    """Rig: Ruhe-Weltkoordinaten -> aktueller Kopf (verschoben; nur wo gezeichnet auch gedreht)."""
    _ensure_app()
    import pet_sprites
    from PyQt6.QtCore import QPointF

    def hook(p):
        p.head_dx, p.head_dy = 3.0, 2.0

    for char_id in CHARACTERS:
        _, pose = _render(char_id, (), pose_hook=hook)
        assert pose.head_xform is not None, char_id
        ref = QPointF(80, 113) if char_id in _CAT_HEADS else QPointF(80, 76)
        pt = pose.head_xform.map(ref)
        pt = (pt.x() - PAD, pt.y() - PAD)
        hx, hy = (0.0, 0.0) if char_id == "animal_hamster" else (3.0, 2.0)    # Ball ohne eigene Kopfbewegung
        float_y = pet_sprites._spooky_float(pose) if char_id == "fantasy_spooky" else 0.0
        py = pose.pivot[1]
        want = (pose.dx + 80 + hx * pose.sx, pose.dy + float_y + py + (ref.y() + hy - py) * pose.sy)
        assert abs(pt[0] - want[0]) < 0.6 and abs(pt[1] - want[1]) < 0.6, (char_id, pt, want)


def test_head_xform_rotates_with_the_cat_head():
    _ensure_app()
    from PyQt6.QtCore import QPointF

    def hook(p):
        p.head_rot = 10.0

    _, pose = _render("cat_mochi", (), pose_hook=hook)
    top = pose.head_xform.map(QPointF(80, 48))      # Kopfspitze kippt mit
    assert abs(top.x() - 80) > 3.0


def test_text_accessories_stay_readable_when_mirrored():
    """new_year: aktuelles Jahr; gespiegelt werden die Haelften getauscht (Glyphen werden zurueckgespiegelt)."""
    _ensure_app()
    import pet_sprites
    year = str(datetime.date.today().year)
    seen = []
    orig = pet_sprites._draw_text_upright
    pet_sprites._draw_text_upright = lambda p, rect, text, flags=None: seen.append(text)
    try:
        _render("cat_mochi", ("new_year",))
        assert seen == [year[:2], year[2:]]
        seen.clear()
        _render("cat_mochi", ("new_year",), flip=True)
        assert seen == [year[2:], year[:2]]
    finally:
        pet_sprites._draw_text_upright = orig


def test_seasonal_accessory():
    """Saisonale Zubehoer-Erkennung fuer bestimmte Kalendertage."""
    assert seasonal_accessory(datetime.date(2026, 10, 20)) == "pumpkin_hat"
    assert seasonal_accessory(datetime.date(2026, 10, 31)) == "pumpkin_hat"
    assert seasonal_accessory(datetime.date(2026, 12, 24)) == "santa_hat"
    assert seasonal_accessory(datetime.date(2026, 12, 6)) == "santa_hat"
    assert seasonal_accessory(datetime.date(2026, 12, 31)) == "new_year"
    assert seasonal_accessory(datetime.date(2026, 1, 1)) == "new_year"
    assert seasonal_accessory(datetime.date(2026, 7, 15)) is None
    assert seasonal_accessory(datetime.date(2026, 4, 1)) is None


def test_weather_accessory():
    """Wetter-Zubehoer fuer Regen, Schnee, Hitze, Kaelte und mildes Wetter."""
    # Regen
    assert weather_accessory(14.0, "Leichter Regen") == "umbrella"
    assert weather_accessory(18.0, "Regenschauer mit Gewitter") == "umbrella"
    # Schnee
    assert weather_accessory(-1.0, "Schneefall") == "beanie"
    # Hitze
    assert weather_accessory(29.0, "Sonnig") == "sunglasses"
    # Kaelte ohne Schnee
    assert weather_accessory(1.0, "Klar") == "scarf"
    # Mild
    assert weather_accessory(19.0, "Heiter") is None

    # Mehrere Accessoires
    snow_accs = weather_accessories(-2.0, "Dichter Schneefall")
    assert "scarf" in snow_accs
    assert "beanie" in snow_accs

    rain_accs = weather_accessories(12.0, "Regen")
    assert rain_accs == ["umbrella"]


def test_cpu_calculation():
    """CPU-Lastberechnung aus zwei Messungen (GetSystemTimes)."""
    # 90 % Last: 100 Idle von 1000 Gesamtzeit
    t1 = (1000, 2000, 1000)
    t2 = (1100, 2500, 1500)
    assert calculate_cpu_percent(t1, t2) == 90.0

    # 0 % Last: 1000 Idle von 1000 Gesamtzeit
    t3 = (1000, 1000, 0)
    t4 = (2000, 2000, 0)
    assert calculate_cpu_percent(t3, t4) == 0.0

    # 100 % Last: 0 Idle von 1000 Gesamtzeit
    t5 = (1000, 1000, 1000)
    t6 = (1000, 1500, 1500)
    assert calculate_cpu_percent(t5, t6) == 100.0


def test_fly_position_within_screen():
    """fly_position muss die Figur neben dem Ziel platzieren und im Bildschirm halten."""
    screen = (0.0, 0.0, 1920.0, 1080.0)
    pet_size = (160.0, 160.0)

    # Ziel in der Bildschirmmitte (960, 540) -> rechts daneben (960 + 24 = 984)
    fx, fy = fly_position((960.0, 540.0), pet_size, screen)
    assert fx >= 960.0
    assert fx + 160.0 <= 1920.0
    assert 0.0 <= fy <= 1080.0 - 160.0

    # Ziel am rechten Rand (1900, 500) -> links neben das Ziel
    fx2, fy2 = fly_position((1900.0, 500.0), pet_size, screen)
    assert fx2 + 160.0 <= 1920.0
    assert fx2 < 1900.0

    # Ziel oben links (-50, -50) geklemmt
    fx3, fy3 = fly_position((-50.0, -50.0), pet_size, screen)
    assert fx3 >= 0.0
    assert fy3 >= 0.0


class _FakeConfig:
    def __init__(self):
        self._d = {"pet": {"scale": 1.0, "speed": 90, "character": "cat_mochi"}, "animations": {}}
    def get(self, k, default=None):
        return self._d.get(k, default)
    def set(self, k, v):
        self._d[k] = v
    def save(self):
        pass


def test_pet_window_accessory_and_flying():
    """PetWindow Methoden fuer Accessoires, Fliegen und Landen."""
    _ensure_app()
    cfg = _FakeConfig()
    win = PetWindow(cfg, Path("."))

    # Accessoires setzen und entfernen
    win.set_accessory("party_hat", True)
    assert "party_hat" in win._accessories
    win.set_accessory("party_hat", False)
    assert "party_hat" not in win._accessories

    # Temporaeres Accessoire
    win.set_accessory("fan", True, until=1.0) # laengst abgelaufen
    pose = win._build_pose(now=2.0)
    assert "fan" not in win._accessories
    assert "fan" not in pose.accessories

    # fly_to
    win.fly_to(500, 300)
    assert win.state == PetState.FLY
    assert "cloud" in win._accessories
    assert win._fly_target is not None

    # land
    win.land()
    assert win.state in (PetState.FALLING, PetState.IDLE)
    assert "cloud" not in win._accessories
    assert win._fly_target is None
