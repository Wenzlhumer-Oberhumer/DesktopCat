# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Einstellungsdialog: Katze, Fragen & Gemini, System - speichert direkt in config.json."""
from __future__ import annotations

import webbrowser

from PyQt6.QtCore import Qt, pyqtSignal
from PyQt6.QtGui import QPainter, QPixmap
from PyQt6.QtWidgets import (
    QApplication, QCheckBox, QComboBox, QDialog, QFormLayout, QFrame,
    QHBoxLayout, QLabel, QLineEdit, QMessageBox, QPushButton, QScrollArea,
    QSlider, QTabWidget, QVBoxLayout, QWidget,
)

import gemini
import auth_manager
from paths import set_autostart


try:
    from pet_sprites import CHARACTERS, Pose, draw_character, get_character_info
except ImportError:
    CHARACTERS = {}
    def get_character_info(cid):
        return {"name": cid, "species": "", "desc": "", "sound": "Miau~", "emoji": "🐾"}

NEW_ACCESSORIES = ("flower_crown", "headphones", "tail_bow", "bell_collar", "mini_backpack",
                   "strawberry_hat", "heart_glasses", "bat_wings", "teacup", "wizard_hat")

STYLE = """
QDialog {
    background-color: #202226;
    color: #F2F3F5;
}
QLabel {
    color: #E2E4E9;
    font: 10pt "Segoe UI";
}
QLabel#title {
    font: 700 16pt "Segoe UI";
    color: #FF8FB1;
}
QLabel#subtitle {
    color: #9AA0A6;
    font: 9pt "Segoe UI";
}
QLabel#section {
    font: 700 11pt "Segoe UI";
    color: #FFB3C6;
    margin-top: 4px;
}
QLabel#hint {
    color: #8D919B;
    font: 9pt "Segoe UI";
}
QLabel#status {
    font: 10pt "Segoe UI";
    font-weight: bold;
}
QLineEdit, QComboBox {
    background-color: #2D3036;
    color: #F2F3F5;
    border: 1px solid #484B54;
    border-radius: 8px;
    padding: 7px 10px;
    font: 10pt "Segoe UI";
}
QLineEdit:focus, QComboBox:focus {
    border: 1px solid #FF8FB1;
    background-color: #33363D;
}
QComboBox QAbstractItemView {
    background: #25272D;
    color: #F2F3F5;
    selection-background-color: #FF8FB1;
    selection-color: #202226;
    border: 1px solid #484B54;
    border-radius: 6px;
    padding: 4px;
}
QCheckBox {
    color: #F2F3F5;
    font: 10pt "Segoe UI";
    spacing: 8px;
}
QCheckBox::indicator {
    width: 18px;
    height: 18px;
    border-radius: 5px;
    border: 1px solid #4F525C;
    background: #2D3036;
}
QCheckBox::indicator:checked {
    background: #FF8FB1;
    border: 1px solid #FF8FB1;
}
QSlider::groove:horizontal {
    height: 6px;
    background: #383A42;
    border-radius: 3px;
}
QSlider::sub-page:horizontal {
    background: #FF8FB1;
    border-radius: 3px;
}
QSlider::handle:horizontal {
    background: #FFFFFF;
    width: 16px;
    height: 16px;
    margin: -5px 0;
    border-radius: 8px;
}
QSlider::handle:horizontal:hover {
    background: #FFE4EC;
}
QPushButton {
    background-color: #353840;
    color: #F2F3F5;
    border: 1px solid #444750;
    border-radius: 8px;
    padding: 8px 16px;
    font: 10pt "Segoe UI";
}
QPushButton:hover {
    background-color: #434650;
    border-color: #555964;
}
QPushButton#google {
    background-color: #4285F4;
    color: #FFFFFF;
    font-weight: 600;
    border: none;
    padding: 9px 16px;
}
QPushButton#google:hover {
    background-color: #5393FF;
}
QPushButton#google:disabled {
    background-color: #333C48;
    color: #79828F;
}
QPushButton#danger {
    background-color: #4A2E35;
    color: #FF8FB1;
    border: 1px solid #633640;
}
QPushButton#danger:hover {
    background-color: #5A353E;
}
QPushButton#primary {
    background-color: #FF8FB1;
    color: #202226;
    font-weight: 700;
    border: none;
    padding: 8px 20px;
}
QPushButton#primary:hover {
    background-color: #FFA5C0;
}
QPushButton#hide_btn {
    background-color: #383442;
    color: #D8B4FE;
    border: 1px solid #5B4875;
}
QPushButton#hide_btn:hover {
    background-color: #493F5A;
}
QTabWidget::pane {
    border: 1px solid #383B44;
    background: #25282E;
    border-radius: 12px;
    padding: 4px;
}
QTabBar::tab {
    background: #1C1E22;
    color: #9AA0AA;
    padding: 10px 18px;
    border-top-left-radius: 8px;
    border-top-right-radius: 8px;
    margin-right: 4px;
    font: 600 10pt "Segoe UI";
}
QTabBar::tab:selected {
    background: #25282E;
    color: #FF8FB1;
    border: 1px solid #383B44;
    border-bottom: none;
}
QTabBar::tab:hover:!selected {
    background: #2B2E35;
    color: #F2F3F5;
}
QScrollArea {
    background: transparent;
    border: none;
}
QScrollBar:vertical {
    background: #1C1E22;
    width: 8px;
    border-radius: 4px;
    margin: 2px;
}
QScrollBar::handle:vertical {
    background: #474A54;
    min-height: 24px;
    border-radius: 4px;
}
QScrollBar::handle:vertical:hover {
    background: #FF8FB1;
}
QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {
    height: 0px;
}
QFrame#card {
    background-color: #2B2E35;
    border: 1px solid #3A3D46;
    border-radius: 10px;
    padding: 12px;
}
"""


class SettingsDialog(QDialog):
    hide_pet_requested = pyqtSignal()

    def __init__(self, cfg, parent=None):
        super().__init__(parent)
        self.cfg = cfg

        import i18n
        self.setWindowTitle(i18n.tr("settings.title"))
        self.setWindowFlag(Qt.WindowType.WindowStaysOnTopHint, True)
        self.resize(650, 560)
        self.setMinimumSize(560, 460)
        self.setStyleSheet(STYLE)

        root = QVBoxLayout(self)
        root.setContentsMargins(20, 16, 20, 16)
        root.setSpacing(12)

        title = QLabel("🐾  Desktop Cat – Einstellungen")
        title.setObjectName("title")
        subtitle = QLabel("Name, Figur, Accessoires, Gemini-Key und wie oft ich dich etwas frage.")
        subtitle.setObjectName("subtitle")
        root.addWidget(title)
        root.addWidget(subtitle)

        self.tabs = QTabWidget()
        root.addWidget(self.tabs, 1)
        self._build_tab_appearance()
        self._build_tab_ai()
        self._build_tab_system()

        footer = QHBoxLayout()
        footer.setSpacing(10)
        footer.addStretch(1)
        cancel_btn = QPushButton(i18n.tr("settings.cancel"))
        cancel_btn.clicked.connect(self.reject)
        footer.addWidget(cancel_btn)
        save_btn = QPushButton(i18n.tr("settings.save"))
        save_btn.setObjectName("primary")
        save_btn.setDefault(True)
        save_btn.clicked.connect(self._save)
        footer.addWidget(save_btn)
        root.addLayout(footer)

        self._refresh_auth_ui()
        self._update_character_preview()

    # ==================================================================================
    #  Helper fuer scrollbare Tabs
    # ==================================================================================
    def _create_scrollable_tab(self, tab_title: str) -> QVBoxLayout:
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        container = QWidget()
        layout = QVBoxLayout(container)
        layout.setContentsMargins(16, 16, 16, 16)
        layout.setSpacing(14)
        scroll.setWidget(container)
        self.tabs.addTab(scroll, tab_title)
        return layout

    @staticmethod
    def _with_label(slider: QSlider, label: QLabel, suffix: str) -> QWidget:
        box = QWidget()
        lay = QHBoxLayout(box)
        lay.setContentsMargins(0, 0, 0, 0)
        label.setMinimumWidth(64)
        label.setAlignment(Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter)
        slider.valueChanged.connect(lambda v: label.setText(f"{v}{suffix}"))
        label.setText(f"{slider.value()}{suffix}")
        lay.addWidget(slider, 1)
        lay.addWidget(label)
        return box

    # ==================================================================================
    #  Tab 1: 🎨 Aussehen & Style
    # ==================================================================================
    def _build_tab_appearance(self) -> None:
        import i18n
        lay = self._create_scrollable_tab(i18n.tr("settings.tab_appearance"))

        # Card: Charakter-Wahl & Live-Preview
        card_char = QFrame()
        card_char.setObjectName("card")
        card_char_lay = QVBoxLayout(card_char)
        card_char_lay.setSpacing(10)

        sec_lbl = QLabel("🎭  Charakter & Aussehen")
        sec_lbl.setObjectName("section")
        card_char_lay.addWidget(sec_lbl)

        form = QFormLayout()
        form.setSpacing(10)

        self.user_name_edit = QLineEdit(str(self.cfg.get("pet.user_name", "Boss")))
        self.user_name_edit.setPlaceholderText("Boss (Standard)")
        form.addRow("Dein Name / Anrede:", self.user_name_edit)

        self.char_combo = QComboBox()
        self.char_combo.setSizeAdjustPolicy(QComboBox.SizeAdjustPolicy.AdjustToMinimumContentsLengthWithIcon)
        self.char_combo.setMinimumContentsLength(14)
        cur_char = str(self.cfg.get("pet.character", "cat_mochi"))
        try:
            import pet_care
            from memory_store import get_memory_store
            _store = get_memory_store()
            _unlocked = lambda c: pet_care.is_character_unlocked(c, _store)
        except Exception:
            _unlocked = lambda c: (True, 1, 0)
        for cid, ci in CHARACTERS.items():
            ok, lvl, _ = _unlocked(cid)
            label = f"{ci.get('emoji', '🐾')}  {ci.get('name', cid)} ({ci.get('species', '')})"
            self.char_combo.addItem(label if ok else f"🔒 {label} – ab Level {lvl}", cid)
            if not ok:   # gesperrte Figuren nicht waehlbar (Freischalt-Baum nicht umgehen)
                self.char_combo.model().item(self.char_combo.count() - 1).setEnabled(False)
        self.char_combo.setCurrentIndex(max(0, self.char_combo.findData(cur_char)))
        self.char_combo.setEnabled(bool(CHARACTERS))
        self.char_combo.currentIndexChanged.connect(self._update_character_preview)
        form.addRow("Figur:", self.char_combo)

        # Outfit / Zubehör
        self.worn_combo = QComboBox()
        self.worn_combo.setSizeAdjustPolicy(QComboBox.SizeAdjustPolicy.AdjustToMinimumContentsLengthWithIcon)
        self.worn_combo.setMinimumContentsLength(14)
        outfit_options = [
            ("", "Keines (Standard)"),
            ("cozy_set", "🧶  Gemütliches Set: Strickjacke, Schal & Ohrwärmer"),
            ("knitted_cardigan", "🧶  Salbeigrüne Strickjacke"),
            ("cozy_scarf", "🧣  Kuschelschal in Lavendel"),
            ("earmuffs", "🎧  Flauschige Ohrwärmer"),
            ("bow", "🎀  Schleife"),
            ("bandana", "🧣  Halstuch"),
            ("scarf", "🧣  Winterschal"),
            ("party_hat", "🎉  Partyhut"),
            ("sunglasses", "🕶️  Sonnenbrille"),
            ("crown", "👑  Königliche Krone"),
            ("hacker_glasses", "💻  Hacker-Brille"),
            ("nightcap", "🌙  Schlafmütze"),
            ("beanie", "🧢  Beanie-Mütze"),
            ("umbrella", "☂️  Regenschirm"),
            *((aid, i18n.tr(_key)) for aid in NEW_ACCESSORIES for _key in (f"acc.{aid}",)),
            ("gold_sparkle", "✨  Goldener Glanz"),
        ]
        self._outfit_options = outfit_options
        self._fill_worn_combo(str(cur_char), str(self.cfg.get("fun.worn", "")).strip())
        self.char_combo.currentIndexChanged.connect(lambda *_: (self._fill_worn_combo(
            str(self.char_combo.currentData() or ""), str(self.worn_combo.currentData() or "")),
            self._update_character_preview()))
        self.worn_combo.currentIndexChanged.connect(self._update_character_preview)
        form.addRow(i18n.tr("settings.worn_accessory"), self.worn_combo)

        card_char_lay.addLayout(form)

        # Live-Vorschau Box
        self.preview_box = QFrame()
        self.preview_box.setStyleSheet("background-color: #212328; border: 1px dashed #4F525C; border-radius: 8px; padding: 10px;")
        prev_lay = QVBoxLayout(self.preview_box)
        prev_lay.setSpacing(4)
        self.prev_image = QLabel()
        self.prev_image.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.prev_image.setMinimumHeight(180)
        self.prev_image.setStyleSheet("border: none; background: transparent; padding: 0;")
        self.prev_title = QLabel()
        self.prev_title.setStyleSheet("font-weight: bold; color: #FF8FB1; font-size: 11pt;")
        self.prev_desc = QLabel()
        self.prev_desc.setWordWrap(True)
        self.prev_desc.setStyleSheet("color: #CCD0D9; font-size: 9pt;")
        self.prev_sound = QLabel()
        self.prev_sound.setWordWrap(True)
        self.prev_sound.setStyleSheet("color: #FFB3C6; font-style: italic; font-size: 9pt;")
        prev_lay.addWidget(self.prev_image)
        prev_lay.addWidget(self.prev_title)
        prev_lay.addWidget(self.prev_desc)
        prev_lay.addWidget(self.prev_sound)
        card_char_lay.addWidget(self.preview_box)

        lay.addWidget(card_char)

        # Card: Visuelle Anpassungen (Transparenz & Größe)
        card_vis = QFrame()
        card_vis.setObjectName("card")
        card_vis_lay = QVBoxLayout(card_vis)
        card_vis_lay.setSpacing(10)

        vis_title = QLabel("✨  Transparenz & Skalierung")
        vis_title.setObjectName("section")
        card_vis_lay.addWidget(vis_title)

        form_vis = QFormLayout()
        form_vis.setSpacing(10)

        # Deckkraft / Transparenz
        self.opacity_slider = QSlider(Qt.Orientation.Horizontal)
        self.opacity_slider.setRange(30, 100)
        cur_op = int(float(self.cfg.get("pet.opacity", 1.0)) * 100)
        self.opacity_slider.setValue(max(30, min(100, cur_op)))
        self.opacity_lbl = QLabel()
        form_vis.addRow(i18n.tr("settings.opacity"), self._with_label(self.opacity_slider, self.opacity_lbl, " %"))

        # Größe
        self.scale = QSlider(Qt.Orientation.Horizontal)
        self.scale.setRange(60, 180)
        self.scale.setValue(int(float(self.cfg.get("pet.scale", 1.0)) * 100))
        self.scale_lbl = QLabel()
        form_vis.addRow("Größe:", self._with_label(self.scale, self.scale_lbl, " %"))

        # Wetter-Outfits
        fun = self.cfg.get("fun", {}) if isinstance(self.cfg.get("fun"), dict) else {}
        self.weather_outfits_chk = QCheckBox("Wetter-Outfits automatisch anziehen")
        self.weather_outfits_chk.setToolTip('Zum Wetter passende Accessoires wie Regenschirm oder Sonnenbrille ergänzen.')
        self.weather_outfits_chk.setChecked(bool(fun.get("weather_outfits", True)))
        form_vis.addRow("", self.weather_outfits_chk)

        card_vis_lay.addLayout(form_vis)
        lay.addWidget(card_vis)
        lay.addStretch(1)

    def _fill_worn_combo(self, char_id: str, current: str) -> None:
        """Nur Zubehoer anbieten, das zur Figur passt; ein nicht erlaubtes getragenes Stueck faellt weg."""
        from accessories import allowed_accessories
        allowed = set(allowed_accessories(char_id))
        keep = {"", "gold_sparkle"}
        parts = {"cozy_set": {"knitted_cardigan", "cozy_scarf", "earmuffs"}}
        self.worn_combo.blockSignals(True)
        self.worn_combo.clear()
        for wid, wlabel in self._outfit_options:
            if wid in keep or wid in allowed or (wid in parts and parts[wid] <= allowed):
                self.worn_combo.addItem(wlabel, wid)
        idx = self.worn_combo.findData(current)
        self.worn_combo.setCurrentIndex(idx if idx >= 0 else 0)
        self.worn_combo.blockSignals(False)

    def _update_character_preview(self) -> None:
        cid = self.char_combo.currentData()
        if not cid:
            return
        info = get_character_info(str(cid))
        name = info.get("name", "Buddy")
        emoji = info.get("emoji", "🐾")
        species = info.get("species", "")
        desc = info.get("desc", "")
        sound = info.get("sound", "Miau~")
        self.prev_title.setText(f"{emoji}  {name} – {species}")
        self.prev_desc.setText(desc)
        self.prev_sound.setText(f"Typischer Spruch: „{sound}“")
        worn = str(self.worn_combo.currentData() or "")
        accessories = ("knitted_cardigan", "cozy_scarf", "earmuffs") if worn == "cozy_set" else (
            (worn,) if worn and worn != "gold_sparkle" else ()
        )
        pose = Pose(accessories=accessories, sparkles=0.5 if worn == "gold_sparkle" else None)
        pixmap = QPixmap(180, 180)
        pixmap.fill(Qt.GlobalColor.transparent)
        painter = QPainter(pixmap)
        try:
            painter.scale(180.0 / 160.0, 180.0 / 160.0)
            draw_character(painter, pose, str(cid))
        finally:
            painter.end()
        self.prev_image.setPixmap(pixmap)

    # ==================================================================================
    #  Tab 2: Gemini & Fragen
    # ==================================================================================
    def _build_tab_ai(self) -> None:
        import i18n
        lay = self._create_scrollable_tab(i18n.tr("settings.tab_ai"))

        card_ai = QFrame()
        card_ai.setObjectName("card")
        ai_lay = QVBoxLayout(card_ai)
        ai_lay.setSpacing(12)

        sec_lbl = QLabel("🧠  Google Gemini – eigener Gratis-Key")
        sec_lbl.setObjectName("section")
        ai_lay.addWidget(sec_lbl)

        self.status_lbl = QLabel()
        self.status_lbl.setObjectName("status")
        ai_lay.addWidget(self.status_lbl)

        steps = QLabel("1. „API-Key holen“ klicken & mit Google-Konto anmelden\n"
                       "2. „Create API key“ wählen & Key kopieren\n"
                       "3. Hier einfügen → „Prüfen & speichern“")
        steps.setObjectName("hint")
        ai_lay.addWidget(steps)

        self.key_edit = QLineEdit()
        self.key_edit.setEchoMode(QLineEdit.EchoMode.Password)
        self.key_edit.setPlaceholderText("Gemini-Key einfügen (beginnt mit AIza…)")
        self.key_edit.textChanged.connect(lambda t: self.save_key_btn.setEnabled(bool(t.strip())))
        ai_lay.addWidget(self.key_edit)

        btn_box = QHBoxLayout()
        btn_box.setSpacing(10)
        get_key_btn = QPushButton("API-Key holen")
        get_key_btn.setObjectName("google")
        get_key_btn.clicked.connect(lambda: webbrowser.open(gemini.KEY_URL))
        btn_box.addWidget(get_key_btn, 1)
        self.save_key_btn = QPushButton("Prüfen & speichern")
        self.save_key_btn.setObjectName("primary")
        self.save_key_btn.setEnabled(False)
        self.save_key_btn.clicked.connect(self._on_save_key)
        btn_box.addWidget(self.save_key_btn)
        self.logout_btn = QPushButton("Key entfernen")
        self.logout_btn.setObjectName("danger")
        self.logout_btn.clicked.connect(self._on_logout_click)
        btn_box.addWidget(self.logout_btn)
        ai_lay.addLayout(btn_box)

        self.ai_enabled = QCheckBox("Gemini fürs freie Plaudern verwenden")
        self.ai_enabled.setChecked(bool(self.cfg.get("ai.enabled", True)))
        self.ai_enabled.toggled.connect(self._refresh_auth_ui)
        ai_lay.addWidget(self.ai_enabled)

        access_hint = QLabel("Der Key liegt sicher in der Windows-Anmeldeinformationsverwaltung. "
                             "Ohne Key plaudere ich mit eingebauten Sprüchen - alles andere funktioniert trotzdem.")
        access_hint.setWordWrap(True)
        access_hint.setObjectName("hint")
        ai_lay.addWidget(access_hint)
        lay.addWidget(card_ai)

        card = QFrame()
        card.setObjectName("card")
        card_lay = QVBoxLayout(card)
        card_lay.setSpacing(10)
        sec = QLabel("💬  Kleine Fragen")
        sec.setObjectName("section")
        card_lay.addWidget(sec)
        form = QFormLayout()
        form.setSpacing(10)
        daily = self.cfg.get("daily", {}) if isinstance(self.cfg.get("daily"), dict) else {}
        self.curious_chk = QCheckBox("Kleine Fragen & Mitmachaktionen automatisch anbieten")
        self.curious_chk.setChecked(bool(daily.get("curious", True)))
        form.addRow("", self.curious_chk)
        self.interaction_frequency = QComboBox()
        for key, label in [("calm", "Selten · frühestens alle 90 Min."),
                           ("normal", "Normal · frühestens alle 45 Min."),
                           ("often", "Öfter · frühestens alle 20 Min.")]:
            self.interaction_frequency.addItem(label, key)
        self.interaction_frequency.setCurrentIndex(max(0, self.interaction_frequency.findData(daily.get("interaction_frequency", "normal"))))
        self.interaction_frequency.setEnabled(self.curious_chk.isChecked())
        self.curious_chk.toggled.connect(self.interaction_frequency.setEnabled)
        form.addRow("Häufigkeit:", self.interaction_frequency)
        self.bedtime_edit = QLineEdit(str(daily.get("bedtime", "23:00")))
        self.bedtime_edit.setPlaceholderText("z. B. 23:00 (leer = aus)")
        form.addRow("Schlafenszeit:", self.bedtime_edit)
        card_lay.addLayout(form)
        lay.addWidget(card)
        lay.addStretch(1)

    # ==================================================================================
    #  Tab 3: System
    # ==================================================================================
    def _build_tab_system(self) -> None:
        import i18n
        lay = self._create_scrollable_tab(i18n.tr("settings.tab_system"))

        card_sys = QFrame()
        card_sys.setObjectName("card")
        card_sys_lay = QVBoxLayout(card_sys)
        card_sys_lay.setSpacing(10)
        sec_lbl = QLabel("💻  System & Startverhalten")
        sec_lbl.setObjectName("section")
        card_sys_lay.addWidget(sec_lbl)
        form_sys = QFormLayout()
        form_sys.setSpacing(10)
        self.autostart = QCheckBox("Automatisch mit Windows starten")
        self.autostart.setChecked(bool(self.cfg.get("autostart", True)))
        form_sys.addRow("", self.autostart)
        self.auto_update = QCheckBox("Automatisch nach neuen Updates suchen")
        self.auto_update.setChecked(bool(self.cfg.get("update.auto", True)))
        form_sys.addRow("", self.auto_update)
        self.always_on_top_chk = QCheckBox(i18n.tr("settings.always_on_top"))
        self.always_on_top_chk.setChecked(bool(self.cfg.get("pet.always_on_top", True)))
        form_sys.addRow("", self.always_on_top_chk)
        self.sound_enabled_chk = QCheckBox(i18n.tr("settings.sound_enabled"))
        self.sound_enabled_chk.setChecked(bool(self.cfg.get("pet.sound_enabled", True)))
        form_sys.addRow("", self.sound_enabled_chk)
        card_sys_lay.addLayout(form_sys)
        lay.addWidget(card_sys)

        card_act = QFrame()
        card_act.setObjectName("card")
        card_act_lay = QVBoxLayout(card_act)
        card_act_lay.setSpacing(8)
        act_lbl = QLabel("⚡  Aktionen")
        act_lbl.setObjectName("section")
        card_act_lay.addWidget(act_lbl)
        hide_btn = QPushButton(i18n.tr("settings.hide_pet_btn"))
        hide_btn.setObjectName("hide_btn")
        hide_btn.clicked.connect(self._on_hide_pet_click)
        card_act_lay.addWidget(hide_btn)
        wipe_btn = QPushButton(i18n.tr("data.btn_wipe_all"))
        wipe_btn.setObjectName("danger")
        wipe_btn.clicked.connect(self._on_wipe_data)
        card_act_lay.addWidget(wipe_btn)
        lay.addWidget(card_act)
        lay.addStretch(1)

    def _on_hide_pet_click(self) -> None:
        self.hide_pet_requested.emit()
        self.accept()

    def _on_wipe_data(self) -> None:
        """"Meine Daten loeschen": alles in der lokalen Datenbank samt Freundschaft; Buddy setzt die Config zurueck."""
        import i18n
        ans = QMessageBox.warning(self, i18n.tr("data.wipe_title"), i18n.tr("data.wipe_text"),
                                  QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No,
                                  QMessageBox.StandardButton.No)
        if ans == QMessageBox.StandardButton.Yes:
            from memory_store import get_memory_store
            get_memory_store().wipe_everything()
            QMessageBox.information(self, i18n.tr("data.reset_title"), i18n.tr("data.reset_text"))

    # ==================================================================================
    #  Auth & Key Handling (Dual-Login Option A & C)
    # ==================================================================================
    def _set_status(self, text: str, color: str) -> None:
        self.status_lbl.setText(text)
        self.status_lbl.setStyleSheet(f"color: {color};")

    def _refresh_auth_ui(self) -> None:
        mode = auth_manager.get_auth_manager().get_auth_mode()
        if not self.ai_enabled.isChecked():
            self._set_status('⚪  KI ausgeschaltet – lokale Funktionen bleiben verfügbar', '#A0A5B5')
            self.logout_btn.setVisible(mode == 'apikey')
        elif mode == "apikey":
            self._set_status("🟢  API-Key gespeichert – KI nutzt dein eigenes API-Konto", "#79D279")
            self.logout_btn.setVisible(True)
        else:
            self._set_status("⚪  Offline-Modus (Kein API-Key hinterlegt)", "#A0A5B5")
            self.logout_btn.setVisible(False)

    def _on_save_key(self) -> None:
        key = self.key_edit.text().strip()
        self._set_status("🔄  Prüfe Key…", "#8D919B")
        QApplication.setOverrideCursor(Qt.CursorShape.WaitCursor)
        QApplication.processEvents()
        try:
            gemini.validate_key(key)
            gemini.save_key(key)
        except Exception as exc:  # noqa: BLE001
            self._set_status(f"❌  {exc}", "#FF8F8F")
            return
        finally:
            QApplication.restoreOverrideCursor()
        self.key_edit.clear()
        self._refresh_auth_ui()
        parent = self.parent()
        if parent and hasattr(parent, "celebrate"):
            parent.celebrate()

    def _on_logout_click(self) -> None:
        if QMessageBox.question(self, "Key entfernen", "Gemini-Key wirklich entfernen? Danach arbeite ich offline.",
                                QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No) != QMessageBox.StandardButton.Yes:
            return
        gemini.clear_key()
        self._refresh_auth_ui()

    # ==================================================================================
    #  Speichern
    # ==================================================================================
    def _save(self) -> None:
        c = self.cfg
        char = self.char_combo.currentData()
        if char:
            c.set("pet.character", str(char))
        c.set("fun.worn", str(self.worn_combo.currentData() or ""))
        c.set("pet.user_name", self.user_name_edit.text().strip() or "Boss")
        c.set("pet.opacity", self.opacity_slider.value() / 100.0)
        c.set("pet.scale", self.scale.value() / 100.0)
        c.set("pet.always_on_top", self.always_on_top_chk.isChecked())
        c.set("pet.sound_enabled", self.sound_enabled_chk.isChecked())
        c.set("fun.weather_outfits", self.weather_outfits_chk.isChecked())
        c.set("ai.enabled", self.ai_enabled.isChecked())
        c.set("daily.curious", self.curious_chk.isChecked())
        c.set("daily.interaction_frequency", self.interaction_frequency.currentData())
        c.set("daily.bedtime", self.bedtime_edit.text().strip())
        c.set("autostart", self.autostart.isChecked())
        set_autostart(self.autostart.isChecked())
        c.set("update.auto", self.auto_update.isChecked())
        c.save()
        self.accept()
