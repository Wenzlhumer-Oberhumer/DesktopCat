# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Config-Migration 4.x -> 5.x: ungueltige Werte bereinigen, altes Lively-Zimmer einmalig zurueckbauen."""
import tempfile
from pathlib import Path
from unittest.mock import patch

import migrate_legacy
from config import Config


def _cfg(td, **values):
    cfg = Config(Path(td) / "config.json")
    for key, value in values.items():
        cfg.set(key.replace("__", "."), value)
    return cfg


def test_unknown_character_worn_and_frequency_are_cleaned():
    with tempfile.TemporaryDirectory() as td:
        cfg = _cfg(td, pet__character="alien_blob", fun__worn="laser_helmet", daily__interaction_frequency="spam")
        migrate_legacy.migrate_config(cfg)
        assert cfg.get("pet.character") == "cat_mochi"
        assert cfg.get("fun.worn") == ""
        assert cfg.get("daily.interaction_frequency") == "calm"


def test_valid_values_and_old_keys_stay_untouched():
    with tempfile.TemporaryDirectory() as td:
        cfg = _cfg(td, pet__character="dog_shiba", fun__worn="cozy_set", daily__interaction_frequency="calm",
                   voice__enabled=True, hotkey="ctrl+alt+p")
        migrate_legacy.migrate_config(cfg)
        assert cfg.get("pet.character") == "dog_shiba"
        assert cfg.get("fun.worn") == "cozy_set"
        assert cfg.get("daily.interaction_frequency") == "calm"
        assert cfg.get("hotkey") == "ctrl+alt+p"        # alte Schluessel bleiben harmlos liegen


def test_active_lively_room_is_restored_once_and_flag_reset():
    with tempfile.TemporaryDirectory() as td:
        cfg = _cfg(td, lively__active=True)
        with patch("migrate_legacy.restore_original_wallpaper") as restore:
            migrate_legacy.migrate_lively(cfg)
            restore.assert_called_once_with(cfg)
            assert cfg.get("lively.active") is False
            migrate_legacy.migrate_lively(cfg)          # zweiter Start: nichts mehr zu tun
            restore.assert_called_once()


def test_inactive_lively_does_nothing_and_errors_never_crash():
    with tempfile.TemporaryDirectory() as td:
        cfg = _cfg(td)
        with patch("migrate_legacy.restore_original_wallpaper") as restore:
            migrate_legacy.migrate_lively(cfg)
            restore.assert_not_called()
        cfg.set("lively.active", True)
        with patch("migrate_legacy.restore_original_wallpaper", side_effect=RuntimeError("boom")):
            migrate_legacy.migrate_lively(cfg)          # darf nicht werfen
