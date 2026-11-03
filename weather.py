# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Aktuelles Wetter von wttr.in - nur fuer die automatischen Wetter-Outfits."""
from __future__ import annotations

import re
from typing import Optional

import requests


def fetch_weather(city: str = "") -> Optional[dict]:
    """{'temp_c': float|None, 'desc': str} oder None, wenn offline. Leere Stadt = Ortung per IP."""
    city = (city or "").strip()
    first = re.split(r"\s*[-/,(]\s*", city)[0].strip() if city else ""   # "Ort - Bezirk - Land" kennt wttr.in nicht
    for candidate in dict.fromkeys([city, first, ""]):
        try:
            resp = requests.get(f"https://wttr.in/{requests.utils.quote(candidate)}",
                                params={"format": "j1", "lang": "de"},
                                headers={"User-Agent": "curl/8.0", "Accept": "application/json"}, timeout=6)
            resp.raise_for_status()
            cur = resp.json()["current_condition"][0]
            desc = (cur.get("lang_de") or cur.get("weatherDesc") or [{}])[0].get("value", "")
            try:
                temp = float(cur.get("temp_C"))
            except (TypeError, ValueError):
                temp = None
            return {"temp_c": temp, "desc": desc}
        except (requests.RequestException, ValueError, KeyError, IndexError):
            continue
    return None
