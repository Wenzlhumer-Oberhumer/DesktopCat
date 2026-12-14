use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

static LANG: OnceLock<RwLock<String>> = OnceLock::new();
static STRINGS: OnceLock<HashMap<&'static str, (&'static str, &'static str)>> = OnceLock::new();

fn lang_lock() -> &'static RwLock<String> {
    LANG.get_or_init(|| RwLock::new("de".to_string()))
}

pub fn set_language(language: &str) {
    let norm = language.trim().to_lowercase();
    let code = if norm.starts_with("en") { "en" } else { "de" };
    if let Ok(mut guard) = lang_lock().write() {
        *guard = code.to_string();
    }
}

pub fn lang() -> String {
    lang_lock()
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|_| "de".to_string())
}

fn strings() -> &'static HashMap<&'static str, (&'static str, &'static str)> {
    STRINGS.get_or_init(|| {
        let mut m: HashMap<&'static str, (&'static str, &'static str)> = HashMap::with_capacity(340);

        // -- Kontext- & Tray-Menue --
        m.insert("menu.hide_pet", ("🙈  {name} ausblenden (Päuschen)", "🙈  Hide {name} (Take a break)"));
        m.insert("menu.show_pet", ("👁️  {name} wieder anzeigen", "👁️  Show {name}"));
        m.insert("menu.focus_mode", ("🎯  Fokus-Modus (Katze pausieren)", "🎯  Focus Mode (Pause pet)"));
        m.insert("menu.end_focus_mode", ("🎯  Fokus-Modus beenden", "🎯  End Focus Mode"));
        m.insert("menu.feed_pet", ("🐟  {name} füttern (Leckerli)", "🐟  Feed {name} (Treat)"));
        m.insert("menu.character_tree", ("🌳  Charakter-Baum & Tamagotchi", "🌳  Character Tree & Tamagotchi"));
        m.insert("menu.laser", ("🔴 Laserpointer jagen", "🔴 Chase laser pointer"));
        m.insert("menu.ghost_mode", ("👻 Durchklick-Modus (Geist)", "👻 Click-through mode (Ghost)"));
        m.insert("care.hunger", ("Hunger & Appetit", "Hunger & Appetite"));
        m.insert("care.happiness", ("Laune & Zufriedenheit", "Happiness & Mood"));
        m.insert("care.feed_btn", ("🥣  Füttern", "🥣  Feed"));
        m.insert("care.pet_btn", ("💖  Streicheln", "💖  Pet"));
        m.insert("care.locked", ("🔒 Level {lvl} nötig", "🔒 Level {lvl} required"));
        m.insert("care.unlock_req", ("Freischaltung ab Level {lvl} ({pts} FP)", "Unlocks at Level {lvl} ({pts} FP)"));
        m.insert("care.activate", ("Auswählen", "Activate"));
        m.insert("care.active", ("✔ Aktiv", "✔ Active"));
        m.insert("care.tree_title", ("🌳 Charakter-Baum & Haustier-Pflege", "🌳 Character Tree & Pet Care"));
        m.insert("care.tree_subtitle", ("Pflege deine Katze, sammle Freundschaftspunkte und schalte alle 17 Gefährten frei!", "Care for your pet, earn friendship points, and unlock all 17 companions!"));
        m.insert("care.tab_tree", ("🌳  Charakter-Baum", "🌳  Character Tree"));
        m.insert("care.tab_trophies", ("🏆  Trophäen & Quests", "🏆  Trophies & Quests"));
        m.insert("care.tab_games", ("🎮  Minispiele & Zimmer", "🎮  Minigames & Room"));
        m.insert("game.yarn_title", ("🧶  Wollknäuel-Fangen", "🧶  Yarn Ball Catch"));
        m.insert("game.yarn_desc", ("Wirf das Wollknäuel über den Bildschirm – dein Tier jagt hinterher und kickt es zurück!", "Fling the yarn ball across your desktop – your pet chases it and kicks it back!"));
        m.insert("game.yarn_btn", ("🧶  Wollknäuel werfen", "🧶  Throw Yarn Ball"));
        m.insert("furniture.bed_title", ("🛋️  Kuscheliges Katzenbett", "🛋️  Cozy Pet Bed"));
        m.insert("furniture.bed_desc", ("Platziere ein weiches Körbchen am Desktop. Dein Tier kuschelt sich zum Schlafen hinein!", "Place a soft basket on your desktop. Your pet curls up inside when sleeping!"));
        m.insert("furniture.bed_btn", ("🛋️  Katzenbett ein-/ausblenden", "🛋️  Toggle Pet Bed"));
        m.insert("menu.yarn_game", ("🧶  Wollknäuel werfen", "🧶  Throw Yarn Ball"));
        m.insert("menu.hide_bed", ("🛏️ Bett ausblenden", "🛏️ Hide bed"));
        m.insert("menu.show_bed", ("🛏️ Bett einblenden", "🛏️ Show bed"));
        m.insert("menu.sub_learn", ("💖  Freundschaft & Lernen", "💖  Friendship & Learning"));
        m.insert("tray.pet_hidden_notify", ("{name} macht ein Päuschen! 💤 Klicke auf das Icon in der Taskleiste oder drücke {hotkey}, um sie zurückzuholen.", "{name} is taking a break! 💤 Click the taskbar icon or press {hotkey} to bring them back."));
        m.insert("menu.enter_key", ("🔑  Gemini-Key eintragen", "🔑  Enter Gemini Key"));
        m.insert("menu.input", ("💬  Befehl eingeben", "💬  Enter Command"));
        m.insert("menu.friendship", ("💖  Freundschaft", "💖  Friendship"));
        m.insert("menu.photo", ("📸  Foto mit {name}", "📸  Photo with {name}"));
        m.insert("menu.onboarding", ("✨  Kennenlernen wiederholen", "✨  Repeat Onboarding"));
        m.insert("menu.choose_char", ("🎭  Charakter wählen", "🎭  Choose Character"));
        m.insert("menu.tricks", ("✨  Tricks & Spaß", "✨  Tricks & Fun"));
        m.insert("menu.dance", ("💃  {name}, tanz für mich!", "💃  {name}, dance for me!"));
        m.insert("menu.cool", ("🕶️  Coole Pose (Sonnenbrille)", "🕶️  Cool Pose (Sunglasses)"));
        m.insert("menu.push", ("💨  Hau-Ruck! Schiebe-Animation", "💨  Heave-ho! Push animation"));
        m.insert("menu.chase", ("🐭  Fang die Maus! (15 s)", "🐭  Catch the mouse! (15 s)"));
        m.insert("menu.treat", ("🍖  Leckerli geben", "🍖  Give a treat"));
        m.insert("menu.sleep", ("💤  Schlafen legen", "💤  Go to sleep"));
        m.insert("menu.wake", ("🐾  Aufwecken", "🐾  Wake up"));
        m.insert("menu.reset_taskbar", ("🏠  Zur Taskleiste zurücksetzen", "🏠  Reset to Taskbar"));
        m.insert("menu.settings", ("⚙️  Einstellungen", "⚙️  Settings"));
        m.insert("menu.about", ("ℹ️  Über Desktop Cat (v{version})", "ℹ️  About Desktop Cat (v{version})"));
        m.insert("menu.quit", ("👋  Beenden", "👋  Quit"));
        m.insert("menu.check_updates", ("🔄 Nach Updates suchen", "🔄 Check for Updates"));
        m.insert("menu.install_update", ("✨ Update auf v{version} installieren", "✨ Install update to v{version}"));

        // -- Einstellungen --
        m.insert("settings.title", ("Einstellungen – Desktop Cat", "Settings – Desktop Cat"));
        m.insert("settings.language", ("Sprache:", "Language:"));
        m.insert("settings.general", ("Allgemein", "General"));
        m.insert("settings.ai", ("KI & Gehirn", "AI & Brain"));
        m.insert("settings.wellbeing", ("Wohlbefinden", "Wellbeing"));
        m.insert("settings.privacy", ("Datenschutz", "Privacy"));
        m.insert("settings.autostart", ("Mit Windows starten (Autostart)", "Start with Windows (Autostart)"));
        m.insert("settings.wander", ("Autonomes Wandern am Bildschirm", "Autonomous wandering on screen"));
        m.insert("settings.pet_name", ("Name der Figur:", "Pet Name:"));
        m.insert("settings.user_name", ("Wie soll die Figur dich nennen?", "What should your pet call you?"));
        m.insert("settings.save", ("Speichern", "Save"));
        m.insert("settings.cancel", ("Abbrechen", "Cancel"));
        m.insert("settings.tab_appearance", ("🎨  Aussehen & Style", "🎨  Appearance & Style"));
        m.insert("settings.tab_behavior", ("🐾  Verhalten & Katze", "🐾  Behavior & Pet"));
        m.insert("settings.tab_ai", ("🤖  KI-Gehirn & Fragen", "🤖  AI Brain & Questions"));
        m.insert("settings.tab_wellbeing", ("🌿  Wohlbefinden & Alltag", "🌿  Wellbeing & Daily"));
        m.insert("settings.tab_system", ("⚙️  System & Hotkeys", "⚙️  System & Hotkeys"));
        m.insert("settings.opacity", ("Deckkraft / Transparenz:", "Opacity / Transparency:"));
        m.insert("settings.always_on_top", ("Immer im Vordergrund (über allen Fenstern)", "Always on top (above all windows)"));
        m.insert("settings.sound_enabled", ("Sound-Effekte bei Klicks & Aktionen", "Sound effects on clicks & actions"));
        m.insert("settings.bubble_seconds", ("Sprechblasen-Dauer:", "Speech bubble duration:"));
        m.insert("acc.flower_crown", ("🌸  Blumenkranz", "🌸  Flower crown"));
        m.insert("acc.headphones", ("🎧  Mini-Kopfhörer", "🎧  Mini headphones"));
        m.insert("acc.tail_bow", ("🎀  Schwanzschleife", "🎀  Tail bow"));
        m.insert("acc.bell_collar", ("🔔  Glöckchen-Halsband", "🔔  Bell collar"));
        m.insert("acc.mini_backpack", ("🎒  Mini-Rucksack", "🎒  Mini backpack"));
        m.insert("acc.strawberry_hat", ("🍓  Erdbeermütze", "🍓  Strawberry hat"));
        m.insert("acc.heart_glasses", ("💖  Herzbrille", "💖  Heart glasses"));
        m.insert("acc.bat_wings", ("🦇  Fledermausflügel", "🦇  Bat wings"));
        m.insert("acc.teacup", ("🍵  Teetasse", "🍵  Teacup"));
        m.insert("acc.wizard_hat", ("🧙  Zauberhut", "🧙  Wizard hat"));
        m.insert("settings.worn_accessory", ("Outfit / Accessoire:", "Outfit / Accessory:"));
        m.insert("settings.preview_title", ("Charakter-Vorschau", "Character Preview"));
        m.insert("settings.hide_pet_btn", ("🙈  Katze jetzt ausblenden (Päuschen)", "🙈  Hide pet now (Take a break)"));
        m.insert("settings.open_cfg", ("config.json öffnen", "Open config.json"));
        m.insert("settings.my_data", ("🔒  Meine Daten", "🔒  My Data"));

        // -- Standard-Sprechblasen-Meldungen --
        m.insert("bubble.working", ("Ich bin dran... 🐾", "Working on it... 🐾"));
        m.insert("bubble.busy_wait", ("Moment, ich bin noch dran... 🛠️", "One moment, still working... 🛠️"));
        m.insert("bubble.done", ("Fertig! ✨  ", "Done! ✨  "));
        m.insert("bubble.timer_expired", ("⏰ {sound}, {user}! Dein Timer für „{label}“ ({time_hint}) ist abgelaufen! {emoji}", "⏰ {sound}, {user}! Your timer for \"{label}\" ({time_hint}) is up! {emoji}"));
        m.insert("bubble.wake_stretch", ("Mrrrp… ich bin wach! 😽", "Mrrrp… I'm awake! 😽"));
        m.insert("bubble.treat_thanks", ("{sound} Danke, {user}! 🍖 Schon {count} Leckerli bekommen! 💖", "{sound} Thanks, {user}! 🍖 Received {count} treats so far! 💖"));
        m.insert("bubble.battery_warn", ("Achtung, Akku fast leer ({percent}%)! 🔌 Steck mich bitte an!", "Warning, battery low ({percent}%)! 🔌 Please plug me in!"));
        m.insert("bubble.water_reminder", ("Kleiner Schluck Wasser gefällig, {user}? 💧", "Time for a sip of water, {user}? 💧"));
        m.insert("bubble.break_reminder", ("Zeit für eine kurze Bildschirmpause, {user}! 🐾 Kurz strecken?", "Time for a quick screen break, {user}! 🐾 Stretch a bit?"));
        m.insert("bubble.photo_warning", ("Achtung, der ganze Bildschirm ist auf dem Foto mit {name} 📸", "Notice: the entire screen will be in the photo with {name} 📸"));
        m.insert("bubble.photo_saved", ("Klick! 📸 Wunderschön geworden! ✨", "Click! 📸 Turned out wonderful! ✨"));
        m.insert("bubble.note_stuck", ("Haftnotiz angeklebt! 📌", "Sticky note attached! 📌"));
        m.insert("bubble.note_done", ("Erledigt! Super gemacht! ✨", "Done! Great job! ✨"));

        // -- Freundschaft & Belohnungen --
        m.insert("friendship.title", ("💖 Freundschaft mit {name}", "💖 Friendship with {name}"));
        m.insert("friendship.level", ("💖 Level {level}: {title}", "💖 Level {level}: {title}"));
        m.insert("friendship.progress_title", ("Fortschritt zum nächsten Level", "Progress to next level"));
        m.insert("friendship.points_info", ("{pts} / {next_pts} Punkte ({pct}%) • Noch {remain} Punkte bis Level {next_lvl}", "{pts} / {next_pts} points ({pct}%) • {remain} points until Level {next_lvl}"));
        m.insert("friendship.max_level", ("{pts} Punkte • Maximales Freundschafts-Level erreicht! 🌟", "{pts} points • Maximum friendship level reached! 🌟"));
        m.insert("friendship.rewards_box", ("Freigeschaltete Belohnungen & Accessoires", "Unlocked Rewards & Accessories"));
        m.insert("friendship.equip", ("Anziehen", "Equip"));
        m.insert("friendship.unequip", ("✔ Ablegen", "✔ Unequip"));
        m.insert("friendship.unlock_at", ("ab {pts} Pkt.", "from {pts} pts"));
        m.insert("friendship.close", ("Schließen", "Close"));
        m.insert("friendship.levelup_msg", ("Level {level}! Wir sind jetzt {title}, {user} 💖{reward}", "Level {level}! We are now {title}, {user} 💖{reward}"));
        m.insert("friendship.reward_unlocked", (" Belohnung freigeschaltet: {reward}! 🎁", " Reward unlocked: {reward}! 🎁"));
        m.insert("friendship.header", ("<b>{name}</b> & Du", "<b>{name}</b> & You"));
        m.insert("friendship.level_header", ("💖 Level {lvl}: <span style='color: #EC4899;'>{title}</span>", "💖 Level {lvl}: <span style='color: #EC4899;'>{title}</span>"));

        // -- Allgemeine UI-Elemente --
        m.insert("common.done", ("Fertig", "Done"));
        m.insert("common.close", ("Schließen", "Close"));
        m.insert("common.cancel", ("Abbrechen", "Cancel"));
        m.insert("data.btn_wipe_all", ("🧹  Alles vergessen", "🧹  Forget Everything"));

        // -- Gemini API --
        m.insert("gemini.no_internet", ("Keine Internetverbindung zu Gemini 📡", "No internet connection to Gemini 📡"));
        m.insert("gemini.invalid_key", ("Mein API-Key ist ungültig – bitte in den Einstellungen neu eintragen 🔑", "My API key is invalid – please re-enter it in settings 🔑"));
        m.insert("gemini.quota_exceeded", ("Mein Gratis-Kontingent ist gerade aufgebraucht – versuch es gleich nochmal 😿", "My free quota is currently exhausted – please try again shortly 😿"));
        m.insert("gemini.overloaded", ("Gemini ist gerade überlastet – versuch es gleich nochmal 😿", "Gemini is currently overloaded – please try again shortly 😿"));
        m.insert("gemini.enter_key_first", ("Bitte zuerst in den Einstellungen deinen Gemini-Key eintragen 🔑", "Please enter your Gemini key in settings first 🔑"));
        m.insert("gemini.unreachable", ("Gemini ist gerade nicht erreichbar 😿", "Gemini is currently unreachable 😿"));
        m.insert("gemini.timeout", ("Die KI antwortet nicht (Zeitüberschreitung) ⌛", "The AI is not responding (timeout) ⌛"));
        m.insert("gemini.blocked", ("Die KI wollte darauf nicht antworten", "The AI chose not to answer this"));
        m.insert("gemini.error", ("Gemini-Fehler {code}: {msg}", "Gemini error {code}: {msg}"));
        m.insert("gemini.daily_limit", ("Für heute habe ich genug geplaudert – morgen wieder! 🐾", "I have chatted enough for today – see you tomorrow! 🐾"));

        // -- Onboarding --
        m.insert("onboarding.q1_welcome", ("Hiii! 👋 Ich bin {name}, deine neue Desktop-Katze. Ich würde dich gern kennenlernen – ist das okay?", "Hiii! 👋 I am {name}, your new desktop companion. I'd love to get to know you – is that okay?"));
        m.insert("onboarding.q1_welcome_update", ("Ich kenn dich ja schon ein bisschen, {user_name} 😺 – darf ich dir noch ein paar Fragen stellen?", "I already know you a little, {user_name} 😺 – may I ask you a few quick questions?"));
        m.insert("onboarding.q1_chip_yes", ("Klar! 😺", "Sure! 😺"));
        m.insert("onboarding.q1_chip_later", ("Später", "Later"));
        m.insert("onboarding.q2_language", ("Hi! 👋 Welche Sprache magst du?\nWhich language do you prefer?", "Hi! 👋 Welche Sprache magst du?\nWhich language do you prefer?"));
        m.insert("onboarding.q2_chip_de", ("Deutsch 🇩🇪", "Deutsch 🇩🇪"));
        m.insert("onboarding.q2_chip_en", ("English 🇬🇧", "English 🇬🇧"));
        m.insert("onboarding.q3_name", ("Wie heißt du?", "What's your name?"));
        m.insert("onboarding.q3_placeholder", ("Dein Name (z. B. Florian)", "Your name (e.g. Alex)"));
        m.insert("onboarding.q4_nickname", ("Und wie soll ich dich nennen? Spitzname, Boss, Chef…?", "And what should I call you? Nickname, Boss, Chief…?"));
        m.insert("onboarding.q4_placeholder", ("Spitzname oder Anrede", "Nickname or salutation"));
        m.insert("onboarding.q5_pronouns", ("Wie soll ich über dich sprechen?", "How should I refer to you?"));
        m.insert("onboarding.q5_chip_he", ("er / ihm", "he / him"));
        m.insert("onboarding.q5_chip_she", ("sie / ihr", "she / her"));
        m.insert("onboarding.q5_chip_they", ("they / them", "they / them"));
        m.insert("onboarding.q5_chip_name_only", ("Einfach mein Name", "Just use my name"));
        m.insert("onboarding.q6_uses", ("Wofür nutzt du deinen PC am meisten?", "What do you use your PC for the most?"));
        m.insert("onboarding.q6_chip_school", ("Schule / Studium", "School / Studies"));
        m.insert("onboarding.q6_chip_work", ("Arbeit", "Work"));
        m.insert("onboarding.q6_chip_coding", ("Coding", "Coding"));
        m.insert("onboarding.q6_chip_gaming", ("Gaming", "Gaming"));
        m.insert("onboarding.q6_chip_creative", ("Kreativ", "Creative"));
        m.insert("onboarding.q6_chip_surfing", ("Surfen", "Web browsing"));
        m.insert("onboarding.q7_interests", ("Was machst du gern? Hobbys, Lieblingsdinge…", "What do you like to do? Hobbies, favorite things…"));
        m.insert("onboarding.q7_placeholder", ("z. B. Gitarre, Katzen, Python, Kochen...", "e.g. Guitar, cats, Rust, cooking..."));
        m.insert("onboarding.q8_tone", ("Wie soll ich so drauf sein?", "What personality style should I have?"));
        m.insert("onboarding.q8_chip_sweet", ("🥰 lieb & verspielt", "🥰 sweet & playful"));
        m.insert("onboarding.q8_chip_cheeky", ("😎 frech & witzig", "😎 cheeky & witty"));
        m.insert("onboarding.q8_chip_calm", ("🧘 ruhig & kurz", "🧘 calm & concise"));
        m.insert("onboarding.q8_chip_smart", ("🤓 schlau & erklärend", "🤓 smart & explanatory"));
        m.insert("onboarding.q9_chatter", ("Wie oft darf ich mich melden?", "How often should I pop up to chat?"));
        m.insert("onboarding.q9_chip_often", ("Oft 📢", "Often 📢"));
        m.insert("onboarding.q9_chip_sometimes", ("Ab und zu 💬", "Sometimes 💬"));
        m.insert("onboarding.q9_chip_rare", ("Nur wenn du mich rufst 🤫", "Only when called 🤫"));
        m.insert("onboarding.q10_city", ("In welcher Stadt bist du ungefähr? Dann kann ich dir morgens das Wetter sagen ☀️", "Which city are you in approximately? Then I can tell you the weather in the morning ☀️"));
        m.insert("onboarding.q10_placeholder", ("z. B. Berlin, Wien, Linz...", "e.g. Berlin, Vienna, London..."));
        m.insert("onboarding.q11_key", ("Wie soll mein kleines Katzen-Gehirn laufen? Am besten direkt lokal mit Qwen 3.5 4B (gratis & privat auf deinem PC) oder per Gemini-Key!", "How should my little cat brain run? Best locally with Qwen 3.5 4B (free & private on your PC) or with a Gemini key!"));
        m.insert("onboarding.q11_get_key", ("🌐 Gratis-Key holen (Google AI Studio)", "🌐 Get free key (Google AI Studio)"));
        m.insert("onboarding.q11_placeholder", ("Gemini API-Key einfügen (AIzaSy...)", "Paste Gemini API key (AIzaSy...)"));
        m.insert("onboarding.q11_btn_check", ("Prüfen & Speichern", "Verify & Save"));
        m.insert("onboarding.q11_skip", ("Ohne KI weitermachen", "Continue without AI"));
        m.insert("onboarding.q11_success", ("Juhu! Jetzt bin ich richtig schlau und kann mit dir plaudern! 🧠✨", "Yay! Now I am super smart and ready to chat! 🧠✨"));
        m.insert("onboarding.q11_invalid", ("Der Schlüssel konnte nicht bestätigt werden 🥺 Bitte prüfe ihn nochmal.", "Could not verify this key 🥺 Please check it again."));
        m.insert("onboarding.q12_character", ("Willst du mich so lassen oder lieber eine andere Figur?", "Would you like to keep me as I am, or choose another character?"));
        m.insert("onboarding.q12_btn_keep", ("Mit dieser Figur weitermachen ▶", "Continue with this character ▶"));
        m.insert("onboarding.q13_privacy", ("Hier noch deine Datenschutzeinstellungen – alles bleibt auf deinem PC:", "Here are your privacy settings – everything stays on your PC:"));
        m.insert("onboarding.q14_autostart", ("Soll ich mit Windows starten?", "Should I start automatically with Windows?"));
        m.insert("onboarding.q14_chip_yes", ("Ja, immer dabei! 🚀", "Yes, always! 🚀"));
        m.insert("onboarding.q14_chip_no", ("Nein, ich starte dich selbst 💻", "No, I'll launch you manually 💻"));
        m.insert("onboarding.q15_done", ("Fertig! 🎉 Schön, dich kennenzulernen, {user_name}! Ich hüpf jetzt auf deine Taskleiste – doppelklick mich, wenn du was brauchst.", "All done! 🎉 Nice to meet you, {user_name}! I'll hop onto your taskbar now – double-click me whenever you need something."));
        m.insert("onboarding.btn_start", ("Los geht's! 🐾", "Let's go! 🐾"));
        m.insert("onboarding.btn_skip", ("Überspringen", "Skip"));
        m.insert("onboarding.btn_send", ("Senden", "Send"));
        m.insert("onboarding.btn_next", ("Weiter ▶", "Next ▶"));
        m.insert("onboarding.typing", ("tippt…", "typing…"));
        m.insert("tray.tooltip", ("Desktop Cat - dein Desktop-Buddy", "Desktop Cat - your desktop buddy"));
        m.insert("about.text", ("Desktop Cat v{version} 🐾\nDein lokaler KI-Desktop-Buddy & Saison-Welt!\nFreie Software unter der GNU GPL v3", "Desktop Cat v{version} 🐾\nYour local AI desktop buddy & Season World!\nFree software under the GNU GPL v3"));

        // -- Updates & Sayings --
        m.insert("say.update_checking", ("Suche nach Updates... 🔍", "Checking for updates... 🔍"));
        m.insert("say.update_available", ("Hey! Ich habe ein neues Update auf v{ver} gefunden 🐾 Schreib ja, wenn ich es jetzt installieren soll, oder später.", "Hey! I found a new update to v{ver} 🐾 Reply yes to install it now, or later."));
        m.insert("say.update_latest", ("Du hast die neueste Version 😺", "You have the latest version 😺"));
        m.insert("say.update_check_failed", ("Konnte nicht nach Updates suchen 😿", "Couldn't check for updates 😿"));
        m.insert("say.update_downloading", ("Lade Update herunter... ⏳", "Downloading update... ⏳"));
        m.insert("say.update_installing", ("Update wird installiert... Bis gleich! 🐾", "Installing update... See you in a moment! 🐾"));
        m.insert("say.update_error", ("Update-Fehler: {err} 😿", "Update error: {err} 😿"));
        m.insert("say.still_busy", ("Moment, ich bin noch dran... 🛠️", "Hang on, I'm still working on it... 🛠️"));
        m.insert("say.working", ("Ich bin dran... 🐾", "On it... 🐾"));
        m.insert("say.i_am", ("{sound} Ich bin {name}! {emoji}", "{sound} I'm {name}! {emoji}"));
        m.insert("say.treat_thanks", ("{sound} Danke, {name}! 🍖 Schon {n} Leckerli bekommen! 💖", "{sound} Thanks, {name}! 🍖 That's {n} treats already! 💖"));
        m.insert("say.birthday", ("Alles Gute zum Geburtstag, {name}! 🎂🎉✨", "Happy birthday, {name}! 🎂🎉✨"));
        m.insert("say.late_night_1", ("Immer noch fleißig, {name}? Schlaf gut und erhol dich schön! 😴💤", "Still hard at work, {name}? Sleep well and get some rest! 😴💤"));
        m.insert("say.late_night_2", ("Es ist schon spät, {name} – Zeit fürs Bett? 😴", "It's getting late, {name} – time for bed? 😴"));
        m.insert("say.pc_hot", ("Puh, dein PC kocht! 🥵 Soll ich nachsehen, was so viel frisst? (Antworte mit Ja oder Nein)", "Phew, your PC is boiling! 🥵 Want me to check what's eating so much? (Answer yes or no)"));
        m.insert("say.battery_low", ("🔋 Nur noch {pct} % Akku, {name}! Bitte Ladekabel anschließen.", "🔋 Only {pct} % battery left, {name}! Please plug in the charger."));
        m.insert("say.hotkey_taken", ("Dieses Tastenkürzel ist schon belegt 😿 Ich behalte das alte.", "That shortcut is already taken 😿 I'll keep the old one."));
        m.insert("say.saved", ("Gespeichert! 🐾", "Saved! 🐾"));
        m.insert("say.nice_to_meet", ("Schön dich kennenzulernen, {u}! Ich bin {cname} 🐾", "Nice to meet you, {u}! I'm {cname} 🐾"));
        m.insert("say.no_cards", ("Du hast noch keine Lernkarten! 📚", "You don't have any flashcards yet! 📚"));
        m.insert("say.quiz_start", ("Quiz-Runde startet! 📚 ({n} Karten)", "Quiz round starting! 📚 ({n} cards)"));
        m.insert("say.quiz_cancelled", ("Quiz abgebrochen. Wir üben ein andermal weiter! 🐾", "Quiz cancelled. We'll practice another time! 🐾"));
        m.insert("say.cards_need_key", ("Für automatische KI-Lernkarten trage bitte erst deinen Gemini-Key ein 🔑", "For automatic AI flashcards, please enter your Gemini key first 🔑"));
        m.insert("say.cards_creating", ("Ich erstelle {count} Lernkarten zu „{topic}“ für dich... 🧠📚", "I'm creating {count} flashcards about “{topic}” for you... 🧠📚"));
        m.insert("say.cards_done", ("Fertig! 🎉 {n} Lernkarten im Deck „{deck_name}“ gespeichert.", "Done! 🎉 {n} flashcards saved in the deck “{deck_name}”."));
        m.insert("say.cards_failed", ("Konnte keine Karten erstellen: {err}", "Couldn't create any cards: {err}"));
        m.insert("say.photo_warn", ("Achtung, der ganze Bildschirm ist auf dem Foto mit {cname} 📸", "Heads up, the whole screen will be in the photo with {cname} 📸"));
        m.insert("say.countdown_3", ("3... 🐾", "3... 🐾"));
        m.insert("say.countdown_2", ("2... 📸", "2... 📸"));
        m.insert("say.countdown_1", ("1... Smile! ✨", "1... Smile! ✨"));
        m.insert("say.photo_done", ("Klick! 📸 Wunderschön geworden! ✨", "Click! 📸 It turned out beautifully! ✨"));
        m.insert("say.care_hungry", ("Mein Bäuchlein knurrt ganz schön, {name}... Hast du ein kleines Leckerli für mich? 🥣🐟", "My tummy is rumbling, {name}... do you have a little treat for me? 🥣🐟"));
        m.insert("say.care_sad", ("Ich hätte so gern ein paar Streicheleinheiten, {name}... 💖", "I'd love a few cuddles, {name}... 💖"));
        m.insert("say.voice_needs_ai", ("🎙️ Zum Sprechen brauche ich die KI 🔑", "🎙️ Voice needs the AI 🔑"));
        m.insert("say.voice_listening", ("🎙️ Ich höre dir zu… (Taste loslassen zum Senden)", "🎙️ I'm listening… (release the key to send)"));
        m.insert("say.voice_thinking", ("🤔 Ich denke nach…", "🤔 Let me think…"));
        m.insert("say.photo_done_clip", ("Klick! 📸 Wunderschön geworden! Liegt auch in der Zwischenablage ✨", "Click! 📸 It turned out beautifully! It's in your clipboard too ✨"));
        m.insert("photo.caption_prompt", ("Schreib eine kurze, süße Bildunterschrift für ein Polaroid-Selfie von {cname} (Desktop-Haustier) mit {user}. Max. 40 Zeichen, höchstens 1 Emoji, nur der Text, keine Anführungszeichen.", "Write a short, cute caption for a polaroid selfie of {cname} (desktop pet) with {user}. Max 40 characters, at most 1 emoji, text only, no quotes."));
        m.insert("say.photo_failed", ("Konnte kein Foto aufnehmen: {exc}", "Couldn't take a photo: {exc}"));
        m.insert("say.note_stuck", ("Haftnotiz angeklebt! 📌", "Sticky note attached! 📌"));
        m.insert("say.done_great", ("Erledigt! Super gemacht! ✨", "Done! Well done! ✨"));
        m.insert("say.select_first", ("Markier erst etwas und drück Strg+C 😺", "Select something first and press Ctrl+C 😺"));
        m.insert("say.explain_need_key", ("Für Erklärungen brauche ich meinen KI-Modus 🔑", "I need my AI mode for explanations 🔑"));
        m.insert("say.looking", ("Ich schau's mir an... 🐾", "Let me take a look... 🐾"));
        m.insert("say.error", ("Fehler: {err} 😿", "Error: {err} 😿"));
        m.insert("say.doctor_need_key", ("Für den Fehlermeldungs-Doktor brauche ich meinen Gemini-Key 🔑", "I need my Gemini key for the error doctor 🔑"));
        m.insert("say.doctor_scanning", ("Ich untersuche den Bildschirm... 🩺", "Examining the screen... 🩺"));
        m.insert("say.doctor_error", ("Doktor-Fehler: {err} 😿", "Doctor error: {err} 😿"));
        m.insert("say.guide_need_key", ("Für die Klick-Anleitung brauche ich meinen Gemini-Key 🔑", "I need my Gemini key for the click guide 🔑"));
        m.insert("say.guide_start", ("IT-Support-Modus aktiviert! 🕶️ Ich zeig's dir Schritt für Schritt.", "IT support mode activated! 🕶️ I'll show you step by step."));
        m.insert("say.guide_step_failed", ("Konnte den nächsten Schritt nicht laden: {err} 😿", "Couldn't load the next step: {err} 😿"));
        m.insert("say.guide_done", ("Geschafft! 🎉", "Done! 🎉"));
        m.insert("say.guide_ended", ("Klick-Anleitung beendet! 🐾", "Click guide finished! 🐾"));
        m.insert("data.wipe_title", ("Alles vergessen", "Forget everything"));
        m.insert("data.wipe_text", ("Wirklich alles vergessen? Das kann nicht rückgängig gemacht werden.\nAlle Chats, gemerkten Fakten und Statistiken werden unwiderruflich gelöscht.", "Really forget everything? This cannot be undone.\nAll chats, remembered facts and statistics will be permanently deleted."));
        m.insert("data.reset_title", ("Zurückgesetzt", "Reset"));
        m.insert("data.reset_text", ("Alle Daten wurden vollständig gelöscht. 🧹✨", "All data has been completely deleted. 🧹✨"));
        m.insert("common.file_filter_txt", ("Textdateien (*.txt);;Alle Dateien (*.*)", "Text files (*.txt);;All files (*.*)"));
        m.insert("common.export_ok_title", ("Export erfolgreich", "Export successful"));
        m.insert("common.export_ok_text", ("Deine Daten wurden nach:\n{path}\nexportiert! 📄✨", "Your data was exported to:\n{path}\n📄✨"));
        m.insert("common.error_title", ("Fehler", "Error"));
        m.insert("onboarding.none", ("Keine", "None"));
        m.insert("onboarding.privacy_ack", ("Datenschutz bestätigt ✓", "Privacy confirmed ✓"));
        m.insert("onboarding.key_entered", ("🔑 [API-Key eingegeben]", "🔑 [API key entered]"));

        // -- Saison-Welt & Events --
        m.insert("menu.season_world", ("✨  Saison-Welt & Events", "✨  Season World & Events"));
        m.insert("season_world.title", ("✨ Saison-Welt & Events", "✨ Season World & Events"));
        m.insert("season_world.mode_cat_and_world", ("🐱+✨ Katze + Saison-Welt", "🐱+✨ Cat + Season World"));
        m.insert("season_world.mode_world_only", ("❄️ Nur Saison-Welt (ohne Katze)", "❄️ Season World Only (no cat)"));
        m.insert("season_world.mode_cat_only", ("🐱 Nur Katze", "🐱 Cat Only"));
        m.insert("season_world.theme_auto", ("🗓️ Automatisch nach Jahreszeit", "🗓️ Automatic by season"));
        m.insert("season_world.theme_winter", ("❄️ Winter & Schneefall", "❄️ Winter & Snowfall"));
        m.insert("season_world.theme_spring", ("🌸 Frühling & Kirschblüten", "🌸 Spring & Sakura"));
        m.insert("season_world.theme_summer", ("☀️ Sommer, Strand & Glühwürmchen", "☀️ Summer, Beach & Fireflies"));
        m.insert("season_world.theme_autumn", ("🍂 Herbst & Laub", "🍂 Autumn & Falling Leaves"));
        m.insert("season_world.theme_halloween", ("🎃 Halloween & Kürbisse", "🎃 Halloween & Pumpkins"));
        m.insert("season_world.theme_new_year", ("🎆 Silvester & Feuerwerk", "🎆 New Year & Fireworks"));
        m.insert("season_world.theme_starry_night", ("🌠 Sternschnuppen-Nacht", "🌠 Starry Night & Meteors"));
        m.insert("season_world.spawn_prop", ("☃️ Interaktives Objekt neu spawnen", "☃️ Respawn Interactive Prop"));
        m.insert("season_world.start_patrol", ("🚜 Patrouille / Effekt starten", "🚜 Start Patrol / Clearing Event"));
        m.insert("season_world.clear_pileup", ("🧹 Ablagerungen wegfegen", "🧹 Clear Window Pileups"));
        m.insert("season_world.open_hub", ("✨ Saison-Welt öffnen…", "✨ Open Season World Hub…"));
        m.insert("season_world.prop_done_winter", ("Juhu! Ein Schneemann auf dem Fenster! ☃️✨ (+5 FP)", "Yay! A snowman on the window! ☃️✨ (+5 FP)"));
        m.insert("season_world.prop_done_spring", ("Wunderschön! Der Kirschblüten-Bonsai blüht! 🌸✨ (+5 FP)", "Lovely! The sakura bonsai bloomed! 🌸✨ (+5 FP)"));
        m.insert("season_world.prop_done_summer", ("Eine richtige Sandburg! 🏖️🏰 (+5 FP)", "A real sandcastle! 🏖️🏰 (+5 FP)"));
        m.insert("season_world.prop_done_autumn", ("Gemütlicher Kürbislaternen-Turm! 🍂🏮 (+5 FP)", "Cozy pumpkin lantern tower! 🍂🏮 (+5 FP)"));
        m.insert("season_world.prop_done_halloween", ("Gruseliges Kürbis-Totem leuchtet! 🎃✨ (+5 FP)", "Spooky jack-o'-lantern totem glowing! 🎃✨ (+5 FP)"));
        m.insert("season_world.prop_done_newyear", ("Frohes Neues! 🎆✨ (+3 FP)", "Happy New Year! 🎆✨ (+3 FP)"));
        m.insert("season_world.prop_done_starry", ("Mach dir einen Wunsch! 🌠✨ (+3 FP)", "Make a wish! 🌠✨ (+3 FP)"));

        // -- Lokales Qwen 3.5 4B Gehirn --
        m.insert("local_ai.title", ("🧠 Lokales Qwen 3.5 4B Katzen-Gehirn", "🧠 Local Qwen 3.5 4B Cat Brain"));
        m.insert("local_ai.download_btn", ("⬇️ Qwen 3.5 4B + Vulkan-Engine laden (~2,8 GB)", "⬇️ Download Qwen 3.5 4B + Vulkan Engine (~2.8 GB)"));
        m.insert("local_ai.ready", ("🟢 Qwen 3.5 4B bereit (100% lokal & unbegrenzt)", "🟢 Qwen 3.5 4B ready (100% local & unlimited)"));
        m.insert("local_ai.running", ("🟢 Qwen 3.5 4B aktiv im Arbeitsspeicher/GPU", "🟢 Qwen 3.5 4B running in RAM/GPU"));
        m.insert("local_ai.missing", ("⚪ Noch nicht heruntergeladen", "⚪ Not downloaded yet"));

        m
    })
}

pub fn tr(key: &str) -> String {
    let cur = lang();
    if let Some((de, en)) = strings().get(key) {
        let s = if cur == "en" && !en.is_empty() { *en } else { *de };
        return s.to_string();
    }
    key.to_string()
}

pub fn tr_fmt(key: &str, args: &[(&str, &str)]) -> String {
    let mut out = tr(key);
    for (k, v) in args {
        let pat = format!("{{{k}}}");
        out = out.replace(&pat, v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i18n_contains_core_keys_and_formats() {
        set_language("de");
        assert!(tr("menu.settings").contains("Einstellungen"));
        assert_eq!(tr_fmt("say.saved", &[]), "Gespeichert! 🐾");
        assert_eq!(
            tr_fmt("say.nice_to_meet", &[("u", "Florian"), ("cname", "Kylie")]),
            "Schön dich kennenzulernen, Florian! Ich bin Kylie 🐾"
        );
        set_language("en");
        assert!(tr("menu.settings").contains("Settings"));
        set_language("de");
    }
}
