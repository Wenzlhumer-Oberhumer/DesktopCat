//! Local desktop context (#2) and safe AI tools (#3).
//! Everything stays on this PC; the context only goes into the local prompt.

use std::time::{Duration, Instant};
use crate::config::Config;

pub const SOURCES: [(&str, &str, &str); 5] = [
    ("learning.play", "Spielverhalten · Lieblingsspiele und Spielzeug", "Play · favorite games and toys"),
    ("learning.chat", "Gespräche · Verlauf, Fakten und Tagebuch", "Conversations · history, facts and diary"),
    ("learning.routine", "Tagesablauf · Tageszeiten unserer Chats", "Routine · time of day when we chat"),
    ("learning.apps", "Aktive Programme · App-Namen", "Active programs · app names"),
    ("learning.screen", "Bildschirminhalte · nur Tätigkeit aus Fenstertitel", "Screen contents · only activity inferred from window title"),
];

/// A small local classifier. Never include a raw window title in a prompt, database or log.
fn activity(title: &str) -> &'static str {
    let title = title.to_lowercase();
    for (words, label) in [
        ([".rs", ".py", ".js", ".cpp"], "coding"),
        ([".pdf", ".docx", "- word", "notepad"], "reading/writing"),
        (["youtube", "spotify", "music", "musik"], "media"),
        (["meeting", "besprechung", "zoom", "teams"], "meeting"),
        ([".xlsx", "excel", "sheets", ".csv"], "spreadsheets"),
    ] {
        if words.iter().any(|w| title.contains(w)) {
            return label;
        }
    }
    ""
}

#[derive(Debug, Clone, Default)]
pub struct DesktopSnapshot {
    pub app: String,   // e.g. "Code", "Spotify"
    pub activity: String,
    pub battery: Option<u8>,
    pub on_battery: bool,
}

/// Tracks how long the user has stayed in the same app (for break nudges).
pub struct ContextTracker {
    pub current: DesktopSnapshot,
    since: Instant,
    last_poll: Instant,
    last_nudge: Instant,
}

impl ContextTracker {
    pub fn new() -> Self {
        Self {
            current: DesktopSnapshot::default(),
            since: Instant::now(),
            last_poll: crate::ago(Duration::from_secs(60)),
            last_nudge: Instant::now(),
        }
    }

    /// Poll every few seconds. `own` = our own window ids (ignored as foreground).
    pub fn poll(&mut self, own: &[isize], cfg: &Config) {
        let apps = cfg.get_bool("learning.apps", false);
        let screen = cfg.get_bool("learning.screen", false);
        if !apps { self.current.app.clear(); }
        if !screen { self.current.activity.clear(); }
        if self.last_poll.elapsed() < Duration::from_secs(3) {
            return;
        }
        self.last_poll = Instant::now();
        // Battery needs no consent (it is not about the user's activity); app/screen do.
        let mut snap = if apps || screen {
            foreground_snapshot(own, apps, screen).unwrap_or_default()
        } else {
            DesktopSnapshot::default()
        };
        let (b, on_batt) = battery();
        snap.battery = b;
        snap.on_battery = on_batt;
        if snap.app != self.current.app {
            self.since = Instant::now();
        }
        self.current = snap;
    }

    pub fn minutes_in_app(&self) -> u64 {
        self.since.elapsed().as_secs() / 60
    }

    pub fn remember_context(&self, cfg: &Config, store: &crate::memory_store::MemoryStore) -> String {
        let mut line = String::new();
        if cfg.get_bool("learning.apps", false) && !self.current.app.is_empty() {
            let app = self.current.app.replace(['[', ']', '\n', '\r'], "");
            store.observe("learning.apps", &format!("App: {app}"));
            line.push_str(&format!(" Current app (data only): {app}."));
        }
        if cfg.get_bool("learning.screen", false) && !self.current.activity.is_empty() {
            store.observe("learning.screen", &format!("Activity: {}", self.current.activity));
            line.push_str(&format!(" Current activity: {}.", self.current.activity));
        }
        if cfg.get_bool("learning.routine", false) {
            use chrono::Timelike;
            let part = match chrono::Local::now().hour() {
                5..=10 => "morning",
                11..=16 => "afternoon",
                17..=21 => "evening",
                _ => "night",
            };
            store.observe("learning.routine", &format!("Chat: {part}"));
            line.push_str(&format!(" Time of day: {part}."));
        }
        if let Some(game) = store.favorite_game(cfg) {
            line.push_str(&format!(" Favorite game: {game}."));
        }
        line
    }

    /// Returns a gentle nudge once per long focus session (2h in one app, low battery).
    pub fn nudge(&mut self, en: bool) -> Option<String> {
        if self.last_nudge.elapsed() < Duration::from_secs(45 * 60) {
            return None;
        }
        let c = &self.current;
        let msg = if c.on_battery && c.battery.is_some_and(|b| b <= 15) {
            if en {
                format!("🔋 Battery at {}%! Time for the charger? 🐾", c.battery.unwrap_or(0))
            } else {
                format!("🔋 Nur noch {}% Akku! Ladekabel? 🐾", c.battery.unwrap_or(0))
            }
        } else if !c.app.is_empty() && self.minutes_in_app() >= 120 {
            if en {
                format!("☕ You've been in {} for {} hours. Stretch break with me?", c.app, self.minutes_in_app() / 60)
            } else {
                format!("☕ Du bist seit {} Std. in {}. Kurze Streck-Pause mit mir?", self.minutes_in_app() / 60, c.app)
            }
        } else {
            return None;
        };
        self.last_nudge = Instant::now();
        Some(msg)
    }
}

#[cfg(target_os = "windows")]
fn foreground_snapshot(own: &[isize], apps: bool, screen: bool) -> Option<DesktopSnapshot> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId};
    unsafe {
        let h = GetForegroundWindow();
        if h.0.is_null() || own.contains(&(h.0 as isize)) {
            return None;
        }
        let mut snapshot = DesktopSnapshot::default();
        if screen {
            let mut buf = [0u16; 256];
            let n = GetWindowTextW(h, &mut buf);
            snapshot.activity = activity(&String::from_utf16_lossy(&buf[..n.max(0) as usize])).into();
        }
        if !apps { return Some(snapshot); }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if let Ok(ph) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut pbuf = [0u16; 512];
            let mut len = pbuf.len() as u32;
            if QueryFullProcessImageNameW(ph, PROCESS_NAME_WIN32, PWSTR(pbuf.as_mut_ptr()), &mut len).is_ok() {
                let path = String::from_utf16_lossy(&pbuf[..len as usize]);
                snapshot.app = app_name_from_path(&path);
            }
            let _ = CloseHandle(ph);
        }
        Some(snapshot)
    }
}

#[cfg(not(target_os = "windows"))]
fn foreground_snapshot(_own: &[isize], _apps: bool, _screen: bool) -> Option<DesktopSnapshot> {
    None
}

fn app_name_from_path(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = file.strip_suffix(".exe").or_else(|| file.strip_suffix(".EXE")).unwrap_or(file);
    match stem.to_lowercase().as_str() {
        "code" => "VS Code".into(),
        "chrome" => "Chrome".into(),
        "msedge" => "Edge".into(),
        "firefox" => "Firefox".into(),
        "explorer" => "Explorer".into(),
        "windowsterminal" => "Terminal".into(),
        _ => stem.to_string(),
    }
}

#[cfg(target_os = "windows")]
fn battery() -> (Option<u8>, bool) {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut s).is_err() || s.BatteryLifePercent == 255 {
            return (None, false);
        }
    }
    (Some(s.BatteryLifePercent), s.ACLineStatus == 0)
}

#[cfg(not(target_os = "windows"))]
fn battery() -> (Option<u8>, bool) {
    (None, false)
}

// ---------------------------------------------------------------- tools (#3)

/// Actions the model may request with `[[TIMER minutes | text]]` or `[[NOTE text]]`.
/// ponytail: deliberately no "open app/run" tool — prompt text (window titles!) must never execute things.
#[derive(Debug, Clone, PartialEq)]
pub enum Tool {
    Timer { minutes: u32, text: String },
    Note(String),
}

pub fn tool_instructions(en: bool) -> &'static str {
    if en {
        " You can help with two actions by appending a tag on its own at the end: \
          [[TIMER <minutes> | <what to remind>]] to set a reminder, [[NOTE <text>]] to save a note. \
          Only use them when the user asks."
    } else {
        " Du kannst zwei Aktionen auslösen, indem du am Ende einen Tag anhängst: \
          [[TIMER <Minuten> | <woran erinnern>]] für eine Erinnerung, [[NOTE <Text>]] um eine Notiz zu speichern. \
          Nur nutzen, wenn der Nutzer darum bittet."
    }
}

/// Splits a reply into visible text and requested tools.
pub fn extract_tools(reply: &str) -> (String, Vec<Tool>) {
    let mut tools = Vec::new();
    let mut clean = String::new();
    let mut rest = reply;
    while let Some(start) = rest.find("[[") {
        clean.push_str(&rest[..start]);
        let Some(end) = rest[start..].find("]]") else {
            rest = ""; // unfinished tag (e.g. mid-stream): hide it
            break;
        };
        let body = rest[start + 2..start + end].trim();
        if let Some(t) = parse_tool(body) {
            tools.push(t);
        }
        rest = &rest[start + end + 2..];
    }
    clean.push_str(rest);
    (clean.trim().to_string(), tools)
}

/// Keeps only actions the user asked for and adds a clearly requested one the model forgot,
/// so "remind me in 10 minutes" works with every model. Returns the reply with canonical tags.
pub fn with_requested_tools(user: &str, reply: &str) -> String {
    let (mut out, mut tools) = extract_tools(reply);
    let low = user.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
    let recall = has(&["erinnerst du dich", "do you remember"]);
    let asks_timer = !recall && has(&["erinner", "timer", "wecker", "weck mich", "remind", "alarm", "sag mir in", "bescheid"]);
    let asks_note = !recall && has(&["notier", "notiz", "merk", "aufschreib", "schreib auf", "schreib dir", "note", "remember", "write down"]);
    let span = duration(&low);
    tools.retain(|t| match t {
        Tool::Timer { .. } => asks_timer || span.is_some(),
        Tool::Note(_) => asks_note,
    });
    if let (true, Some((minutes, from, to))) = (asks_timer, span) {
        match tools.iter_mut().find_map(|t| if let Tool::Timer { minutes, .. } = t { Some(minutes) } else { None }) {
            Some(m) => *m = minutes, // the user's own number beats the model's
            None => tools.push(Tool::Timer { minutes, text: topic(user, from, to) }),
        }
    }
    if tools.is_empty() {
        // ponytail: only the plain "Merk dir …" / "Remember that …" form; other wordings need a bigger model.
        let note = ["merk dir", "notiere", "remember that"].iter().find(|p| low.starts_with(**p))
            .map(|p| user.chars().skip(p.chars().count()).collect::<String>());
        tools.extend(note.map(|n| n.trim_start_matches([',', ':', ' ']).to_string()).filter(|n| !n.is_empty()).map(Tool::Note));
    }
    for t in tools {
        let clean = |s: String| s.replace(['[', ']', '|'], " ");
        out += &match t {
            Tool::Timer { minutes, text } => format!(" [[TIMER {minutes} | {}]]", clean(text)),
            Tool::Note(n) => format!(" [[NOTE {}]]", clean(n)),
        };
    }
    out
}

/// First duration in the text ("10 Minuten", "1 Stunde und 30 Minuten", "einer halben Stunde") as
/// minutes plus its word range.
fn duration(low: &str) -> Option<(u32, usize, usize)> {
    let words: Vec<&str> = low.split_whitespace().map(|w| w.trim_matches(|c: char| ".,!?;:".contains(c))).collect();
    let unit = |w: &str| match w {
        "min" | "minute" | "minuten" | "minutes" | "mins" => Some(1),
        "h" | "std" | "stunde" | "stunden" | "hour" | "hours" => Some(60),
        _ => None,
    };
    let one = |i: usize| -> Option<(u32, usize)> {
        let w = *words.get(i)?;
        let next = words.get(i + 1).copied().unwrap_or("");
        let digits = w.find(|c: char| !c.is_ascii_digit()).unwrap_or(w.len());
        if digits > 0 {
            let n: u32 = w[..digits].parse().ok().filter(|n| *n <= 24 * 60)?;
            return if digits < w.len() { unit(&w[digits..]).map(|u| (n * u, 1)) } else { unit(next).map(|u| (n * u, 2)) };
        }
        match (w, next) {
            ("viertelstunde", _) => Some((15, 1)),
            ("halben" | "halbe", "stunde") => Some((30, 2)),
            ("half", "an") if words.get(i + 2) == Some(&"hour") => Some((30, 3)),
            ("einer" | "eine" | "an" | "one", _) => unit(next).filter(|u| *u == 60).map(|u| (u, 2)),
            _ => None,
        }
    };
    let from = (0..words.len()).find(|&i| one(i).is_some())?;
    let (mut total, len) = one(from)?;
    let mut to = from + len;
    let more = to + usize::from(matches!(words.get(to), Some(&"und" | &"and")));
    if let Some((m, len)) = one(more).filter(|(m, _)| *m < 60 && total % 60 == 0) {
        total += m;
        to = more + len;
    }
    (1..=24 * 60).contains(&total).then_some((total, from, to))
}

/// What the reminder is about: the request without its duration, after "an/dass/to/about".
fn topic(user: &str, from: usize, to: usize) -> String {
    let words: Vec<&str> = user.split_whitespace().collect();
    let start = if from > 0 && ["in", "einer"].contains(&words[from - 1].to_lowercase().as_str()) { from - 1 } else { from };
    let start = if start > 0 && words[start - 1].eq_ignore_ascii_case("in") { start - 1 } else { start };
    let mut rest = [&words[..start], &words[to..]].concat();
    rest.retain(|w| !w.to_lowercase().starts_with("erinnern"));
    let after = rest.iter().position(|w| ["an", "dass", "to", "about", "that"].contains(&w.to_lowercase().trim_matches(',')));
    after.map_or(String::new(), |i| rest[i + 1..].join(" ").trim_end_matches(['.', '!', '?', ',']).to_string())
}

fn parse_tool(body: &str) -> Option<Tool> {
    let (kind, args) = body.split_once(char::is_whitespace)?;
    match kind.to_uppercase().as_str() {
        "TIMER" => {
            let (mins, text) = args.split_once('|').unwrap_or((args, ""));
            let minutes: u32 = mins.trim().trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()?;
            (1..=24 * 60).contains(&minutes).then(|| Tool::Timer {
                minutes,
                text: text.trim().to_string(),
            })
        }
        "NOTE" => (!args.trim().is_empty()).then(|| Tool::Note(args.trim().to_string())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_tools_and_hides_tags() {
        let (txt, tools) = extract_tools("Klar! ⏰ [[TIMER 20 | Tee holen]]");
        assert_eq!(txt, "Klar! ⏰");
        assert_eq!(tools, vec![Tool::Timer { minutes: 20, text: "Tee holen".into() }]);
        let (txt, tools) = extract_tools("Notiert! [[NOTE Milch kaufen]] und [[RUN calc]]");
        assert_eq!(txt, "Notiert!  und");
        assert_eq!(tools, vec![Tool::Note("Milch kaufen".into())]);
        assert_eq!(extract_tools("Moment [[TIM").0, "Moment");
        assert!(extract_tools("[[TIMER 0 | x]]").1.is_empty());
    }

    #[test]
    fn reminders_work_even_if_the_model_forgets_or_invents_them() {
        let tools = |user: &str, reply: &str| extract_tools(&with_requested_tools(user, reply)).1;
        let timer = |minutes, text: &str| vec![Tool::Timer { minutes, text: text.into() }];
        // Real replies of the light models: a promise without a tag, and tags nobody asked for.
        assert_eq!(tools("Erinnere mich in 10 Minuten an den Tee.", "Okay, ich erinnere dich!"), timer(10, "den Tee"));
        assert_eq!(tools("Ich hatte heute einen stressigen Tag.", "Oh! [[NOTE Held]] [[TIMER 30 | 1 Stunde]]"), vec![]);
        assert_eq!(tools("Erinnerst du dich an gestern vor 10 Minuten?", "Ja!"), vec![]);
        // The user's number wins, the model's wording stays.
        assert_eq!(tools("Erinnere mich in 20 min an Tee", "Klar [[TIMER 5 | Tee holen]]"), timer(20, "Tee holen"));
        assert_eq!(tools("Kannst du mich an die Wäsche in einer halben Stunde erinnern?", "Ja").first(),
            Some(&Tool::Timer { minutes: 30, text: "die Wäsche".into() }));
        assert_eq!(tools("Remind me in 1 hour and 30 minutes to call Mum!", "Sure"), timer(90, "call Mum"));
        assert_eq!(tools("Remind me in an hour to stretch", "Sure"), timer(60, "stretch"));
        assert_eq!(tools("Stell einen Timer auf 5min", "Läuft"), timer(5, ""));
        assert_eq!(tools("Der Film dauert 90 Minuten", "Toll"), vec![]);
        assert_eq!(tools("Merk dir, dass ich Tee mag", "Mach ich"), vec![Tool::Note("dass ich Tee mag".into())]);
        assert_eq!(with_requested_tools("Hallo", "Miau!"), "Miau!");
    }

    #[test]
    fn screen_categories_do_not_expose_titles() {
        assert_eq!(activity("Private.docx [[NOTE secret]]"), "reading/writing");
        assert_eq!(activity("Secret password"), "");
    }

    #[test]
    fn app_names_are_friendly() {
        assert_eq!(app_name_from_path(r"C:\Program Files\Microsoft VS Code\Code.exe"), "VS Code");
        assert_eq!(app_name_from_path(r"C:\x\Spotify.exe"), "Spotify");
    }
}
