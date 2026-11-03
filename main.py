# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Einstiegspunkt: baut Katze, Sprechblase, Eingabeleiste und Tray-Icon zusammen."""
from __future__ import annotations

import ctypes
import ctypes.wintypes
import datetime
import os
import random
import sys
import time
import traceback
from pathlib import Path
from typing import Optional

from paths import APP_DIR, DATA_DIR, FROZEN, set_autostart
from updater import CheckUpdateWorker, DownloadUpdateWorker, launch_installer
from version import __version__
import i18n
from i18n import tr


# Sicherstellen, dass Module aus APP_DIR importiert werden koennen, auch nach os.chdir(DATA_DIR)
if str(APP_DIR) not in sys.path:
    sys.path.insert(0, str(APP_DIR))

_is_test_mode = bool(
    os.environ.get("DESKTOPCAT_TEST")
    or os.environ.get("QT_QPA_PLATFORM") == "offscreen"
    or os.environ.get("PYTEST_CURRENT_TEST")
    or "unittest" in sys.modules
    or "pytest" in sys.modules
    or any("test" in arg.lower() for arg in sys.argv)
)

if not _is_test_mode:
    os.chdir(DATA_DIR)

# Unter pythonw.exe gibt es keine Konsole -> stdout/stderr in Logdatei umleiten
# Logdatei bei > 2 MB beim Start nach buddy.log.1 rotieren (nur im normalen Betrieb, nie in Tests)
if not _is_test_mode and not os.environ.get("DESKTOPCAT_NO_LOG"):
    log_path = DATA_DIR / "buddy.log"
    try:
        if log_path.exists() and log_path.stat().st_size > 2 * 1024 * 1024:
            backup = DATA_DIR / "buddy.log.1"
            if backup.exists():
                backup.unlink()
            log_path.rename(backup)
    except Exception:
        pass

    class _TeeStream:
        """Schreibt Ausgaben sowohl in die Konsole (falls vorhanden) als auch in buddy.log."""

        def __init__(self, console_stream, log_file):
            self._console = console_stream
            self._file = log_file

        def write(self, data):
            if self._console:
                try:
                    self._console.write(data)
                except Exception:
                    pass
            if self._file:
                try:
                    self._file.write(data)
                except Exception:
                    pass

        def flush(self):
            if self._console:
                try:
                    self._console.flush()
                except Exception:
                    pass
            if self._file:
                try:
                    self._file.flush()
                except Exception:
                    pass

    try:
        _log_file = open(log_path, "a", encoding="utf-8", buffering=1)
        sys.stdout = _TeeStream(sys.stdout, _log_file)
        sys.stderr = _TeeStream(sys.stderr, _log_file)
    except Exception:
        pass


import gemini
from PyQt6.QtCore import QObject, QStandardPaths, QThread, QTimer, pyqtSignal
from PyQt6.QtGui import QAction, QGuiApplication, QIcon
from PyQt6.QtWidgets import QApplication, QMenu, QSystemTrayIcon

import chat
from config import Config
from pet_sprites import render_icon
try:
    from pet_sprites import get_character_info
except ImportError:         # alte pet_sprites ohne Charakter-Registry
    def get_character_info(char_id):
        return {}
from pet_window import PetState, PetWindow, is_night, style_menu
from settings_dialog import SettingsDialog
from speech_bubble import InputBar, SpeechBubble
from accessories import seasonal_accessory, weather_accessories


class WeatherWorker(QThread):
    finished_with_result = pyqtSignal(object)

    def __init__(self, city: str = ""):
        super().__init__()
        self.city = city

    def run(self) -> None:
        try:
            from weather import fetch_weather
            self.finished_with_result.emit(fetch_weather(self.city))
        except Exception:
            pass


APP_ID = "MochiDesktopBuddy"

CLICK_LINES = [
    "Miau~ \U0001F496", "Schnurr schnurr \U0001F63A", "Hihi, das kitzelt! \U0001F6B8", "Nyaa~ ✨",
    "Streicheln erlaubt! \U0001F43E", "Pfoten-High-Five! \U0001F43E",
    "Mehr Kraulen, bitte~ \U0001F63B",
]
CHATTER_LINES = [
    "Brauchst du was? Doppelklick auf mich! \U0001F43E", "Ich pass auf deinen Desktop auf \U0001F440",
    "Sitzt du gut? Kurz strecken! \U0001F638", "*gaehn* ... ich bin wach! \U0001F63A",
]


def _is_fullscreen_foreground() -> bool:
    """True, wenn ein Vollbild-Fenster (Praesentation, Video, Spiel) im Vordergrund ist."""
    try:
        u32 = ctypes.windll.user32
        hwnd = u32.GetForegroundWindow()
        if not hwnd:
            return False
        cls = ctypes.create_unicode_buffer(64)
        u32.GetClassNameW(hwnd, cls, 64)
        if cls.value in ("Progman", "WorkerW", "Shell_TrayWnd"):
            return False
        r = ctypes.wintypes.RECT()
        u32.GetWindowRect(hwnd, ctypes.byref(r))
        return any(r.left <= g.left() and r.top <= g.top() and r.right >= g.right() + 1 and r.bottom >= g.bottom() + 1
                   for g in (s.geometry() for s in QGuiApplication.screens()))
    except Exception:
        return False



def _ai_ready(cfg) -> bool:
    """Gemini darf angefragt werden: aktiviert, Key vorhanden, Tagesbudget/-sperre frei."""
    return bool(cfg.get('ai.enabled', True)) and gemini.budget_left() > 0 and gemini.has_key()


class Buddy(QObject):
    """Verdrahtet alle Module miteinander."""

    data_wiped = pyqtSignal()                      # "Alles vergessen" - evtl. aus einem Hintergrund-Thread

    def __init__(self, app: QApplication, cfg: Config):
        super().__init__()
        self.app, self.cfg = app, cfg
        i18n.set_language(str(cfg.get("language", "de")))
        self.pet = PetWindow(cfg, APP_DIR)

        self.bubble = SpeechBubble(cfg)
        self.input = InputBar()
        from interaction_card import InteractionCard
        self.interaction_card = InteractionCard()
        self._active_interaction = None
        self._interaction_manual = False
        gemini.set_budget_config(cfg)       # Tagesbudget + Tages-Sperre liegen in der Config
        # calm (Standard): erste Frage erst nach ~20 min, sonst nach 3 min
        self._interaction_ready_at = time.time() + (1200 if cfg.get('daily.interaction_frequency', 'calm') == 'calm' else 180)
        self._prompt_workers: list = []
        self._interaction_watchdog = QTimer(self)
        self._interaction_watchdog.timeout.connect(self._check_active_interaction)
        self._chat_worker: Optional[chat.ChatWorker] = None
        self._chat_history: list[tuple[str, str]] = []
        self._settings_open = False
        self._focus_mode = False
        self._mochi_asked_question = False

        # Tray-Icon (auch Quelle fuer Windows-Benachrichtigungen)
        self.icon = QIcon(render_icon(64))
        self.tray = QSystemTrayIcon(self.icon, self)
        self.tray.setToolTip(tr("tray.tooltip"))
        self.tray_menu = style_menu(QMenu())
        self.tray_menu.aboutToShow.connect(self._update_tray_menu)
        self.tray.setContextMenu(self.tray_menu)
        self.tray.activated.connect(self._on_tray)
        self.tray.show()

        # Signale
        self.pet.moved.connect(self._follow)
        self.pet.character_changed.connect(self._on_character_changed)
        self.pet.treat_given.connect(self._on_treat)
        self.pet.petted.connect(self._on_petted)
        self.pet.input_requested.connect(self.open_input)
        self.pet.interaction_requested.connect(self.start_pet_interaction)
        self.pet.settings_requested.connect(self.open_settings)
        self.pet.quit_requested.connect(self.quit)
        self.pet.friendship_requested.connect(self.open_friendship_dialog)
        self.pet.photobox_requested.connect(self.start_photobox)
        self.pet.onboarding_requested.connect(lambda: self._open_onboarding(is_update=True))
        self.pet.wash_requested.connect(self._on_wash)
        self.pet.character_tree_requested.connect(self.open_character_tree)
        self.pet.yarn_game_requested.connect(self.start_yarn_game)
        self.pet.laser_requested.connect(self.toggle_laser_game)
        self.pet.pet_bed_requested.connect(self.toggle_pet_bed)
        self.pet.hide_requested.connect(self.hide_pet)
        self.pet.focus_mode_requested.connect(self.start_focus_mode)
        self.pet.ghost_mode_toggled.connect(lambda *_: self._update_tray_menu())
        self.bubble.clicked.connect(self._on_bubble_clicked)
        self.input.submitted.connect(self._on_submit)
        self.input.closed.connect(self._on_input_closed)
        self.interaction_card.answered.connect(self._complete_interaction)
        self.interaction_card.dismissed.connect(self._dismiss_interaction)
        self.interaction_card.pause_requested.connect(self.pause_pet_questions)
        self.tray.messageClicked.connect(self._on_tray_message_clicked)
        self._last_photo_folder: Optional[str] = None

        from memory_store import MemoryStore, get_memory_store
        MemoryStore.on_wipe.append(self.data_wiped.emit)
        self.data_wiped.connect(self._on_data_wiped)

        # Katzenbett
        from furniture import PetBedWidget
        self.pet_bed = PetBedWidget(cfg)
        self.pet.pet_bed = self.pet_bed
        self.pet_bed.bed_moved.connect(self.pet.on_bed_moved)
        self.pet_bed.hide_requested.connect(lambda: self.toggle_pet_bed(False))
        self.pet_bed.bed_moved.connect(lambda *_: self.pet.raise_())
        if bool(cfg.get("furniture.bed_visible", True)):
            self.pet_bed.show()
            self.pet.raise_()
        else:
            self.pet_bed.hide()

        # Spielzeug: Wollknaeuel & Laserpunkt
        from toys import LaserPointerManager, YarnToy
        store = get_memory_store()
        self.yarn = YarnToy(self.pet, store)
        self.laser_mgr = LaserPointerManager(self.pet, cfg, store)

        # Freundschaft: Level-Up-Jubel
        self._last_friendship_points = store.get_friendship_points()
        self._pending_friendship_level = None
        self._friendship_timer = QTimer(self)
        self._friendship_timer.timeout.connect(self._refresh_friendship_progress)
        self._friendship_timer.start(5000)
        MemoryStore.on_friendship_changed.append(lambda: QTimer.singleShot(0, self._refresh_friendship_progress))

        # Auto-Update
        self._pending_update: dict | None = None
        from update_ui import UpdatePrompt
        self.update_prompt = UpdatePrompt()
        self.update_prompt.install_requested.connect(self._install_update_offer)
        self.update_prompt.later_requested.connect(self._defer_update)
        self._awaiting_update_reply = False
        self._update_worker: QThread | None = None
        self._download_worker: QThread | None = None
        self._update_timer = QTimer(self)
        self._update_timer.timeout.connect(lambda: self._check_update(manual=False))
        self._update_timer.start(60 * 1000)

        self._chatter = QTimer(self)
        self._chatter.setSingleShot(True)
        self._chatter.timeout.connect(self._on_chatter)

        # Neugier-Fragen, Schlafenszeit, Wetter-Outfits
        self._curious_timer = QTimer(self)
        self._curious_timer.timeout.connect(self._on_curious_check)
        self._bedtime_timer = QTimer(self)
        self._bedtime_timer.timeout.connect(self._on_bedtime_check)
        self._active_workers: list[QThread] = []
        self._weather_timer = QTimer(self)
        self._weather_timer.timeout.connect(self._check_weather_outfit)
        self._update_tray_menu()

    def user_name(self) -> str:
        return str(self.cfg.get("pet.user_name", "Boss")).strip() or "Boss"

    def char_info(self) -> dict:
        return get_character_info(self.pet.character)

    @property
    def chat_busy(self) -> bool:
        return self._chat_worker is not None and self._chat_worker.isRunning()

    def _update_tray_menu(self) -> None:
        self.tray_menu.clear()
        cname = self.char_info().get("name", "Kylie")

        if self._focus_mode:
            self._act(self.tray_menu, tr("menu.end_focus_mode"), self.end_focus_mode)
            self.tray_menu.addSeparator()
            self._act(self.tray_menu, tr("menu.settings"), self.open_settings)
            self._act(self.tray_menu, tr("menu.quit"), self.quit)
            return

        if not gemini.has_key():
            self._act(self.tray_menu, tr("menu.enter_key"), self.open_settings)
            self.tray_menu.addSeparator()
        self._act(self.tray_menu, tr("menu.input"), self.open_input)
        self._act(self.tray_menu, '🐾  Time together' if i18n.lang() == 'en' else '🐾  Zeit miteinander', self.start_pet_interaction)
        pause_until = float(self.cfg.get('daily.interaction_pause_until', 0))
        if pause_until > time.time():
            stamp = datetime.datetime.fromtimestamp(pause_until).strftime('%H:%M')
            self._act(self.tray_menu, f'Fragen bis {stamp} pausiert – Pause beenden', self.resume_pet_questions)
        else:
            self._act(self.tray_menu, 'Fragen 1 Std. pausieren', self.pause_pet_questions)
        self._act(self.tray_menu, tr("menu.feed_pet", name=cname), self.pet.give_treat)
        if self.pet.isVisible():
            self._act(self.tray_menu, tr("menu.hide_pet", name=cname), self.hide_pet)
        else:
            self._act(self.tray_menu, tr("menu.show_pet", name=cname), self.show_pet)
        self._act(self.tray_menu, tr("menu.focus_mode"), self.start_focus_mode)
        bed_visible = bool(self.pet_bed.isVisible())
        self._act(self.tray_menu, tr('menu.hide_bed' if bed_visible else 'menu.show_bed'), self.toggle_pet_bed)
        ghost_on = bool(self.pet._ghost_mode)

        def _toggle_ghost():
            self.pet.set_ghost_mode(not self.pet._ghost_mode)
            self._update_tray_menu()
        act = self._act(self.tray_menu, "👻 Durchklick-Modus (Geist)", _toggle_ghost)
        act.setCheckable(True)
        act.setChecked(ghost_on)
        self.tray_menu.addSeparator()

        self._act(self.tray_menu, tr("menu.character_tree"), self.open_character_tree)
        self._act(self.tray_menu, tr("menu.friendship"), self.open_friendship_dialog)
        self._act(self.tray_menu, tr("menu.photo", name=cname), self.start_photobox)
        self._act(self.tray_menu, tr("menu.reset_taskbar"), self.pet.reset_to_taskbar)
        self.tray_menu.addSeparator()
        if self._pending_update:
            ver = self._pending_update.get("version", "")
            state = self.update_prompt.state
            caption = (f'Update {ver}: Fehler ansehen' if state == 'error' else
                       f'Update {ver}: Fortschritt anzeigen' if state in ('download', 'verify', 'install') else
                       tr('menu.install_update', version=ver))
            self._act(self.tray_menu, caption, self._show_update_status)
        self._act(self.tray_menu, tr("menu.check_updates"), lambda: self._check_update(manual=True))
        self._act(self.tray_menu, tr("menu.settings"), self.open_settings)
        self._act(self.tray_menu, tr("menu.about", version=__version__), self._about)
        self._act(self.tray_menu, tr("menu.quit"), self.quit)

    @staticmethod
    def _act(menu: QMenu, text: str, slot) -> QAction:
        act = menu.addAction(text)
        act.triggered.connect(lambda _=False: slot())
        return act

    # -- Start / Ende ------------------------------------------------------------------
    def start(self) -> None:
        set_autostart(bool(self.cfg.get("autostart", True)))
        self.pet.drop_in()

        if not _is_test_mode and not self.cfg.get("onboarding_done", False):
            skips = int(self.cfg.get("onboarding_skips", 0))
            if skips < 3:
                is_up = bool(self.cfg.get("first_run_done", False) or self.cfg.get("rename_intro_done", False))
                QTimer.singleShot(500, lambda: self._open_onboarding(is_update=is_up))

        first_run = not self.cfg.get("first_run_done", False)
        if first_run:
            self.cfg.set("first_run_done", True)
            self.cfg.set("rename_intro_done", True)
            self.cfg.save()
        cname = self.char_info().get('name', 'Kylie')
        if first_run and not gemini.has_key():
            hint = "Hi! Klick mich rechts → Gemini-Key eintragen, dann kann ich richtig plaudern \U0001f9e0"
        else:
            hint = f"Hallo {self.user_name()}! Ich bin {cname} \U0001F43E Doppelklick auf mich = plaudern"
        QTimer.singleShot(1500, lambda: self._say(hint, 6000))

        self._schedule_chatter()
        self._curious_timer.start(60000)
        self._bedtime_timer.start(300000)
        self._weather_timer.start(3600000)
        QTimer.singleShot(5000, self._check_seasonal_accessory)
        QTimer.singleShot(20000, self._check_weather_outfit)
        QTimer.singleShot(30000, lambda: self._check_update(manual=False))

    def _on_data_wiped(self) -> None:
        self.yarn.stop()
        self._dismiss_interaction()
        self._chat_history.clear()      # sonst geht der alte Verlauf bei der naechsten Frage noch mit
        # Auch die laufende Config zuruecksetzen - sonst ueberschreibt sie beim naechsten Speichern das Loeschen
        c = self.cfg
        c.set("profile", {"name": "", "pronouns": "", "uses": [], "interests": "", "tone": "", "city": ""})
        c.set("onboarding_done", False)
        c.set("care", {})
        c.set("treats", 0)
        c.set("fun.worn", "")
        try:
            import pet_care
            if not pet_care.is_character_unlocked(str(c.get("pet.character", "cat_mochi")))[0]:
                c.set("pet.character", "cat_mochi")      # Freundschaft ist weg -> gesperrte Figur nicht behalten
                self.pet.apply_config()
        except Exception:
            pass
        c.save()

    def _about(self) -> None:
        self._say(tr("about.text", version=__version__), 6000)

    def quit(self) -> None:
        self.yarn.stop()
        self.laser_mgr.stop()
        self._dismiss_interaction()
        self.tray.hide()
        self.app.quit()

    # -- Auto-Update -------------------------------------------------------------------
    def _check_update(self, manual: bool = False) -> None:
        if self._update_worker is not None and self._update_worker.isRunning():
            return
        if not manual:
            if not FROZEN or not self.cfg.get("update.auto", True):
                return
            last_check = float(self.cfg.get("update.last_check", 0.0))
            if time.time() - last_check < 21600:
                self._offer_update()
                return
        if manual:
            self._say(tr("say.update_checking"), 3000)

        self._update_worker = CheckUpdateWorker(manual=manual)
        self._update_worker.check_completed.connect(self._on_update_checked)
        self._update_worker.start()

    def _on_update_checked(self, res: dict) -> None:
        status = res.get("status")
        manual = res.get("manual", False)
        if status == "update_available":
            if not self._pending_update or self._pending_update.get('version') != res.get('version'):
                self._awaiting_update_reply = False
            self._pending_update = res
            if self.cfg.get('update.deferred_version', res.get('version')) != res.get('version'):
                self.cfg.set('update.remind_after', 0)
            self._offer_update(force=manual)
            self._update_tray_menu()
        elif status == "up_to_date":
            self._pending_update = None
            self._awaiting_update_reply = False
            self.update_prompt.hide_now()
            self._update_tray_menu()
            if manual:
                self._say(tr("say.update_latest"), 5000)
        elif status == "error" and manual:
            self._say(tr("say.update_check_failed"), 5000)
        if status != 'error':
            self.cfg.set('update.last_check', time.time())
            self.cfg.save()

    def _offer_update(self, force: bool = False) -> None:
        if getattr(self, '_choosing_update_reminder', False) or QApplication.activeModalWidget() is not None:
            return
        if not force and (self._focus_mode or not self.pet.isVisible()):
            return
        if self._active_interaction:
            if not force:
                return
            self._dismiss_interaction()
        if not self._pending_update or self.update_prompt.isVisible():
            return
        if self._download_worker is not None and self._download_worker.isRunning():
            return
        if not force and (not self.cfg.get('update.auto', True)
                          or time.time() < self.cfg.get('update.remind_after', 0)):
            return
        if self.chat_busy or self.input.isVisible():
            return
        self.bubble.hide_now()
        self.update_prompt.anchor_to(self.pet.head_anchor())
        self.update_prompt.offer(self._pending_update['version'])
        self._awaiting_update_reply = True
        self.bubble.click_opens_reply = True

    def _install_update_offer(self, version: str) -> None:
        if not self._pending_update or self._pending_update.get('version') != version:
            self.update_prompt.hide_now()
            self._offer_update(force=True)
            return
        if self.chat_busy or self.input.isVisible() or QApplication.activeModalWidget() is not None:
            self.update_prompt.offer(version)
            self.update_prompt.message.setText('Bitte zuerst das aktuelle Gespräch abschließen.')
            return
        self._start_update_download()

    def _defer_update(self) -> None:
        if getattr(self, '_choosing_update_reminder', False):
            return
        from update_ui import SnoozeDialog
        self.update_prompt.hide_now()
        dialog = SnoozeDialog(self.pet)
        version = self._pending_update.get('version') if self._pending_update else None
        self._choosing_update_reminder = True
        try:
            accepted = dialog.exec() == dialog.DialogCode.Accepted
        finally:
            self._choosing_update_reminder = False
        if accepted and self._pending_update and self._pending_update.get('version') == version:
            self.update_prompt.hide_now()
            remind_at = dialog.selected_time()
            self.cfg.set('update.remind_after', remind_at)
            self.cfg.set('update.deferred_version', self._pending_update['version'])
            self.cfg.save()
            self._awaiting_update_reply = False
            stamp = datetime.datetime.fromtimestamp(remind_at).strftime('%d.%m. um %H:%M')
            self._say(f'Okay, ich erinnere dich am {stamp} an das Update. 🐾', 5000)
        else:
            self._offer_update(force=True)

    def _start_update_download(self) -> None:
        if not self._pending_update:
            return
        if self._download_worker is not None and self._download_worker.isRunning():
            return
        self._awaiting_update_reply = False
        self.bubble.hide_now()
        self.update_prompt.anchor_to(self.pet.head_anchor())
        self.update_prompt.begin_download(self._pending_update['version'])
        self._download_worker = DownloadUpdateWorker(
            self._pending_update["setup_url"],
            self._pending_update["sha_url"],
            self._pending_update["version"],
        )
        self._update_download_result = None
        self._download_worker.download_completed.connect(
            lambda ok, detail: setattr(self, '_update_download_result', (ok, detail)))
        self._download_worker.finished.connect(self._finish_update_download)
        self._download_worker.progress.connect(self.update_prompt.set_progress)
        self._download_worker.verifying.connect(self.update_prompt.set_verifying)
        self._download_worker.start()

    def _finish_update_download(self) -> None:
        result = self._update_download_result or (False, 'Download wurde unerwartet beendet.')
        self._on_update_downloaded(*result)

    def _show_update_status(self) -> None:
        if self.update_prompt.state in ('download', 'verify', 'install', 'error'):
            self.update_prompt.anchor_to(self.pet.head_anchor())
            self.update_prompt.show()
            self.update_prompt.fade_in()
        else:
            self._offer_update(force=True)

    def _on_update_downloaded(self, ok: bool, path_or_err: str) -> None:
        if ok:
            self.update_prompt.set_installing()
            QTimer.singleShot(1500, lambda: self._apply_update(path_or_err))
        else:
            self.update_prompt.show_error(path_or_err)

    def _apply_update(self, setup_exe: str) -> None:
        launch_installer(setup_exe)
        self.quit()

    # -- Sprechblase / Eingabe / Plaudern ----------------------------------------------
    def _follow(self) -> None:
        a = self.pet.head_anchor()
        self.bubble.anchor_to(a)
        self.interaction_card.anchor_to(a)
        self.update_prompt.anchor_to(a)
        self.input.anchor_to(a)

    def _say(self, text: str, duration_ms=None, persistent: bool = False) -> None:
        if self.input.isVisible():
            return
        if self._active_interaction:
            self._dismiss_interaction()
        self._follow()
        if self.update_prompt.isVisible():
            self.update_prompt.hide_now()
        self._awaiting_update_reply = False
        self.bubble.click_opens_reply = bool(self._mochi_asked_question)
        self.bubble.say(text, duration_ms, persistent)

    def open_input(self, reply_mode: bool = False) -> None:
        self.yarn.stop()
        self._dismiss_interaction()
        self.update_prompt.hide_now()
        self._awaiting_update_reply = False
        self.bubble.click_opens_reply = False
        if self.input.isVisible():
            self.input.dismiss()
            return
        if self.chat_busy:
            self._say(tr("say.still_busy"), 2500)
            return
        self.bubble.hide_now()
        self.pet.freeze(True)
        self.pet.wake()
        placeholder = (f"Antworte {self.char_info().get('name', 'Kylie')}... \U0001F43E" if (reply_mode or self._mochi_asked_question)
                       else f"Was magst du erzählen, {self.user_name()}? \U0001F43E")
        self.input.popup(self.pet.head_anchor(), placeholder)

    def _on_bubble_clicked(self) -> None:
        if not self.chat_busy:
            self.open_input(reply_mode=True)

    def _on_input_closed(self) -> None:
        if not self.chat_busy:
            self.pet.freeze(False)

    def _on_submit(self, text: str) -> None:
        awaiting_update = self._awaiting_update_reply
        self._awaiting_update_reply = False
        if awaiting_update and self._pending_update:
            answer = text.strip().lower().strip(' .!?')
            if answer in {'ja', 'yes', 'update installieren'}:
                self.input.hide_now()
                self._start_update_download()
                return
            if answer in {'später', 'spaeter', 'later', 'nein', 'no'}:
                self.input.hide_now()
                self._defer_update()
                return
        was_question = self._mochi_asked_question
        self._mochi_asked_question = False
        self.input.hide_now()       # sofort weg, damit die "Ich bin dran"-Blase erscheinen darf
        if was_question:
            self._award_friendship("curious")
        if self.chat_busy:
            self._say(tr("say.still_busy"), 2500)
            return
        text = text.strip()
        if not text:
            return
        self.pet.freeze(True)
        self.pet.set_working()
        self._say(tr("say.working"), persistent=True)
        worker = chat.ChatWorker(text, self.char_info(), self.user_name(), self._chat_history,
                                 use_ai=bool(self.cfg.get("ai.enabled", True)))
        worker.answered.connect(lambda reply, online, t=text: self._on_chat_answer(t, reply, online))
        worker.finished.connect(lambda w=worker: self._chat_thread_done(w))
        self._chat_worker = worker
        worker.start()

    def _chat_thread_done(self, worker) -> None:
        if self._chat_worker is worker:
            self._chat_worker = None
        worker.deleteLater()

    def _on_chat_answer(self, question: str, reply: str, online: bool) -> None:
        self.pet.freeze(False)
        if online:
            self._chat_history.append((question, reply))
            del self._chat_history[:-chat.MAX_TURNS]
            self._award_friendship("chat")
            self.pet.celebrate()
        else:
            self.pet.react_happy()
        self.bubble.hide_now()
        self._say(reply)
        if "?" in reply:
            self._mochi_asked_question = True
            self.bubble.click_opens_reply = True

    # -- Verhalten & Pflege ------------------------------------------------------------
    def _on_character_changed(self, _cid: str) -> None:
        self.yarn.stop()
        self._dismiss_interaction()
        ci = self.char_info()
        self._say(tr("say.i_am", sound=ci.get('sound', ''), name=ci.get('name', 'Kylie'), emoji=ci.get('emoji', '')), 3000)

    def _on_treat(self) -> None:
        import pet_care
        from memory_store import get_memory_store
        try:
            store = get_memory_store()
        except Exception:
            store = None
        pet_care.feed_pet(self.cfg, None)       # Punkte vergibt _award_friendship (sonst doppelt + kein Level-up-Jubel)
        n = int(self.cfg.get("treats", 0))
        ci = self.char_info()
        self._say(tr("say.treat_thanks", sound=ci.get('sound', 'Mjam!'), name=self.user_name(), n=n), 4000)
        self._award_friendship("treat")
        from achievements import record_achievement_event
        from seasonal_events import record_quest_event
        record_achievement_event(store, "treats_given", 1)
        record_quest_event(store, "quest_hl_treats", 1)

    def _on_wash(self) -> None:
        import pet_care
        from memory_store import get_memory_store
        try:
            store = get_memory_store()
        except Exception:
            store = None
        pet_care.wash_pet(self.cfg, None)       # Punkte vergibt _award_friendship (sonst doppelt)
        self.pet.wash_pet(4.5)
        from achievements import record_achievement_event
        from seasonal_events import record_quest_event
        record_achievement_event(store, "washes_given", 1)
        record_quest_event(store, "quest_sp_washes", 1)
        cname = self.char_info().get("name", "Kylie")
        lines = [
            f"Bubbly fresh! 🫧 {cname} glänzt wieder wie neu!",
            f"Ooh wie das herrlich duftet! 🧼 Danke {self.user_name()}!",
        ]
        self._say(random.choice(lines), 4500)
        self._award_friendship("wash")

    def _on_petted(self) -> None:
        if self.chat_busy:
            return
        import pet_care
        pet_care.pet_pet(self.cfg)
        now = time.monotonic()
        if now - getattr(self, "_last_pet_bubble_ts", -1e9) > 6.0:
            self._last_pet_bubble_ts = now
            u = self.user_name()
            lines = self.char_info().get("pet_sounds") or CLICK_LINES + [f"Du bist der Beste, {u}! 💖"]
            self._say(random.choice(lines), 2500)

    # -- Neugier-Fragen & Schlafenszeit ------------------------------------------------
    def _on_curious_check(self) -> None:
        self._maybe_fetch_batch()
        self._start_pet_interaction(manual=False)

    def _recent_fact_texts(self) -> list[str]:
        """Die 5 neuesten Fakten als Prompt-Kontext - nur bei aktivem „Merken“."""
        if not self.cfg.get('privacy.remember', True):
            return []
        from memory_store import get_memory_store
        return [f['text'] for f in get_memory_store().facts()[:5]]

    def _start_prompt_worker(self, prompt: str, callback, timeout_s: float = 30.0) -> None:
        worker = chat.PromptWorker(prompt, timeout_s)
        worker.answered.connect(callback)
        worker.finished.connect(lambda w=worker: (self._prompt_workers.remove(w) if w in self._prompt_workers else None, w.deleteLater()))
        self._prompt_workers.append(worker)
        worker.start()

    def _maybe_fetch_batch(self) -> None:
        """Hoechstens 1 Gemini-Anfrage pro Tag fuer ~5 neue Fragen auf Vorrat (Datum wird VOR der Anfrage gesetzt)."""
        today = datetime.date.today().isoformat()
        if (time.time() < self._interaction_ready_at or is_night(self.cfg) or not self.cfg.get('daily.curious', True)
                or self.cfg.get('daily.batch_date', '') == today or not _ai_ready(self.cfg)):
            return
        self.cfg.set('daily.batch_date', today)
        self.cfg.save()
        try:
            from pet_interactions import build_batch_prompt
            prompt = build_batch_prompt(self.char_info(), self.user_name(), self._recent_fact_texts(), i18n.lang())
        except Exception as exc:
            print(f'[pet] Fragen-Batch nicht vorbereitet: {exc}')
            return
        self._start_prompt_worker(prompt, self._on_batch_answer, 40.0)

    def _on_batch_answer(self, text: str, online: bool) -> None:
        from pet_interactions import parse_batch
        items = parse_batch(text) if online else []
        if items:                               # kaputte Antwort -> ignorieren, lokaler Pool bleibt
            self.cfg.set('daily.question_cache', items)
            self.cfg.save()

    def start_pet_interaction(self) -> None:
        if self._focus_mode:
            return
        if not self.pet.isVisible():
            self.show_pet()
        if self.interaction_card.isVisible():
            self.interaction_card.raise_()
            return
        self._start_pet_interaction(manual=True)

    def _can_offer_interaction(self, manual: bool = False) -> bool:
        if (self._focus_mode or not self.pet.isVisible() or self.chat_busy or self._settings_open
                or self.pet.frozen or self.pet._dragging
                or QApplication.activeModalWidget() is not None
                or _is_fullscreen_foreground()):
            return False
        if any(card.isVisible() for card in (self.input, self.update_prompt, self.interaction_card)):
            return False
        if not manual and (is_night(self.cfg) or self.bubble.isVisible()
                           or QApplication.activePopupWidget() is not None):
            return False
        return True

    def _start_pet_interaction(self, manual: bool = False) -> None:
        if not self._can_offer_interaction(manual):
            return
        if not manual and time.time() < self._interaction_ready_at:
            return
        try:
            import json
            from daily import should_ask_curious
            from pet_interactions import choose_interaction
            from memory_store import get_memory_store
            store = get_memory_store()
            now = datetime.datetime.now()
            stats = {key: store.get_stat(key, default) for key, default in (
                ('curious_date', ''), ('curious_count', '0'), ('curious_last_ts', '0'))}
            if not manual and not should_ask_curious(now, stats, self.cfg.snapshot()):
                return
            try:
                recent = json.loads(store.get_stat('curious_recent', '[]'))
                if not isinstance(recent, list):
                    recent = []
            except (ValueError, TypeError):
                recent = []
            cache = self.cfg.get('daily.question_cache', [])
            item = choose_interaction(recent, i18n.lang(),
                                      store.facts() if self.cfg.get('privacy.remember', True) else [], cache)
            if item.id.startswith('gem'):       # gecachte Frage verbraucht
                from pet_interactions import gem_id
                self.cfg.set('daily.question_cache', [e for e in cache if gem_id(str(e.get('text', ''))) != item.id])
                self.cfg.save()
            try:
                count = int(stats['curious_count']) if stats['curious_date'] == now.date().isoformat() else 0
            except (ValueError, TypeError):
                count = 0
            if not manual:
                store.set_stat('curious_date', now.date().isoformat())
                store.set_stat('curious_count', str(count + 1))
            store.set_stat('curious_last_ts', str(now.timestamp()))
            store.set_stat('curious_recent', json.dumps((recent + [item.id])[-6:]))
            self.bubble.hide_now()
            self._mochi_asked_question = False
            self.pet.wake()
            self.pet.freeze(True)
            self._active_interaction = item
            self._interaction_manual = manual
            self.interaction_card.present(item, self.char_info().get('name', 'Kylie'), self.pet.head_anchor(), i18n.lang())
            self._interaction_watchdog.start(2000)
        except Exception as exc:
            self._dismiss_interaction()
            print(f'[pet] Kleine Interaktion konnte nicht gestartet werden: {exc}')

    def _check_active_interaction(self) -> None:
        if self._active_interaction is None:
            return
        if (self._focus_mode or not self.pet.isVisible() or self.chat_busy
                or self.input.isVisible()
                or QApplication.activeModalWidget() is not None
                or _is_fullscreen_foreground()
                or (not self._interaction_manual and is_night(self.cfg))):
            self._dismiss_interaction()

    def pause_pet_questions(self) -> None:
        deadline = time.time() + 3600
        self.cfg.set('daily.interaction_pause_until', deadline)
        self.cfg.save()
        self._dismiss_interaction()
        stamp = datetime.datetime.fromtimestamp(deadline).strftime('%H:%M')
        self._say(f'Okay, bis {stamp} stelle ich keine automatischen Fragen. Du kannst jederzeit selbst eine Runde starten. 🐾', 7000)
        self._update_tray_menu()

    def resume_pet_questions(self) -> None:
        self.cfg.set('daily.interaction_pause_until', 0)
        self.cfg.save()
        self._say('Die Fragenpause ist beendet. Ich warte wie gewohnt auf einen ruhigen Moment. 🐾', 5000)
        self._update_tray_menu()

    def _dismiss_interaction(self) -> None:
        if self._active_interaction is None:
            return
        self._active_interaction = None
        self._interaction_watchdog.stop()
        self.interaction_card.hide_now()
        if not self.chat_busy:
            self.pet.freeze(False)

    def _complete_interaction(self, key: str, answer) -> None:
        from pet_interactions import reaction_for, save_answer
        item = self._active_interaction
        if item is None or item.id != key:
            return
        result = reaction_for(item, answer, self.pet.character, self.char_info().get('name', 'Kylie'), i18n.lang())
        if result is None:
            return
        reply, action = result
        self._dismiss_interaction()
        try:
            from memory_store import get_memory_store
            save_answer(get_memory_store(), self.cfg, item, answer, reply, self.pet.character)
        except Exception as exc:
            print(f'[pet] Antwort konnte nicht lokal gespeichert werden: {exc}')
        actions = {
            'happy': self.pet.react_happy, 'dance': self.pet.dance,
            'stretch': self.pet.wake_with_stretch, 'sleep': self.pet.go_to_sleep,
            'celebrate': self.pet.celebrate_confetti, 'treat': self.pet.eat_treat,
        }
        if action == 'treat':
            import pet_care
            pet_care.feed_pet(self.cfg)
        actions.get(action, self.pet.react_happy)()
        added, level_up, _ = self._award_friendship('curious')
        if not level_up:
            points = (f'  +{added} friendship' if i18n.lang() == 'en' else f'  +{added} Freundschaft') if added else ''
            if not item.choices and _ai_ready(self.cfg):
                # Freitext: 1-2 Saetze Katzenstimme von Gemini (zaehlt zum Tagesbudget), sonst lokale Reaktion
                from pet_interactions import build_reaction_prompt
                name = self.char_info().get('name', 'Kylie')
                prompt = build_reaction_prompt(item, answer.strip(), self.char_info(), self.user_name(), self._recent_fact_texts())
                self._start_prompt_worker(
                    prompt, lambda text, online: self._say((f'{name}: {text[:300]}' if online else reply) + points, 9000), 20.0)
            else:
                self._say(reply + points, 9000)

    def _on_bedtime_check(self) -> None:
        try:
            daily_cfg = self.cfg.get("daily", {}) if isinstance(self.cfg.get("daily"), dict) else {}
            bedtime = str(daily_cfg.get("bedtime", "23:00") or "").strip()
            if not bedtime:
                return
            from memory_store import get_memory_store
            from daily import bedtime_due
            store = get_memory_store()
            now = datetime.datetime.now()
            last_shown_str = store.get_stat("bedtime_last_ts")
            last_shown = float(last_shown_str) if last_shown_str else None
            due, is_second = bedtime_due(now, bedtime, last_shown)
            if due and not self.chat_busy and not self.input.isVisible():
                store.set_stat("bedtime_last_ts", str(now.timestamp()))
                self.pet.wake_with_stretch(4.0)
                self.pet.set_accessory("nightcap", True, until=time.monotonic() + 1800.0)
                self._say(tr("say.late_night_1" if is_second else "say.late_night_2", name=self.user_name()), 9000)
        except Exception:
            pass

    # -- Saison- & Wetter-Outfits ------------------------------------------------------
    def _reap_worker(self) -> None:
        alive = []
        for w in self._active_workers:
            if w.isFinished():
                w.deleteLater()
            else:
                alive.append(w)
        self._active_workers = alive

    def _check_seasonal_accessory(self) -> None:
        try:
            acc = seasonal_accessory(datetime.date.today())
            if acc:
                self.pet.set_accessory(acc, True)
        except Exception:
            pass

    def _check_weather_outfit(self) -> None:
        if not self.cfg.get("fun.weather_outfits", True):
            return
        worker = WeatherWorker(str(self.cfg.get("profile.city", "")))
        worker.finished_with_result.connect(self._on_weather_outfit_result)
        worker.finished.connect(self._reap_worker)
        self._active_workers.append(worker)
        worker.start()

    def _on_weather_outfit_result(self, res) -> None:
        if res:
            outfits = weather_accessories(res.get("temp_c"), res.get("desc", ""))
            for w_acc in ("umbrella", "sunglasses", "scarf", "beanie"):
                self.pet.set_accessory(w_acc, False)
            for o in outfits:
                self.pet.set_accessory(o, True)

    # -- Sichtbarkeit ------------------------------------------------------------------
    def hide_pet(self) -> None:
        self.yarn.stop()
        self._dismiss_interaction()
        self.pet.hide()
        self.pet_bed.hide()
        self.update_prompt.hide_now()
        self._awaiting_update_reply = False
        self.bubble.hide_now()
        self.input.hide_now()
        cname = self.char_info().get("name", "Kylie")
        self.tray.showMessage(
            f"🙈 {cname} macht ein Päuschen",
            tr("tray.pet_hidden_notify", name=cname, hotkey=""),
            self.icon,
            5000,
        )
        self._update_tray_menu()

    def show_pet(self) -> None:
        if self._focus_mode:
            self.end_focus_mode()
            return
        if bool(self.cfg.get("furniture.bed_visible", True)):
            self.pet_bed.show()
            self.pet.raise_()
        self.pet.show()
        self.pet.wake()
        self.pet.react_happy()
        self._update_tray_menu()

    def start_focus_mode(self) -> None:
        self.yarn.stop()
        self._dismiss_interaction()
        self._focus_mode = True
        self.update_prompt.hide_now()
        self._awaiting_update_reply = False
        self.pet.hide()
        self.pet_bed.hide()
        self.bubble.hide_now()
        self.input.hide_now()
        cname = self.char_info().get("name", "Kylie")
        self.tray.setToolTip(f"{cname} – Fokus-Modus aktiv (Klicke zum Beenden)")
        self.tray.showMessage(
            "🎯 Fokus-Modus aktiviert",
            f"{cname} hat sich schlafen gelegt, damit du ungestört arbeiten kannst. Klicke auf das Katzen-Icon in der Taskleiste (^), um den Fokus-Modus zu beenden!",
            self.icon,
            6000,
        )
        self._update_tray_menu()

    def end_focus_mode(self) -> None:
        self._focus_mode = False
        self.tray.setToolTip(tr("tray.tooltip"))
        if bool(self.cfg.get("furniture.bed_visible", True)):
            self.pet_bed.show()
            self.pet.raise_()
        self.pet.show()
        self.pet.wake()
        self.pet.react_happy()
        self._update_tray_menu()
        self._say(f"🎯 Fokus-Modus beendet! Schön, dass du wieder da bist, {self.user_name()}! ✨🐾", 4500)

    def _on_tray(self, reason) -> None:
        if reason in (QSystemTrayIcon.ActivationReason.Trigger, QSystemTrayIcon.ActivationReason.DoubleClick):
            if self._focus_mode:
                self.end_focus_mode()
                return
            if not self.pet.isVisible():
                self.show_pet()
            else:
                self.open_input()

    # -- Dialoge -----------------------------------------------------------------------
    def open_settings(self) -> None:
        self.yarn.stop()
        self._dismiss_interaction()
        if self._settings_open:
            return
        self._settings_open = True
        try:
            dlg = SettingsDialog(self.cfg)
            dlg.hide_pet_requested.connect(self.hide_pet)
            dlg.setWindowIcon(self.icon)
            if dlg.exec():
                self.pet.apply_config()
                self._schedule_chatter()
                self._update_tray_menu()
                self._say(tr("say.saved"), 2000)
        finally:
            self._settings_open = False

    def _open_onboarding(self, is_update: bool = False) -> None:
        try:
            from onboarding import OnboardingDialog
            dlg = OnboardingDialog(self.cfg, parent=None, is_update=is_update)
            dlg.setWindowIcon(self.icon)
            dlg.exec()
            self.pet.character = str(self.cfg.get("pet.character", "cat_mochi"))
            self.pet.apply_config()
            self._schedule_chatter()
            if self.cfg.get("onboarding_done", False):
                self.pet.drop_in()
                self.pet.celebrate_confetti(4.0)
                self._say(tr("say.nice_to_meet", u=self.user_name(), cname=self.char_info().get("name", "Kylie")), 6000)
        except Exception as e:
            print(f"[main] Fehler beim Öffnen des Onboardings: {e}")

    # -- Freundschaft ------------------------------------------------------------------
    def _award_friendship(self, kind: str) -> tuple[int, bool, int]:
        try:
            from fun import add_friendship_points
            from memory_store import get_memory_store
            pts_added, did_lvl_up, new_lvl = add_friendship_points(get_memory_store(), kind)
            QTimer.singleShot(0, self._refresh_friendship_progress)
            return pts_added, did_lvl_up, new_lvl
        except Exception as exc:
            print(f"[friendship] Fehler beim Vergeben von Punkten: {exc}")
            return 0, False, 1

    def _refresh_friendship_progress(self) -> None:
        from fun import get_level_name, get_level_reward, level_for
        from memory_store import get_memory_store
        try:
            if getattr(self, '_pending_friendship_level', None) is None:
                points = get_memory_store().get_friendship_points()
                old_points = self._last_friendship_points
                if points != old_points:
                    self._last_friendship_points = points
                    new_lvl, _ = level_for(points)
                    old_lvl, _ = level_for(old_points)
                    dialog = getattr(self, '_character_dialog', None)
                    if dialog is not None and dialog.isVisible():
                        dialog.refresh_all()
                    if points < old_points:
                        self._pending_friendship_level = None
                    elif new_lvl > old_lvl:
                        self._pending_friendship_level = new_lvl
            new_lvl = getattr(self, '_pending_friendship_level', None)
            if new_lvl is not None:
                if (self.chat_busy or self.input.isVisible()
                        or self.update_prompt.isVisible() or self._active_interaction
                        or self._focus_mode or not self.pet.isVisible()
                        or QApplication.activeModalWidget() is not None):
                    return
                self._pending_friendship_level = None
                self.pet.celebrate_confetti(5.0)
                lvl_title = get_level_name(new_lvl)
                reward_title, _ = get_level_reward(new_lvl)
                rew_text = f" Belohnung freigeschaltet: {reward_title}! 🎁" if reward_title else ""
                self._say(f"Level {new_lvl}! Wir sind jetzt {lvl_title}, {self.user_name()} 💖{rew_text}", 6000)
        except Exception as exc:
            print(f"[friendship] Fortschritt konnte nicht aktualisiert werden: {exc}")

    def open_character_tree(self) -> None:
        self._dismiss_interaction()
        from character_tree_dialog import CharacterTreeDialog
        from memory_store import get_memory_store
        try:
            store = get_memory_store()
        except Exception:
            store = None
        dlg = CharacterTreeDialog(self.cfg, store, self.pet)
        dlg.yarn_game_requested.connect(self.start_yarn_game)
        dlg.bed_toggled.connect(self.toggle_pet_bed)
        self._character_dialog = dlg
        try:
            dlg.exec()
        finally:
            self._character_dialog = None

    def open_friendship_dialog(self) -> None:
        self._dismiss_interaction()
        from fun_dialogs import FriendshipDialog
        from memory_store import get_memory_store
        dlg = FriendshipDialog(get_memory_store(), self.cfg, self.char_info(), self.pet)
        dlg.accessory_changed.connect(lambda acc: self.pet.update())
        dlg.exec()

    # -- Spielzeug & Bett --------------------------------------------------------------
    def start_yarn_game(self) -> None:
        self.yarn.start()

    def toggle_laser_game(self) -> None:
        if self.laser_mgr.toggle():
            self._say("🔴 Oh, der rote Punkt! Den krieg ich! 🐾✨", 4000)

    def toggle_pet_bed(self, visible: Optional[bool] = None) -> None:
        new_vis = (not self.pet_bed.isVisible()) if visible is None else visible
        self.cfg.set("furniture.bed_visible", new_vis)
        self.cfg.save()
        if new_vis:
            self.pet_bed.show()
            self.pet.raise_()
            self._say("🛋️ Dein kuscheliges Katzenbett steht bereit! Du kannst es mit der Maus frei verschieben.", 4000)
        else:
            self.pet_bed.hide()
            self.pet.on_bed_hidden()
        self._update_tray_menu()

    # -- Fotobox -----------------------------------------------------------------------
    def start_photobox(self) -> None:
        cname = self.char_info().get("name", "Kylie")
        self._say(tr("say.photo_warn", cname=cname), 2400)
        pose_choice = random.choice(["dance", "cool", "celebrate"])
        if pose_choice == "dance":
            self.pet.dance(7.0)
        elif pose_choice == "cool":
            self.pet.be_cool(7.0)
        else:
            self.pet.celebrate(7.0)
        acc = random.choice(["sunglasses", "party_hat", "bow", "crown", "bandana", None])
        if acc:
            self.pet.set_accessory(acc, True, until=time.monotonic() + 8.0)
        # Selfie: Kylie posiert kurz doppelt so gross (Fuesse bleiben stehen)
        self._photo_old_scale = self.pet.scale
        self.pet.set_scale(min(2.5, self.pet.scale * 2))

        # Spruch: offline sofort, mit Gemini-Key wird er waehrend des Countdowns ersetzt
        from fun import photo_caption
        self._photo_caption = photo_caption(cname, self.user_name())
        if self.cfg.get('ai.enabled', True) and gemini.has_key():
            import threading
            prompt = tr("photo.caption_prompt", cname=cname, user=self.user_name())

            def _ask() -> None:
                try:
                    txt = gemini.ask(prompt, timeout_s=5).strip().strip('"„“')
                    if 3 <= len(txt) <= 60:
                        self._photo_caption = txt          # nur ein String - kein Qt-Objekt im Thread
                except Exception:
                    pass
            threading.Thread(target=_ask, daemon=True).start()

        QTimer.singleShot(2400, lambda: self._say(tr("say.countdown_3"), 1000))
        QTimer.singleShot(3500, lambda: self._say(tr("say.countdown_2"), 1000))
        QTimer.singleShot(4600, lambda: self._say(tr("say.countdown_1"), 900))
        QTimer.singleShot(5600, self._snap_photobox)

    def _snap_photobox(self) -> None:
        try:
            from fun import flatten_on_white, frame_photobox_image, generate_photobox_filename, photo_crop_rect
            self.bubble.hide_now()
            pet_geo = self.pet.frameGeometry()
            screen = QGuiApplication.screenAt(pet_geo.center()) or self.app.primaryScreen()
            if not screen:
                return
            sg = screen.geometry()
            x, y, w, h = photo_crop_rect(pet_geo.x(), pet_geo.y(), pet_geo.width(), pet_geo.height(),
                                         sg.x(), sg.y(), sg.width(), sg.height())
            img = screen.grabWindow(0, x - sg.x(), y - sg.y(), w, h).toImage()
            self._photo_flash(screen)

            now_dt = datetime.datetime.now()
            framed = frame_photobox_image(img, self._photo_caption, now_dt.strftime("%d.%m.%Y"),
                                          angle=random.uniform(-4.0, 4.0))
            target_dir = Path(QStandardPaths.writableLocation(QStandardPaths.StandardLocation.PicturesLocation)) / "Desktop Cat"
            target_dir.mkdir(parents=True, exist_ok=True)
            out_path = target_dir / generate_photobox_filename(now_dt)
            framed.save(str(out_path))
            QGuiApplication.clipboard().setImage(flatten_on_white(framed))

            self.pet.react_happy()
            self._say(tr("say.photo_done_clip"), 4000)
            self._last_photo_folder = str(target_dir)
            os.startfile(str(out_path))                    # mit dem Standard-Bildprogramm oeffnen
        except Exception as exc:
            print(f"[photobox] Fehler: {exc}")
            self._say(tr("say.photo_failed", exc=exc), 4000)
        finally:
            QTimer.singleShot(400, lambda: self.pet.set_scale(getattr(self, "_photo_old_scale", 1.0)))

    def _photo_flash(self, screen) -> None:
        """Weisser Blitz + Klick-Klack (nach dem Foto, damit beides nicht drauf ist)."""
        from PyQt6.QtCore import QPropertyAnimation, Qt
        from PyQt6.QtWidgets import QWidget
        flash = QWidget(None, Qt.WindowType.FramelessWindowHint | Qt.WindowType.WindowStaysOnTopHint
                        | Qt.WindowType.Tool | Qt.WindowType.WindowTransparentForInput)
        flash.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
        flash.setAttribute(Qt.WidgetAttribute.WA_DeleteOnClose)
        flash.setStyleSheet("background: white;")
        flash.setGeometry(screen.geometry())
        flash.setWindowOpacity(0.85)
        flash.show()
        anim = QPropertyAnimation(flash, b"windowOpacity", flash)
        anim.setDuration(380)
        anim.setStartValue(0.85)
        anim.setEndValue(0.0)
        anim.finished.connect(flash.close)
        anim.start()
        try:
            import threading
            import winsound
            from fun import shutter_wav
            threading.Thread(target=winsound.PlaySound, args=(shutter_wav(), winsound.SND_MEMORY), daemon=True).start()
        except Exception:
            pass

    def _on_tray_message_clicked(self) -> None:
        if self._last_photo_folder:
            folder, self._last_photo_folder = self._last_photo_folder, None
            try:
                os.startfile(folder)
            except Exception:
                pass

    # -- Gelegentliches Geplauder ------------------------------------------------------
    def _schedule_chatter(self) -> None:
        self._chatter.stop()
        if self.cfg.get("pet.chatter", True):
            self._chatter.start(random.randint(240, 420) * 1000)      # alle 4 bis 7 Minuten

    def _on_chatter(self) -> None:
        if (self.update_prompt.isVisible() or self.interaction_card.isVisible() or self._focus_mode
                or not self.pet.isVisible() or is_night(self.cfg) or self.pet.state == PetState.SLEEP):
            self._schedule_chatter()
            return
        if self.pet.state == PetState.IDLE and not self.chat_busy and not self.input.isVisible() and not self.bubble.isVisible():
            import pet_care
            care_stats = pet_care.get_care_stats(self.cfg)
            # hoechstens alle 30 Min. betteln
            can_nag = time.monotonic() - getattr(self, "_last_care_nag", -1e9) > 1800
            if can_nag and care_stats["hunger"] < 35 and random.random() < 0.6:
                self._last_care_nag = time.monotonic()
                self._say(tr("say.care_hungry", name=self.user_name()), 6000)
            elif can_nag and care_stats["hygiene"] < 35 and random.random() < 0.6:
                self._last_care_nag = time.monotonic()
                self._say(tr("say.care_dirty"), 6000)
            else:
                self._say(random.choice(self.char_info().get("ambient_lines") or CHATTER_LINES))
        self._schedule_chatter()


def _single_instance():
    """Verhindert doppelte Instanzen (Mutex). Rueckgabe muss referenziert bleiben."""
    try:
        import win32api
        import win32event
        mutex = win32event.CreateMutex(None, False, "MochiDesktopPetMutex")
        if win32api.GetLastError() == 183:      # ERROR_ALREADY_EXISTS
            return None
        return mutex
    except Exception:
        return True


def main() -> int:
    sys.excepthook = lambda et, ev, tb: print("".join(traceback.format_exception(et, ev, tb)), file=sys.stderr)
    try:
        ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID(APP_ID)
    except Exception:
        pass

    lock = _single_instance()
    if lock is None:
        print("Desktop Cat laeuft bereits.")
        return 0

    app = QApplication(sys.argv)
    app.setApplicationName("Desktop Cat")
    app.setQuitOnLastWindowClosed(False)      # Pet lebt weiter, auch wenn Dialoge schliessen
    cfg = Config()
    from migrate_legacy import run_migrations
    run_migrations(cfg)                       # 4.x -> 5.x: Config bereinigen, altes Lively-Zimmer zurueckbauen

    buddy = Buddy(app, cfg)
    buddy.start()
    code = app.exec()

    worker = buddy._chat_worker
    if worker is not None and worker.isRunning() and not worker.wait(1500):
        os._exit(code)                          # Antwort haengt (Netz) -> hart beenden
    return code


if __name__ == "__main__":
    sys.exit(main())
