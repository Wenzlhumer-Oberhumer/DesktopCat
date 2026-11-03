# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Tests fuer das (gekuerzte) Onboarding: Ablauf-Logik, Textbereinigung, Daten loeschen."""
import tempfile
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import MagicMock, patch

from config import Config
from onboarding import OnboardingFlow, OnboardingReactionWorker, clean_free_text


def test_clean_free_text():
    assert clean_free_text("") == ""
    assert clean_free_text("   ") == ""
    assert clean_free_text("Hallo\nWelt\r\nTest", max_len=60) == "Hallo Welt Test"
    assert clean_free_text("A" * 100, max_len=40) == "A" * 40
    assert clean_free_text("   Mehrere   Leerzeichen   ") == "Mehrere Leerzeichen"


def test_onboarding_flow_sequence():
    with tempfile.TemporaryDirectory() as td:
        cfg = Config(Path(td) / "config.json")

        # Flow ohne Key (Key-Schritt soll nicht uebersprungen werden)
        flow = OnboardingFlow(cfg, has_key_fn=lambda: False)
        assert flow.current_step() == 2          # Sprache kommt zuerst
        assert flow.position() == (1, 7)
        assert not flow.is_done()

        assert flow.submit_answer("English 🇬🇧")
        assert flow.current_step() == 1
        assert cfg.get("language") == "en"

        assert flow.submit_answer("Klar! 😺")
        assert flow.current_step() == 3

        # Schritt 3: Name (Pflichtfeld)
        assert not flow.submit_answer("")  # leere Eingabe darf nicht weitergehen
        assert not flow.can_skip()
        assert not flow.skip_current_step()
        assert flow.submit_answer("Alex")
        assert flow.current_step() == 4
        assert cfg.get("profile.name") == "Alex"

        # Schritt 4: Anrede
        assert flow.can_skip()
        assert flow.submit_answer("Chief")
        assert flow.current_step() == 12
        assert cfg.get("pet.user_name") == "Chief"

        # Schritt 12: Figur
        assert flow.submit_answer("cat_luna")
        assert flow.current_step() == 11
        assert cfg.get("pet.character") == "cat_luna"

        # Schritt 11: Key
        assert flow.submit_answer("AIzaSyTest")
        assert flow.current_step() == 15
        assert flow.position() == (7, 7)

        # Schritt 15: Fertig
        assert flow.submit_answer("Los")
        assert flow.is_done()
        assert cfg.get("onboarding_done") is True


def test_onboarding_flow_skip_key_if_has_key():
    with tempfile.TemporaryDirectory() as td:
        cfg = Config(Path(td) / "config.json")
        flow = OnboardingFlow(cfg, has_key_fn=lambda: True)
        flow.step = 12
        flow.submit_answer("cat_mochi")
        # Key schon da -> direkt zum Abschluss
        assert flow.current_step() == 15


def test_onboarding_flow_update_prefill():
    with tempfile.TemporaryDirectory() as td:
        cfg = Config(Path(td) / "config.json")
        cfg.set("profile.name", "Florian")
        cfg.set("pet.user_name", "Flo")
        cfg.set("pet.character", "dog_shiba")
        cfg.save()

        flow = OnboardingFlow(cfg, is_update=True)
        assert flow.answers.get("name") == "Florian"
        assert flow.answers.get("user_name") == "Flo"
        assert flow.answers.get("character") == "dog_shiba"


def test_onboarding_flow_skip_later():
    with tempfile.TemporaryDirectory() as td:
        cfg = Config(Path(td) / "config.json")
        flow = OnboardingFlow(cfg)
        assert cfg.get("onboarding_skips", 0) == 0

        flow.skip_later()
        assert cfg.get("onboarding_skips") == 1
        flow.skip_later()
        assert cfg.get("onboarding_skips") == 2


def test_data_wipe_resets_profile_and_onboarding():
    """'Meine Daten loeschen' setzt Profil und Onboarding-Status in der laufenden Config zurueck."""
    from main import Buddy
    with tempfile.TemporaryDirectory() as td:
        cfg = Config(Path(td) / "config.json")
        cfg.set("profile.name", "Florian")
        cfg.set("profile.tone", "frech")
        cfg.set("onboarding_done", True)
        cfg.save()
        buddy = SimpleNamespace(yarn=MagicMock(), _dismiss_interaction=MagicMock(), _chat_history=[("a", "b")],
                                cfg=cfg, pet=MagicMock())
        Buddy._on_data_wiped(buddy)
        cfg.load()
        assert cfg.get("profile.name") == ""
        assert cfg.get("profile.tone") == ""
        assert cfg.get("onboarding_done") is False
        assert buddy._chat_history == []


def test_gemini_reaction_worker_fallback():
    from onboarding import FALLBACK_REACTIONS_DE, FALLBACK_REACTIONS_EN
    worker = OnboardingReactionWorker("cat_mochi", "Name: Flo", "Hobby?", "Gitarre", "de")
    replies = []
    worker.reaction_ready.connect(replies.append)

    with patch("gemini.ask", side_effect=Exception("Timeout / Offline")):
        worker.run()

    assert len(replies) == 1
    assert replies[0] in FALLBACK_REACTIONS_DE or replies[0] in FALLBACK_REACTIONS_EN
