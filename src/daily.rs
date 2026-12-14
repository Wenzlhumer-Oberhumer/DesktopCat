use chrono::{DateTime, Local, Timelike};
use std::collections::HashMap;

use crate::config::Config;

pub fn should_ask_curious(
    now: DateTime<Local>,
    stats: &HashMap<String, String>,
    cfg: &Config,
) -> bool {
    if !cfg.get_bool("daily.curious", true) {
        return false;
    }
    let now_ts = now.timestamp() as f64;
    if now_ts < cfg.get_f64("daily.interaction_pause_until", 0.0) {
        return false;
    }

    let freq = cfg.get_str("daily.interaction_frequency", "calm");
    let (interval, daily_limit) = match freq.as_str() {
        "normal" => (2700.0, 12),
        "often" => (1200.0, 24),
        _ => (5400.0, 4),
    };

    let hour = now.hour();
    if hour >= 23 || hour < 7 {
        return false;
    }

    let today_str = now.format("%Y-%m-%d").to_string();
    let count: i64 = if stats.get("curious_date").map(|s| s.as_str()) == Some(&today_str) {
        stats
            .get("curious_count")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    } else {
        0
    };
    if count >= daily_limit {
        return false;
    }

    let last_ts: f64 = stats
        .get("curious_last_ts")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);

    (now_ts - last_ts) >= interval
}

pub fn bedtime_due(
    now: DateTime<Local>,
    bedtime: &str,
    last_shown: Option<f64>,
) -> (bool, bool) {
    let trimmed = bedtime.trim();
    if trimmed.is_empty() || !trimmed.contains(':') {
        return (false, false);
    }
    let mut parts = trimmed.splitn(2, ':');
    let Ok(b_hour) = parts.next().unwrap_or("").parse::<u32>() else {
        return (false, false);
    };
    let Ok(b_min) = parts.next().unwrap_or("").parse::<u32>() else {
        return (false, false);
    };

    let cur_min = now.hour() * 60 + now.minute();
    let target_min = b_hour * 60 + b_min;
    let is_in_window = target_min <= cur_min || now.hour() < 5;
    if !is_in_window {
        return (false, false);
    }

    let now_ts = now.timestamp() as f64;
    let Some(last) = last_shown else {
        return (true, false);
    };
    let diff = now_ts - last;
    if diff > 43200.0 {
        return (true, false);
    }
    if (1800.0..=5400.0).contains(&diff) {
        return (true, true);
    }
    (false, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn curious_respects_daytime_pause_and_limits() {
        let dir = std::env::temp_dir().join(format!("dc_daily_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = Config::load(dir.join("config.json"));
        let day_dt = Local.with_ymd_and_hms(2026, 12, 14, 14, 0, 0).unwrap();
        let night_dt = Local.with_ymd_and_hms(2026, 12, 14, 23, 30, 0).unwrap();
        let stats = HashMap::new();

        assert!(should_ask_curious(day_dt, &stats, &cfg));
        assert!(!should_ask_curious(night_dt, &stats, &cfg));

        let mut full_stats = HashMap::new();
        full_stats.insert("curious_date".into(), "2026-12-14".into());
        full_stats.insert("curious_count".into(), "4".into());
        assert!(!should_ask_curious(day_dt, &full_stats, &cfg));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
