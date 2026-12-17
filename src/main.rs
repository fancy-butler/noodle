#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// Noodle — the desktop app. Everything lives in the library (src/lib.rs), which the Android
// app (android/) uses too.

fn main() {
    noodle::desktop_main();
}
