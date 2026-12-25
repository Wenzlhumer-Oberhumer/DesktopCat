use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveWeatherKind {
    None,
    Rain,
    Storm,
    Snow,
    Sunny,
}

#[derive(Debug, Clone)]
pub struct WeatherInfo {
    pub temp_c: Option<f64>,
    pub desc: String,
}

impl WeatherInfo {
    pub fn live_kind(&self) -> LiveWeatherKind {
        let d = self.desc.to_lowercase();
        if ["gewitter", "thunder", "storm", "blitz", "sturm"]
            .iter()
            .any(|w| d.contains(w))
        {
            LiveWeatherKind::Storm
        } else if ["schnee", "snow", "blizzard", "sleet", "graupel"]
            .iter()
            .any(|w| d.contains(w))
        {
            LiveWeatherKind::Snow
        } else if ["regen", "rain", "schauer", "shower", "drizzle", "niesel"]
            .iter()
            .any(|w| d.contains(w))
        {
            LiveWeatherKind::Rain
        } else if ["sonn", "sunny", "klar", "clear", "heiter"]
            .iter()
            .any(|w| d.contains(w))
        {
            LiveWeatherKind::Sunny
        } else {
            LiveWeatherKind::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_weather_kind_parses_de_and_en() {
        let kind = |s: &str| WeatherInfo { temp_c: Some(12.0), desc: s.into() }.live_kind();
        assert_eq!(kind("Starker Regen"), LiveWeatherKind::Rain);
        assert_eq!(kind("Light drizzle"), LiveWeatherKind::Rain);
        assert_eq!(kind("Gewitter mit Hagel"), LiveWeatherKind::Storm);
        assert_eq!(kind("Thunderstorm nearby"), LiveWeatherKind::Storm);
        assert_eq!(kind("Leichter Schneefall"), LiveWeatherKind::Snow);
        assert_eq!(kind("Sonnig und klar"), LiveWeatherKind::Sunny);
        assert_eq!(kind("Bewölkt"), LiveWeatherKind::None);
    }
}

fn url_encode_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn fetch_weather(city: &str) -> Option<WeatherInfo> {
    let city = city.trim();
    let first = city
        .split(|c| matches!(c, '-' | '/' | ',' | '('))
        .next()
        .unwrap_or("")
        .trim();
    let mut candidates = Vec::new();
    for c in [city, first, ""] {
        if !candidates.contains(&c) {
            candidates.push(c);
        }
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        .timeout(Duration::from_secs(6))
        .build();

    for cand in candidates {
        let url = format!("https://wttr.in/{}?format=j1&lang=de", url_encode_path(cand));
        let Ok(resp) = agent
            .get(&url)
            .set("User-Agent", "curl/8.0")
            .set("Accept", "application/json")
            .call()
        else {
            continue;
        };
        let Ok(json) = resp.into_json::<Value>() else {
            continue;
        };
        let Some(cur) = json
            .get("current_condition")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
        else {
            continue;
        };
        let desc = cur
            .get("lang_de")
            .or_else(|| cur.get("weatherDesc"))
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|o| o.get("value"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let temp_c = cur
            .get("temp_C")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<f64>().ok());
        return Some(WeatherInfo { temp_c, desc });
    }
    None
}
