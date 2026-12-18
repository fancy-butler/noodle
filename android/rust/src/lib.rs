// Noodle on Android: the entry point NativeActivity looks for, and the functions
// MainActivity.java calls (MIDI from keyboards, files from the system picker).
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use jni::objects::{JByteArray, JClass, JObjectArray, JString};
use jni::sys::jint;
use jni::JNIEnv;

#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    noodle::android_main(app);
}

fn strings(env: &mut JNIEnv, arr: &JObjectArray) -> Vec<String> {
    let mut out = Vec::new();
    let n = env.get_array_length(arr).unwrap_or(0);
    for i in 0..n {
        if let Ok(o) = env.get_object_array_element(arr, i) {
            let s: JString = o.into();
            let v: Option<String> = env.get_string(&s).ok().map(|v| v.into());
            if let Some(v) = v {
                out.push(v);
            }
        }
    }
    out
}

/// MainActivity.nativePicked(int id, String[] paths)
#[no_mangle]
pub extern "system" fn Java_nu_fancybutler_noodle_MainActivity_nativePicked(mut env: JNIEnv, _c: JClass, id: jint, paths: JObjectArray) {
    let p = strings(&mut env, &paths).into_iter().map(std::path::PathBuf::from).collect();
    noodle::android_picked(id, p);
}

/// MainActivity.nativeMidi(byte[] data)
#[no_mangle]
pub extern "system" fn Java_nu_fancybutler_noodle_MainActivity_nativeMidi(env: JNIEnv, _c: JClass, data: JByteArray) {
    if let Ok(v) = env.convert_byte_array(&data) {
        noodle::android_midi(&v);
    }
}

/// MainActivity.nativeMidiDevices(String[] names)
#[no_mangle]
pub extern "system" fn Java_nu_fancybutler_noodle_MainActivity_nativeMidiDevices(mut env: JNIEnv, _c: JClass, names: JObjectArray) {
    let n = strings(&mut env, &names);
    noodle::android_midi_devices(n);
}

/// MainActivity.nativeMidiOuts(String[] names): devices Noodle can play
#[no_mangle]
pub extern "system" fn Java_nu_fancybutler_noodle_MainActivity_nativeMidiOuts(mut env: JNIEnv, _c: JClass, names: JObjectArray) {
    let n = strings(&mut env, &names);
    noodle::android_midi_outs(n);
}

/// MainActivity.nativeBle(String[] names, String[] addrs, String status)
#[no_mangle]
pub extern "system" fn Java_nu_fancybutler_noodle_MainActivity_nativeBle(mut env: JNIEnv, _c: JClass, names: JObjectArray, addrs: JObjectArray, status: JString) {
    let n = strings(&mut env, &names);
    let a = strings(&mut env, &addrs);
    let s: String = env.get_string(&status).map(|v| v.into()).unwrap_or_default();
    noodle::android_ble(n.into_iter().zip(a).collect(), s);
}

/// MainActivity.nativeNote(String text): a message for the person
#[no_mangle]
pub extern "system" fn Java_nu_fancybutler_noodle_MainActivity_nativeNote(mut env: JNIEnv, _c: JClass, text: JString) {
    let s: String = env.get_string(&text).map(|v| v.into()).unwrap_or_default();
    noodle::android_note(s);
}

/// MainActivity.nativeLog(String text): a line for Noodle's own log
#[no_mangle]
pub extern "system" fn Java_nu_fancybutler_noodle_MainActivity_nativeLog(mut env: JNIEnv, _c: JClass, text: JString) {
    let s: String = env.get_string(&text).map(|v| v.into()).unwrap_or_default();
    noodle::android_log(s);
}
