# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Tests fuer Phase 1: Name 'Desktop Cat', Kylie und Namensreaktion."""
import json
import tempfile
from pathlib import Path

from config import Config
from pet_sprites import CHARACTERS


def test_character_name_is_kylie():
    assert CHARACTERS["cat_mochi"]["name"] == "Kylie"
















def test_config_migration_mochi_to_kylie():
    with tempfile.TemporaryDirectory() as td:
        cfg_file = Path(td) / "config.json"
        # Alte v2.1-Config mit Mochi als Name
        old_cfg = {
            "pet": {"name": "Mochi", "character": "cat_mochi"},
            "first_run_done": True,
        }
        cfg_file.write_text(json.dumps(old_cfg), encoding="utf-8")

        cfg = Config(cfg_file)
        assert cfg.get("pet.name") == "Kylie"

        # Sicherstellen, dass die Migration auf Platte gespeichert wurde
        with open(cfg_file, "r", encoding="utf-8") as fh:
            saved = json.load(fh)
        assert saved["pet"]["name"] == "Kylie"


def test_config_custom_name_not_overwritten():
    with tempfile.TemporaryDirectory() as td:
        cfg_file = Path(td) / "config.json"
        custom_cfg = {
            "pet": {"name": "Sammy", "character": "cat_mochi"},
        }
        cfg_file.write_text(json.dumps(custom_cfg), encoding="utf-8")

        cfg = Config(cfg_file)
        assert cfg.get("pet.name") == "Sammy"
