use chrono::Datelike;

pub const ACCESSORY_NAMES: &[&str] = &[
    "hacker_glasses",
    "cloud",
    "party_hat",
    "nightcap",
    "earmuffs",
    "pumpkin_hat",
    "santa_hat",
    "new_year",
    "umbrella",
    "sunglasses",
    "scarf",
    "beanie",
    "crown",
    "bow",
    "bandana",
    "fan",
    "knitted_cardigan",
    "cozy_scarf",
    // v5: new accessories
    "flower_crown",
    "headphones",
    "tail_bow",
    "bell_collar",
    "mini_backpack",
    "strawberry_hat",
    "heart_glasses",
    "bat_wings",
    "teacup",
    "wizard_hat",
    // v6: +12 premium accessories (40 total)
    "chef_hat",
    "pirate_hat",
    "witch_hat",
    "gamer_headset",
    "halo",
    "flower_lei",
    "hoodie",
    "raincoat",
    "cape",
    "angel_wings",
    "boba_tea",
    "lantern",
];

pub const HEAD_SLOT_PRIORITY: &[&str] = &[
    "nightcap",
    "earmuffs",
    "party_hat",
    "beanie",
    "pumpkin_hat",
    "santa_hat",
    "crown",
    "wizard_hat",
    "witch_hat",
    "chef_hat",
    "pirate_hat",
    "strawberry_hat",
    "gamer_headset",
    "headphones",
    "flower_crown",
    "halo",
];

pub const EYES_SLOT_PRIORITY: &[&str] = &[
    "hacker_glasses",
    "sunglasses",
    "heart_glasses",
    "new_year",
];

pub const NECK_SLOT_PRIORITY: &[&str] = &[
    "cozy_scarf",
    "scarf",
    "flower_lei",
    "bandana",
    "bow",
    "bell_collar",
];

pub const BODY_SLOT_PRIORITY: &[&str] = &["raincoat", "hoodie", "knitted_cardigan"];
pub const BACK_SLOT_PRIORITY: &[&str] = &["angel_wings", "bat_wings", "cape", "mini_backpack"];
pub const HELD_SLOT_PRIORITY: &[&str] = &["boba_tea", "lantern", "fan", "umbrella", "teacup"];
pub const TAIL_SLOT_PRIORITY: &[&str] = &["tail_bow"];

pub fn is_accessory_allowed(char_id: &str, acc: &str) -> bool {
    if !ACCESSORY_NAMES.contains(&acc) {
        return false;
    }
    let base;
    let char_id = if char_id == "custom" {
        base = if crate::sprites::custom::current().base == "bunny" { "animal_bunny" } else { "animal_fox" };
        base
    } else {
        char_id
    };
    match char_id {
        "dog_shiba" => !matches!(acc, "tail_bow" | "bandana" | "bow" | "bell_collar"),
        "fantasy_drago" => !matches!(
            acc,
            "nightcap"
                | "santa_hat"
                | "wizard_hat"
                | "witch_hat"
                | "beanie"
                | "bat_wings"
                | "angel_wings"
        ),
        "fantasy_byte" => !matches!(
            acc,
            "tail_bow"
                | "cozy_scarf"
                | "scarf"
                | "bell_collar"
                | "knitted_cardigan"
                | "hoodie"
                | "raincoat"
        ),
        "fantasy_spooky" => {
            acc != "tail_bow"
                && !HEAD_SLOT_PRIORITY.contains(&acc)
                && !matches!(acc, "mini_backpack" | "bell_collar")
        }
        "fantasy_axolotl" => acc != "bell_collar",
        "animal_penguin" => acc != "tail_bow" && !NECK_SLOT_PRIORITY.contains(&acc),
        "animal_frog" => !matches!(
            acc,
            "tail_bow"
                | "nightcap"
                | "beanie"
                | "santa_hat"
                | "earmuffs"
                | "headphones"
                | "gamer_headset"
                | "flower_crown"
        ),
        "animal_bunny" | "animal_cocoa_bunny" | "animal_hamster" => acc != "tail_bow",
        _ => true,
    }
}

pub fn allowed_accessories(char_id: &str) -> Vec<&'static str> {
    ACCESSORY_NAMES
        .iter()
        .copied()
        .filter(|acc| is_accessory_allowed(char_id, acc))
        .collect()
}

pub fn seasonal_accessory<D: Datelike>(d: D) -> Option<&'static str> {
    let month = d.month();
    let day = d.day();
    if month == 10 && (15..=31).contains(&day) {
        return Some("witch_hat");
    }
    if (month == 12 && day == 31) || (month == 1 && day == 1) {
        return Some("new_year");
    }
    if month == 12 && (1..=26).contains(&day) {
        return Some("santa_hat");
    }
    if (month == 6 && day >= 21) || month == 7 || month == 8 {
        return Some("flower_lei");
    }
    None
}

pub fn weather_accessories(temp_c: Option<f64>, condition_text: &str) -> Vec<&'static str> {
    let mut accs = Vec::new();
    let text = condition_text.to_lowercase();
    if [
        "regen",
        "rain",
        "schauer",
        "shower",
        "gewitter",
        "thunderstorm",
        "drizzle",
        "niesel",
    ]
    .iter()
    .any(|w| text.contains(w))
    {
        accs.push("raincoat");
        accs.push("umbrella");
    }
    if ["schnee", "snow", "graupel", "sleet"]
        .iter()
        .any(|w| text.contains(w))
    {
        accs.push("scarf");
        accs.push("beanie");
    } else if let Some(t) = temp_c {
        if t < 3.0 {
            accs.push("scarf");
        }
    }
    if let Some(t) = temp_c {
        if t > 25.0 {
            accs.push("sunglasses");
        }
    }
    accs
}

pub fn fly_position(
    target: (f64, f64),
    pet_size: (f64, f64),
    screen_rect: (f64, f64, f64, f64),
) -> (f64, f64) {
    let (tx, ty) = target;
    let (pw, ph) = pet_size;
    let (sx, sy, sw, sh) = screen_rect;
    let offset_x = 24.0;
    let mut cand_x = tx + offset_x;
    if cand_x + pw > sx + sw {
        cand_x = tx - pw - offset_x;
    }
    let safe_x = cand_x.clamp(sx, sx + sw - pw);
    let cand_y = ty - ph * 0.4;
    let safe_y = cand_y.clamp(sy, sy + sh - ph);
    (
        (safe_x * 10.0).round() / 10.0,
        (safe_y * 10.0).round() / 10.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn accessory_count_and_compatibility() {
        assert_eq!(ACCESSORY_NAMES.len(), 40);
        assert_eq!(allowed_accessories("cat_mochi").len(), 40);
        assert!(!is_accessory_allowed("fantasy_spooky", "santa_hat"));
        assert!(!is_accessory_allowed("fantasy_spooky", "witch_hat"));
        assert!(!is_accessory_allowed("fantasy_spooky", "tail_bow"));
        assert!(is_accessory_allowed("fantasy_spooky", "sunglasses"));
        assert!(!is_accessory_allowed("animal_penguin", "scarf"));
        assert!(!is_accessory_allowed("animal_penguin", "flower_lei"));
        assert!(!is_accessory_allowed("dog_shiba", "bandana"));
        assert!(!is_accessory_allowed("fantasy_drago", "bat_wings"));
        assert!(!is_accessory_allowed("fantasy_drago", "angel_wings"));
        assert!(!is_accessory_allowed("animal_frog", "beanie"));
        assert!(!is_accessory_allowed("animal_frog", "gamer_headset"));
        assert!(is_accessory_allowed("cat_mochi", "boba_tea"));
        assert!(is_accessory_allowed("cat_mochi", "lantern"));
    }

    #[test]
    fn seasonal_and_weather_mapping() {
        assert_eq!(
            seasonal_accessory(NaiveDate::from_ymd_opt(2026, 10, 20).unwrap()),
            Some("witch_hat")
        );
        assert_eq!(
            seasonal_accessory(NaiveDate::from_ymd_opt(2026, 7, 15).unwrap()),
            Some("flower_lei")
        );
        assert_eq!(
            seasonal_accessory(NaiveDate::from_ymd_opt(2026, 12, 24).unwrap()),
            Some("santa_hat")
        );
        assert_eq!(
            seasonal_accessory(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()),
            Some("new_year")
        );
        assert_eq!(
            weather_accessories(Some(1.0), "Regen"),
            vec!["raincoat", "umbrella", "scarf"]
        );
        assert_eq!(weather_accessories(Some(28.0), "Sunny"), vec!["sunglasses"]);
    }
}
