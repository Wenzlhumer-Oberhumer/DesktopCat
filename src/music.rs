//! Quiet music (8.0), made on this PC: a loop per season and mood, or the band's own song.
//! Off until the player turns it on. `PlaySound` can only play one sound at a time, so the music
//! has its own output; a thread feeds it in small pieces, which also makes volume and fades smooth.

use std::f32::consts::TAU;
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::game::village::Song;

const RATE: usize = 22_050;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Happy,
    Calm,
    Sleepy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Track {
    /// `day` picks today's variation.
    Mood(Season, Mood, u32),
    Song(Song),
    /// The waltz of the yearly review.
    Year,
}

/// Seconds per step of the band's song; the page moves its marker with the same number.
pub const STEP: f32 = 0.27;

fn hz(semitones_from_a4: i32) -> f32 {
    440.0 * 2f32.powf(semitones_from_a4 as f32 / 12.0)
}

/// Adds one note. Its tail wraps around the end, so the loop has no seam.
fn note(buf: &mut [f32], at: f32, len: f32, freq: f32, loud: f32, soft: bool) {
    let (start, n, size) = ((at * RATE as f32) as usize, (len * RATE as f32) as usize, buf.len());
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let env = if soft {
            (t / 0.5).min(1.0) * ((len - t) / 0.9).clamp(0.0, 1.0)
        } else {
            (t / 0.006).min(1.0) * (-t * 3.2).exp() * ((len - t) / 0.05).min(1.0)
        };
        let p = TAU * freq * t;
        let wave = if soft { p.sin() + 0.3 * (p * 1.004).sin() + 0.12 * (2.0 * p).sin() } else { p.sin() + 0.35 * (2.0 * p).sin() * (-t * 6.0).exp() + 0.12 * (3.0 * p).sin() * (-t * 9.0).exp() };
        buf[(start + i) % size] += wave * env * loud;
    }
}

/// A brushed snare: noise from a tiny generator, so the piece is always the same.
fn brush(buf: &mut [f32], at: f32, loud: f32) {
    let (start, size) = ((at * RATE as f32) as usize, buf.len());
    let (mut x, mut low) = (0x2545_F491u32, 0.0f32);
    for i in 0..RATE / 9 {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        low += ((x as f32 / u32::MAX as f32 * 2.0 - 1.0) - low) * 0.35;
        buf[(start + i) % size] += low * (-(i as f32) / RATE as f32 * 32.0).exp() * loud;
    }
}

fn thump(buf: &mut [f32], at: f32, loud: f32) {
    let (start, size) = ((at * RATE as f32) as usize, buf.len());
    for i in 0..RATE / 5 {
        let t = i as f32 / RATE as f32;
        buf[(start + i) % size] += (TAU * (48.0 * t + 2.6 * (1.0 - (-t * 26.0).exp()))).sin() * (-t * 15.0).exp() * loud;
    }
}

pub fn compose(track: Track) -> Vec<i16> {
    let mut buf;
    match track {
        Track::Song(s) => {
            // Four bars over the oldest chords in the world: C, A minor, F, G.
            let bar = STEP * 8.0;
            buf = vec![0.0; (bar * 4.0 * RATE as f32) as usize];
            for (b, (root, chord)) in [(-9, [0, 4, 7]), (-12, [0, 3, 7]), (-16, [0, 4, 7]), (-14, [0, 4, 7])].into_iter().enumerate() {
                for i in 0..8 {
                    let at = b as f32 * bar + i as f32 * STEP;
                    let on = |row: usize| s[row] >> i & 1 == 1;
                    if on(0) {
                        if i % 4 == 0 { thump(&mut buf, at, 0.8) } else { brush(&mut buf, at, 0.7) }
                    }
                    if on(1) {
                        note(&mut buf, at, 0.7, hz(root - 12), 0.42, false);
                    }
                    if on(2) {
                        let up = [0, 1, 2, 1, 2, 0, 1, 2][(i + b) % 8];
                        note(&mut buf, at, 0.9, hz(root + chord[up] + 12), 0.26, false);
                    }
                    if on(3) {
                        note(&mut buf, at, 1.3, hz(root + 31), 0.12, false);
                    }
                }
            }
        }
        Track::Year => {
            // A music-box waltz, sixteen bars in C. Bass and chord per bar, melody as (beat, length, note).
            let beat = 0.46;
            let bars: [(i32, [i32; 3]); 16] = [
                (-21, [-5, -2, 3]), (-22, [-7, -2, 2]), (-24, [-9, -5, 0]), (-17, [-5, -2, 2]),
                (-28, [-9, -4, 0]), (-21, [-5, -2, 3]), (-19, [-7, -4, 0]), (-26, [-7, -2, 2]),
                (-21, [-5, -2, 3]), (-22, [-7, -2, 2]), (-24, [-9, -5, 0]), (-17, [-5, -2, 2]),
                (-28, [-9, -4, 0]), (-27, [-6, -3, 0]), (-26, [-7, -2, 2]), (-21, [-5, -2, 3]),
            ];
            let tune: [&[(f32, f32, i32)]; 16] = [
                &[(0.0, 2.0, 7), (2.0, 1.0, 10)], &[(0.0, 2.0, 14), (2.0, 1.0, 10)], &[(0.0, 1.0, 12), (1.0, 1.0, 10), (2.0, 1.0, 7)], &[(0.0, 3.0, 10)],
                &[(0.0, 2.0, 8), (2.0, 1.0, 12)], &[(0.0, 2.0, 10), (2.0, 1.0, 7)], &[(0.0, 1.0, 5), (1.0, 1.0, 7), (2.0, 1.0, 8)], &[(0.0, 3.0, 5)],
                &[(0.0, 2.0, 7), (2.0, 1.0, 10)], &[(0.0, 2.0, 14), (2.0, 1.0, 17)], &[(0.0, 1.0, 15), (1.0, 1.0, 14), (2.0, 1.0, 12)], &[(0.0, 3.0, 10)],
                &[(0.0, 2.0, 12), (2.0, 1.0, 8)], &[(0.0, 1.0, 9), (1.0, 1.0, 12), (2.0, 1.0, 9)], &[(0.0, 1.0, 10), (1.0, 1.0, 7), (2.0, 1.0, 5)], &[(0.0, 3.0, 3)],
            ];
            let bar = beat * 3.0;
            buf = vec![0.0; (bar * 32.0 * RATE as f32) as usize];
            for b in 0..32 {
                let at = b as f32 * bar;
                let (root, chord) = bars[b % 16];
                note(&mut buf, at, 1.7, hz(root), 0.30, false);
                for i in 1..3 {
                    chord.iter().for_each(|n| note(&mut buf, at + i as f32 * beat, 0.8, hz(*n), 0.085, false));
                }
                // The second time round strings carry it, with a small bell on top.
                if b >= 16 {
                    chord.iter().for_each(|n| note(&mut buf, at, bar + 0.6, hz(*n), 0.05, true));
                }
                for (on, len, n) in tune[b % 16] {
                    note(&mut buf, at + on * beat, len * beat + 1.1, hz(*n), 0.24, false);
                    if b >= 16 {
                        note(&mut buf, at + on * beat, 1.6, hz(n + 12), 0.06, false);
                    }
                }
            }
        }
        Track::Mood(season, mood, day) => {
            let beat = match mood { Mood::Happy => 0.52, Mood::Calm => 0.72, Mood::Sleepy => 1.05 };
            // Root key, chords (steps above the root, minor?) and the notes a melody may use.
            let (key, chords, scale): (i32, [(i32, bool); 4], [i32; 5]) = match season {
                Season::Spring => (-7, [(0, false), (9, true), (5, false), (7, false)], [0, 2, 4, 7, 9]),
                Season::Summer => (-5, [(0, false), (5, false), (0, false), (7, false)], [0, 2, 4, 7, 9]),
                Season::Autumn => (-12, [(0, true), (8, false), (3, false), (10, false)], [0, 3, 5, 7, 10]),
                Season::Winter => (-10, [(0, true), (5, true), (8, false), (3, false)], [0, 3, 5, 7, 10]),
            };
            let bar = beat * 4.0;
            buf = vec![0.0; (bar * 8.0 * RATE as f32) as usize];
            let mut dice = (day.wrapping_mul(2_654_435_761) ^ (key as u32).wrapping_mul(97) ^ mood as u32) | 1;
            let mut roll = |n: u32| {
                dice ^= dice << 13;
                dice ^= dice >> 17;
                dice ^= dice << 5;
                dice % n
            };
            let mut step = 2i32;
            for b in 0..8 {
                let (up, minor) = chords[b % 4];
                let root = key + up - if up > 6 { 12 } else { 0 };
                let at = b as f32 * bar;
                for n in [0, if minor { 3 } else { 4 }, 7] {
                    note(&mut buf, at, bar + 0.8, hz(root + n), 0.075, true);
                }
                note(&mut buf, at, 1.8, hz(root - 12), 0.24, false);
                if mood != Mood::Sleepy {
                    note(&mut buf, at + 2.0 * beat, 1.4, hz(root - 5), 0.15, false);
                }
                // Eighths; how many of them sound depends on the mood.
                for i in 0..8 {
                    let chance = match mood { Mood::Happy => 62, Mood::Calm => 40, Mood::Sleepy => 20 } + if i % 4 == 0 { 25 } else { 0 };
                    if roll(100) < chance {
                        step = (step + roll(5) as i32 - 2).clamp(0, 9);
                        let n = scale[(step % 5) as usize] + 12 * (step / 5);
                        note(&mut buf, at + i as f32 * beat / 2.0, 1.9, hz(key + n + 12), 0.13 + 0.04 * (i % 4 == 0) as i32 as f32, false);
                    }
                    if mood == Mood::Happy && i % 2 == 1 {
                        brush(&mut buf, at + i as f32 * beat / 2.0, 0.09);
                    }
                }
                if season == Season::Winter {
                    note(&mut buf, at + 3.0 * beat, 2.2, hz(root + 31), 0.035, false);
                }
            }
        }
    }
    let peak = buf.iter().fold(0.01f32, |m, s| m.max(s.abs()));
    buf.iter().map(|s| (s / peak * 0.8 * 32_000.0) as i16).collect()
}

// ---------- output ----------

#[cfg_attr(test, allow(dead_code))]
enum Cmd {
    Play(Option<Track>),
    Volume(f32),
}

struct Remote {
    tx: Option<Sender<Cmd>>,
    track: Option<Track>,
    volume: f32,
    /// The band page plays its song and says so again and again; closing the page ends it.
    rehearsal: Option<Instant>,
}

static REMOTE: Mutex<Remote> = Mutex::new(Remote { tx: None, track: None, volume: 0.0, rehearsal: None });

fn send(r: &mut Remote, track: Option<Track>, volume: f32) {
    if r.track == track && (r.volume - volume).abs() < 0.005 {
        return;
    }
    if track.is_none() && r.track.is_none() {
        return;
    }
    let tx = r.tx.get_or_insert_with(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        // Tests and other systems keep the state, but never open a sound device.
        #[cfg(all(target_os = "windows", not(test)))]
        std::thread::spawn(move || output::run(rx));
        #[cfg(not(all(target_os = "windows", not(test))))]
        drop(rx);
        tx
    });
    let _ = tx.send(Cmd::Volume(volume));
    if r.track != track {
        let _ = tx.send(Cmd::Play(track));
    }
    (r.track, r.volume) = (track, volume);
}

pub fn volume(cfg: &Config) -> f32 {
    (cfg.get_i64("music.volume", 35).clamp(0, 100) as f32 / 100.0).powi(2)
}

/// Background music, asked for about twice a second by the main loop. None = silence.
pub fn want(cfg: &Config, track: Option<Track>) {
    let mut r = REMOTE.lock().unwrap_or_else(|e| e.into_inner());
    if r.rehearsal.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) {
        return;
    }
    r.rehearsal = None;
    send(&mut r, track, volume(cfg));
}

/// The band or the album plays while its page keeps calling this. None stops at once.
pub fn rehearse(cfg: &Config, song: Option<Track>) {
    let mut r = REMOTE.lock().unwrap_or_else(|e| e.into_inner());
    r.rehearsal = song.map(|_| Instant::now());
    let track = song.filter(|_| cfg.get_bool("pet.sound_enabled", true));
    send(&mut r, track, volume(cfg).max(0.02));
}

/// What to play now. `quiet` = night or quiet hours: only the sleepy pieces.
pub fn pick(cfg: &Config, happy: bool, quiet: bool, song: impl FnOnce() -> Song, month: u32, day: u32) -> Option<Track> {
    if !cfg.get_bool("music.on", false) || !cfg.get_bool("pet.sound_enabled", true) {
        return None;
    }
    if cfg.get_bool("music.band", false) && !quiet {
        return Some(Track::Song(song()));
    }
    let season = match month { 3..=5 => Season::Spring, 6..=8 => Season::Summer, 9..=11 => Season::Autumn, _ => Season::Winter };
    Some(Track::Mood(season, if quiet { Mood::Sleepy } else if happy { Mood::Happy } else { Mood::Calm }, day))
}

#[cfg(all(target_os = "windows", not(test)))]
mod output {
    use super::*;
    use std::sync::mpsc::{Receiver, RecvTimeoutError};
    use windows::Win32::Media::Audio::*;

    const CHUNK: usize = 2048;
    const BUFFERS: usize = 4;

    struct Out {
        h: HWAVEOUT,
        // Boxed: the driver keeps the addresses until the headers are unprepared.
        bufs: Vec<Box<([i16; CHUNK], WAVEHDR)>>,
    }

    impl Out {
        fn open() -> Option<Self> {
            let fmt = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: 1,
                nSamplesPerSec: RATE as u32,
                nAvgBytesPerSec: RATE as u32 * 2,
                nBlockAlign: 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut h = HWAVEOUT::default();
            // SAFETY: `fmt` and `h` outlive the call; no callback is registered.
            if unsafe { waveOutOpen(Some(&mut h), WAVE_MAPPER, &fmt, 0, 0, CALLBACK_NULL) } != 0 {
                return None;
            }
            let mut bufs: Vec<Box<([i16; CHUNK], WAVEHDR)>> = (0..BUFFERS).map(|_| Box::new(([0; CHUNK], WAVEHDR::default()))).collect();
            for b in &mut bufs {
                b.1.lpData = windows::core::PSTR(b.0.as_mut_ptr().cast());
                b.1.dwBufferLength = (CHUNK * 2) as u32;
                // SAFETY: header and data live in the same box until `drop` unprepares them.
                unsafe { waveOutPrepareHeader(h, &mut b.1, size_of::<WAVEHDR>() as u32) };
                b.1.dwFlags |= WHDR_DONE;
            }
            Some(Out { h, bufs })
        }

        /// Refills every finished buffer. False when the device is gone.
        fn feed(&mut self, mut next: impl FnMut() -> i16) -> bool {
            for b in &mut self.bufs {
                // SAFETY: the driver changes the flags from its own thread, so the read is volatile. The
                // header is packed; WHDR_DONE sits in the lowest byte, and a byte is always aligned.
                if unsafe { std::ptr::read_volatile((&raw const b.1.dwFlags).cast::<u8>()) } as u32 & WHDR_DONE == 0 {
                    continue;
                }
                b.0.iter_mut().for_each(|s| *s = next());
                b.1.dwFlags &= !WHDR_DONE;
                // SAFETY: prepared above and not queued at the moment (WHDR_DONE was set).
                if unsafe { waveOutWrite(self.h, &mut b.1, size_of::<WAVEHDR>() as u32) } != 0 {
                    return false;
                }
            }
            true
        }
    }

    impl Drop for Out {
        fn drop(&mut self) {
            // SAFETY: reset gives all buffers back before they are unprepared and freed.
            unsafe {
                waveOutReset(self.h);
                for b in &mut self.bufs {
                    waveOutUnprepareHeader(self.h, &mut b.1, size_of::<WAVEHDR>() as u32);
                }
                waveOutClose(self.h);
            }
        }
    }

    pub fn run(rx: Receiver<Cmd>) {
        let (mut out, mut data, mut pos): (Option<Out>, Vec<i16>, usize) = (None, Vec::new(), 0);
        // `gain` glides to `volume`; a new piece waits until the old one has faded out.
        let (mut gain, mut volume, mut next): (f32, f32, Option<Option<Track>>) = (0.0, 0.0, None);
        loop {
            // Nothing to play: sleep until somebody asks. Playing: look after the buffers.
            let cmd = if out.is_none() && next.is_none() {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                rx.recv_timeout(Duration::from_millis(40))
            };
            match cmd {
                Ok(Cmd::Volume(v)) => volume = v,
                Ok(Cmd::Play(t)) => next = Some(t),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if gain < 0.002 || out.is_none() {
                match next.take() {
                    Some(None) => (out, data) = (None, Vec::new()),
                    Some(Some(t)) => {
                        data = compose(t);
                        (pos, gain) = (0, 0.0);
                        // No sound device right now: stay silent until the next change.
                        out = out.or_else(Out::open);
                    }
                    None => {}
                }
            }
            let Some(o) = &mut out else { continue };
            let goal = if next.is_some() { 0.0 } else { volume };
            // About 0.6 s from silence to full volume.
            let ok = o.feed(|| {
                gain += (goal - gain).clamp(-1.0 / 13_000.0, 1.0 / 13_000.0);
                pos = (pos + 1) % data.len().max(1);
                (data.get(pos).copied().unwrap_or(0) as f32 * gain) as i16
            });
            if !ok {
                out = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::village::SONGS;

    #[test]
    fn every_piece_is_audible_different_and_loops_without_a_click() {
        let mut seen = std::collections::HashSet::new();
        let mut all: Vec<Track> = SONGS.iter().map(|s| Track::Song(s.2)).collect();
        for s in [Season::Spring, Season::Summer, Season::Autumn, Season::Winter] {
            all.extend([Mood::Happy, Mood::Calm, Mood::Sleepy].map(|m| Track::Mood(s, m, 3)));
        }
        all.extend([Track::Mood(Season::Spring, Mood::Calm, 4), Track::Year]);
        for t in all {
            let d = compose(t);
            let secs = d.len() as f32 / RATE as f32;
            // The waltz of the yearly review is a whole piece, not a short loop.
            let most = if matches!(t, Track::Year) { 60.0 } else { 40.0 };
            assert!((8.0..most).contains(&secs), "{t:?} {secs}");
            let step = |i: usize| (d[i] as i32 - d[(i + 1) % d.len()] as i32).abs();
            let worst = (0..d.len() - 1).map(step).max().unwrap();
            assert!(step(d.len() - 1) <= worst && worst < 14_000, "{t:?} clicks: {worst}");
            assert!(d.iter().any(|s| s.abs() > 20_000));
            assert!(seen.insert(d), "{t:?}");
        }
        // An empty song is silence, not a crash.
        assert!(compose(Track::Song([0; 4])).iter().all(|s| *s == 0));
    }

    #[test]
    fn music_is_off_until_wanted_and_quiet_at_night() {
        let store = crate::game::test_store("music");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        let pick = |happy, quiet| pick(&cfg, happy, quiet, || [1; 4], 10, 3);
        assert_eq!(pick(true, false), None);
        cfg.set_bool("music.on", true);
        assert_eq!(pick(true, false), Some(Track::Mood(Season::Autumn, Mood::Happy, 3)));
        assert_eq!(pick(true, true), Some(Track::Mood(Season::Autumn, Mood::Sleepy, 3)));
        cfg.set_bool("music.band", true);
        assert_eq!((pick(false, false), pick(false, true)), (Some(Track::Song([1; 4])), Some(Track::Mood(Season::Autumn, Mood::Sleepy, 3))));
        cfg.set_bool("pet.sound_enabled", false);
        assert_eq!(pick(true, false), None);
    }
}
