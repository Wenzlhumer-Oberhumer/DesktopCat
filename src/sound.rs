use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::OnceLock;

use crate::config::Config;
use crate::fun::build_wav_16bit_mono;

const SAMPLE_RATE: u32 = 44100;

fn float_to_wav(samples: &[f64]) -> Vec<u8> {
    let i16s: Vec<i16> = samples
        .iter()
        .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
        .collect();
    build_wav_16bit_mono(SAMPLE_RATE, &i16s)
}

fn gen_meow() -> Vec<u8> {
    let dur = 0.36;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (t / dur * PI).sin().powf(0.8);
        let freq = 480.0 + 300.0 * (t / dur * PI).sin();
        let phase = 2.0 * PI * freq * t;
        let s = 0.65 * phase.sin() + 0.25 * (2.0 * phase).sin() + 0.10 * (3.0 * phase).sin();
        let vib = 1.0 + 0.15 * (2.0 * PI * 18.0 * t).sin();
        out.push(s * env * vib * 0.75);
    }
    float_to_wav(&out)
}

fn gen_purr() -> Vec<u8> {
    let dur = 0.55;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (t / dur * PI).sin().powf(0.5);
        let rumble = (2.0 * PI * 75.0 * t).sin();
        let pulse = 0.5 + 0.5 * (2.0 * PI * 24.0 * t).sin();
        let sub = 0.3 * (2.0 * PI * 42.0 * t).sin();
        out.push((rumble * pulse + sub) * env * 0.70);
    }
    float_to_wav(&out)
}

fn gen_pop() -> Vec<u8> {
    let dur = 0.08;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (-t * 55.0).exp();
        let freq = 1100.0 - 780.0 * (t / dur);
        out.push((2.0 * PI * freq * t).sin() * env * 0.85);
    }
    float_to_wav(&out)
}

fn gen_chomp() -> Vec<u8> {
    let dur = 0.18;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env1 = if t < 0.09 { (-t * 45.0).exp() } else { 0.0 };
        let env2 = if t >= 0.09 { (-(t - 0.09) * 45.0).exp() } else { 0.0 };
        let env = env1 + env2;
        let freq = 650.0 + 350.0 * (2.0 * PI * 80.0 * t).sin();
        let s = (0.7 * (2.0 * PI * freq * t).sin() + 0.3 * (2.0 * PI * 1400.0 * t).sin()) * env * 0.70;
        out.push(s);
    }
    float_to_wav(&out)
}

fn gen_water() -> Vec<u8> {
    let dur = 0.22;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (t / dur * PI).sin() * (-t * 12.0).exp();
        let freq = 800.0 + 400.0 * (2.0 * PI * 15.0 * t).cos();
        out.push((2.0 * PI * freq * t).sin() * env * 0.65);
    }
    float_to_wav(&out)
}

fn gen_squeak() -> Vec<u8> {
    let dur = 0.16;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (t / dur * PI).sin().powf(1.2);
        let freq = 1600.0 + 800.0 * (t / dur * PI).sin();
        let s = (0.8 * (2.0 * PI * freq * t).sin() + 0.2 * (4.0 * PI * freq * t).sin()) * env * 0.60;
        out.push(s);
    }
    float_to_wav(&out)
}

fn gen_meow_purr() -> Vec<u8> {
    let dur = 0.62;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let s_meow = if t < 0.24 {
            let env_m = (t / 0.24 * PI).sin().powf(0.8);
            let freq_m = 520.0 + 260.0 * (t / 0.24 * PI).sin();
            let pm = 2.0 * PI * freq_m * t;
            let sm = 0.65 * pm.sin() + 0.25 * (2.0 * pm).sin() + 0.10 * (3.0 * pm).sin();
            let vib = 1.0 + 0.12 * (2.0 * PI * 18.0 * t).sin();
            sm * env_m * vib * 0.72
        } else {
            0.0
        };
        let s_purr = if t >= 0.20 {
            let tp = t - 0.20;
            let env_p = (tp / 0.42 * PI).sin().powf(0.5);
            let rumble = (2.0 * PI * 75.0 * tp).sin();
            let pulse = 0.5 + 0.5 * (2.0 * PI * 24.0 * tp).sin();
            let sub = 0.3 * (2.0 * PI * 42.0 * tp).sin();
            (rumble * pulse + sub) * env_p * 0.70
        } else {
            0.0
        };
        let s = if t < 0.20 {
            s_meow
        } else if t > 0.24 {
            s_purr
        } else {
            let a = (t - 0.20) / 0.04;
            (1.0 - a) * s_meow + a * s_purr
        };
        out.push(s);
    }
    float_to_wav(&out)
}

fn gen_chirp() -> Vec<u8> {
    let dur = 0.20;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    let mut phase = 0.0;
    let dt = 1.0 / SAMPLE_RATE as f64;
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (t / dur * PI).sin().powf(0.6);
        let freq = 520.0 + 400.0 * (t / dur) + 45.0 * (2.0 * PI * 22.0 * t).sin();
        phase += 2.0 * PI * freq * dt;
        let trill = 0.78 + 0.22 * (2.0 * PI * 22.0 * t).sin();
        let s = 0.70 * phase.sin() + 0.22 * (2.0 * phase).sin() + 0.08 * (3.0 * phase).sin();
        out.push(s * env * trill * 0.75);
    }
    float_to_wav(&out)
}

fn gen_yawn() -> Vec<u8> {
    let dur = 0.45;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    let mut phase = 0.0;
    let dt = 1.0 / SAMPLE_RATE as f64;
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (t / dur * PI).sin().powf(0.85);
        let freq = 620.0 - 280.0 * (t / dur);
        phase += 2.0 * PI * freq * dt;
        let harm = 0.65 * phase.sin() + 0.25 * (2.0 * phase).sin() + 0.10 * (3.0 * phase).sin();
        let breathy = 0.05 * (2.0 * PI * 1200.0 * t).sin();
        out.push((harm + breathy) * env * 0.65);
    }
    float_to_wav(&out)
}

fn gen_chime() -> Vec<u8> {
    let dur = 0.45;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (-t * 8.0).exp();
        let s = 0.55 * (2.0 * PI * 1046.5 * t).sin() + 0.35 * (2.0 * PI * 1318.5 * t).sin() + 0.25 * (2.0 * PI * 1568.0 * t).sin();
        out.push(s * env * 0.55);
    }
    float_to_wav(&out)
}

fn gen_firework_pop() -> Vec<u8> {
    let dur = 0.32;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    let mut seed: u64 = 1337;
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let noise = ((seed >> 11) as f64) / ((1u64 << 53) as f64) * 2.0 - 1.0;
        let boom = (2.0 * PI * (120.0 - 70.0 * (t / dur)) * t).sin() * (-t * 14.0).exp();
        let crackle = noise * (-t * 18.0).exp() * 0.6;
        out.push((boom * 0.7 + crackle) * 0.75);
    }
    float_to_wav(&out)
}

fn gen_snow_crunch() -> Vec<u8> {
    let dur = 0.14;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    let mut seed: u64 = 42;
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let noise = ((seed >> 11) as f64) / ((1u64 << 53) as f64) * 2.0 - 1.0;
        let env = (t / dur * PI).sin();
        out.push(noise * env * 0.35);
    }
    float_to_wav(&out)
}

fn gen_bark() -> Vec<u8> {
    let dur = 0.22;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = if t < 0.03 { t / 0.03 } else { (-(t - 0.03) * 18.0).exp() };
        let f = 360.0 - 180.0 * (t / dur);
        let p = 2.0 * PI * f * t;
        let s = 0.65 * p.sin() + 0.3 * (2.0 * p).sin() + 0.15 * (3.0 * p).sin();
        out.push(s * env * 0.78);
    }
    float_to_wav(&out)
}

fn gen_ribbit() -> Vec<u8> {
    let dur = 0.28;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let pulse = (2.0 * PI * 28.0 * t).sin().max(0.0);
        let env = (t / dur * PI).sin();
        let f = 220.0 + 140.0 * (t / dur);
        let s = (2.0 * PI * f * t).sin() * (0.4 + 0.6 * pulse);
        out.push(s * env * 0.75);
    }
    float_to_wav(&out)
}

fn gen_honk() -> Vec<u8> {
    let dur = 0.24;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (t / dur * PI).sin().powf(0.6);
        let f = 430.0 - 40.0 * (t / dur);
        let p = 2.0 * PI * f * t;
        let s = 0.5 * p.sin() + 0.35 * (2.0 * p).sin() + 0.22 * (3.0 * p).sin() + 0.1 * (4.0 * p).sin();
        out.push(s * env * 0.62);
    }
    float_to_wav(&out)
}

fn gen_dragon_purr() -> Vec<u8> {
    let dur = 0.48;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (t / dur * PI).sin().powf(0.5);
        let mod_lfo = 0.55 + 0.45 * (2.0 * PI * 19.0 * t).sin();
        let s = 0.6 * (2.0 * PI * 92.0 * t).sin() + 0.3 * (2.0 * PI * 138.0 * t).sin() + 0.2 * (2.0 * PI * 54.0 * t).sin();
        out.push(s * mod_lfo * env * 0.78);
    }
    float_to_wav(&out)
}

fn gen_beep() -> Vec<u8> {
    let dur = 0.18;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let f = if t < 0.08 { 880.0 } else { 1174.66 };
        let lt = if t < 0.08 { t } else { t - 0.08 };
        let env = (lt / 0.09 * PI).clamp(0.0, PI).sin();
        let s = 0.75 * (2.0 * PI * f * t).sin() + 0.25 * (6.0 * PI * f * t).sin();
        out.push(s * env * 0.55);
    }
    float_to_wav(&out)
}

fn gen_yip() -> Vec<u8> {
    let dur = 0.18;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (t / dur * PI).sin().powf(0.9);
        let f = 780.0 + 480.0 * (t / dur * PI).sin();
        out.push((0.8 * (2.0 * PI * f * t).sin() + 0.2 * (4.0 * PI * f * t).sin()) * env * 0.65);
    }
    float_to_wav(&out)
}

fn gen_nibble() -> Vec<u8> {
    let dur = 0.22;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let c = (t % 0.07) / 0.07;
        let env = (c * PI).sin() * (-c * 3.0).exp();
        let f = 1350.0 + 300.0 * (2.0 * PI * 40.0 * t).sin();
        out.push((2.0 * PI * f * t).sin() * env * 0.55);
    }
    float_to_wav(&out)
}

fn gen_ghost_boo() -> Vec<u8> {
    let dur = 0.52;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (t / dur * PI).sin().powf(0.9);
        let f = 380.0 + 70.0 * (t / dur * PI).sin() + 18.0 * (2.0 * PI * 6.0 * t).sin();
        out.push((0.85 * (2.0 * PI * f * t).sin() + 0.15 * (4.0 * PI * f * t).sin()) * env * 0.55);
    }
    float_to_wav(&out)
}

fn gen_raccoon_chitter() -> Vec<u8> {
    let dur = 0.26;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let gate = (2.0 * PI * 24.0 * t).sin().max(0.0);
        let env = (t / dur * PI).sin();
        let f = 1200.0 + 500.0 * (2.0 * PI * 14.0 * t).sin();
        out.push((2.0 * PI * f * t).sin() * gate * env * 0.52);
    }
    float_to_wav(&out)
}

fn gen_panda_bleat() -> Vec<u8> {
    let dur = 0.28;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (t / dur * PI).sin().powf(0.75);
        let f = 620.0 + 180.0 * (t / dur * PI).sin() + 25.0 * (2.0 * PI * 16.0 * t).sin();
        out.push((0.75 * (2.0 * PI * f * t).sin() + 0.25 * (4.0 * PI * f * t).sin()) * env * 0.58);
    }
    float_to_wav(&out)
}

fn gen_axolotl_bloop() -> Vec<u8> {
    let dur = 0.24;
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SAMPLE_RATE as f64;
        let env = (t / dur * PI).sin();
        let f = 420.0 + 620.0 * (t / dur).powf(0.6);
        out.push((2.0 * PI * f * t).sin() * env * 0.65);
    }
    float_to_wav(&out)
}

fn sounds() -> &'static HashMap<&'static str, Vec<u8>> {
    static SOUNDS: OnceLock<HashMap<&'static str, Vec<u8>>> = OnceLock::new();
    SOUNDS.get_or_init(|| {
        let mut m = HashMap::new();
        m.insert("meow", gen_meow());
        m.insert("purr", gen_purr());
        m.insert("pop", gen_pop());
        m.insert("chomp", gen_chomp());
        m.insert("water", gen_water());
        m.insert("squeak", gen_squeak());
        m.insert("meow_purr", gen_meow_purr());
        m.insert("chirp", gen_chirp());
        m.insert("yawn", gen_yawn());
        m.insert("chime", gen_chime());
        m.insert("firework_pop", gen_firework_pop());
        m.insert("snow_crunch", gen_snow_crunch());
        m.insert("bark", gen_bark());
        m.insert("ribbit", gen_ribbit());
        m.insert("honk", gen_honk());
        m.insert("dragon_purr", gen_dragon_purr());
        m.insert("beep", gen_beep());
        m.insert("yip", gen_yip());
        m.insert("nibble", gen_nibble());
        m.insert("ghost_boo", gen_ghost_boo());
        m.insert("raccoon_chitter", gen_raccoon_chitter());
        m.insert("panda_bleat", gen_panda_bleat());
        m.insert("axolotl_bloop", gen_axolotl_bloop());
        m
    })
}

/// Maps every built-in character (or custom character via its body id) to its species sound.
pub fn sound_for_character(char_id: &str) -> &'static str {
    let base = crate::sprites::custom::body_id(char_id);
    match base {
        "cat_mochi" | "cat_luna" => "meow",
        "dog_shiba" | "dog_balu" => "bark",
        "fantasy_drago" => "dragon_purr",
        "fantasy_byte" => "beep",
        "fantasy_spooky" => "ghost_boo",
        "fantasy_axolotl" => "axolotl_bloop",
        "animal_penguin" => "honk",
        "animal_bunny" | "animal_cocoa_bunny" | "animal_hamster" => "nibble",
        "animal_fox" | "animal_arctic_fox" => "yip",
        "animal_panda" => "panda_bleat",
        "animal_raccoon" => "raccoon_chitter",
        "animal_frog" => "ribbit",
        _ => "meow",
    }
}

pub fn play_character_sound(char_id: &str, cfg: Option<&Config>) -> bool {
    play_sound(sound_for_character(char_id), cfg)
}

pub fn sound_bytes(name: &str) -> Option<&'static [u8]> {
    sounds().get(name).map(|v| v.as_slice())
}

#[cfg(target_os = "windows")]
pub fn play_wav_bytes(data: &[u8]) -> bool {
    if crate::paths::is_test_mode() {
        return true;
    }
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY};
    // Note: SND_ASYNC requires buffer to stay alive during playback.
    // For cached sounds (`'static`), pointer stays valid forever; for transient sounds, leak or copy into static/owned?
    // For shutter_wav (transient), copy to a small ring or use SND_ASYNC on leaked/pooled slot; for static sounds, it's already 'static.
    unsafe { PlaySoundW(PCWSTR(data.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC).as_bool() }
}

#[cfg(target_os = "windows")]
pub fn play_sound(name: &str, cfg: Option<&Config>) -> bool {
    if let Some(c) = cfg {
        if !c.get_bool("pet.sound_enabled", true) {
            return false;
        }
    }
    let Some(bytes) = sound_bytes(name) else {
        return false;
    };
    play_wav_bytes(bytes)
}

#[cfg(not(target_os = "windows"))]
pub fn play_wav_bytes(data: &[u8]) -> bool {
    if crate::paths::is_test_mode() {
        return true;
    }
    let owned = data.to_vec();
    std::thread::spawn(move || {
        let path = std::env::temp_dir().join(format!("dc-sfx-{}.wav", std::process::id()));
        if std::fs::write(&path, &owned).is_err() {
            return;
        }
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("afplay").arg(&path).status();
        #[cfg(target_os = "linux")]
        {
            let ok = std::process::Command::new("paplay").arg(&path).status().is_ok_and(|s| s.success());
            if !ok {
                let _ = std::process::Command::new("aplay").args(["-q"]).arg(&path).status();
            }
        }
        let _ = std::fs::remove_file(&path);
    });
    true
}

#[cfg(not(target_os = "windows"))]
pub fn play_sound(name: &str, cfg: Option<&Config>) -> bool {
    if let Some(c) = cfg {
        if !c.get_bool("pet.sound_enabled", true) {
            return false;
        }
    }
    let Some(bytes) = sound_bytes(name) else {
        return false;
    };
    play_wav_bytes(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_wav_sounds_valid_riff() {
        for name in [
            "meow", "purr", "pop", "chomp", "water", "squeak", "meow_purr", "chirp", "yawn",
            "chime", "firework_pop", "snow_crunch", "bark", "ribbit", "honk", "dragon_purr",
            "beep", "yip", "nibble", "ghost_boo", "raccoon_chitter", "panda_bleat", "axolotl_bloop",
        ] {
            let b = sound_bytes(name).expect(name);
            assert!(b.len() > 44);
            assert_eq!(&b[..4], b"RIFF");
            assert_eq!(&b[8..12], b"WAVE");
        }
        for ch in crate::sprites::CHARACTERS {
            let key = sound_for_character(ch.id);
            assert!(sound_bytes(key).is_some(), "missing sound {key} for {}", ch.id);
        }
    }
}
