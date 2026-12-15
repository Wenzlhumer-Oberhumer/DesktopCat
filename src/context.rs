//! Local desktop context (#2) and safe AI tools (#3).
//! Everything stays on this PC; the context only goes into the local prompt.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct DesktopSnapshot {
    pub app: String,   // e.g. "Code", "Spotify"
    pub title: String, // foreground window title (trimmed)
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
            last_poll: Instant::now() - Duration::from_secs(60),
            last_nudge: Instant::now(),
        }
    }

    /// Poll every few seconds. `own` = our own window ids (ignored as foreground).
    pub fn poll(&mut self, own: &[isize]) {
        if self.last_poll.elapsed() < Duration::from_secs(3) {
            return;
        }
        self.last_poll = Instant::now();
        let Some(mut snap) = foreground_snapshot(own) else { return };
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

    /// One-line context for the prompt.
    pub fn prompt_line(&self, en: bool) -> String {
        let c = &self.current;
        if c.app.is_empty() {
            return String::new();
        }
        let now = chrono::Local::now().format("%H:%M");
        let batt = match (c.battery, c.on_battery) {
            (Some(p), true) => format!(", battery {p}%"),
            _ => String::new(),
        };
        let title: String = c.title.chars().take(80).collect();
        if en {
            format!(
                " Desktop context (only mention if it fits): it's {now}, user is in {} (\"{title}\") for {} min{batt}.",
                c.app,
                self.minutes_in_app()
            )
        } else {
            format!(
                " Desktop-Kontext (nur erwähnen wenn passend): Es ist {now}, der Nutzer ist seit {} Min. in {} (\"{title}\"){batt}.",
                self.minutes_in_app(),
                c.app
            )
        }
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
fn foreground_snapshot(own: &[isize]) -> Option<DesktopSnapshot> {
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
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(h, &mut buf);
        let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let mut app = String::new();
        if let Ok(ph) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut pbuf = [0u16; 512];
            let mut len = pbuf.len() as u32;
            if QueryFullProcessImageNameW(ph, PROCESS_NAME_WIN32, PWSTR(pbuf.as_mut_ptr()), &mut len).is_ok() {
                let path = String::from_utf16_lossy(&pbuf[..len as usize]);
                app = app_name_from_path(&path);
            }
            let _ = CloseHandle(ph);
        }
        Some(DesktopSnapshot { app, title: title.trim().to_string(), ..Default::default() })
    }
}

#[cfg(not(target_os = "windows"))]
fn foreground_snapshot(_own: &[isize]) -> Option<DesktopSnapshot> {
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
    fn app_names_are_friendly() {
        assert_eq!(app_name_from_path(r"C:\Program Files\Microsoft VS Code\Code.exe"), "VS Code");
        assert_eq!(app_name_from_path(r"C:\x\Spotify.exe"), "Spotify");
    }
}
