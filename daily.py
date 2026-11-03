# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Alltags-Logik: wann darf die Katze eine Frage stellen, wann ist Schlafenszeit."""
from __future__ import annotations

import datetime
from typing import Optional


def should_ask_curious(now: datetime.datetime, stats: dict, cfg: dict) -> bool:
    """Prueft, ob eine Neugier-Frage gestellt werden soll.

    Bedingungen:
    - daily.curious muss True sein; lokale Fragen gehen auch ohne Erinnern.
    - Nicht nachts (zwischen 23:00 und 07:00).
    - Abstand und Tageslimit richten sich nach der gewaehlten Haeufigkeit.
    """
    daily_cfg = cfg.get("daily", {}) if isinstance(cfg.get("daily"), dict) else {}
    if not daily_cfg.get("curious", True):
        return False
    if now.timestamp() < float(daily_cfg.get('interaction_pause_until', 0)):
        return False

    interval, daily_limit = {
        'calm': (5400, 4), 'normal': (2700, 12), 'often': (1200, 24),
    }.get(daily_cfg.get('interaction_frequency', 'normal'), (2700, 12))

    # Nachtruhe
    if now.hour >= 23 or now.hour < 7:
        return False

    today_str = now.strftime("%Y-%m-%d")
    curious_date = stats.get("curious_date", "")
    try:
        count = int(stats.get("curious_count", "0")) if curious_date == today_str else 0
    except ValueError:
        count = 0

    if count >= daily_limit:
        return False

    try:
        last_ts = float(stats.get("curious_last_ts", "0"))
    except ValueError:
        last_ts = 0.0

    if (now.timestamp() - last_ts) < interval:
        return False

    return True


def bedtime_due(now: datetime.datetime, bedtime: str, last_shown: Optional[float] = None) -> tuple[bool, bool]:
    """Prueft, ob die Schlafenszeit-Erinnerung faellig ist.

    Rueckgabe: (is_due, is_second_reminder)
    - Erste Erinnerung: ab bedtime.
    - Zweite Erinnerung: nach mind. 30 Minuten, falls der User weiterarbeitet.
    """
    bedtime = (bedtime or "").strip()
    if not bedtime or ":" not in bedtime:
        return False, False

    try:
        b_hour, b_min = [int(p) for p in bedtime.split(":", 1)]
    except ValueError:
        return False, False

    cur_min = now.hour * 60 + now.minute
    target_min = b_hour * 60 + b_min

    # Gueltiger Schlafenszeit-Bereich: von bedtime bis 04:30 Uhr morgens
    is_in_window = False
    if target_min <= cur_min or now.hour < 5:
        is_in_window = True

    if not is_in_window:
        return False, False

    if last_shown is None or (now.timestamp() - last_shown) > 43200:  # > 12h
        return True, False

    diff = now.timestamp() - last_shown
    if 1800 <= diff <= 5400:  # 30-90 min spaeter
        return True, True

    return False, False
