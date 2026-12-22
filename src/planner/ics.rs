//! Reads iCalendar files (`.ics`): only title and time, never attendees, notes or links.
//! ponytail: no WKST and no yearly BYDAY without BYMONTH; nobody's dentist needs them.

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Weekday};
use std::collections::{HashMap, HashSet};

/// Larger calendars are cut off here.
const MAX_EVENTS: usize = 3000;

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub title: String,
    pub at: i64,
    pub until: i64,
    pub all_day: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Freq { Day, Week, Month, Year }

#[derive(Clone)]
struct Rule {
    freq: Freq,
    interval: i64,
    count: usize,
    until: Option<NaiveDateTime>,
    until_utc: bool,
    by_day: Vec<(i32, Weekday)>,
    by_month_day: Vec<i32>,
    by_month: Vec<u32>,
    set_pos: Vec<i32>,
}

/// One STANDARD or DAYLIGHT block of a VTIMEZONE.
struct Shift { start: NaiveDateTime, offset: i64, rule: Option<Rule> }

type Zones = HashMap<String, Vec<Shift>>;

#[derive(Clone, PartialEq)]
enum Zone { Utc, Local, Named(String) }

struct Prop { name: String, params: Vec<(String, String)>, value: String }

struct Raw { uid: String, title: String, start: NaiveDateTime, zone: Zone, all_day: bool, len: i64, rule: Option<Rule>, skip: HashSet<i64>, instead_of: Option<i64>, cancelled: bool }

/// Local wall time to a timestamp; a time skipped by the clock change moves one hour on.
pub fn local_ts(t: NaiveDateTime) -> i64 {
    let find = |t: NaiveDateTime| Local.from_local_datetime(&t).earliest().map(|d: DateTime<Local>| d.timestamp());
    find(t).or_else(|| find(t + Duration::hours(1))).unwrap_or_else(|| t.and_utc().timestamp())
}

fn lines(bytes: &[u8]) -> Vec<Prop> {
    // Long lines are folded, sometimes in the middle of an umlaut: join bytes before decoding.
    let mut raw: Vec<Vec<u8>> = Vec::new();
    for l in bytes.split(|b| *b == b'\n') {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        match (l.first(), raw.last_mut()) {
            (Some(b' ' | b'\t'), Some(last)) => last.extend_from_slice(&l[1..]),
            _ => raw.push(l.to_vec()),
        }
    }
    raw.iter().filter_map(|l| {
        let l = String::from_utf8_lossy(l);
        let mut quoted = false;
        let cut = l.char_indices().find(|(_, c)| {
            if *c == '"' { quoted = !quoted; }
            *c == ':' && !quoted
        })?.0;
        let mut head = l[..cut].split(';');
        let name = head.next()?.trim_start_matches('\u{feff}').to_ascii_uppercase();
        let params = head.filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_ascii_uppercase(), v.trim_matches('"').to_string())).collect();
        Some(Prop { name, params, value: l[cut + 1..].trim().to_string() })
    }).collect()
}

/// `20261222`, `20261222T140000` or `20261222T130000Z` → (time, whole day, UTC).
/// Years beyond four digits would overflow the date arithmetic later on.
fn stamp(v: &str) -> Option<(NaiveDateTime, bool, bool)> {
    read_stamp(v.trim()).filter(|s| (1..=9999).contains(&s.0.year()))
}

fn read_stamp(v: &str) -> Option<(NaiveDateTime, bool, bool)> {
    if v.len() == 8 {
        return Some((NaiveDate::parse_from_str(v, "%Y%m%d").ok()?.and_time(NaiveTime::MIN), true, false));
    }
    let utc = v.ends_with('Z');
    Some((NaiveDateTime::parse_from_str(v.trim_end_matches('Z'), "%Y%m%dT%H%M%S").ok()?, false, utc))
}

fn when(p: &Prop) -> Option<(NaiveDateTime, bool, Zone)> {
    let (t, day, utc) = stamp(&p.value)?;
    let zone = match p.params.iter().find(|(k, _)| k == "TZID") {
        _ if utc => Zone::Utc,
        Some((_, z)) if !day => Zone::Named(z.clone()),
        _ => Zone::Local,
    };
    Some((t, day, zone))
}

fn seconds(v: &str) -> Option<i64> {
    let mut total = 0i64;
    let mut n = 0i64;
    for c in v.trim_start_matches(['+', '-']).strip_prefix('P')?.chars() {
        let unit = match c {
            '0'..='9' => {
                n = n.checked_mul(10)?.checked_add(c as i64 - '0' as i64)?;
                continue;
            }
            'T' => continue,
            'W' => 604_800,
            'D' => 86_400,
            'H' => 3600,
            'M' => 60,
            'S' => 1,
            _ => return None,
        };
        total = total.checked_add(n.checked_mul(unit)?)?;
        n = 0;
    }
    Some(total)
}

fn weekday(s: &str) -> Option<Weekday> {
    Some(match s { "MO" => Weekday::Mon, "TU" => Weekday::Tue, "WE" => Weekday::Wed, "TH" => Weekday::Thu, "FR" => Weekday::Fri, "SA" => Weekday::Sat, "SU" => Weekday::Sun, _ => return None })
}

fn rule(v: &str) -> Option<Rule> {
    let v = v.to_ascii_uppercase();
    let parts: HashMap<&str, &str> = v.split(';').filter_map(|p| p.split_once('=')).collect();
    let freq = match *parts.get("FREQ")? { "DAILY" => Freq::Day, "WEEKLY" => Freq::Week, "MONTHLY" => Freq::Month, "YEARLY" => Freq::Year, _ => return None };
    let ints = |k: &str| -> Vec<i32> { parts.get(k).map(|s| s.split(',').filter_map(|n| n.trim().parse().ok()).collect()).unwrap_or_default() };
    let until = parts.get("UNTIL").and_then(|u| stamp(u));
    Some(Rule {
        freq,
        interval: parts.get("INTERVAL").and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 1000),
        count: parts.get("COUNT").and_then(|s| s.parse().ok()).unwrap_or(usize::MAX),
        // A date without a time includes that whole day.
        until: until.map(|(t, day, _)| if day { t + Duration::seconds(86_399) } else { t }),
        until_utc: until.is_some_and(|u| u.2),
        by_day: parts.get("BYDAY").map(|s| s.split(',').filter_map(|d| {
            let d = d.trim();
            let cut = d.len().checked_sub(2).filter(|c| d.is_char_boundary(*c))?;
            Some((if cut == 0 { 0 } else { d[..cut].parse().ok()? }, weekday(&d[cut..])?))
        }).collect()).unwrap_or_default(),
        by_month_day: ints("BYMONTHDAY"),
        by_month: ints("BYMONTH").into_iter().filter(|m| (1..=12).contains(m)).map(|m| m as u32).collect(),
        set_pos: ints("BYSETPOS"),
    })
}

/// The n-th entry of a list, counted from the end when negative.
fn nth<T: Copy>(list: &[T], n: i32) -> Option<T> {
    match n { 1.. => list.get(n as usize - 1).copied(), 0 => None, _ => list.len().checked_sub(n.unsigned_abs() as usize).map(|i| list[i]) }
}

fn month_days(r: &Rule, year: i32, month: u32, start_day: u32) -> Vec<NaiveDate> {
    let all: Vec<NaiveDate> = (1..=31).filter_map(|d| NaiveDate::from_ymd_opt(year, month, d)).collect();
    let mut out: Vec<NaiveDate> = if !r.by_month_day.is_empty() {
        r.by_month_day.iter().filter_map(|d| nth(&all, *d))
            .filter(|d| r.by_day.is_empty() || r.by_day.iter().any(|(_, w)| *w == d.weekday())).collect()
    } else if !r.by_day.is_empty() {
        r.by_day.iter().flat_map(|(n, w)| {
            let days: Vec<NaiveDate> = all.iter().copied().filter(|d| d.weekday() == *w).collect();
            if *n == 0 { days } else { nth(&days, *n).into_iter().collect() }
        }).collect()
    } else {
        all.get(start_day as usize - 1).copied().into_iter().collect()
    };
    out.sort();
    out.dedup();
    if r.set_pos.is_empty() { out } else {
        let mut picked: Vec<NaiveDate> = r.set_pos.iter().filter_map(|n| nth(&out, *n)).collect();
        picked.sort();
        picked
    }
}

/// Every start of a repeating event up to `stop`, in its own wall time.
fn repeats(r: &Rule, start: NaiveDateTime, stop: NaiveDateTime) -> Vec<NaiveDateTime> {
    let (first, time) = (start.date(), start.time());
    let mut out = Vec::new();
    for i in 0..40_000i64 {
        let step = i * r.interval;
        let month_ok = |d: &NaiveDate| r.by_month.is_empty() || r.by_month.contains(&d.month());
        let (from, days) = match r.freq {
            Freq::Day => {
                let Some(d) = first.checked_add_signed(Duration::days(step)) else { break };
                let fits = month_ok(&d)
                    && (r.by_day.is_empty() || r.by_day.iter().any(|(_, w)| *w == d.weekday()));
                (d, if fits { vec![d] } else { vec![] })
            }
            Freq::Week => {
                let monday = first - Duration::days(first.weekday().num_days_from_monday() as i64);
                let Some(week) = monday.checked_add_signed(Duration::days(step * 7)) else { break };
                let mut on: Vec<i64> = r.by_day.iter().map(|(_, w)| w.num_days_from_monday() as i64).collect();
                if on.is_empty() { on.push(first.weekday().num_days_from_monday() as i64); }
                on.sort();
                on.dedup();
                (week, on.into_iter().filter_map(|d| week.checked_add_signed(Duration::days(d))).filter(month_ok).collect())
            }
            Freq::Month => {
                let m = first.year() as i64 * 12 + first.month0() as i64 + step;
                let (y, m) = ((m / 12) as i32, (m % 12) as u32 + 1);
                let Some(d) = NaiveDate::from_ymd_opt(y, m, 1) else { break };
                (d, if month_ok(&d) { month_days(r, y, m, first.day()) } else { vec![] })
            }
            Freq::Year => {
                let y = first.year() + step as i32;
                let Some(d) = NaiveDate::from_ymd_opt(y, 1, 1) else { break };
                let mut months = r.by_month.clone();
                if months.is_empty() { months.push(first.month()); }
                months.sort();
                (d, months.into_iter().flat_map(|m| month_days(r, y, m, first.day())).collect())
            }
        };
        if from > stop.date() { break }
        for d in days.into_iter().filter(|d| *d >= first) {
            let t = d.and_time(time);
            if out.len() >= r.count || t > stop { return out }
            out.push(t);
        }
    }
    out
}

fn offset(shifts: &[Shift], t: NaiveDateTime) -> Option<i64> {
    let onset = |s: &Shift| -> Option<NaiveDateTime> {
        let Some(r) = &s.rule else { return (s.start <= t).then_some(s.start) };
        // This year's and last year's change are enough to know the current one.
        [t.year(), t.year() - 1].into_iter().filter(|y| *y >= s.start.year()).find_map(|y| {
            let months = if r.by_month.is_empty() { vec![s.start.month()] } else { r.by_month.clone() };
            months.into_iter().flat_map(|m| month_days(r, y, m, s.start.day())).map(|d| d.and_time(s.start.time()))
                .filter(|o| *o <= t && r.until.is_none_or(|u| *o <= u)).max()
        })
    };
    shifts.iter().filter_map(|s| Some((onset(s)?, s.offset))).max_by_key(|x| x.0).map(|x| x.1)
        .or_else(|| shifts.first().map(|s| s.offset))
}

fn ts(t: NaiveDateTime, zone: &Zone, zones: &Zones) -> i64 {
    match zone {
        Zone::Utc => t.and_utc().timestamp(),
        Zone::Local => local_ts(t),
        // A zone the file does not describe is taken as our own.
        Zone::Named(z) => zones.get(z).and_then(|s| offset(s, t)).map_or_else(|| local_ts(t), |o| t.and_utc().timestamp() - o),
    }
}

fn zones(props: &[Prop]) -> Zones {
    let mut out = Zones::new();
    let (mut id, mut part): (String, Option<(Option<NaiveDateTime>, Option<i64>, Option<Rule>)>) = (String::new(), None);
    for p in props {
        match (p.name.as_str(), p.value.to_ascii_uppercase().as_str()) {
            ("TZID", _) => id = p.value.clone(),
            ("BEGIN", "STANDARD" | "DAYLIGHT") => part = Some((None, None, None)),
            ("END", "STANDARD" | "DAYLIGHT") => {
                if let Some((Some(start), Some(offset), rule)) = part.take() {
                    out.entry(id.clone()).or_default().push(Shift { start, offset, rule });
                }
            }
            (name, _) => if let Some(s) = &mut part {
                match name {
                    "DTSTART" => s.0 = stamp(&p.value).map(|t| t.0),
                    "RRULE" => s.2 = rule(&p.value),
                    "TZOFFSETTO" => {
                        let digits = p.value.trim_start_matches(['+', '-']);
                        let n = |r: std::ops::Range<usize>| digits.get(r).and_then(|d| d.parse::<i64>().ok());
                        s.1 = n(0..2).zip(n(2..4)).map(|(h, m)| (h * 3600 + m * 60) * if p.value.starts_with('-') { -1 } else { 1 });
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

fn plain(v: &str) -> String {
    let mut out = String::new();
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next() { Some('n' | 'N') | None => ' ', Some(c) => c },
            c if c.is_control() => ' ',
            c => c,
        });
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect()
}

/// All events that touch `from..to`, sorted. `None` if this is not a calendar.
pub fn parse(bytes: &[u8], from: i64, to: i64) -> Option<Vec<Event>> {
    let props = lines(bytes);
    if !props.iter().any(|p| p.name == "BEGIN" && p.value.eq_ignore_ascii_case("VCALENDAR")) {
        return None;
    }
    let zones = zones(&props);
    let mut raws: Vec<Raw> = Vec::new();
    // Alarms and other parts inside an event have their own times: `depth` skips them.
    let (mut open, mut depth): (Option<Vec<&Prop>>, usize) = (None, 0);
    for p in &props {
        match p.name.as_str() {
            "BEGIN" if p.value.eq_ignore_ascii_case("VEVENT") => (open, depth) = (Some(Vec::new()), 0),
            "BEGIN" => depth += 1,
            "END" if p.value.eq_ignore_ascii_case("VEVENT") => raws.extend(open.take().and_then(|e| event(&e, &zones))),
            "END" => depth = depth.saturating_sub(1),
            _ if depth == 0 => if let Some(e) = &mut open { e.push(p) },
            _ => {}
        }
    }
    // A moved or cancelled date of a series replaces the original one.
    let mut moved: HashMap<String, HashSet<i64>> = HashMap::new();
    for r in &raws {
        if let Some(t) = r.instead_of {
            moved.entry(r.uid.clone()).or_default().insert(t);
        }
    }
    let mut out = Vec::new();
    for r in raws.iter().filter(|r| !r.cancelled) {
        // One day of slack: `to` is a timestamp, the series runs in its own wall time.
        let stop = DateTime::from_timestamp(to, 0)?.naive_utc() + Duration::days(1);
        let starts = match &r.rule {
            Some(rule) if r.instead_of.is_none() => repeats(rule, r.start, stop),
            _ => vec![r.start],
        };
        for t in starts {
            let at = ts(t, &r.zone, &zones);
            let over = r.rule.as_ref().and_then(|x| x.until.map(|u| at > if x.until_utc { u.and_utc().timestamp() } else { ts(u, &r.zone, &zones) }));
            let gone = r.skip.contains(&at) || r.instead_of.is_none() && moved.get(&r.uid).is_some_and(|m| m.contains(&at));
            if gone || over == Some(true) && r.instead_of.is_none() {
                continue;
            }
            // Whole days end at local midnight, also when the clocks change in between.
            let until = if r.all_day { local_ts(t + Duration::seconds(r.len)) } else { at + r.len };
            if at < to && until.max(at + 1) > from {
                out.push(Event { title: r.title.clone(), at, until, all_day: r.all_day });
            }
        }
    }
    out.sort_by(|a, b| (a.at, &a.title).cmp(&(b.at, &b.title)));
    out.truncate(MAX_EVENTS);
    Some(out)
}

fn event(props: &[&Prop], zones: &Zones) -> Option<Raw> {
    let get = |n: &str| props.iter().find(|p| p.name == n);
    let (start, all_day, zone) = when(get("DTSTART")?)?;
    let end = get("DTEND").and_then(|p| when(p));
    let len = match (end, get("DURATION").and_then(|p| seconds(&p.value))) {
        (Some((e, ..)), _) if all_day => (e - start).num_seconds(),
        (Some((e, _, z)), _) => ts(e, &z, zones) - ts(start, &zone, zones),
        (None, Some(d)) => d,
        _ if all_day => 86_400,
        _ => 0,
    }.clamp(0, 366 * 86_400);
    let title = get("SUMMARY").map(|p| plain(&p.value)).filter(|t| !t.is_empty());
    Some(Raw {
        uid: get("UID").map(|p| p.value.clone()).unwrap_or_default(),
        title: title.unwrap_or_else(|| crate::dialogs::bi("Termin", "Event").into()),
        start, all_day, len,
        rule: get("RRULE").and_then(|p| rule(&p.value)),
        skip: props.iter().filter(|p| p.name == "EXDATE").flat_map(|p| {
            p.value.split(',').filter_map(|v| when(&Prop { name: String::new(), params: p.params.clone(), value: v.into() }))
                .map(|(t, _, z)| ts(t, &z, zones)).collect::<Vec<_>>()
        }).collect(),
        instead_of: get("RECURRENCE-ID").and_then(|p| when(p)).map(|(t, _, z)| ts(t, &z, zones)),
        cancelled: get("STATUS").is_some_and(|p| p.value.eq_ignore_ascii_case("CANCELLED")),
        zone,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(s: &str) -> i64 {
        stamp(s).unwrap().0.and_utc().timestamp()
    }

    fn read(events: &str) -> Vec<Event> {
        let zone = "BEGIN:VTIMEZONE\r\nTZID:America/New_York\r\nBEGIN:DAYLIGHT\r\nTZOFFSETFROM:-0500\r\nTZOFFSETTO:-0400\r\nDTSTART:19700308T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU\r\nEND:DAYLIGHT\r\nBEGIN:STANDARD\r\nTZOFFSETFROM:-0400\r\nTZOFFSETTO:-0500\r\nDTSTART:19701101T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";
        let all = format!("BEGIN:VCALENDAR\r\n{zone}{events}END:VCALENDAR\r\n");
        parse(all.as_bytes(), utc("20260101T000000Z"), utc("20270101T000000Z")).unwrap()
    }

    fn ev(body: &str) -> String {
        format!("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:X\r\n{body}\r\nEND:VEVENT\r\n")
    }

    #[test]
    fn folded_umlauts_escapes_and_alarms_are_read_correctly() {
        let mut file = b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20260310T090000Z\r\nDTEND:20260310T100000Z\r\nSUMMARY:Z\xC3".to_vec();
        file.extend_from_slice(b"\r\n \xA4hne\\, Dr. Maus\\nbitte\r\nBEGIN:VALARM\r\nTRIGGER:-PT15M\r\nDTSTART:19990101T000000Z\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR");
        let e = parse(&file, utc("20260101T000000Z"), utc("20270101T000000Z")).unwrap();
        assert_eq!(e, vec![Event { title: "Zähne, Dr. Maus bitte".into(), at: utc("20260310T090000Z"), until: utc("20260310T100000Z"), all_day: false }]);
        assert!(parse(b"<html>Sign in</html>", 0, 1).is_none(), "a login page is no calendar");
    }

    #[test]
    fn a_foreign_zone_follows_its_own_clock_change() {
        // New York changes on 8 March 2026: 9:00 is 14:00 UTC before and 13:00 UTC after.
        let e = read(&ev("DTSTART;TZID=America/New_York:20260302T090000\r\nDURATION:PT1H30M\r\nRRULE:FREQ=WEEKLY;COUNT=2"));
        assert_eq!(e.iter().map(|e| e.at).collect::<Vec<_>>(), [utc("20260302T140000Z"), utc("20260309T130000Z")]);
        assert_eq!(e[0].until - e[0].at, 5400);
    }

    #[test]
    fn series_with_exceptions_moved_and_cancelled_dates() {
        let mut s = ev("DTSTART:20260105T100000Z\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=20260121T100000Z\r\nEXDATE:20260107T100000Z");
        s += &ev("RECURRENCE-ID:20260112T100000Z\r\nDTSTART:20260113T150000Z");
        s += &ev("RECURRENCE-ID:20260114T100000Z\r\nDTSTART:20260114T100000Z\r\nSTATUS:CANCELLED");
        let at: Vec<i64> = read(&s).iter().map(|e| e.at).collect();
        assert_eq!(at, ["20260105T100000Z", "20260113T150000Z", "20260119T100000Z", "20260121T100000Z"].map(utc));
    }

    #[test]
    fn monthly_and_yearly_rules() {
        let days = |rule: &str| read(&ev(&format!("DTSTART:20260131T100000Z\r\nRRULE:{rule}"))).iter()
            .map(|e| DateTime::from_timestamp(e.at, 0).unwrap().format("%m-%d").to_string()).collect::<Vec<_>>();
        assert_eq!(days("FREQ=MONTHLY;COUNT=3"), ["01-31", "03-31", "05-31"], "months without a 31st are skipped");
        assert_eq!(days("FREQ=MONTHLY;BYDAY=-1FR;COUNT=2"), ["02-27", "03-27"]);
        assert_eq!(days("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=2"), ["02-27", "03-31"]);
        assert_eq!(days("FREQ=YEARLY;BYMONTH=12;BYMONTHDAY=24"), ["12-24"]);
        assert_eq!(days("FREQ=DAILY;INTERVAL=100;COUNT=3"), ["01-31", "05-11", "08-19"]);
    }

    #[test]
    fn whole_days_last_from_midnight_to_midnight() {
        let e = read(&ev("DTSTART;VALUE=DATE:20260328\r\nDTEND;VALUE=DATE:20260330"));
        let day = |d| local_ts(NaiveDate::from_ymd_opt(2026, 3, d).unwrap().and_time(NaiveTime::MIN));
        assert_eq!((e[0].at, e[0].until, e[0].all_day), (day(28), day(30), true));
    }

    #[test]
    fn hostile_files_end_quickly() {
        for bad in ["RRULE:FREQ=DAILY;INTERVAL=0", "RRULE:FREQ=WEEKLY;BYDAY=ÄÄ,9999999999MO", "RRULE:FREQ=YEARLY;BYMONTHDAY=-99", "DURATION:P99999999999999999999D"] {
            assert!(read(&ev(&format!("DTSTART:00010101T000000Z\r\n{bad}"))).len() <= MAX_EVENTS);
        }
        for start in ["+2621421231T235959", "-2621420101T000000", "00000101T000000", "99991231T235959"] {
            read(&ev(&format!("DTSTART:{start}\r\nRRULE:FREQ=WEEKLY\r\nDURATION:P400D")));
        }
        assert!(read("BEGIN:VEVENT\r\nDTSTART:\r\nEND:VEVENT\r\nEND:VEVENT\r\n").is_empty());
    }
}
