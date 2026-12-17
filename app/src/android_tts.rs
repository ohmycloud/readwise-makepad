//! Android text-to-speech bridge backed by `android.speech.tts.TextToSpeech`
//! in `MakepadApp.java`.

use makepad_android_state::{get_activity, get_java_vm};
use makepad_jni_sys as jni;
use std::ffi::CString;

/// Speaks `text` using Android's system `TextToSpeech` engine via `MakepadApp.speakText`.
pub fn speak_text(text: &str) {
    speak_text_with_locale(text, "en-US");
}

/// Speaks `text` with a preferred English locale tag (`en-US` or `en-GB`), falling back to `speakText`.
pub fn speak_text_with_locale(text: &str, locale: &str) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    unsafe {
        let vm = get_java_vm();
        let activity = get_activity();
        if vm.is_null() || activity.is_null() {
            ::log::warn!("Android activity is not ready for TTS");
            return;
        }

        let mut env: *mut jni::JNIEnv = std::ptr::null_mut();
        let attach = ((**vm).AttachCurrentThread.unwrap())(vm, &mut env, std::ptr::null_mut());
        if attach != 0 || env.is_null() {
            ::log::warn!("Failed to attach thread to JVM for TTS");
            return;
        }

        let class = ((**env).GetObjectClass.unwrap())(env, activity);
        if class.is_null() {
            return;
        }
        let utf16: Vec<u16> = trimmed.encode_utf16().collect();
        let jtext = ((**env).NewString.unwrap())(env, utf16.as_ptr(), utf16.len() as jni::jsize);
        if jtext.is_null() {
            ((**env).DeleteLocalRef.unwrap())(env, class);
            return;
        }

        let name2 = CString::new("speakTextWithLocale").unwrap();
        let sig2 = CString::new("(Ljava/lang/String;Ljava/lang/String;)V").unwrap();
        let method2 = ((**env).GetMethodID.unwrap())(env, class, name2.as_ptr(), sig2.as_ptr());
        if !method2.is_null() {
            let loc_u16: Vec<u16> = locale.encode_utf16().collect();
            let jloc =
                ((**env).NewString.unwrap())(env, loc_u16.as_ptr(), loc_u16.len() as jni::jsize);
            if !jloc.is_null() {
                ((**env).CallVoidMethod.unwrap())(env, activity, method2, jtext, jloc);
                if ((**env).ExceptionCheck.unwrap())(env) != 0 {
                    ((**env).ExceptionDescribe.unwrap())(env);
                    ((**env).ExceptionClear.unwrap())(env);
                }
                ((**env).DeleteLocalRef.unwrap())(env, jloc);
            }
        } else {
            ((**env).ExceptionClear.unwrap())(env);
            let name = CString::new("speakText").unwrap();
            let sig = CString::new("(Ljava/lang/String;)V").unwrap();
            let method = ((**env).GetMethodID.unwrap())(env, class, name.as_ptr(), sig.as_ptr());
            if !method.is_null() {
                ((**env).CallVoidMethod.unwrap())(env, activity, method, jtext);
                if ((**env).ExceptionCheck.unwrap())(env) != 0 {
                    ((**env).ExceptionDescribe.unwrap())(env);
                    ((**env).ExceptionClear.unwrap())(env);
                }
            } else {
                ((**env).ExceptionClear.unwrap())(env);
                ::log::warn!("MakepadApp.speakText method not found");
            }
        }
        ((**env).DeleteLocalRef.unwrap())(env, jtext);
        ((**env).DeleteLocalRef.unwrap())(env, class);
    }
}
