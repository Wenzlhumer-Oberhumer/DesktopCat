# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Tests fuer Alltagslogik: Neugier-Fragen und Schlafenszeit."""
from __future__ import annotations

import datetime

from daily import (
    bedtime_due,
    should_ask_curious,
)


def test_should_ask_curious():
    cfg = {"daily": {"curious": True}, "privacy": {"remember": True}}

    # Tag, keine Fragen bisher
    now_day = datetime.datetime(2026, 10, 14, 14, 0, 0)
    stats_empty = {}
    assert should_ask_curious(now_day, stats_empty, cfg) is True

    # Nachts (23:30 oder 04:00) -> nicht fragen
    now_night = datetime.datetime(2026, 10, 14, 23, 30, 0)
    assert should_ask_curious(now_night, stats_empty, cfg) is False
    now_early = datetime.datetime(2026, 10, 14, 4, 0, 0)
    assert should_ask_curious(now_early, stats_empty, cfg) is False

    # Tageslimit fuer die normale Haeufigkeit erreicht
    stats_limit = {"curious_date": "2026-10-14", "curious_count": "12", "curious_last_ts": "0"}
    assert should_ask_curious(now_day, stats_limit, cfg) is False

    # 1 Frage gestellt, aber erst 30 Min her (< 2h)
    stats_recent = {
        "curious_date": "2026-10-14",
        "curious_count": "1",
        "curious_last_ts": str(now_day.timestamp() - 1800),
    }
    assert should_ask_curious(now_day, stats_recent, cfg) is False

    # 1 Frage gestellt, mehr als 2h her -> darf fragen
    stats_ok = {
        "curious_date": "2026-10-14",
        "curious_count": "1",
        "curious_last_ts": str(now_day.timestamp() - 7500),
    }
    assert should_ask_curious(now_day, stats_ok, cfg) is True

    # Schalter deaktiviert
    assert should_ask_curious(now_day, stats_empty, {"daily": {"curious": False}, "privacy": {"remember": True}}) is False
    assert should_ask_curious(now_day, stats_empty, {"daily": {"curious": True}, "privacy": {"remember": False}}) is True










def test_bedtime_due():
    bedtime = "23:00"

    # Noch vor der Zeit (21:00)
    now_early = datetime.datetime(2026, 10, 14, 21, 0, 0)
    assert bedtime_due(now_early, bedtime) == (False, False)

    # Zur Zeit (23:15), noch nie gezeigt
    now_night = datetime.datetime(2026, 10, 14, 23, 15, 0)
    assert bedtime_due(now_night, bedtime, None) == (True, False)

    # Vor 10 Minuten gezeigt (< 30 min) -> nichts
    last_10m = now_night.timestamp() - 600
    assert bedtime_due(now_night, bedtime, last_10m) == (False, False)

    # Vor 40 Minuten gezeigt (30-90 min spaeter) -> zweite Erinnerung
    last_40m = now_night.timestamp() - 2400
    assert bedtime_due(now_night, bedtime, last_40m) == (True, True)

    # Leere Schlafenszeit -> aus
    assert bedtime_due(now_night, "") == (False, False)


