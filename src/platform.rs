// Noodle — the few things that differ on Android: where files live, and the bridge to the
// app's Java side (android/app/src/main/java/…/MainActivity.java) for USB/Bluetooth MIDI
// keyboards and the system's file picker.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static BASE: OnceLock<PathBuf> = OnceLock::new();

/// Where Noodle keeps its files when the platform says so (Android's app storage); None on the
/// desktop, which uses the usual data and config folders.
pub fn base_dir() -> Option<&'static PathBuf> {
    BASE.get()
}

pub fn set_base_dir(p: PathBuf) {
    let _ = BASE.set(p);
}

/// MIDI from the Java side lands here, then goes to the engine like any keyboard's.
static MIDI: Mutex<Option<(crossbeam_channel::Sender<crate::engine::Cmd>, std::sync::Arc<Mutex<Vec<String>>>)>> = Mutex::new(None);

pub fn midi_attach(tx: crossbeam_channel::Sender<crate::engine::Cmd>, devices: std::sync::Arc<Mutex<Vec<String>>>) {
    *MIDI.lock().unwrap() = Some((tx, devices));
}

/// Raw MIDI bytes from a device (may hold several messages, running status allowed).
pub fn midi_bytes(data: &[u8]) {
    let g = MIDI.lock().unwrap();
    let Some((tx, _)) = g.as_ref() else { return };
    let mut status = 0u8;
    let mut i = 0;
    while i < data.len() {
        let b = data[i];
        if b >= 0xF8 {
            i += 1; // clock and other real-time bytes
            continue;
        }
        if b & 0x80 != 0 {
            status = b;
            i += 1;
            if b >= 0xF0 {
                // system messages (sysex…): skip to the next status byte
                while i < data.len() && data[i] & 0x80 == 0 {
                    i += 1;
                }
                status = 0;
            }
            continue;
        }
        if status == 0 {
            i += 1;
            continue;
        }
        let two = matches!(status & 0xF0, 0xC0 | 0xD0);
        let d1 = data[i];
        let d2 = if two { 0 } else { data.get(i + 1).copied().unwrap_or(0) };
        let _ = tx.try_send(crate::engine::Cmd::Midi([status, d1, d2]));
        i += if two { 1 } else { 2 };
    }
}

/// Devices Noodle can play (MIDI out), as the Java side last reported them.
static OUTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn midi_outs_set(names: Vec<String>) {
    *OUTS.lock().unwrap() = names;
}

pub fn midi_outs() -> Vec<String> {
    OUTS.lock().unwrap().clone()
}

/// Bluetooth MIDI: what the last look found (name, address), and how it's going.
#[derive(Clone, Default)]
pub struct Ble {
    pub found: Vec<(String, String)>,
    pub status: String,
    pub asked: bool,
}

static BLE: Mutex<Ble> = Mutex::new(Ble { found: Vec::new(), status: String::new(), asked: false });

pub fn ble_set(found: Vec<(String, String)>, status: String) {
    let mut b = BLE.lock().unwrap();
    b.found = found;
    b.status = status;
}

pub fn ble() -> Ble {
    BLE.lock().unwrap().clone()
}

/// Can this platform find Bluetooth MIDI devices itself? (Android: yes. The desktop's system
/// Bluetooth settings already make them ordinary MIDI ports.)
pub const HAS_BLE: bool = cfg!(target_os = "android");

#[cfg(target_os = "android")]
pub fn ble_scan() {
    BLE.lock().unwrap().asked = true;
    let _ = android::call_void("bleScan");
}

#[cfg(target_os = "android")]
pub fn ble_connect(addr: &str) {
    let _ = android::call_str("bleConnect", addr);
}

#[cfg(target_os = "android")]
pub fn ble_forget(name: &str) {
    let _ = android::call_str("bleForget", name);
}

/// Play the device called `name` (MIDI out). Called from the MIDI-out thread.
#[cfg(target_os = "android")]
pub fn midi_send(name: &str, bytes: &[u8]) {
    let _ = android::call_send(name, bytes);
}

#[cfg(not(target_os = "android"))]
pub fn ble_scan() {}
#[cfg(not(target_os = "android"))]
pub fn ble_connect(_addr: &str) {}
#[cfg(not(target_os = "android"))]
pub fn ble_forget(_name: &str) {}
#[cfg(not(target_os = "android"))]
pub fn midi_send(_name: &str, _bytes: &[u8]) {}

pub fn midi_devices(names: Vec<String>) {
    if let Some((_, d)) = MIDI.lock().unwrap().as_ref() {
        *d.lock().unwrap() = names;
    }
}

/// Ask the Java side to open the system's document picker. false if there's no picker here.
#[cfg(target_os = "android")]
pub fn open_picker(id: i32, exts: &[String], many: bool) -> bool {
    let mimes: Vec<String> = exts
        .iter()
        .map(|e| {
            match e.as_str() {
                "pdf" => "application/pdf",
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                "wav" => "audio/wav",
                "mp3" => "audio/mpeg",
                "flac" => "audio/flac",
                "ogg" => "audio/ogg",
                "m4a" | "aac" | "mp4" => "audio/mp4",
                "mid" | "midi" | "kar" => "audio/midi",
                "zip" => "application/zip",
                _ => "*/*",
            }
            .to_string()
        })
        .collect();
    android::call_picker(id, &mimes, many).is_ok()
}

/// Use Noodle's own scanner (the camera, then Noodle's corner screen) even where Google's
/// document scanner is there.
pub static OWN_SCANNER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The phone's camera app, saving its photo where Noodle can read it. false if there's none.
#[cfg(target_os = "android")]
pub fn open_camera(id: i32) -> bool {
    let own = OWN_SCANNER.load(std::sync::atomic::Ordering::Relaxed);
    let r = android::call_int(if own { "openOwnCamera" } else { "openCamera" }, id);
    log_line(format!("rust: openCamera → {r:?}"));
    r.is_ok()
}

#[cfg(not(target_os = "android"))]
pub fn open_camera(_id: i32) -> bool {
    false
}

/// May Noodle use the microphone? On Android this asks the first time (and says no until the
/// person answers); elsewhere always yes.
#[cfg(target_os = "android")]
pub fn mic_allowed() -> bool {
    android::call_bool("micAllowed").unwrap_or(true)
}

#[cfg(not(target_os = "android"))]
pub fn mic_allowed() -> bool {
    true
}

/// The battery: its charge (percent) and whether it's charging; None where there's no battery.
/// Asked at most every 30 s.
pub fn battery() -> Option<(u8, bool)> {
    use std::sync::Mutex;
    static CACHE: Mutex<Option<(std::time::Instant, Option<(u8, bool)>)>> = Mutex::new(None);
    let mut c = CACHE.lock().unwrap();
    if let Some((t, v)) = *c {
        if t.elapsed().as_secs() < 30 {
            return v;
        }
    }
    let v = battery_now();
    *c = Some((std::time::Instant::now(), v));
    v
}

#[cfg(target_os = "android")]
fn battery_now() -> Option<(u8, bool)> {
    let v = android::call_ret_int("battery").ok()?;
    if v < 0 {
        return None;
    }
    Some(((v % 1000).clamp(0, 100) as u8, v >= 1000))
}

#[cfg(not(target_os = "android"))]
fn battery_now() -> Option<(u8, bool)> {
    // Linux (laptops, Linux phones): the kernel's battery files
    let dir = std::fs::read_dir("/sys/class/power_supply").ok()?;
    for e in dir.flatten() {
        let p = e.path();
        if std::fs::read_to_string(p.join("type")).map(|t| t.trim() == "Battery").unwrap_or(false) {
            let pct: u8 = std::fs::read_to_string(p.join("capacity")).ok()?.trim().parse().ok()?;
            let st = std::fs::read_to_string(p.join("status")).unwrap_or_default();
            return Some((pct.min(100), matches!(st.trim(), "Charging" | "Full")));
        }
    }
    None
}

/// Hand text to another app (Android's share sheet). false where there's no such thing.
#[cfg(target_os = "android")]
pub fn share_text(text: &str) -> bool {
    android::call_str("shareText", text).is_ok()
}

#[cfg(not(target_os = "android"))]
pub fn share_text(_text: &str) -> bool {
    false
}

/// Hand a file to another app (Android's share sheet: save to Files, Drive, print, send…).
#[cfg(target_os = "android")]
pub fn share_file(path: &str) -> bool {
    android::call_str("shareFile", path).is_ok()
}

#[cfg(not(target_os = "android"))]
#[allow(dead_code)]
pub fn share_file(_path: &str) -> bool {
    false
}

/// Noodle's own log: the last few hundred lines (to look at, or send in, from the app).
static LOG: Mutex<std::collections::VecDeque<String>> = Mutex::new(std::collections::VecDeque::new());

pub fn log_line(s: String) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() % 86400).unwrap_or(0);
    let mut l = LOG.lock().unwrap();
    l.push_back(format!("{:02}:{:02}:{:02} {s}", secs / 3600, secs / 60 % 60, secs % 60));
    while l.len() > 400 {
        l.pop_front();
    }
}

pub fn log_text() -> String {
    LOG.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n")
}

/// Messages for the person from the platform side, waiting to be shown.
static NOTES: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn note_push(s: String) {
    NOTES.lock().unwrap().push(s);
}

pub fn notes_take() -> Vec<String> {
    std::mem::take(&mut *NOTES.lock().unwrap())
}

pub const HAS_CAMERA: bool = cfg!(target_os = "android");

/// Windows 11 takes three- and four-finger touches for itself (switching, minimising windows)
/// unless its "Three- and four-finger touch gestures" switch is off: open that settings page,
/// as Microsoft recommends apps do (ms-settings:devices-touch). Elsewhere: nothing.
pub fn open_touch_settings() {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg("ms-settings:devices-touch").spawn();
    }
}

/// Open a web page (or a download) in the phone's browser.
#[cfg(target_os = "android")]
pub fn open_url(url: &str) {
    let _ = android::call_str("openUrl", url);
}

#[cfg(not(target_os = "android"))]
pub fn open_url(_url: &str) {}

#[cfg(not(target_os = "android"))]
pub fn open_picker(_id: i32, _exts: &[String], _many: bool) -> bool {
    false
}

/// The running Activity (a JNI global reference android-activity holds), for calls into Java.
#[cfg(target_os = "android")]
pub static ACTIVITY: std::sync::atomic::AtomicPtr<std::ffi::c_void> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

#[cfg(target_os = "android")]
mod android {
    use super::ACTIVITY;
    use jni::objects::{JObject, JValue};
    use jni::JNIEnv;

    /// Run `f` with the JVM and the activity. Anything the Java side throws is written to the
    /// log and cleared: an exception left pending makes the next call into Java abort the app.
    /// Take the pending Java exception, clear it, and say what it was.
    fn describe(env: &mut JNIEnv) -> String {
        let ex = env.exception_occurred();
        let _ = env.exception_clear();
        let Ok(ex) = ex else { return "?".into() };
        let s = env.call_method(&ex, "toString", "()Ljava/lang/String;", &[]).and_then(|v| v.l());
        let _ = env.exception_clear();
        match s {
            Ok(o) => env.get_string(&jni::objects::JString::from(o)).map(|v| v.into()).unwrap_or_else(|_| "?".into()),
            Err(_) => "?".into(),
        }
    }

    fn with<T>(what_for: &str, permanent: bool, f: impl FnOnce(&mut JNIEnv, &JObject) -> Result<T, jni::errors::Error>) -> Result<T, jni::errors::Error> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }?;
        // the Activity (ndk_context's "context" is the Application, which has none of these methods)
        let ptr = ACTIVITY.load(std::sync::atomic::Ordering::Relaxed);
        if ptr.is_null() {
            return Err(jni::errors::Error::NullPtr("no activity yet"));
        }
        let activity = unsafe { JObject::from_raw(ptr.cast()) };
        let run = |env: &mut JNIEnv| {
            // something left pending from before would make this call fail: clear it first
            if env.exception_check().unwrap_or(false) {
                let what = describe(env);
                super::log_line(format!("rust: a Java exception was left pending: {what}"));
            }
            let r = f(env, &activity);
            if env.exception_check().unwrap_or(false) {
                let what = describe(env);
                log::warn!("noodle: call into Java ({what_for}) threw: {what}");
            } else if let Err(e) = &r {
                log::warn!("noodle: call into Java ({what_for}) failed: {e}");
            }
            r
        };
        if permanent {
            let mut env = vm.attach_current_thread_permanently()?;
            run(&mut env)
        } else {
            let mut env = vm.attach_current_thread()?;
            run(&mut env)
        }
    }

    pub fn call_str(method: &str, s: &str) -> Result<(), jni::errors::Error> {
        with(method, false, |env, a| {
            let js = env.new_string(s)?;
            env.call_method(a, method, "(Ljava/lang/String;)V", &[JValue::Object(&js)])?;
            Ok(())
        })
    }

    pub fn call_bool(method: &str) -> Result<bool, jni::errors::Error> {
        with(method, false, |env, a| env.call_method(a, method, "()Z", &[])?.z())
    }

    pub fn call_ret_int(method: &str) -> Result<i32, jni::errors::Error> {
        with(method, false, |env, a| env.call_method(a, method, "()I", &[])?.i())
    }

    pub fn call_int(method: &str, v: i32) -> Result<(), jni::errors::Error> {
        with(method, false, |env, a| {
            env.call_method(a, method, "(I)V", &[JValue::Int(v)])?;
            Ok(())
        })
    }

    pub fn call_void(method: &str) -> Result<(), jni::errors::Error> {
        with(method, false, |env, a| {
            env.call_method(a, method, "()V", &[])?;
            Ok(())
        })
    }

    /// From the MIDI-out thread, many times a second: it stays attached to the JVM.
    pub fn call_send(name: &str, bytes: &[u8]) -> Result<(), jni::errors::Error> {
        with("midiSend", true, |env, a| {
            env.with_local_frame(8, |env| -> Result<(), jni::errors::Error> {
                let js = env.new_string(name)?;
                let arr = env.byte_array_from_slice(bytes)?;
                env.call_method(a, "midiSend", "(Ljava/lang/String;[B)V", &[JValue::Object(&js), JValue::Object(&arr)])?;
                Ok(())
            })
        })
    }

    pub fn call_picker(id: i32, mimes: &[String], many: bool) -> Result<(), jni::errors::Error> {
        with("openPicker", false, |env, a| {
            let arr = env.new_object_array(mimes.len() as i32, "java/lang/String", JObject::null())?;
            for (i, m) in mimes.iter().enumerate() {
                let s = env.new_string(m)?;
                env.set_object_array_element(&arr, i as i32, s)?;
            }
            env.call_method(a, "openPicker", "(I[Ljava/lang/String;Z)V", &[JValue::Int(id), JValue::Object(&arr), JValue::Bool(many as u8)])?;
            Ok(())
        })
    }
}
