//! iOS text-to-speech bridge backed by AVFoundation's `AVSpeechSynthesizer`.
//!
//! Uses Objective-C runtime lookup so no extra Cargo dependencies are needed.

use makepad_apple_sys::*;
use makepad_widgets::makepad_platform::makepad_objc_sys::runtime::objc_getClass;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Once;

static SYNTHESIZER: AtomicUsize = AtomicUsize::new(0);
static LOAD_AVFOUNDATION: Once = Once::new();

fn ensure_avfoundation_loaded() {
    LOAD_AVFOUNDATION.call_once(|| unsafe {
        let cls = objc_getClass(b"AVSpeechSynthesizer\0".as_ptr() as *const _);
        if cls.is_null() {
            let path = b"/System/Library/Frameworks/AVFoundation.framework/AVFoundation\0";
            let _ = libc::dlopen(
                path.as_ptr() as *const _,
                libc::RTLD_LAZY | libc::RTLD_LOCAL,
            );
        }
    });
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|ch| {
        matches!(
            ch as u32,
            0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2A6DF
        )
    })
}

unsafe fn configure_audio_session() {
    let session_cls = objc_getClass(b"AVAudioSession\0".as_ptr() as *const _) as ObjcId;
    if session_cls.is_null() {
        return;
    }
    let session: ObjcId = msg_send![session_cls, sharedInstance];
    if session == nil {
        return;
    }
    // AVAudioSessionCategoryPlayback + AVAudioSessionCategoryOptionDuckOthers (0x2)
    // ensures pronunciation plays even when the hardware Ring/Silent switch is muted.
    let category = str_to_nsstring("AVAudioSessionCategoryPlayback");
    let mut err: ObjcId = nil;
    let _: BOOL = msg_send![
        session,
        setCategory: category
        withOptions: 2u64
        error: &mut err
    ];
    let mut active_err: ObjcId = nil;
    let _: BOOL = msg_send![session, setActive: YES error: &mut active_err];
}

unsafe fn speak_on_main_thread(text: &str, english_locale: &str) {
    ensure_avfoundation_loaded();

    let synth_cls = objc_getClass(b"AVSpeechSynthesizer\0".as_ptr() as *const _) as ObjcId;
    let utt_cls = objc_getClass(b"AVSpeechUtterance\0".as_ptr() as *const _) as ObjcId;
    let voice_cls = objc_getClass(b"AVSpeechSynthesisVoice\0".as_ptr() as *const _) as ObjcId;
    if synth_cls.is_null() || utt_cls.is_null() {
        ::log::warn!("AVSpeechSynthesizer is unavailable on this iOS runtime");
        return;
    }

    configure_audio_session();

    let mut synth = SYNTHESIZER.load(Ordering::Acquire) as ObjcId;
    if synth == nil {
        let created: ObjcId = msg_send![synth_cls, new];
        if created == nil {
            return;
        }
        SYNTHESIZER.store(created as usize, Ordering::Release);
        synth = created;
    }

    // AVSpeechBoundaryImmediate = 0: interrupt any ongoing utterance immediately.
    let _: BOOL = msg_send![synth, stopSpeakingAtBoundary: 0i64];

    let utterance: ObjcId = msg_send![utt_cls, speechUtteranceWithString: str_to_nsstring(text)];
    if utterance == nil {
        return;
    }

    let is_cjk = contains_cjk(text);
    if !voice_cls.is_null() {
        let lang = if is_cjk { "zh-CN" } else { english_locale };
        let voice: ObjcId = msg_send![voice_cls, voiceWithLanguage: str_to_nsstring(lang)];
        if voice != nil {
            let () = msg_send![utterance, setVoice: voice];
        }
    }
    if !is_cjk {
        let single_word = !text.contains(char::is_whitespace);
        let rate: f32 = if single_word { 0.45 } else { 0.49 };
        let () = msg_send![utterance, setRate: rate];
    }

    let () = msg_send![synth, speakUtterance: utterance];
}

/// Speaks `text` asynchronously on the main queue using iOS `AVSpeechSynthesizer`.
pub fn speak_text(text: String) {
    speak_text_with_locale(text, "en-US");
}

/// Speaks `text` asynchronously with the preferred English BCP-47 locale (`en-US` or `en-GB`).
pub fn speak_text_with_locale(text: String, english_locale: &'static str) {
    let trimmed = text.trim().to_string();
    if trimmed.is_empty() {
        return;
    }
    unsafe {
        let block = makepad_widgets::makepad_platform::makepad_objc_sys::objc_block!(move || {
            speak_on_main_thread(&trimmed, english_locale);
        });
        let main_queue: ObjcId = msg_send![class!(NSOperationQueue), mainQueue];
        if main_queue != nil {
            let () = msg_send![main_queue, addOperationWithBlock: &block];
        }
    }
}
