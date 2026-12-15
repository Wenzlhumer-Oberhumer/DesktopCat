//! Voice (#4): text-to-speech via the built-in Windows SAPI voice and push-to-talk
//! speech recognition via Windows.Media.SpeechRecognition. Both offline, no downloads.
//! ponytail: OS voices instead of Whisper/neural TTS; swap in whisper.cpp if recognition is too weak.

use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;

static TTS: OnceLock<Sender<String>> = OnceLock::new();

/// Speaks `text` asynchronously; a newer utterance never overlaps an older one.
pub fn speak(text: &str) {
    let tx = TTS.get_or_init(|| {
        let (tx, rx) = channel::<String>();
        std::thread::spawn(move || tts_worker(rx));
        tx
    });
    let _ = tx.send(text.to_string());
}

/// Strips emoji/symbols so the voice doesn't read them out, and escapes XML.
fn speakable(text: &str) -> String {
    text.replace('&', " und ")
        .replace(['<', '>'], " ")
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace() || ".,!?;:'\"-()".contains(*c))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(target_os = "windows")]
fn tts_worker(rx: std::sync::mpsc::Receiver<String>) {
    use windows::core::HSTRING;
    use windows::Win32::Media::Speech::{ISpVoice, SpVoice, SPF_IS_XML, SPF_PURGEBEFORESPEAK};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(voice) = CoCreateInstance::<_, ISpVoice>(&SpVoice, None, CLSCTX_ALL) else { return };
        for text in rx {
            let clean = speakable(&text);
            if clean.is_empty() {
                continue;
            }
            // Higher pitch + slightly faster = small-creature voice. ponytail: tune per character later.
            let xml = HSTRING::from(format!("<pitch absmiddle=\"7\"><rate absspeed=\"1\">{clean}</rate></pitch>"));
            let _ = voice.Speak(&xml, (SPF_IS_XML.0 | SPF_PURGEBEFORESPEAK.0) as u32, None);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn tts_worker(_rx: std::sync::mpsc::Receiver<String>) {}

/// Blocking: listens once via the microphone and returns the recognized sentence.
#[cfg(target_os = "windows")]
pub fn listen() -> Result<String, String> {
    use windows::Media::SpeechRecognition::{SpeechRecognitionResultStatus, SpeechRecognizer};
    let err = |e: windows::core::Error| {
        format!("Spracherkennung nicht verfügbar ({}). Mikrofon-Zugriff für Desktop-Apps in den Windows-Datenschutzeinstellungen erlauben.", e.message())
    };
    let rec = SpeechRecognizer::new().map_err(err)?;
    rec.CompileConstraintsAsync().map_err(err)?.get().map_err(err)?;
    let res = rec.RecognizeAsync().map_err(err)?.get().map_err(err)?;
    if res.Status().map_err(err)? != SpeechRecognitionResultStatus::Success {
        return Err("Nichts verstanden 🙉".into());
    }
    let text = res.Text().map_err(err)?.to_string();
    if text.trim().is_empty() {
        Err("Nichts verstanden 🙉".into())
    } else {
        Ok(text)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn listen() -> Result<String, String> {
    Err("unsupported".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn speakable_drops_emoji_and_xml() {
        assert_eq!(super::speakable("Miau! 🐾 <b>Hi</b> & so"), "Miau! b Hi b und so");
    }
}
