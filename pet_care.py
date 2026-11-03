# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Tamagotchi-Care & Charakter-Freischalt-Baum (Gamification).

Verwaltet Beduerfnisse (Hunger, Laune/Kuscheln) und die stufenweise
Freischaltung aller Charaktere ueber das Freundschaftslevel.
Die Katze kann NIEMALS sterben (unsterblich!), sondern wird bei
Vernachlaessigung hungrig oder traurig (nur Mimik, kein Betteln) und freut sich umso mehr ueber Zuwendung.
"""
from __future__ import annotations

import datetime
import time
from typing import Any, Optional

from fun import LEVEL_THRESHOLDS, add_friendship_points, level_for

# Stufenweise Freischaltung der 17 Charaktere nach Freundschafts-Level (1-8)
UNLOCK_TIERS: dict[int, list[str]] = {
    1: ["cat_mochi", "animal_arctic_fox", "animal_cocoa_bunny"],                              # Start: Kylie, Flocke & Kakao
    2: ["dog_shiba", "animal_bunny"],              # Level 2 (25 FP): Hachi & Mimi (Häschen)
    3: ["cat_luna", "animal_hamster"],             # Level 3 (75 FP): Luna & Hamsti (Goldhamster)
    4: ["dog_balu", "animal_fox"],                 # Level 4 (150 FP): Balu & Kitsune (Rotfuchs)
    5: ["animal_penguin", "animal_panda"],         # Level 5 (300 FP): Pip & Pao (Roter Panda)
    6: ["fantasy_axolotl", "animal_raccoon"],      # Level 6 (500 FP): Lotti & Roki (Waschbär)
    7: ["fantasy_spooky", "animal_frog"],          # Level 7 (800 FP): Spooky & Kero (Laubfrosch)
    8: ["fantasy_drago", "fantasy_byte"],          # Level 8 (1200 FP): Drago & Byte (Cyber-Bot)
}


def get_character_unlock_req(char_id: str) -> tuple[int, int]:
    """Gibt (benoetigtes_level, benoetigte_punkte) fuer einen Charakter zurueck."""
    for lvl, chars in UNLOCK_TIERS.items():
        if char_id in chars:
            pts = LEVEL_THRESHOLDS[lvl - 1] if lvl - 1 < len(LEVEL_THRESHOLDS) else 0
            return lvl, pts
    return 1, 0


def get_unlocked_characters(store=None) -> set[str]:
    """Gibt alle Charaktere zurueck, die gemaess aktuellem Freundschaftslevel freigeschaltet sind."""
    current_lvl = 1
    if store is not None:
        try:
            pts = store.get_friendship_points()
            current_lvl, _ = level_for(pts)
        except Exception:
            current_lvl = 1

    unlocked: set[str] = set()
    for lvl, chars in UNLOCK_TIERS.items():
        if lvl <= current_lvl:
            unlocked.update(chars)
    # Kylie ist immer freigeschaltet
    unlocked.add("cat_mochi")
    return unlocked


def is_character_unlocked(char_id: str, store=None) -> tuple[bool, int, int]:
    """Prueft, ob ein Charakter freigeschaltet ist.
    Gibt (freigeschaltet?, benoetigtes_level, benoetigte_punkte) zurueck.
    """
    req_lvl, req_pts = get_character_unlock_req(char_id)
    if req_lvl == 1 or char_id == "cat_mochi":
        return True, 1, 0

    current_lvl = 1
    if store is not None:
        try:
            pts = store.get_friendship_points()
            current_lvl, _ = level_for(pts)
        except Exception:
            current_lvl = 1

    return current_lvl >= req_lvl, req_lvl, req_pts


# ======================================================================================
#  Tamagotchi Beduerfnisse (Hunger, Laune/Kuscheln)
# ======================================================================================
MIN_STAT = 30           # Unsterblich und nie "verhungert": faellt niemals unter 30 %
OFFLINE_CAP_H = 8.0     # Zeit bei ausgeschaltetem PC zaehlt hoechstens so viele Stunden
LOW_STAT = 40           # darunter: nur Mimik (Ohren, Blick, leerer Napf)


def begin_session(cfg, now: Optional[float] = None) -> None:
    """Beim Start: Offline-Zeit (seit dem letzten Herzschlag `last_seen`) auf OFFLINE_CAP_H deckeln.

    Statt die Werte zu aendern, schiebt das den Zerfalls-Startpunkt `last_updated` nach vorn."""
    now = time.time() if now is None else now
    care = cfg.get("care", {}) if isinstance(cfg.get("care"), dict) else {}
    last_updated = float(care.get("last_updated") or 0.0)
    if not last_updated:
        return
    gap = max(0.0, now - float(care.get("last_seen") or last_updated))     # alte Configs: kein Herzschlag
    forgiven = max(0.0, gap - OFFLINE_CAP_H * 3600.0)
    if forgiven:
        cfg.set("care.last_updated", min(now, last_updated + forgiven))


def flush(cfg) -> None:
    """Herzschlag + gebuendeltes Speichern (Aufruf alle ~60 s und beim Beenden, nie pro Streicheln)."""
    cfg.set("care.last_seen", time.time())
    cfg.save()


def get_care_stats(cfg) -> dict[str, int]:
    """Berechnet aktuelle Beduerfnis-Werte (0-100) unter Beruecksichtigung des Zeitverlaufs."""
    care = cfg.get("care", {}) if isinstance(cfg.get("care"), dict) else {}
    now = time.time()
    if not care.get("last_updated") and hasattr(cfg, "set"):
        cfg.set("care.last_updated", now)       # Startpunkt merken, sonst sinkt Hunger bis zur 1. Fuetterung nie
    last_update = float(care.get("last_updated") or now)
    elapsed_hours = max(0.0, (now - last_update) / 3600.0)

    # Zerfall pro Stunde
    raw_hunger = float(care.get("hunger", 100)) - elapsed_hours * 5.0      # nach ~12h hungrig (< 40%)
    raw_happiness = float(care.get("happiness", 100)) - elapsed_hours * 4.0

    return {
        "hunger": int(max(MIN_STAT, min(100, round(raw_hunger)))),
        "happiness": int(max(MIN_STAT, min(100, round(raw_happiness)))),
    }


def _store_care(cfg, stats: dict[str, int], **extra) -> None:
    """Werte merken (ohne Speichern; das macht flush gebuendelt)."""
    cfg.set("care", {**stats, "last_updated": time.time(), "last_seen": time.time(),
                     "last_fed": float((cfg.get("care") or {}).get("last_fed") or 0.0),
                     "last_hint": str((cfg.get("care") or {}).get("last_hint") or ""), **extra})


def feed_pet(cfg, store=None) -> tuple[dict[str, int], int]:
    """Fuettert die Katze. Fuellt Hunger auf 100 % und vergibt Freundschaftspunkte."""
    stats = get_care_stats(cfg)
    stats["hunger"] = 100
    stats["happiness"] = min(100, stats["happiness"] + 15)
    _store_care(cfg, stats, last_fed=time.time())
    cfg.save()          # Fuettern ist selten -> sofort sichern

    pts = 0
    if store is not None:
        try:
            pts, _, _ = add_friendship_points(store, "treat")
        except Exception:
            pass
    return stats, pts


def pet_pet(cfg, store=None) -> dict[str, int]:
    """Streicheln hebt die Laune sofort an (nur im Speicher, gespeichert wird gebuendelt)."""
    stats = get_care_stats(cfg)
    stats["happiness"] = min(100, stats["happiness"] + 20)
    _store_care(cfg, stats)
    return stats


def gentle_hint(cfg) -> Optional[str]:
    """Hoechstens 1 sanfter Hinweis pro Tag: 'hungry' | 'sad' | None (kein Betteln, kein Wiederholen)."""
    stats = get_care_stats(cfg)
    today = datetime.date.today().isoformat()
    if str(cfg.get("care.last_hint", "")) == today:
        return None
    kind = "hungry" if stats["hunger"] < LOW_STAT else "sad" if stats["happiness"] < LOW_STAT else None
    if kind:
        cfg.set("care.last_hint", today)
    return kind
