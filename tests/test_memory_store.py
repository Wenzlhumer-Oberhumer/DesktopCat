# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Tests fuer MemoryStore, Chat-Speicherung, Fakten und Datenschutz."""
from __future__ import annotations

import tempfile
from pathlib import Path
from unittest.mock import patch

from memory_store import MemoryStore


def test_add_message_and_30min_split():
    with tempfile.TemporaryDirectory() as tmpdir:
        db_path = Path(tmpdir) / "test.db"
        store = MemoryStore(db_path)

        t0 = 100000.0
        with patch("time.time", return_value=t0):
            store.add_message("user", "Hallo Kylie, wie geht es dir?", "cat_mochi")
            store.add_message("assistant", "Mir geht es super!", "cat_mochi")

        convs = store.conversations()
        assert len(convs) == 1
        assert convs[0]["title"] == "Hallo Kylie, wie geht es dir?"[:40]
        assert convs[0]["msg_count"] == 2

        # 10 Minuten spaeter -> selbes Gespraech
        with patch("time.time", return_value=t0 + 600):
            store.add_message("user", "Noch eine Frage...", "cat_mochi")

        convs = store.conversations()
        assert len(convs) == 1
        assert convs[0]["msg_count"] == 3

        # 35 Minuten nach der letzten Nachricht -> neues Gespraech
        with patch("time.time", return_value=t0 + 600 + 2100):
            store.add_message("user", "Ein neues Thema heute", "cat_mochi")

        convs = store.conversations()
        assert len(convs) == 2
        # Neuestes zuerst
        assert convs[0]["title"] == "Ein neues Thema heute"
        assert convs[0]["msg_count"] == 1
        assert convs[1]["msg_count"] == 3


def test_conversation_search():
    with tempfile.TemporaryDirectory() as tmpdir:
        db_path = Path(tmpdir) / "test.db"
        store = MemoryStore(db_path)

        store.add_message("user", "Koche Rezept für Pfannkuchen", "cat_mochi")
        store.add_message("assistant", "Pfannkuchen sind lecker!", "cat_mochi")

        # Suche nach Titel/Inhalt
        assert len(store.conversations("Pfannkuchen")) == 1
        assert len(store.conversations("rezept")) == 1
        assert len(store.conversations("Spaghetti")) == 0


def test_relevant_snippets():
    with tempfile.TemporaryDirectory() as tmpdir:
        db_path = Path(tmpdir) / "test.db"
        store = MemoryStore(db_path)

        t0 = 100000.0
        # Altes Gespraech
        with patch("time.time", return_value=t0):
            store.add_message("user", "Ich programmiere gerade fleißig in Python und mag Algorithmen", "cat_mochi")
            store.add_message("assistant", "Python ist wunderbar!", "cat_mochi")

        # Neues Gespraech (mehr als 30 Min spaeter)
        with patch("time.time", return_value=t0 + 5000):
            store.add_message("user", "Hilfe bei etwas anderem", "cat_mochi")

            # Suche nach 'Python' und 'Algorithmen'
            snippets = store.relevant_snippets("Kannst du mir bei Python und Algorithmen helfen?", limit=3)
            assert len(snippets) > 0
            assert any("Python" in s for s in snippets)

            # Aktuelles Gespraech darf NICHT in Snippets auftauchen
            snippets_current = store.relevant_snippets("Hilfe bei etwas anderem", limit=3)
            assert len(snippets_current) == 0


def test_facts_crud_and_forget_matching():
    with tempfile.TemporaryDirectory() as tmpdir:
        db_path = Path(tmpdir) / "test.db"
        store = MemoryStore(db_path)

        fid1 = store.add_fact("Trinkt gerne Espresso ohne Zucker")
        fid2 = store.add_fact("Geburtstag am 15. August", due_date="2026-08-15", kind="date")

        facts = store.facts()
        assert len(facts) == 2
        assert facts[0]["id"] == fid2  # Neueste zuerst
        assert facts[1]["id"] == fid1

        # forget_matching
        deleted = store.forget_matching("espresso")
        assert deleted == 1
        assert len(store.facts()) == 1

        # delete_fact
        store.delete_fact(fid2)
        assert len(store.facts()) == 0


def test_wipe_everything():
    with tempfile.TemporaryDirectory() as tmpdir:
        db_path = Path(tmpdir) / "test.db"
        store = MemoryStore(db_path)

        store.add_message("user", "Hallo", "cat_mochi")
        store.add_fact("Fakt 1")
        store.set_stat("level", "3")

        assert len(store.conversations()) == 1
        assert len(store.facts()) == 1
        assert store.get_stat("level") == "3"

        store.wipe_everything()

        assert len(store.conversations()) == 0
        assert len(store.facts()) == 0
        assert store.get_stat("level") is None


def test_export_text():
    with tempfile.TemporaryDirectory() as tmpdir:
        db_path = Path(tmpdir) / "test.db"
        store = MemoryStore(db_path)

        store.add_message("user", "Testnachricht für Export", "cat_mochi")
        store.add_fact("Liebt Katzenminze")

        export_file = Path(tmpdir) / "export.txt"
        store.export_text(export_file)

        assert export_file.exists()
        content = export_file.read_text(encoding="utf-8")
        assert "Testnachricht für Export" in content
        assert "Liebt Katzenminze" in content
        assert "Desktop Cat - Exportierte Daten" in content






def test_stats_get_and_set():
    with tempfile.TemporaryDirectory() as tmpdir:
        db_path = Path(tmpdir) / "test.db"
        store = MemoryStore(db_path)

        assert store.get_stat("focus_minutes", default="0") == "0"
        store.set_stat("focus_minutes", "25")
        assert store.get_stat("focus_minutes") == "25"
        store.set_stat("focus_minutes", "50")
        assert store.get_stat("focus_minutes") == "50"





def test_facts_are_capped_and_oldest_fall_out():
    import tempfile
    from pathlib import Path
    from memory_store import MAX_FACTS, MemoryStore
    with tempfile.TemporaryDirectory() as td:
        store = MemoryStore(Path(td) / "memory.db")
        for i in range(MAX_FACTS + 5):
            store.add_fact(f"Fakt {i}")
        texts = [f["text"] for f in store.facts()]
        assert len(texts) == MAX_FACTS
        assert texts[0] == f"Fakt {MAX_FACTS + 4}" and "Fakt 0" not in texts and "Fakt 4" not in texts
