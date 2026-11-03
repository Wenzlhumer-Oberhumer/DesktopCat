# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Florian Oberhumer und Stefan Wenzlhumer - Desktop Cat (siehe LICENSE)
"""Internationalisierung (i18n) fuer Desktop Cat (Phase 7).

Unterstuetzt Deutsch ('de') und Englisch ('en').
"""
from __future__ import annotations

from typing import Any

_LANG = "de"

STRINGS: dict[str, dict[str, str]] = {
    # -- Kontext- & Tray-Menue ---------------------------------------------------------
    "menu.hide_pet": {
        "de": "🙈  {name} ausblenden (Päuschen)",
        "en": "🙈  Hide {name} (Take a break)",
    },
    "menu.show_pet": {
        "de": "👁️  {name} wieder anzeigen",
        "en": "👁️  Show {name}",
    },
    "menu.focus_mode": {
        "de": "🎯  Fokus-Modus (Katze pausieren)",
        "en": "🎯  Focus Mode (Pause pet)",
    },
    "menu.end_focus_mode": {
        "de": "🎯  Fokus-Modus beenden",
        "en": "🎯  End Focus Mode",
    },
    "menu.feed_pet": {
        "de": "🐟  {name} füttern (Leckerli)",
        "en": "🐟  Feed {name} (Treat)",
    },
    "menu.character_tree": {
        "de": "🌳  Charakter-Baum & Tamagotchi",
        "en": "🌳  Character Tree & Tamagotchi",
    },
    "menu.laser": {
        "de": "🔴 Laserpointer jagen",
        "en": "🔴 Chase laser pointer",
    },
    "menu.ghost_mode": {
        "de": "👻 Durchklick-Modus (Geist)",
        "en": "👻 Click-through mode (Ghost)",
    },
    "care.hunger": {
        "de": "Hunger & Appetit",
        "en": "Hunger & Appetite",
    },
    "care.happiness": {
        "de": "Laune & Zufriedenheit",
        "en": "Happiness & Mood",
    },
    "care.feed_btn": {
        "de": "🥣  Füttern",
        "en": "🥣  Feed",
    },
    "care.pet_btn": {
        "de": "💖  Streicheln",
        "en": "💖  Pet",
    },
    "care.locked": {
        "de": "🔒 Level {lvl} nötig",
        "en": "🔒 Level {lvl} required",
    },
    "care.unlock_req": {
        "de": "Freischaltung ab Level {lvl} ({pts} FP)",
        "en": "Unlocks at Level {lvl} ({pts} FP)",
    },
    "care.activate": {
        "de": "Auswählen",
        "en": "Activate",
    },
    "care.active": {
        "de": "✔ Aktiv",
        "en": "✔ Active",
    },
    "care.tree_title": {
        "de": "🌳 Charakter-Baum & Haustier-Pflege",
        "en": "🌳 Character Tree & Pet Care",
    },
    "care.tree_subtitle": {
        "de": "Pflege deine Katze, sammle Freundschaftspunkte und schalte alle 17 Gefährten frei!",
        "en": "Care for your pet, earn friendship points, and unlock all 17 companions!",
    },
    "care.tab_tree": {
        "de": "🌳  Charakter-Baum",
        "en": "🌳  Character Tree",
    },
    "care.tab_trophies": {
        "de": "🏆  Trophäen & Quests",
        "en": "🏆  Trophies & Quests",
    },
    "care.tab_games": {
        "de": "🎮  Minispiele & Zimmer",
        "en": "🎮  Minigames & Room",
    },
    "game.yarn_title": {
        "de": "🧶  Wollknäuel-Fangen",
        "en": "🧶  Yarn Ball Catch",
    },
    "game.yarn_desc": {
        "de": "Wirf das Wollknäuel über den Bildschirm – dein Tier jagt hinterher und kickt es zurück!",
        "en": "Fling the yarn ball across your desktop – your pet chases it and kicks it back!",
    },
    "game.yarn_btn": {
        "de": "🧶  Wollknäuel werfen",
        "en": "🧶  Throw Yarn Ball",
    },
    "furniture.bed_title": {
        "de": "🛋️  Kuscheliges Katzenbett",
        "en": "🛋️  Cozy Pet Bed",
    },
    "furniture.bed_desc": {
        "de": "Platziere ein weiches Körbchen am Desktop. Dein Tier kuschelt sich zum Schlafen hinein!",
        "en": "Place a soft basket on your desktop. Your pet curls up inside when sleeping!",
    },
    "furniture.bed_btn": {
        "de": "🛋️  Katzenbett ein-/ausblenden",
        "en": "🛋️  Toggle Pet Bed",
    },
    "menu.yarn_game": {
        "de": "🧶  Wollknäuel werfen",
        "en": "🧶  Throw Yarn Ball",
    },
    "menu.hide_bed": {
        "de": "🛏️ Bett ausblenden",
        "en": "🛏️ Hide bed",
    },
    "menu.show_bed": {
        "de": "🛏️ Bett einblenden",
        "en": "🛏️ Show bed",
    },
    "menu.sub_learn": {
        "de": "💖  Freundschaft & Lernen",
        "en": "💖  Friendship & Learning",
    },
    "tray.pet_hidden_notify": {
        "de": "{name} macht ein Päuschen! 💤 Klicke auf das Icon in der Taskleiste oder drücke {hotkey}, um sie zurückzuholen.",
        "en": "{name} is taking a break! 💤 Click the taskbar icon or press {hotkey} to bring them back.",
    },
    "menu.enter_key": {
        "de": "🔑  Gemini-Key eintragen",
        "en": "🔑  Enter Gemini Key",
    },
    "menu.input": {
        "de": "💬  Befehl eingeben",
        "en": "💬  Enter Command",
    },
    "menu.friendship": {
        "de": "💖  Freundschaft",
        "en": "💖  Friendship",
    },
    "menu.photo": {
        "de": "📸  Foto mit {name}",
        "en": "📸  Photo with {name}",
    },
    "menu.onboarding": {
        "de": "✨  Kennenlernen wiederholen",
        "en": "✨  Repeat Onboarding",
    },
    "menu.choose_char": {
        "de": "🎭  Charakter wählen",
        "en": "🎭  Choose Character",
    },
    "menu.tricks": {
        "de": "✨  Tricks & Spaß",
        "en": "✨  Tricks & Fun",
    },
    "menu.dance": {
        "de": "💃  {name}, tanz für mich!",
        "en": "💃  {name}, dance for me!",
    },
    "menu.cool": {
        "de": "🕶️  Coole Pose (Sonnenbrille)",
        "en": "🕶️  Cool Pose (Sunglasses)",
    },
    "menu.push": {
        "de": "💨  Hau-Ruck! Schiebe-Animation",
        "en": "💨  Heave-ho! Push animation",
    },
    "menu.chase": {
        "de": "🐭  Fang die Maus! (15 s)",
        "en": "🐭  Catch the mouse! (15 s)",
    },
    "menu.treat": {
        "de": "🍖  Leckerli geben",
        "en": "🍖  Give a treat",
    },
    "menu.sleep": {
        "de": "💤  Schlafen legen",
        "en": "💤  Go to sleep",
    },
    "menu.wake": {
        "de": "🐾  Aufwecken",
        "en": "🐾  Wake up",
    },
    "menu.reset_taskbar": {
        "de": "🏠  Zur Taskleiste zurücksetzen",
        "en": "🏠  Reset to Taskbar",
    },
    "menu.settings": {
        "de": "⚙️  Einstellungen",
        "en": "⚙️  Settings",
    },
    "menu.about": {
        "de": "ℹ️  Über Desktop Cat (v{version})",
        "en": "ℹ️  About Desktop Cat (v{version})",
    },
    "menu.quit": {
        "de": "👋  Beenden",
        "en": "👋  Quit",
    },
    "menu.check_updates": {
        "de": "🔄 Nach Updates suchen",
        "en": "🔄 Check for Updates",
    },
    "menu.install_update": {
        "de": "✨ Update auf v{version} installieren",
        "en": "✨ Install update to v{version}",
    },

    # -- Einstellungen -----------------------------------------------------------------
    "settings.title": {
        "de": "Einstellungen – Desktop Cat",
        "en": "Settings – Desktop Cat",
    },
    "settings.language": {
        "de": "Sprache:",
        "en": "Language:",
    },
    "settings.general": {
        "de": "Allgemein",
        "en": "General",
    },
    "settings.ai": {
        "de": "KI & Gehirn",
        "en": "AI & Brain",
    },
    "settings.wellbeing": {
        "de": "Wohlbefinden",
        "en": "Wellbeing",
    },
    "settings.privacy": {
        "de": "Datenschutz",
        "en": "Privacy",
    },
    "settings.autostart": {
        "de": "Mit Windows starten (Autostart)",
        "en": "Start with Windows (Autostart)",
    },
    "settings.wander": {
        "de": "Autonomes Wandern am Bildschirm",
        "en": "Autonomous wandering on screen",
    },
    "settings.pet_name": {
        "de": "Name der Figur:",
        "en": "Pet Name:",
    },
    "settings.user_name": {
        "de": "Wie soll die Figur dich nennen?",
        "en": "What should your pet call you?",
    },
    "settings.save": {
        "de": "Speichern",
        "en": "Save",
    },
    "settings.cancel": {
        "de": "Abbrechen",
        "en": "Cancel",
    },
    "settings.tab_appearance": {
        "de": "🎨  Aussehen & Style",
        "en": "🎨  Appearance & Style",
    },
    "settings.tab_behavior": {
        "de": "🐾  Verhalten & Katze",
        "en": "🐾  Behavior & Pet",
    },
    "settings.tab_ai": {
        "de": "🤖  Gemini-KI & Sprache",
        "en": "🤖  Gemini AI & Language",
    },
    "settings.tab_wellbeing": {
        "de": "🌿  Wohlbefinden & Alltag",
        "en": "🌿  Wellbeing & Daily",
    },
    "settings.tab_system": {
        "de": "⚙️  System & Hotkeys",
        "en": "⚙️  System & Hotkeys",
    },
    "settings.opacity": {
        "de": "Deckkraft / Transparenz:",
        "en": "Opacity / Transparency:",
    },
    "settings.always_on_top": {
        "de": "Immer im Vordergrund (über allen Fenstern)",
        "en": "Always on top (above all windows)",
    },
    "settings.sound_enabled": {
        "de": "Sound-Effekte bei Klicks & Aktionen",
        "en": "Sound effects on clicks & actions",
    },
    "settings.bubble_seconds": {
        "de": "Sprechblasen-Dauer:",
        "en": "Speech bubble duration:",
    },
    "acc.flower_crown": {
        "de": "🌸  Blumenkranz",
        "en": "🌸  Flower crown",
    },
    "acc.headphones": {
        "de": "🎧  Mini-Kopfhörer",
        "en": "🎧  Mini headphones",
    },
    "acc.tail_bow": {
        "de": "🎀  Schwanzschleife",
        "en": "🎀  Tail bow",
    },
    "acc.bell_collar": {
        "de": "🔔  Glöckchen-Halsband",
        "en": "🔔  Bell collar",
    },
    "acc.mini_backpack": {
        "de": "🎒  Mini-Rucksack",
        "en": "🎒  Mini backpack",
    },
    "acc.strawberry_hat": {
        "de": "🍓  Erdbeermütze",
        "en": "🍓  Strawberry hat",
    },
    "acc.heart_glasses": {
        "de": "💖  Herzbrille",
        "en": "💖  Heart glasses",
    },
    "acc.bat_wings": {
        "de": "🦇  Fledermausflügel",
        "en": "🦇  Bat wings",
    },
    "acc.teacup": {
        "de": "🍵  Teetasse",
        "en": "🍵  Teacup",
    },
    "acc.wizard_hat": {
        "de": "🧙  Zauberhut",
        "en": "🧙  Wizard hat",
    },
    "settings.worn_accessory": {
        "de": "Outfit / Accessoire:",
        "en": "Outfit / Accessory:",
    },
    "settings.preview_title": {
        "de": "Charakter-Vorschau",
        "en": "Character Preview",
    },
    "settings.hide_pet_btn": {
        "de": "🙈  Katze jetzt ausblenden (Päuschen)",
        "en": "🙈  Hide pet now (Take a break)",
    },
    "settings.open_cfg": {
        "de": "config.json öffnen",
        "en": "Open config.json",
    },
    "settings.my_data": {
        "de": "🔒  Meine Daten",
        "en": "🔒  My Data",
    },

    # -- Standard-Sprechblasen-Meldungen ------------------------------------------------
    "bubble.working": {
        "de": "Ich bin dran... 🐾",
        "en": "Working on it... 🐾",
    },
    "bubble.busy_wait": {
        "de": "Moment, ich bin noch dran... 🛠️",
        "en": "One moment, still working... 🛠️",
    },
    "bubble.done": {
        "de": "Fertig! ✨  ",
        "en": "Done! ✨  ",
    },
    "bubble.timer_expired": {
        "de": "⏰ {sound}, {user}! Dein Timer für „{label}“ ({time_hint}) ist abgelaufen! {emoji}",
        "en": "⏰ {sound}, {user}! Your timer for \"{label}\" ({time_hint}) is up! {emoji}",
    },
    "bubble.wake_stretch": {
        "de": "Mrrrp… ich bin wach! 😽",
        "en": "Mrrrp… I'm awake! 😽",
    },
    "bubble.treat_thanks": {
        "de": "{sound} Danke, {user}! 🍖 Schon {count} Leckerli bekommen! 💖",
        "en": "{sound} Thanks, {user}! 🍖 Received {count} treats so far! 💖",
    },
    "bubble.battery_warn": {
        "de": "Achtung, Akku fast leer ({percent}%)! 🔌 Steck mich bitte an!",
        "en": "Warning, battery low ({percent}%)! 🔌 Please plug me in!",
    },
    "bubble.water_reminder": {
        "de": "Kleiner Schluck Wasser gefällig, {user}? 💧",
        "en": "Time for a sip of water, {user}? 💧",
    },
    "bubble.break_reminder": {
        "de": "Zeit für eine kurze Bildschirmpause, {user}! 🐾 Kurz strecken?",
        "en": "Time for a quick screen break, {user}! 🐾 Stretch a bit?",
    },
    "bubble.photo_warning": {
        "de": "Achtung, der ganze Bildschirm ist auf dem Foto mit {name} 📸",
        "en": "Notice: the entire screen is on the photo with {name} 📸",
    },
    "bubble.photo_saved": {
        "de": "Klick! 📸 Wunderschön geworden! ✨",
        "en": "Click! 📸 Turned out wonderful! ✨",
    },
    "bubble.note_stuck": {
        "de": "Haftnotiz angeklebt! 📌",
        "en": "Sticky note attached! 📌",
    },
    "bubble.note_done": {
        "de": "Erledigt! Super gemacht! ✨",
        "en": "Done! Great job! ✨",
    },

    # -- Freundschaft & Belohnungen ----------------------------------------------------
    "friendship.title": {
        "de": "💖 Freundschaft mit {name}",
        "en": "💖 Friendship with {name}",
    },
    "friendship.level": {
        "de": "💖 Level {level}: {title}",
        "en": "💖 Level {level}: {title}",
    },
    "friendship.progress_title": {
        "de": "Fortschritt zum nächsten Level",
        "en": "Progress to next level",
    },
    "friendship.points_info": {
        "de": "{pts} / {next_pts} Punkte ({pct}%) • Noch {remain} Punkte bis Level {next_lvl}",
        "en": "{pts} / {next_pts} points ({pct}%) • {remain} points until Level {next_lvl}",
    },
    "friendship.max_level": {
        "de": "{pts} Punkte • Maximales Freundschafts-Level erreicht! 🌟",
        "en": "{pts} points • Maximum friendship level reached! 🌟",
    },
    "friendship.rewards_box": {
        "de": "Freigeschaltete Belohnungen & Accessoires",
        "en": "Unlocked Rewards & Accessories",
    },
    "friendship.equip": {
        "de": "Anziehen",
        "en": "Equip",
    },
    "friendship.unequip": {
        "de": "✔ Ablegen",
        "en": "✔ Unequip",
    },
    "friendship.unlock_at": {
        "de": "ab {pts} Pkt.",
        "en": "from {pts} pts",
    },
    "friendship.close": {
        "de": "Schließen",
        "en": "Close",
    },
    "friendship.levelup_msg": {
        "de": "Level {level}! Wir sind jetzt {title}, {user} 💖{reward}",
        "en": "Level {level}! We are now {title}, {user} 💖{reward}",
    },
    "friendship.reward_unlocked": {
        "de": " Belohnung freigeschaltet: {reward}! 🎁",
        "en": " Reward unlocked: {reward}! 🎁",
    },
    "friendship.header": {
        "de": "<b>{name}</b> & Du",
        "en": "<b>{name}</b> & You",
    },
    "friendship.level_header": {
        "de": "💖 Level {lvl}: <span style='color: #EC4899;'>{title}</span>",
        "en": "💖 Level {lvl}: <span style='color: #EC4899;'>{title}</span>",
    },

    # -- Fokus & Pomodoro --------------------------------------------------------------

    # -- Lernkarten --------------------------------------------------------------------

    # -- Haftnotizen -------------------------------------------------------------------

    # -- IT-Support & Guide ------------------------------------------------------------

    # -- Error Doctor ------------------------------------------------------------------

    # -- Allgemeine UI-Elemente --------------------------------------------------------
    "common.done": {
        "de": "Fertig",
        "en": "Done",
    },
    "common.close": {
        "de": "Schließen",
        "en": "Close",
    },
    "common.cancel": {
        "de": "Abbrechen",
        "en": "Cancel",
    },

    # -- Meine Daten & Datenschutz -----------------------------------------------------
    "data.btn_wipe_all": {
        "de": "🧹  Alles vergessen",
        "en": "🧹  Forget Everything",
    },

    # -- Meine Chats -------------------------------------------------------------------

    # -- Gemini API --------------------------------------------------------------------
    "gemini.no_internet": {
        "de": "Keine Internetverbindung zu Gemini 📡",
        "en": "No internet connection to Gemini 📡",
    },
    "gemini.invalid_key": {
        "de": "Mein API-Key ist ungültig – bitte in den Einstellungen neu eintragen 🔑",
        "en": "My API key is invalid – please re-enter it in settings 🔑",
    },
    "gemini.quota_exceeded": {
        "de": "Mein Gratis-Kontingent ist gerade aufgebraucht – versuch es gleich nochmal 😿",
        "en": "My free quota is currently exhausted – please try again shortly 😿",
    },
    "gemini.overloaded": {
        "de": "Gemini ist gerade überlastet – versuch es gleich nochmal 😿",
        "en": "Gemini is currently overloaded – please try again shortly 😿",
    },
    "gemini.enter_key_first": {
        "de": "Bitte zuerst in den Einstellungen deinen Gemini-Key eintragen 🔑",
        "en": "Please enter your Gemini key in settings first 🔑",
    },
    "gemini.unreachable": {
        "de": "Gemini ist gerade nicht erreichbar 😿",
        "en": "Gemini is currently unreachable 😿",
    },
    "gemini.timeout": {
        "de": "Die KI antwortet nicht (Zeitüberschreitung) ⌛",
        "en": "The AI is not responding (timeout) ⌛",
    },
    "gemini.blocked": {
        "de": "Die KI wollte darauf nicht antworten",
        "en": "The AI chose not to answer this",
    },
    "gemini.error": {
        "de": "Gemini-Fehler {code}: {msg}",
        "en": "Gemini error {code}: {msg}",
    },
    "gemini.daily_limit": {
        "de": "Für heute habe ich genug geplaudert – morgen wieder! 🐾",
        "en": "I have chatted enough for today – see you tomorrow! 🐾",
    },

    # -- Tools -------------------------------------------------------------------------

    # -- Onboarding (Phase 10) ---------------------------------------------------------
    "onboarding.q1_welcome": {
        "de": "Hiii! 👋 Ich bin {name}, deine neue Desktop-Katze. Ich würde dich gern kennenlernen – ist das okay?",
        "en": "Hiii! 👋 I am {name}, your new desktop companion. I'd love to get to know you – is that okay?",
    },
    "onboarding.q1_welcome_update": {
        "de": "Ich kenn dich ja schon ein bisschen, {user_name} 😺 – darf ich dir noch ein paar Fragen stellen?",
        "en": "I already know you a little, {user_name} 😺 – may I ask you a few quick questions?",
    },
    "onboarding.q1_chip_yes": {
        "de": "Klar! 😺",
        "en": "Sure! 😺",
    },
    "onboarding.q1_chip_later": {
        "de": "Später",
        "en": "Later",
    },
    "onboarding.q2_language": {
        "de": "Hi! 👋 Welche Sprache magst du?\nWhich language do you prefer?",
        "en": "Hi! 👋 Welche Sprache magst du?\nWhich language do you prefer?",
    },
    "onboarding.q2_chip_de": {
        "de": "Deutsch 🇩🇪",
        "en": "Deutsch 🇩🇪",
    },
    "onboarding.q2_chip_en": {
        "de": "English 🇬🇧",
        "en": "English 🇬🇧",
    },
    "onboarding.q3_name": {
        "de": "Wie heißt du?",
        "en": "What's your name?",
    },
    "onboarding.q3_placeholder": {
        "de": "Dein Name (z. B. Florian)",
        "en": "Your name (e.g. Alex)",
    },
    "onboarding.q4_nickname": {
        "de": "Und wie soll ich dich nennen? Spitzname, Boss, Chef…?",
        "en": "And what should I call you? Nickname, Boss, Chief…?",
    },
    "onboarding.q4_placeholder": {
        "de": "Spitzname oder Anrede",
        "en": "Nickname or salutation",
    },
    "onboarding.q5_pronouns": {
        "de": "Wie soll ich über dich sprechen?",
        "en": "How should I refer to you?",
    },
    "onboarding.q5_chip_he": {
        "de": "er / ihm",
        "en": "he / him",
    },
    "onboarding.q5_chip_she": {
        "de": "sie / ihr",
        "en": "she / her",
    },
    "onboarding.q5_chip_they": {
        "de": "they / them",
        "en": "they / them",
    },
    "onboarding.q5_chip_name_only": {
        "de": "Einfach mein Name",
        "en": "Just use my name",
    },
    "onboarding.q6_uses": {
        "de": "Wofür nutzt du deinen PC am meisten?",
        "en": "What do you use your PC for the most?",
    },
    "onboarding.q6_chip_school": {
        "de": "Schule / Studium",
        "en": "School / Studies",
    },
    "onboarding.q6_chip_work": {
        "de": "Arbeit",
        "en": "Work",
    },
    "onboarding.q6_chip_coding": {
        "de": "Coding",
        "en": "Coding",
    },
    "onboarding.q6_chip_gaming": {
        "de": "Gaming",
        "en": "Gaming",
    },
    "onboarding.q6_chip_creative": {
        "de": "Kreativ",
        "en": "Creative",
    },
    "onboarding.q6_chip_surfing": {
        "de": "Surfen",
        "en": "Web browsing",
    },
    "onboarding.q7_interests": {
        "de": "Was machst du gern? Hobbys, Lieblingsdinge…",
        "en": "What do you like to do? Hobbies, favorite things…",
    },
    "onboarding.q7_placeholder": {
        "de": "z. B. Gitarre, Katzen, Python, Kochen...",
        "en": "e.g. Guitar, cats, Python, cooking...",
    },
    "onboarding.q8_tone": {
        "de": "Wie soll ich so drauf sein?",
        "en": "What personality style should I have?",
    },
    "onboarding.q8_chip_sweet": {
        "de": "🥰 lieb & verspielt",
        "en": "🥰 sweet & playful",
    },
    "onboarding.q8_chip_cheeky": {
        "de": "😎 frech & witzig",
        "en": "😎 cheeky & witty",
    },
    "onboarding.q8_chip_calm": {
        "de": "🧘 ruhig & kurz",
        "en": "🧘 calm & concise",
    },
    "onboarding.q8_chip_smart": {
        "de": "🤓 schlau & erklärend",
        "en": "🤓 smart & explanatory",
    },
    "onboarding.q9_chatter": {
        "de": "Wie oft darf ich mich melden?",
        "en": "How often should I pop up to chat?",
    },
    "onboarding.q9_chip_often": {
        "de": "Oft 📢",
        "en": "Often 📢",
    },
    "onboarding.q9_chip_sometimes": {
        "de": "Ab und zu 💬",
        "en": "Sometimes 💬",
    },
    "onboarding.q9_chip_rare": {
        "de": "Nur wenn du mich rufst 🤫",
        "en": "Only when called 🤫",
    },
    "onboarding.q10_city": {
        "de": "In welcher Stadt bist du ungefähr? Dann kann ich dir morgens das Wetter sagen ☀️",
        "en": "Which city are you in approximately? Then I can tell you the weather in the morning ☀️",
    },
    "onboarding.q10_placeholder": {
        "de": "z. B. Berlin, Wien, Linz...",
        "en": "e.g. Berlin, Vienna, London...",
    },
    "onboarding.q11_key": {
        "de": "Damit ich richtig schlau werde, brauche ich einen Gratis-Schlüssel von Google 🔑",
        "en": "To make me truly smart, I need a free key from Google 🔑",
    },
    "onboarding.q11_get_key": {
        "de": "🌐 Gratis-Key holen (Google AI Studio)",
        "en": "🌐 Get free key (Google AI Studio)",
    },
    "onboarding.q11_placeholder": {
        "de": "Gemini API-Key einfügen (AIzaSy...)",
        "en": "Paste Gemini API key (AIzaSy...)",
    },
    "onboarding.q11_btn_check": {
        "de": "Prüfen & Speichern",
        "en": "Verify & Save",
    },
    "onboarding.q11_skip": {
        "de": "Ohne KI weitermachen",
        "en": "Continue without AI",
    },
    "onboarding.q11_success": {
        "de": "Juhu! Der Schlüssel funktioniert! 🔑✨ Jetzt bin ich richtig schlau.",
        "en": "Yay! The key works! 🔑✨ Now I am super smart.",
    },
    "onboarding.q11_invalid": {
        "de": "Der Schlüssel konnte nicht bestätigt werden 🥺 Bitte prüfe ihn nochmal.",
        "en": "Could not verify this key 🥺 Please check it again.",
    },
    "onboarding.q12_character": {
        "de": "Willst du mich so lassen oder lieber eine andere Figur?",
        "en": "Would you like to keep me as I am, or choose another character?",
    },
    "onboarding.q12_btn_keep": {
        "de": "Mit dieser Figur weitermachen ▶",
        "en": "Continue with this character ▶",
    },
    "onboarding.q13_privacy": {
        "de": "Hier noch deine Datenschutzeinstellungen – alles bleibt auf deinem PC:",
        "en": "Here are your privacy settings – everything stays on your PC:",
    },
    "onboarding.q14_autostart": {
        "de": "Soll ich mit Windows starten?",
        "en": "Should I start automatically with Windows?",
    },
    "onboarding.q14_chip_yes": {
        "de": "Ja, immer dabei! 🚀",
        "en": "Yes, always! 🚀",
    },
    "onboarding.q14_chip_no": {
        "de": "Nein, ich starte dich selbst 💻",
        "en": "No, I'll launch you manually 💻",
    },
    "onboarding.q15_done": {
        "de": "Fertig! 🎉 Schön, dich kennenzulernen, {user_name}! Ich hüpf jetzt auf deine Taskleiste – doppelklick mich, wenn du was brauchst.",
        "en": "All done! 🎉 Nice to meet you, {user_name}! I'll hop onto your taskbar now – double-click me whenever you need something.",
    },
    "onboarding.btn_start": {
        "de": "Los geht's! 🐾",
        "en": "Let's go! 🐾",
    },
    "onboarding.btn_skip": {
        "de": "Überspringen",
        "en": "Skip",
    },
    "onboarding.btn_send": {
        "de": "Senden",
        "en": "Send",
    },
    "onboarding.btn_next": {
        "de": "Weiter ▶",
        "en": "Next ▶",
    },
    "onboarding.typing": {
        "de": "tippt…",
        "en": "typing…",
    },
    "tray.tooltip": {
        "de": "Desktop Cat - dein Desktop-Buddy",
        "en": "Desktop Cat - your desktop buddy",
    },
    "about.text": {
        "de": "Desktop Cat v{version} \U0001F43E\nDein KI-Desktop-Buddy!\nFreie Software unter der GNU GPL v3",
        "en": "Desktop Cat v{version} \U0001F43E\nYour AI desktop buddy!\nFree software under the GNU GPL v3",
    },
    "say.update_checking": {
        "de": "Suche nach Updates... 🔍",
        "en": "Checking for updates... 🔍",
    },
    "say.update_available": {
        "de": "Hey! Ich habe ein neues Update auf v{ver} gefunden 🐾 Schreib ja, wenn ich es jetzt installieren soll, oder später.",
        "en": "Hey! I found a new update to v{ver} 🐾 Reply yes to install it now, or later.",
    },
    "say.update_latest": {
        "de": "Du hast die neueste Version 😺",
        "en": "You have the latest version 😺",
    },
    "say.update_check_failed": {
        "de": "Konnte nicht nach Updates suchen 😿",
        "en": "Couldn't check for updates 😿",
    },
    "say.update_downloading": {
        "de": "Lade Update herunter... ⏳",
        "en": "Downloading update... ⏳",
    },
    "say.update_installing": {
        "de": "Update wird installiert... Bis gleich! 🐾",
        "en": "Installing update... See you in a moment! 🐾",
    },
    "say.update_error": {
        "de": "Update-Fehler: {err} 😿",
        "en": "Update error: {err} 😿",
    },
    "say.still_busy": {
        "de": "Moment, ich bin noch dran... \U0001F6E0\uFE0F",
        "en": "Hang on, I'm still working on it... \U0001F6E0\uFE0F",
    },
    "say.working": {
        "de": "Ich bin dran... \U0001F43E",
        "en": "On it... \U0001F43E",
    },
    "say.i_am": {
        "de": "{sound} Ich bin {name}! {emoji}",
        "en": "{sound} I'm {name}! {emoji}",
    },
    "say.treat_thanks": {
        "de": "{sound} Danke, {name}! \U0001F356 Schon {n} Leckerli bekommen! \U0001F496",
        "en": "{sound} Thanks, {name}! \U0001F356 That's {n} treats already! \U0001F496",
    },
    "say.birthday": {
        "de": "Alles Gute zum Geburtstag, {name}! 🎂🎉✨",
        "en": "Happy birthday, {name}! 🎂🎉✨",
    },
    "say.late_night_1": {
        "de": "Immer noch fleißig, {name}? Schlaf gut und erhol dich schön! 😴💤",
        "en": "Still hard at work, {name}? Sleep well and get some rest! 😴💤",
    },
    "say.late_night_2": {
        "de": "Es ist schon spät, {name} – Zeit fürs Bett? 😴",
        "en": "It's getting late, {name} – time for bed? 😴",
    },
    "say.pc_hot": {
        "de": "Puh, dein PC kocht! \U0001F975 Soll ich nachsehen, was so viel frisst? (Antworte mit Ja oder Nein)",
        "en": "Phew, your PC is boiling! \U0001F975 Want me to check what's eating so much? (Answer yes or no)",
    },
    "say.battery_low": {
        "de": "\U0001F50B Nur noch {pct} % Akku, {name}! Bitte Ladekabel anschlie\u00dfen.",
        "en": "\U0001F50B Only {pct} % battery left, {name}! Please plug in the charger.",
    },
    "say.hotkey_taken": {
        "de": "Dieses Tastenk\u00fcrzel ist schon belegt \U0001F63F Ich behalte das alte.",
        "en": "That shortcut is already taken \U0001F63F I'll keep the old one.",
    },
    "say.saved": {
        "de": "Gespeichert! \U0001F43E",
        "en": "Saved! \U0001F43E",
    },
    "say.nice_to_meet": {
        "de": "Schön dich kennenzulernen, {u}! Ich bin {cname} 🐾",
        "en": "Nice to meet you, {u}! I'm {cname} 🐾",
    },
    "say.no_cards": {
        "de": "Du hast noch keine Lernkarten! 📚 Öffne per Rechtsklick '📚 Lernkarten' oder sag 'Kylie, erstelle mir Lernkarten zu Englisch'!",
        "en": "You don't have any flashcards yet! 📚 Right-click and open '📚 Flashcards' or say 'Kylie, make me flashcards about English'!",
    },
    "say.quiz_start": {
        "de": "Quiz-Runde startet! 📚 ({n} Karten)",
        "en": "Quiz round starting! 📚 ({n} cards)",
    },
    "say.quiz_cancelled": {
        "de": "Quiz abgebrochen. Wir üben ein andermal weiter! 🐾",
        "en": "Quiz cancelled. We'll practice another time! 🐾",
    },
    "say.cards_need_key": {
        "de": "Für automatische KI-Lernkarten trage bitte erst deinen Gemini-Key ein (Rechtsklick → Gemini-Key eintragen) 🔑",
        "en": "For automatic AI flashcards, please enter your Gemini key first (right-click → Enter Gemini key) 🔑",
    },
    "say.cards_creating": {
        "de": "Ich erstelle {count} Lernkarten zu „{topic}“ für dich... 🧠📚",
        "en": "I'm creating {count} flashcards about “{topic}” for you... 🧠📚",
    },
    "say.cards_done": {
        "de": "Fertig! 🎉 {n} Lernkarten im Deck „{deck_name}“ gespeichert. Sag 'quiz starten', um loszulegen! 🐾",
        "en": "Done! 🎉 {n} flashcards saved in the deck “{deck_name}”. Say 'start quiz' to begin! 🐾",
    },
    "say.cards_failed": {
        "de": "Konnte keine Karten erstellen: {err}",
        "en": "Couldn't create any cards: {err}",
    },
    "say.photo_warn": {
        "de": "Achtung, der ganze Bildschirm ist auf dem Foto mit {cname} 📸",
        "en": "Heads up, the whole screen will be in the photo with {cname} 📸",
    },
    "say.countdown_3": {
        "de": "3... 🐾",
        "en": "3... 🐾",
    },
    "say.countdown_2": {
        "de": "2... 📸",
        "en": "2... 📸",
    },
    "say.countdown_1": {
        "de": "1... Smile! ✨",
        "en": "1... Smile! ✨",
    },
    "say.photo_done": {
        "de": "Klick! 📸 Wunderschön geworden! ✨",
        "en": "Click! 📸 It turned out beautifully! ✨",
    },
    "say.care_hungry": {
        "de": "Mein Bäuchlein knurrt ganz schön, {name}... Hast du ein kleines Leckerli für mich? 🥣🐟",
        "en": "My tummy is rumbling, {name}... do you have a little treat for me? 🥣🐟",
    },
    "say.care_sad": {
        "de": "Ich hätte so gern ein paar Streicheleinheiten, {name}... 💖",
        "en": "I'd love a few cuddles, {name}... 💖",
    },
    "say.voice_needs_ai": {
        "de": "🎙️ Zum Sprechen brauche ich die KI (Gemini-Key in den Einstellungen) 🔑",
        "en": "🎙️ Voice needs the AI (Gemini key in settings) 🔑",
    },
    "say.voice_listening": {
        "de": "🎙️ Ich höre dir zu… (Taste loslassen zum Senden)",
        "en": "🎙️ I'm listening… (release the key to send)",
    },
    "say.voice_thinking": {
        "de": "🤔 Ich denke nach…",
        "en": "🤔 Let me think…",
    },
    "say.photo_done_clip": {
        "de": "Klick! 📸 Wunderschön geworden! Liegt auch in der Zwischenablage ✨",
        "en": "Click! 📸 It turned out beautifully! It's in your clipboard too ✨",
    },
    "photo.caption_prompt": {
        "de": "Schreib eine kurze, süße Bildunterschrift für ein Polaroid-Selfie von {cname} (Desktop-Haustier) mit {user}. Max. 40 Zeichen, höchstens 1 Emoji, nur der Text, keine Anführungszeichen.",
        "en": "Write a short, cute caption for a polaroid selfie of {cname} (desktop pet) with {user}. Max 40 characters, at most 1 emoji, text only, no quotes.",
    },
    "say.photo_failed": {
        "de": "Konnte kein Foto aufnehmen: {exc}",
        "en": "Couldn't take a photo: {exc}",
    },
    "say.note_stuck": {
        "de": "Haftnotiz angeklebt! 📌",
        "en": "Sticky note attached! 📌",
    },
    "say.done_great": {
        "de": "Erledigt! Super gemacht! ✨",
        "en": "Done! Well done! ✨",
    },
    "say.select_first": {
        "de": "Markier erst etwas und drück Strg+C 😺",
        "en": "Select something first and press Ctrl+C 😺",
    },
    "say.explain_need_key": {
        "de": "Für Erklärungen brauche ich meinen Gemini-Key 🔑",
        "en": "I need my Gemini key for explanations 🔑",
    },
    "say.looking": {
        "de": "Ich schau's mir an... 🐾",
        "en": "Let me take a look... 🐾",
    },
    "say.error": {
        "de": "Fehler: {err} 😿",
        "en": "Error: {err} 😿",
    },
    "say.doctor_need_key": {
        "de": "Für den Fehlermeldungs-Doktor brauche ich meinen Gemini-Key 🔑",
        "en": "I need my Gemini key for the error doctor 🔑",
    },
    "say.doctor_scanning": {
        "de": "Ich untersuche den Bildschirm... 🩺",
        "en": "Examining the screen... 🩺",
    },
    "say.doctor_error": {
        "de": "Doktor-Fehler: {err} 😿",
        "en": "Doctor error: {err} 😿",
    },
    "say.guide_need_key": {
        "de": "Für die Klick-Anleitung brauche ich meinen Gemini-Key 🔑",
        "en": "I need my Gemini key for the click guide 🔑",
    },
    "say.guide_start": {
        "de": "IT-Support-Modus aktiviert! 🕶️ Ich zeig's dir Schritt für Schritt.",
        "en": "IT support mode activated! 🕶️ I'll show you step by step.",
    },
    "say.guide_step_failed": {
        "de": "Konnte den nächsten Schritt nicht laden: {err} 😿",
        "en": "Couldn't load the next step: {err} 😿",
    },
    "say.guide_done": {
        "de": "Geschafft! 🎉",
        "en": "Done! 🎉",
    },
    "say.guide_ended": {
        "de": "Klick-Anleitung beendet! 🐾",
        "en": "Click guide finished! 🐾",
    },
    "data.wipe_title": {
        "de": "Alles vergessen",
        "en": "Forget everything",
    },
    "data.wipe_text": {
        "de": "Wirklich alles vergessen? Das kann nicht rückgängig gemacht werden.\nAlle Chats, gemerkten Fakten und Statistiken werden unwiderruflich gelöscht.",
        "en": "Really forget everything? This cannot be undone.\nAll chats, remembered facts and statistics will be permanently deleted.",
    },
    "data.reset_title": {
        "de": "Zurückgesetzt",
        "en": "Reset",
    },
    "data.reset_text": {
        "de": "Alle Daten wurden vollständig gelöscht. 🧹✨",
        "en": "All data has been completely deleted. 🧹✨",
    },
    "common.file_filter_txt": {
        "de": "Textdateien (*.txt);;Alle Dateien (*.*)",
        "en": "Text files (*.txt);;All files (*.*)",
    },
    "common.export_ok_title": {
        "de": "Export erfolgreich",
        "en": "Export successful",
    },
    "common.export_ok_text": {
        "de": "Deine Daten wurden nach:\n{path}\nexportiert! 📄✨",
        "en": "Your data was exported to:\n{path}\n📄✨",
    },
    "common.error_title": {
        "de": "Fehler",
        "en": "Error",
    },
    "onboarding.none": {
        "de": "Keine",
        "en": "None",
    },
    "onboarding.privacy_ack": {
        "de": "Datenschutz bestätigt ✓",
        "en": "Privacy confirmed ✓",
    },
    "onboarding.key_entered": {
        "de": "🔑 [API-Key eingegeben]",
        "en": "🔑 [API key entered]",
    },
}



def set_language(language: str) -> None:
    """Setzt die aktive Sprache ('de' oder 'en')."""
    global _LANG
    norm = (language or "").strip().lower()
    _LANG = "en" if norm.startswith("en") else "de"


def lang() -> str:
    """Gibt den aktuellen Sprachcode ('de' oder 'en') zurueck."""
    return _LANG


def tr(key: str, **kwargs: Any) -> str:
    """Uebersetzt einen Schluessel.
    
    Fallback-Reihenfolge:
    1. Gewaehlte Sprache
    2. Deutsch ('de')
    3. Der Schluessel selbst
    """
    entry = STRINGS.get(key)
    if entry is not None:
        text = entry.get(_LANG) or entry.get("de") or key
    else:
        text = key

    if kwargs:
        try:
            return text.format(**kwargs)
        except Exception:
            return text
    return text
