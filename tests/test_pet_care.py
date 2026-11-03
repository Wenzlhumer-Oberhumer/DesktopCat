# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Tests fuer pet_care.py (Tamagotchi-Care & Charakter-Baum)."""
import time
from pathlib import Path
from unittest.mock import MagicMock

from config import Config
import pet_care
from pet_sprites import CHARACTERS


class DummyConfig:
    def __init__(self, data=None):
        self._d = data or {}

    def get(self, key, default=None):
        node = self._d
        for part in key.split("."):
            if not isinstance(node, dict) or part not in node:
                return default
            node = node[part]
        return node

    def set(self, key, val):
        *parts, last = key.split(".")
        node = self._d
        for part in parts:
            node = node.setdefault(part, {})
        node[last] = val

    def save(self):
        pass


def test_unlock_tiers_cover_all_characters():
    all_tier_chars = set()
    for chars in pet_care.UNLOCK_TIERS.values():
        all_tier_chars.update(chars)
    assert all_tier_chars == set(CHARACTERS.keys())
    assert len(all_tier_chars) == 17


def test_kylie_always_unlocked():
    store = MagicMock()
    store.get_friendship_points.return_value = 0
    unlocked, lvl, pts = pet_care.is_character_unlocked("cat_mochi", store)
    assert unlocked is True
    assert lvl == 1
    assert pts == 0


def test_tier_unlock_progression():
    store = MagicMock()
    # 0 FP -> Level 1 -> Kylie und die beiden neuen Kuschelfiguren
    store.get_friendship_points.return_value = 0
    unlocked_chars = pet_care.get_unlocked_characters(store)
    assert unlocked_chars == {"cat_mochi", "animal_arctic_fox", "animal_cocoa_bunny"}

    # 30 FP -> Level 2 -> Kylie + Hachi (dog_shiba) + Mimi (animal_bunny)
    store.get_friendship_points.return_value = 30
    unlocked_chars = pet_care.get_unlocked_characters(store)
    assert "dog_shiba" in unlocked_chars
    assert "animal_bunny" in unlocked_chars
    assert "cat_luna" not in unlocked_chars

    # 1300 FP -> Level 8 -> alle 17 Charaktere freigeschaltet
    store.get_friendship_points.return_value = 1300
    unlocked_chars = pet_care.get_unlocked_characters(store)
    assert len(unlocked_chars) == 17
    assert set(CHARACTERS.keys()) == unlocked_chars


def test_care_stats_immortal_clamped():
    """Werte fallen selbst nach Monaten Abwesenheit nie unter MIN_STAT (30 %)."""
    old_time = time.time() - 3600 * 24 * 30  # 30 Tage her
    cfg = DummyConfig({"care": {"hunger": 100, "happiness": 100, "last_updated": old_time}})
    stats = pet_care.get_care_stats(cfg)
    assert set(stats) == {"hunger", "happiness"}        # keine Hygiene mehr
    assert stats["hunger"] == stats["happiness"] == pet_care.MIN_STAT == 30


def test_offline_time_is_capped_at_eight_hours():
    now = time.time()
    day = 24 * 3600
    # 3 Tage aus (Herzschlag war vor 3 Tagen) -> nur 8 h zaehlen: Hunger 100 - 8*5 = 60
    cfg = DummyConfig({"care": {"hunger": 100, "happiness": 100, "last_updated": now - 3 * day, "last_seen": now - 3 * day}})
    pet_care.begin_session(cfg, now)
    assert pet_care.get_care_stats(cfg)["hunger"] == 60
    # alte Config ohne Herzschlag: gleiche Deckelung
    cfg = DummyConfig({"care": {"hunger": 100, "happiness": 100, "last_updated": now - 3 * day}})
    pet_care.begin_session(cfg, now)
    assert pet_care.get_care_stats(cfg)["hunger"] == 60
    # PC lief durch (frischer Herzschlag): volle 14 h zaehlen, nichts wird erlassen
    cfg = DummyConfig({"care": {"hunger": 100, "happiness": 100, "last_updated": now - 14 * 3600, "last_seen": now - 30}})
    pet_care.begin_session(cfg, now)
    assert pet_care.get_care_stats(cfg)["hunger"] == 30


def test_feed_pet():
    cfg = DummyConfig({"care": {"hunger": 30, "happiness": 40, "last_updated": time.time()}})
    stats, _ = pet_care.feed_pet(cfg)
    assert stats["hunger"] == 100
    assert stats["happiness"] == 55
    assert cfg.get("care")["hunger"] == 100


def test_pet_pet():
    cfg = DummyConfig({"care": {"hunger": 70, "happiness": 50, "last_updated": time.time()}})
    stats = pet_care.pet_pet(cfg)
    assert stats["happiness"] == 70


def test_petting_never_saves_and_flush_bundles():
    class Counting(DummyConfig):
        saves = 0

        def save(self):
            self.saves += 1

    cfg = Counting({"care": {"hunger": 70, "happiness": 50, "last_updated": time.time()}})
    for _ in range(50):                     # Hover-Streicheln
        pet_care.pet_pet(cfg)
    assert cfg.saves == 0
    pet_care.flush(cfg)
    assert cfg.saves == 1 and cfg.get("care.last_seen")


def test_low_values_give_at_most_one_gentle_hint_per_day():
    cfg = DummyConfig({"care": {"hunger": 100, "happiness": 100, "last_updated": time.time() - 3600 * 14}})
    assert pet_care.gentle_hint(cfg) == "hungry"
    assert pet_care.gentle_hint(cfg) is None            # kein Betteln: heute schon erwaehnt
    ok = DummyConfig({"care": {"hunger": 100, "happiness": 100, "last_updated": time.time()}})
    assert pet_care.gentle_hint(ok) is None


def test_chatter_has_no_begging_loop():
    src = (Path(__file__).resolve().parent.parent / "main.py").read_text(encoding="utf-8")
    assert "_last_care_nag" not in src and "hygiene" not in src and "wash" not in src.lower()
