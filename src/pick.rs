// Noodle — choosing files. On the desktop a file dialog (rfd) opens on its own thread; on
// Android the system's document picker (android/…/MainActivity.java) copies the chosen files
// into the app's cache and hands back their paths. Either way: ask with `request`, and each
// frame collect the answer with `take`.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// What the files are for (so two pickers can't get each other's answers).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Library → Add files…
    Tunes,
    /// Samples → recordings of an instrument
    Recordings,
    /// From a recording → open a recording
    Recording,
    /// Paste → read jianpu from a page
    JianpuPage,
    /// a photo straight from the phone's camera
    Camera,
    /// FM → a DX7 bank or voice (.syx)
    Syx,
    /// Tunes › Chord sheets → open a sheet
    Chords,
    /// Sets → a session's tune list (its spreadsheet saved as text)
    TuneList,
    /// Controller → a photo of the device
    DevicePhoto,
    /// Controller → a layout someone shared (.json)
    CtlLayout,
}

impl Kind {
    pub fn id(self) -> i32 {
        self as i32
    }
    pub fn from_id(i: i32) -> Option<Kind> {
        [Kind::Tunes, Kind::Recordings, Kind::Recording, Kind::JianpuPage, Kind::Camera, Kind::Syx, Kind::Chords, Kind::TuneList, Kind::DevicePhoto, Kind::CtlLayout].into_iter().find(|k| k.id() == i)
    }
}

static DONE: Mutex<Option<HashMap<Kind, Vec<PathBuf>>>> = Mutex::new(None);
static PENDING: Mutex<Vec<Kind>> = Mutex::new(Vec::new());
static CTX: Mutex<Option<eframe::egui::Context>> = Mutex::new(None);

/// Let answers wake the screen up.
pub fn set_ctx(ctx: &eframe::egui::Context) {
    *CTX.lock().unwrap() = Some(ctx.clone());
}

/// The picker's answer arrived (an empty list = cancelled).
pub fn deliver(kind: Kind, files: Vec<PathBuf>) {
    PENDING.lock().unwrap().retain(|k| *k != kind);
    DONE.lock().unwrap().get_or_insert_with(HashMap::new).insert(kind, files);
    if let Some(c) = CTX.lock().unwrap().as_ref() {
        c.request_repaint();
    }
}

/// Is a picker of this kind open?
pub fn busy(kind: Kind) -> bool {
    PENDING.lock().unwrap().contains(&kind)
}

/// The chosen files, once (None while waiting or if nothing was asked).
pub fn take(kind: Kind) -> Option<Vec<PathBuf>> {
    DONE.lock().unwrap().as_mut()?.remove(&kind)
}

/// Take a photo with the phone's camera (Android); the answer comes back as one file.
pub fn camera() {
    // (no "already open" check: if an earlier ask never came back, a new tap should still work)
    crate::platform::log_line("rust: camera asked for".into());
    let mut p = PENDING.lock().unwrap();
    if !p.contains(&Kind::Camera) {
        p.push(Kind::Camera);
    }
    drop(p);
    if !crate::platform::open_camera(Kind::Camera.id()) {
        deliver(Kind::Camera, Vec::new());
    }
}

/// Open a picker. `exts` are file extensions ("pdf", "png"…).
pub fn request(kind: Kind, title: &str, what: &str, exts: &[&str], many: bool) {
    if busy(kind) {
        return;
    }
    PENDING.lock().unwrap().push(kind);
    let (title, what, exts): (String, String, Vec<String>) = (title.into(), what.into(), exts.iter().map(|s| s.to_string()).collect());
    #[cfg(feature = "desktop")]
    {
        std::thread::spawn(move || {
            let ex: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
            let d = rfd::FileDialog::new().set_title(&title).add_filter(&what, &ex);
            let files = if many { d.pick_files().unwrap_or_default() } else { d.pick_file().into_iter().collect() };
            deliver(kind, files);
        });
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = (&title, &what);
        if !crate::platform::open_picker(kind.id(), &exts, many) {
            deliver(kind, Vec::new());
        }
    }
}
