# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Freies Plaudern: eine einfache Frage/Antwort-Runde mit Gemini - ohne Tools, ohne Agent.

Ohne Key oder offline antwortet die Figur mit einem lieben Standardsatz (nie ein Absturz).
"""
from __future__ import annotations

import random

from PyQt6.QtCore import QThread, pyqtSignal

import gemini

MAX_TURNS = 6          # so viele letzte Wortwechsel gehen als Kontext mit


def build_prompt(text: str, info: dict, user: str, history: list[tuple[str, str]]) -> str:
    name = info.get("name", "Kylie")
    lines = [
        f"Du bist {name}, ein suesser kleiner Desktop-Begleiter ({info.get('species', 'Katze')} {info.get('emoji', '')}) "
        f"auf dem Bildschirm von {user}. {info.get('ai_persona', '')}",
        f"Typischer Laut: {info.get('sound', '')}. Antworte immer in der Stimme deiner Figur, auf Deutsch, "
        "in hoechstens 2 kurzen Saetzen und mit hoechstens einem Emoji. Du kannst nichts am PC steuern - "
        "plaudere nur liebevoll.",
    ]
    for q, a in history[-MAX_TURNS:]:
        lines += [f"{user}: {q}", f"{name}: {a}"]
    lines += [f"{user}: {text}", f"{name}:"]
    return "\n".join(lines)


def offline_reply(info: dict, user: str) -> str:
    pool = list(info.get("pet_sounds") or []) or [f"{info.get('sound', 'Miau~')} \U0001F43E"]
    return random.choice(pool)


class ChatWorker(QThread):
    """Holt die Antwort im Hintergrund; `answered(text, online)` kommt immer an."""

    answered = pyqtSignal(str, bool)

    def __init__(self, text: str, info: dict, user: str, history: list[tuple[str, str]], timeout_s: float = 30.0, use_ai: bool = True):
        super().__init__()
        self._args = (text, info, user, list(history))
        self._timeout = timeout_s
        self._use_ai = use_ai

    def run(self) -> None:
        text, info, user, history = self._args
        try:
            if not self._use_ai or not gemini.has_key():
                raise gemini.LLMError("kein Key")
            reply = gemini.ask(build_prompt(text, info, user, history), timeout_s=self._timeout).strip()
            if reply:
                self.answered.emit(reply, True)
                return
        except Exception:
            pass
        self.answered.emit(offline_reply(info, user), False)


class PromptWorker(QThread):
    """Ein einzelner Gemini-Aufruf im Hintergrund; `answered(text, online)` kommt immer an (offline: '', False)."""

    answered = pyqtSignal(str, bool)

    def __init__(self, prompt: str, timeout_s: float = 30.0):
        super().__init__()
        self._prompt, self._timeout = prompt, timeout_s

    def run(self) -> None:
        try:
            reply = gemini.ask(self._prompt, timeout_s=self._timeout).strip()
            if reply:
                self.answered.emit(reply, True)
                return
        except Exception:
            pass
        self.answered.emit('', False)
