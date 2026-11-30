// Noodle — the user interface.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use crate::drums::{KITS, PATTERNS};
use crate::game::{self, Game};
use crate::engine::*;
use crate::settings::Settings;
use crate::song::{self, Song};
use crate::sounds::{self, Loaded, PresetInfo, GM_FAMILIES};
use crate::theory::{self, Speller, ROOTS, SCALES};
use crossbeam_channel::{Receiver, Sender};
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Key, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, Vec2};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;

#[path = "game_screen.rs"]
mod game_screen;
#[path = "acc_screen.rs"]
mod acc_screen;
#[path = "oc_screen.rs"]
mod oc_screen;
#[path = "orn_help.rs"]
mod orn_help;
#[path = "uil_screen.rs"]
mod uil_screen;
#[path = "arr_ui.rs"]
mod arr_ui;
#[path = "pages.rs"]
mod pages;
#[path = "synth_ui.rs"]
mod synth_ui;
#[path = "xy_ui.rs"]
mod xy_ui;
#[path = "tracker_ui.rs"]
mod tracker_ui;
use std::sync::{Arc, Mutex};
use std::time::Instant;

// ---------- palette ----------
static LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn light() -> bool {
    LIGHT.load(Relaxed)
}
fn pick(dark: Color32, lite: Color32) -> Color32 {
    if light() {
        lite
    } else {
        dark
    }
}
fn bg() -> Color32 {
    pick(Color32::from_rgb(0x12, 0x14, 0x17), Color32::from_rgb(0xec, 0xee, 0xf1))
}
fn panel() -> Color32 {
    pick(Color32::from_rgb(0x19, 0x1c, 0x21), Color32::from_rgb(0xf7, 0xf8, 0xfa))
}
fn card_bg() -> Color32 {
    pick(Color32::from_rgb(0x21, 0x25, 0x2b), Color32::from_rgb(0xff, 0xff, 0xff))
}
fn card_hi() -> Color32 {
    // on a dark rack faceplate: a lighter key, so buttons stand off the plate
    if rack() && rack_ink().r() > 128 {
        return Color32::from_gray(68);
    }
    pick(Color32::from_rgb(0x2b, 0x30, 0x38), Color32::from_rgb(0xe2, 0xe5, 0xea))
}
fn text_dim() -> Color32 {
    // on a rack faceplate: the plate's own ink, softened (grey was lost on orange and cream)
    if rack() {
        let i = rack_ink();
        return Color32::from_rgba_unmultiplied(i.r(), i.g(), i.b(), 190);
    }
    pick(Color32::from_rgb(0x8a, 0x93, 0xa0), Color32::from_rgb(0x5d, 0x66, 0x73))
}
/// main text / ink colour
fn fg() -> Color32 {
    pick(Color32::WHITE, Color32::from_rgb(0x16, 0x19, 0x1d))
}
/// theme-aware grey: dark-mode value v, mirrored for light mode
fn gray(v: u8) -> Color32 {
    if light() {
        Color32::from_gray(255u8.saturating_sub(v).saturating_add(12))
    } else {
        Color32::from_gray(v)
    }
}
fn deep() -> Color32 {
    pick(Color32::from_rgb(0x0d, 0x0f, 0x12), Color32::from_rgb(0xe4, 0xe7, 0xec))
}
const LIVE: Color32 = Color32::from_rgb(0xff, 0x8a, 0x3d);
const ARP: Color32 = Color32::from_rgb(0x3d, 0xd6, 0xff);
const LOOPC: Color32 = Color32::from_rgb(0xb4, 0x8c, 0xff);
const SONG: Color32 = Color32::from_rgb(0x6b, 0x84, 0xb0);
const YOURS: Color32 = Color32::from_rgb(0xff, 0xd2, 0x3d);
const GOOD: Color32 = Color32::from_rgb(0x5a, 0xd1, 0x7a);
const BAD: Color32 = Color32::from_rgb(0xff, 0x4d, 0x5e);

const SRC_COL: [Color32; 3] = [LIVE, ARP, LOOPC];


const KEYMAP: [(Key, u8); 17] = [
    (Key::A, 0),
    (Key::W, 1),
    (Key::S, 2),
    (Key::E, 3),
    (Key::D, 4),
    (Key::F, 5),
    (Key::T, 6),
    (Key::G, 7),
    (Key::Y, 8),
    (Key::H, 9),
    (Key::U, 10),
    (Key::J, 11),
    (Key::K, 12),
    (Key::O, 13),
    (Key::L, 14),
    (Key::P, 15),
    (Key::Semicolon, 16),
];

struct Bar {
    key: u8,
    src: u8,
    vel: u8,
    start: f64,
    end: Option<f64>,
}

pub struct Handles {
    pub p: Arc<Params>,
    pub tx: Sender<Cmd>,
    pub rx: Receiver<UiEvt>,
    pub devices: Arc<Mutex<Vec<String>>>,
    pub blocked: Arc<Mutex<Vec<String>>>,
    pub sample_rate: u32,
    pub audio_info: Result<String, String>,
    pub engine: crate::audio::SharedEngine,
    pub audio: Option<crate::audio::Audio>,
    pub midi_out_status: Arc<Mutex<String>>,
}

pub struct App {
    p: Arc<Params>,
    tx: Sender<Cmd>,
    rx: Receiver<UiEvt>,
    devices: Arc<Mutex<Vec<String>>>,
    midi_out_status: Arc<Mutex<String>>,
    sound_search: String,
    file_search: String,
    /// practice sets (sets.json)
    sets: Vec<crate::sets::Set>,
    set_cur: usize,
    set_paste: String,
    set_pasting: bool,
    /// item whose "find" list is open, and its search text
    set_find: Option<usize>,
    set_find_q: String,
    /// practising: (set, item) now loaded
    set_play: Option<(usize, usize)>,
    /// files picked in the "Add files…" dialog (it runs on its own thread)
    pick_rx: Option<crossbeam_channel::Receiver<Vec<PathBuf>>>,
    song_note: Option<String>,
    updater: crate::update::Updater,
    /// which mapping is loaded (so it's only rebuilt when something changes)
    ctl_key: String,
    /// the ready-made mapping in use, if any (index into controllers::PRESETS)
    ctl_preset: Option<usize>,
    /// MIDI learn: waiting for a knob for this target
    learning: Option<u8>,
    update_open: bool,
    /// a MuseScore/MusicXML score converting in the background (result, file name)
    score_pending: Option<(crossbeam_channel::Receiver<Result<Song, String>>, String)>,
    search_focused: bool,
    blocked: Arc<Mutex<Vec<String>>>,
    sample_rate: u32,
    audio_info: Result<String, String>,
    engine: crate::audio::SharedEngine,
    audio: Option<crate::audio::Audio>,
    s: Settings,
    saved_json: String,
    last_save: f64,
    // sounds
    load_tx: Sender<Result<Loaded, String>>,
    load_rx: Receiver<Result<Loaded, String>>,
    loading: Option<String>,
    load_err: Option<String>,
    sf_paths: Vec<PathBuf>,
    sf_current: Option<PathBuf>,
    presets: Vec<PresetInfo>,
    /// sample instrument id → file
    inst_paths: std::collections::HashMap<i32, PathBuf>,
    inst_extra: Vec<PathBuf>,
    packs_open: bool,
    chain_open: bool,
    fing_auto_key: String,
    dl: crate::packs::Downloads,
    dl_seen: std::collections::HashSet<&'static str>,
    /// "Download all": packs waiting their turn (two download at a time)
    dl_queue: std::collections::VecDeque<&'static crate::packs::Pack>,
    /// packs fetched by Download all: don't switch the sound to each one as it lands
    dl_bulk: std::collections::HashSet<&'static str>,
    inst_cache: std::collections::HashMap<i32, Arc<crate::native::InstDef>>,
    inst_tx: crossbeam_channel::Sender<(bool, i32, Result<Arc<crate::native::InstDef>, String>)>,
    inst_rx: crossbeam_channel::Receiver<(bool, i32, Result<Arc<crate::native::InstDef>, String>)>,
    category: Option<usize>, // None all, Some(0..16) family, Some(99) favourites
    // notes
    t0: Instant,
    bars: Vec<Bar>,
    held: [[u8; 128]; 3],
    keys_down: HashMap<Key, u8>,
    mouse_note: Option<u8>,
    // scale trainer
    scale_on: bool,
    walk: bool,
    walk_seq: Vec<u8>,
    walk_pos: usize,
    walk_laps: u32,
    wrong: [f64; 128],
    right: [f64; 128],
    // song
    song: Option<Arc<Song>>,
    /// the song as loaded, before any key change
    song_base: Option<Arc<Song>>,
    omr: crate::omr::Fetcher,
    /// the bagpipe module was switched on by picking a bagpipe chart (not by you)
    pipe_auto: bool,
    /// the sound browser window: open for the main sound (false) or the layer (true)
    browser: Option<bool>,
    /// "make an instrument from a recording": the job running, and what it found
    rec_job: Option<std::sync::Arc<std::sync::Mutex<Option<Result<(PathBuf, Vec<String>), String>>>>>,
    rec_report: Option<Vec<String>>,
    /// uilleann regulator board: open, and what the mouse is holding (regulator, key) or a row
    regs_open: bool,
    /// your sound before the recorded Highland chanter took over the keys
    rec_prev_main: Option<(i32, i32)>,
    /// the recorded drone loop handed to the engine (its .sfz), if any
    dloop_sent: Option<std::path::PathBuf>,
    dloop_ok: bool,
    /// the loaded drone recording's own pitch (cents)
    dloop_native: f64,
    regs_sent: Option<std::path::PathBuf>,
    /// drone notes held on a sample set that has its own drones, and which sound they're on
    set_drones: Vec<(u8, u8)>,
    set_drones_for: Option<(i32, i32)>,
    /// checked for a newer Noodle since this start
    update_this_run: bool,
    /// the sound the last sound-list rescan was for (so a missing one doesn't rescan every frame)
    rescanned_for: Option<(i32, i32)>,
    /// what the engine's copy of the song was last ornamented for
    orn_sent: String,
    orn_mine: u16,
    /// the ornaments the staff shows: (plain melody note start, its key, the ornament)
    orn_marks: Vec<(f64, f64, u8, crate::ornament::Mark)>,
    /// the ornaments how-to window
    orn_help: bool,
    /// the how-to's Highland tab
    /// the how-to's tab: 0 Irish, 1 Highland, 2 klezmer
    orn_help_hl: u8,
    /// the how-to's playback speed (1 = as played), looping, and what's playing
    orn_help_speed: f32,
    orn_help_loop: bool,
    orn_play: Arc<orn_help::HelpPlay>,
    /// width of the header's right-hand cluster, last frame
    hdr_right_w: f32,
    /// the on-screen bend wheel (−1…1), and the portamento state last sent
    ui_bend: f32,
    porta_sent: Option<(bool, u8)>,
    /// each module card's width, last frame (fx, wind, looper, drums, arp, drone)
    card_w: [f32; 6],
    /// the chanter sound last put on the pipes (to tell your own pick from ours)
    chanter_set: Option<(i32, i32)>,
    reg_mouse: Option<(usize, usize)>,
    reg_mouse_row: Option<usize>,
    /// semitones the song is moved from its written key
    song_key: i32,
    song_files: Vec<PathBuf>,
    song_err: Option<String>,
    song_user: u16,
    song_wait: bool,
    // misc
    taps: Vec<f64>,
    xy: xy_ui::XyState,
    trk: tracker_ui::TrkUi,
    music_font: bool,
    show_help: bool,
    // controller
    ml3_active: bool,
    ml3_seen: bool,
    cc_vals: [u8; 128],
    cc_seen: [f64; 128],
    bend: i16,
    pad_hit: [f64; 8],
    wind_active: bool,
    /// wind controller learn: which control we're waiting for (1 bite, 2 cut, 3 roll) and since when
    wind_learn: Option<(u8, f64)>,
    wind_name: String,
    scale_filter: String,
    style_done: bool,
    game_mode: bool,
    acc_mode: bool,
    oc_mode: bool,
    oc_prev: Option<(i32, i32)>,
    oc_prev_oct: i32,
    /// Uilleann mode: the window is a full set of uilleann pipes
    uil_mode: bool,
    /// Arrange: a band playing the tune (None = off)
    arr: Option<arr_ui::ArrState>,
    /// its sounds are in the engine
    arr_loaded: bool,
    /// the Synth view's edits to the playing synth patch (keyed by the preset it came from)
    synth_edit: Option<((i32, i32), crate::analog::Patch)>,
    fm_edit: Option<((i32, i32), crate::fm::FmPatch)>,
    /// a WAV being saved, and the last export's result
    export: Option<arr_ui::ExportJob>,
    export_msg: Option<String>,
    /// what Uilleann mode replaced: (drone mode, pipe, keyboard octave, fingering chart, scale key)
    uil_prev: Option<(u8, usize, i32, usize, usize)>,
    /// the regulator key held with the mouse on the Uilleann page
    uil_reg_mouse: Option<(usize, u8)>,
    oc_tr_seen: usize,
    /// Play as: the sound before we switched it, the one we switched to, the chart/key last applied
    play_prev: Option<(i32, i32)>,
    play_set: Option<(i32, i32)>,
    play_seen: (usize, usize),
    /// the instrument's real range (sounding), when it's shown/enforced
    inst_range: Option<(u8, u8)>,
    range_chart: Option<usize>,
    meter: f32,
    meter_hot: f64,
    acc: Option<acc_screen::AccState>,
    acc_events: Vec<egui::Event>,
    game: Option<Game>,
    show_results: bool,
    drone_running: bool,
    pipe_picker: bool,
    last_live: Option<u8>,
    show_chart: bool,
    tunes_open: bool,
    /// a window shown as the page itself this frame: (which, where). 1 tunes, 2 ornaments,
    /// 3 fingering chart, 4 sounds
    dock: Option<(u8, Rect)>,
    /// the song the Tunes library last saw (a new one switches to the tune)
    lib_song: usize,
    tunes: crate::session::Loader,
    coll: crate::collections::Loader,
    coll_q: String,
    coll_kind: String,
    coll_sel: Option<usize>,
    coll_ver: usize,
    tune_q: String,
    tune_kind: String,
    tune_sel: Option<usize>,
    tune_setting: usize,
    tune_tab: u8,
    abc_paste: String,
    abc_file: Vec<crate::abc::TuneText>,
    tune_info: Option<crate::abc::TuneInfo>,
    last_abc: Option<String>,
}

fn now_s(t0: &Instant) -> f64 {
    t0.elapsed().as_secs_f64()
}

fn is_black(k: u8) -> bool {
    matches!(k % 12, 1 | 3 | 6 | 8 | 10)
}

fn white_index(lo: u8, k: u8) -> f32 {
    (lo..k).filter(|x| !is_black(*x)).count() as f32
}

/// Horizontal geometry of key `k` when keys lo..=hi fill `r`: (left, width, black?)
fn key_x(r: Rect, k: u8, lo: u8, hi: u8) -> (f32, f32, bool) {
    let whites = (lo..=hi).filter(|x| !is_black(*x)).count().max(1) as f32;
    let ww = r.width() / whites;
    if is_black(k) {
        let c = r.left() + (white_index(lo, k.saturating_sub(1)) + 1.0) * ww;
        (c - ww * 0.31, ww * 0.62, true)
    } else {
        (r.left() + white_index(lo, k) * ww, ww, false)
    }
}

/// Common controller sizes and where they start by default.
pub const KB_SIZES: [(u8, u8); 7] = [(25, 48), (32, 41), (37, 48), (49, 36), (61, 36), (76, 28), (88, 21)];

/// MiniLab 3 factory CCs (Arturia support chart): knobs 1-8, faders 1-4, main encoder, shift+encoder.
pub const MINILAB3_MAP: [(u8, u8); 14] = [
    (74, target::FILTER),
    (71, target::RESO),
    (76, target::DRIVE),
    (77, target::DELAY),
    (93, target::REVERB),
    (18, target::REPEATS),
    (19, target::CHORUS),
    (16, target::ARP_GATE),
    (82, target::MASTER),
    (83, target::LAYER_VOL),
    (85, target::DRUM_VOL),
    (17, target::SONG_VOL),
    (114, target::BROWSE),
    (112, target::CATEGORY),
];
/// The same controls in the MiniLab 3's DAW program (Arturia support chart, "DAWs" column).
/// The MiniLab switches to this when a DAW script talks to it and can stay there, so map both.
pub const MINILAB3_DAW_MAP: [(u8, u8); 14] = [
    (86, target::FILTER),
    (87, target::RESO),
    (89, target::DRIVE),
    (90, target::DELAY),
    (110, target::REVERB),
    (111, target::REPEATS),
    (116, target::CHORUS),
    (117, target::ARP_GATE),
    (14, target::MASTER),
    (15, target::LAYER_VOL),
    (30, target::DRUM_VOL),
    (31, target::SONG_VOL),
    (28, target::BROWSE),
    (29, target::CATEGORY),
];
/// Staff transposition (written pitch) for transposing instruments: (label, semitones added to concert pitch)
pub const WRITTEN: [(&str, i32); 7] = [
    ("Concert pitch", 0),
    ("B♭ (soprano sax, clarinet, trumpet)", 2),
    ("B♭ tenor sax (+9th)", 14),
    ("E♭ alto sax", 9),
    ("E♭ baritone sax", 21),
    ("F (horn)", 7),
    ("Tin whistle (written 8vb)", -12),
];

const ML3_KNOBS: [u8; 8] = [74, 71, 76, 77, 93, 18, 19, 16];
const ML3_FADERS: [u8; 4] = [82, 83, 85, 17];

fn arc_points(c: Pos2, r: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let n = 32;
    (0..=n).map(|i| {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        c + Vec2::new(a.cos(), a.sin()) * r
    })
    .collect()
}

/// A synth-style knob. Drag up/down (or scroll) to change, double-click to reset.
thread_local! {
    /// The Synth view draws its panels as a rack of hardware (set while its panels are drawn).
    static RACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
fn rack() -> bool {
    RACK.with(|r| r.get())
}

thread_local! {
    /// how big the rack's knobs are drawn: the rack grows its controls to fill a big window
    static KNOB_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}
thread_local! {
    /// the height a rack device is stretched to (so the two halves of a row line up), and the
    /// height its controls actually needed
    static RACK_MIN_H: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
    static RACK_NAT_H: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}
pub(super) fn knob_k() -> f32 {
    if rack() { KNOB_SCALE.with(|k| k.get()) } else { 1.0 }
}

thread_local! {
    /// the ink of the rack device being drawn (dark on light faceplates)
    static RACK_INK: std::cell::Cell<Color32> = const { std::cell::Cell::new(Color32::from_gray(215)) };
}
fn rack_ink() -> Color32 {
    RACK_INK.with(|r| r.get())
}

/// Each device its own faceplate, the way rack gear has its own look: (plate, ink).
fn rack_plate(title: &str) -> (Color32, Color32) {
    match title {
        "ANALOG SYNTH" => (Color32::from_rgb(0xc9, 0xcd, 0xd3), Color32::from_rgb(0x1d, 0x20, 0x26)),
        "FM SYNTH" => (Color32::from_rgb(0x1f, 0x58, 0x62), Color32::from_rgb(0xe6, 0xf2, 0xf2)),
        "SOUND" | "EFFECTS" => (Color32::from_rgb(0xd8, 0x6b, 0x2e), Color32::from_rgb(0x22, 0x14, 0x0c)),
        "DRUMS" => (Color32::from_rgb(0x2a, 0x2a, 0x2d), Color32::from_rgb(0xec, 0xe6, 0xd6)),
        "ARPEGGIATOR" => (Color32::from_rgb(0x2b, 0x3a, 0x33), Color32::from_rgb(0xd8, 0xe8, 0xdd)),
        "LOOPER" => (Color32::from_rgb(0x35, 0x2b, 0x4a), Color32::from_rgb(0xe4, 0xdc, 0xf2)),
        "XY PAD" => (Color32::from_rgb(0x1a, 0x1c, 0x2e), Color32::from_rgb(0xd8, 0xe6, 0xff)),
        "TRACKER" => (Color32::from_rgb(0x20, 0x26, 0x2c), Color32::from_rgb(0xd6, 0xe4, 0xd8)),
        _ => (Color32::from_rgb(0x2a, 0x2d, 0x31), Color32::from_gray(215)),
    }
}

/// A rack device's colour, by its name: the strip across its top and its power LED.
fn rack_colour(title: &str) -> Color32 {
    match title {
        "SOUND" | "EFFECTS" => LIVE,
        "DRUMS" => Color32::from_rgb(0xff, 0x4d, 0x5e),
        "ARPEGGIATOR" => ARP,
        "LOOPER" => LOOPC,
        "XY PAD" => Color32::from_rgb(0xff, 0x3e, 0xa5),
        "TRACKER" => Color32::from_rgb(0x6c, 0xff, 0x8c),
        _ => YOURS,
    }
}

/// A screw head in a rack ear.
fn rack_screw(p: &egui::Painter, c: Pos2) {
    p.circle_filled(c, 5.0, Color32::from_gray(150));
    p.circle_stroke(c, 5.0, Stroke::new(1.0_f32, Color32::from_gray(70)));
    p.line_segment([c + Vec2::new(-3.0, 1.5), c + Vec2::new(3.0, -1.5)], Stroke::new(1.6_f32, Color32::from_gray(60)));
}

/// An LCD readout, the way a hardware synth shows its patch name.
fn lcd(ui: &mut egui::Ui, text: &str, w: f32) {
    let k = knob_k().powf(0.8);
    let (r, _) = ui.allocate_exact_size(Vec2::new(w * k, 24.0 * k), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 3.0, Color32::from_rgb(0x0c, 0x1a, 0x10));
    p.rect_stroke(r, 3.0, Stroke::new(1.0_f32, Color32::from_gray(20)), egui::StrokeKind::Inside);
    // faint scanlines
    let mut y = r.top() + 2.0;
    while y < r.bottom() {
        p.line_segment([Pos2::new(r.left() + 2.0, y), Pos2::new(r.right() - 2.0, y)], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(80, 255, 120, 8)));
        y += 3.0;
    }
    let t: String = text.to_uppercase().chars().take((w / 8.5) as usize).collect();
    p.text(Pos2::new(r.left() + 7.0 * k, r.center().y), Align2::LEFT_CENTER, t, FontId::monospace(13.0 * k), Color32::from_rgb(0x6c, 0xff, 0x8c));
}

fn knob(ui: &mut egui::Ui, label: &str, v: &mut f32, default: f32, col: Color32, fmt: impl Fn(f32) -> String) -> bool {
    let k = knob_k();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(54.0, 64.0) * k, Sense::click_and_drag());
    let mut changed = false;
    if resp.dragged() {
        let d = resp.drag_delta();
        let fine = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
        *v = (*v + (d.x - d.y) * 0.006 * fine).clamp(0.0, 1.0);
        changed = true;
    }
    if resp.hovered() {
        let sc = ui.input(|i| i.smooth_scroll_delta.y);
        if sc.abs() > 0.0 {
            *v = (*v + sc * 0.002).clamp(0.0, 1.0);
            changed = true;
        }
    }
    if resp.double_clicked() {
        *v = default;
        changed = true;
    }
    if crate::controllers::target_for_label(label).is_some() {
        if resp.secondary_clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("learn_req"), label.to_string()));
        }
        resp.clone().on_hover_text("Drag or scroll · double-click resets · right-click: learn a knob on your controller");
    }
    let p = ui.painter();
    let c = Pos2::new(rect.center().x, rect.top() + 24.0 * k);
    let r = 17.0 * k;
    let a0 = std::f32::consts::PI * 0.75;
    let a1 = std::f32::consts::PI * 2.25;
    if rack() {
        // hardware: tick marks, a black ribbed cap with a white line, an LED ring
        for i in 0..=10 {
            let a = a0 + (a1 - a0) * i as f32 / 10.0;
            let d = Vec2::new(a.cos(), a.sin());
            p.line_segment([c + d * (r + 1.0), c + d * (r + 4.0 * k)], Stroke::new(1.0_f32, Color32::from_gray(120)));
        }
        let lit = (*v * 10.0).round() as i32;
        for i in 0..=10 {
            let a = a0 + (a1 - a0) * i as f32 / 10.0;
            let d = Vec2::new(a.cos(), a.sin());
            p.circle_filled(c + d * (r - 1.0), 1.6 * k, if i <= lit && *v > 0.003 { col } else { Color32::from_gray(45) });
        }
        p.circle_filled(c + Vec2::new(0.0, 1.5 * k), r - 4.5 * k, Color32::from_gray(8));
        p.circle_filled(c, r - 5.0 * k, Color32::from_gray(28));
        p.circle_stroke(c, r - 5.0 * k, Stroke::new(1.0_f32, Color32::from_gray(70)));
        p.circle_filled(c, r - 9.0 * k, Color32::from_gray(36));
        let av = a0 + (a1 - a0) * *v;
        let d = Vec2::new(av.cos(), av.sin());
        p.line_segment([c + d * 3.0 * k, c + d * (r - 6.0 * k)], Stroke::new(2.2 * k, Color32::WHITE));
        let txt = if resp.hovered() || resp.dragged() { fmt(*v) } else { label.to_uppercase() };
        let ink = rack_ink();
        p.text(Pos2::new(c.x, rect.bottom() - 7.0 * k), Align2::CENTER_CENTER, txt, FontId::proportional(10.0 * k.sqrt()), if resp.hovered() { ink } else { ink.gamma_multiply(0.85) });
        resp.on_hover_text(format!("{label}: {}\nDrag up/down · Shift = fine · double-click resets", fmt(*v)));
        return changed;
    }
    p.circle_filled(c, r - 4.0, card_hi());
    p.add(egui::Shape::line(arc_points(c, r, a0, a1), Stroke::new(3.5_f32, gray(55))));
    let av = a0 + (a1 - a0) * *v;
    if *v > 0.003 {
        p.add(egui::Shape::line(arc_points(c, r, a0, av), Stroke::new(3.5_f32, col)));
    }
    let tip = c + Vec2::new(av.cos(), av.sin()) * (r - 6.0);
    p.line_segment([c, tip], Stroke::new(2.5_f32, fg()));
    let txt = if resp.hovered() || resp.dragged() { fmt(*v) } else { label.to_string() };
    p.text(Pos2::new(c.x, rect.bottom() - 7.0), Align2::CENTER_CENTER, txt, FontId::proportional(11.5), if resp.hovered() { fg() } else { text_dim() });
    resp.on_hover_text(format!("{label}: {}\nDrag up/down · Shift = fine · double-click resets", fmt(*v)));
    changed
}

fn tget(p: &Params, t: u8) -> f32 {
    match t {
        target::FILTER => p.cutoff.get(),
        target::RESO => p.resonance.get(),
        target::DRIVE => p.drive.get(),
        target::DELAY => p.delay_mix.get(),
        target::REVERB => p.reverb.get(),
        target::REPEATS => p.delay_fb.get(),
        target::CHORUS => p.chorus.get(),
        target::ARP_GATE => p.arp_gate.get(),
        target::MASTER => p.master.get(),
        target::LAYER_VOL => p.layer_vol.get(),
        target::DRUM_VOL => p.drum_vol.get(),
        target::SONG_VOL => p.song_vol.get(),
        target::SWING => p.swing.get(),
        _ => 0.0,
    }
}

fn tset(p: &Params, t: u8, v: f32) {
    match t {
        target::FILTER => p.cutoff.set(v),
        target::RESO => p.resonance.set(v),
        target::DRIVE => p.drive.set(v),
        target::DELAY => p.delay_mix.set(v),
        target::REVERB => p.reverb.set(v),
        target::REPEATS => p.delay_fb.set(v),
        target::CHORUS => p.chorus.set(v),
        target::ARP_GATE => p.arp_gate.set(v.max(0.05)),
        target::MASTER => p.master.set(v),
        target::LAYER_VOL => p.layer_vol.set(v),
        target::DRUM_VOL => p.drum_vol.set(v),
        target::SONG_VOL => p.song_vol.set(v),
        target::SWING => p.swing.set(v),
        _ => {}
    }
}

/// Vertical fader. Drag the cap.
fn fader(ui: &mut egui::Ui, label: &str, v: &mut f32, col: Color32, hot: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(32.0, 118.0), Sense::click_and_drag());
    let track = Rect::from_min_max(Pos2::new(rect.center().x - 2.0, rect.top() + 6.0), Pos2::new(rect.center().x + 2.0, rect.bottom() - 22.0));
    let mut changed = false;
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            *v = (1.0 - (pos.y - track.top()) / track.height()).clamp(0.0, 1.0);
            changed = true;
        }
    }
    let p = ui.painter();
    p.rect_filled(track, 2.0, gray(45));
    let y = track.bottom() - *v * track.height();
    p.rect_filled(Rect::from_min_max(Pos2::new(track.left(), y), track.right_bottom()), 2.0, col.gamma_multiply(0.7));
    let cap = Rect::from_center_size(Pos2::new(rect.center().x, y), Vec2::new(26.0, 10.0));
    p.rect_filled(cap, 3.0, if hot { fg() } else { gray(200) });
    p.line_segment([Pos2::new(cap.left() + 3.0, y), Pos2::new(cap.right() - 3.0, y)], Stroke::new(1.5_f32, gray(60)));
    p.text(Pos2::new(rect.center().x, rect.bottom() - 8.0), Align2::CENTER_CENTER, label, FontId::proportional(11.0), if hot { fg() } else { text_dim() });
    resp.on_hover_text(format!("{label}: {}", pct(*v)));
    changed
}

fn midi_short(n: &str) -> String {
    n.chars().take(22).collect()
}

fn pct(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}

fn card<R>(ui: &mut egui::Ui, title: &str, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    card_h(ui, title, width, 176.0, add)
}

fn card_h<R>(ui: &mut egui::Ui, title: &str, width: f32, height: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if rack() {
        return rack_unit(ui, title, height, add);
    }
    egui::Frame::new()
        .fill(card_bg())
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.set_height(height);
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(12.0).strong().color(text_dim()));
                ui.add_space(2.0);
                add(ui)
            })
            .inner
        })
        .inner
}

/// A device in the rack: the full width, a brushed faceplate, rack ears with screws, a colour
/// strip and the device's name stencilled on, a power LED.
fn rack_unit<R>(ui: &mut egui::Ui, title: &str, height: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let ear = 22.0;
    let w = ui.available_width();
    let top = ui.cursor().min;
    let col = rack_colour(title);
    let (plate, ink) = rack_plate(title);
    let _ = height;
    // folded down to a 1U strip (click the name): just the plate and its name
    let fid = egui::Id::new(("rack_fold", title));
    let folded = ui.ctx().data(|d| d.get_temp::<bool>(fid)).unwrap_or(false);
    // the plate goes down first, the controls on top of it
    let plate_idx = ui.painter().add(egui::Shape::Noop);
    let mut out: Option<R> = None;
    let mut add = Some(add);
    let r = egui::Frame::new()
        .inner_margin(egui::Margin { left: (ear + 12.0) as i8, right: (ear + 12.0) as i8, top: if folded { 14 } else { 22 }, bottom: if folded { 0 } else { 8 } })
        .show(ui, |ui| {
            ui.set_width(w - 2.0 * (ear + 12.0));
            ui.visuals_mut().override_text_color = Some(ink);
            if ink.r() < 128 {
                // a light faceplate: its plain buttons and lists a shade darker than the plate,
                // so the dark lettering stays readable on them
                let v = ui.visuals_mut();
                let tone = |f: f32| Color32::from_rgb((plate.r() as f32 * f) as u8, (plate.g() as f32 * f) as u8, (plate.b() as f32 * f) as u8);
                v.widgets.inactive.weak_bg_fill = tone(0.86);
                v.widgets.inactive.bg_fill = tone(0.86);
                v.widgets.hovered.weak_bg_fill = tone(0.78);
                v.widgets.hovered.bg_fill = tone(0.78);
                v.widgets.active.weak_bg_fill = tone(0.7);
                v.widgets.active.bg_fill = tone(0.7);
                v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, tone(0.6));
            } else {
                // a dark faceplate: its buttons a shade lighter, so they read as buttons
                let v = ui.visuals_mut();
                v.widgets.inactive.weak_bg_fill = plate.lerp_to_gamma(Color32::WHITE, 0.18);
                v.widgets.inactive.bg_fill = plate.lerp_to_gamma(Color32::WHITE, 0.18);
                v.widgets.hovered.weak_bg_fill = plate.lerp_to_gamma(Color32::WHITE, 0.3);
                v.widgets.hovered.bg_fill = plate.lerp_to_gamma(Color32::WHITE, 0.3);
            }
            let prev = rack_ink();
            RACK_INK.with(|r| r.set(ink));
            if !folded {
                let y0 = ui.min_rect().top();
                out = add.take().map(|f| f(ui));
                let used = ui.min_rect().bottom() - y0;
                RACK_NAT_H.with(|h| h.set(used + 30.0));
                let want = RACK_MIN_H.with(|h| h.get()) - 30.0;
                if used < want {
                    ui.add_space(want - used);
                }
            } else {
                RACK_NAT_H.with(|h| h.set(44.0));
                ui.add_space(14.0);
            }
            RACK_INK.with(|r| r.set(prev));
        });
    let rect = Rect::from_min_size(top, Vec2::new(w, r.response.rect.height()));
    let mut shapes: Vec<egui::Shape> = Vec::new();
    // faceplate: dark brushed metal (fine horizontal grain), bevelled edges
    shapes.push(egui::Shape::rect_filled(rect, 2.0, plate));
    let mut y = rect.top() + 1.0;
    let mut k = 0u32;
    while y < rect.bottom() {
        k = k.wrapping_mul(1103515245).wrapping_add(12345);
        let a = 4 + (k >> 16) % 7;
        shapes.push(egui::Shape::line_segment([Pos2::new(rect.left() + ear, y), Pos2::new(rect.right() - ear, y)], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, a as u8))));
        y += 2.0;
    }
    shapes.push(egui::Shape::line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0_f32, Color32::from_gray(95))));
    shapes.push(egui::Shape::line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(2.0_f32, Color32::from_gray(10))));
    // rack ears with two screws each
    for x in [rect.left(), rect.right() - ear] {
        let e = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(ear, rect.height()));
        shapes.push(egui::Shape::rect_filled(e, 1.0, Color32::from_rgb(0x3a, 0x3e, 0x44)));
        shapes.push(egui::Shape::line_segment([Pos2::new(if x == rect.left() { e.right() } else { e.left() }, e.top()), Pos2::new(if x == rect.left() { e.right() } else { e.left() }, e.bottom())], Stroke::new(1.0_f32, Color32::from_gray(18))));
    }
    // colour strip and name, LED
    let strip = Rect::from_min_size(Pos2::new(rect.left() + ear, rect.top()), Vec2::new(rect.width() - 2.0 * ear, 4.0));
    shapes.push(egui::Shape::rect_filled(strip, 0.0, col));
    ui.painter().set(plate_idx, egui::Shape::Vec(shapes));
    let p = ui.painter();
    for x in [rect.left() + ear / 2.0, rect.right() - ear / 2.0] {
        rack_screw(p, Pos2::new(x, rect.top() + 12.0));
        rack_screw(p, Pos2::new(x, rect.bottom() - 12.0));
    }
    let led = Pos2::new(rect.left() + ear + 14.0, rect.top() + 14.0);
    p.circle_filled(led, 6.0, col.gamma_multiply(0.25));
    p.circle_filled(led, 3.5, col);
    p.text(Pos2::new(led.x + 12.0, led.y), Align2::LEFT_CENTER, format!("{} {title}", if folded { "▸" } else { "▾" }), FontId::monospace(13.0), ink);
    p.text(Pos2::new(rect.right() - ear - 12.0, led.y), Align2::RIGHT_CENTER, "NOODLE", FontId::monospace(10.0), ink.gamma_multiply(0.55));
    let hit = Rect::from_min_size(Pos2::new(led.x - 8.0, rect.top() + 4.0), Vec2::new(180.0, 20.0));
    if ui.interact(hit, fid.with("hit"), Sense::click()).on_hover_text(if folded { "Unfold" } else { "Fold down to a 1U strip" }).clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(fid, !folded));
    }
    match out {
        Some(o) => o,
        // folded: the device's own controls weren't drawn this frame, so its return value is
        // made by drawing them out of sight (nothing in Noodle reads it from a rack unit)
        None => {
            let mut hidden = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(-10000.0, -10000.0), Vec2::new(10.0, 10.0))).invisible());
            (add.take().unwrap())(&mut hidden)
        }
    }
}

fn big_toggle(ui: &mut egui::Ui, on: bool, label: &str, col: Color32, size: Vec2) -> egui::Response {
    let fill = if on { col } else { card_hi() };
    let tc = if on { Color32::BLACK } else { fg() };
    ui.add_sized(size, egui::Button::new(RichText::new(label).strong().size(14.0).color(tc)).fill(fill).corner_radius(8.0))
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, h: Handles) -> Self {
        let music_font = setup_fonts(&cc.egui_ctx);
        setup_style(&cc.egui_ctx);
        let mut s = Settings::load();
        if s.pipe_sounds_v < 1 {
            // 0.36–0.38 could save the sound that was up before a recorded chanter loaded as if you'd
            // picked it, which kept the pipes off their recording: start these picks over
            s.pipe_sounds.clear();
            s.pipe_sounds_v = 1;
        }
        s.drone_mode = 0; // performance modes never come back on by themselves
        s.pipe_cont = false;
        if let Ok(f) = std::env::var("NOODLE_FING") {
            if let Some(i) = crate::fingering::CHARTS.iter().position(|c| c.name.starts_with(f.as_str())) {
                s.fing_idx = i;
                s.fing_tr = 0;
            }
        }
        if let Some(i) = s.kb_inst.as_deref().and_then(|n| crate::fingering::CHARTS.iter().position(|c| c.name == n)) {
            s.fing_idx = i;
            s.fing_tr = s.kb_inst_tr;
            s.fing_any = false;
            // computer keys on the instrument's range (an older Noodle could leave them octaves away)
            let c = &crate::fingering::CHARTS[i];
            let tr = c.trans.get(s.fing_tr.min(c.trans.len().saturating_sub(1))).map(|t| t.1).unwrap_or(0) as i32;
            let lo = c.fings.iter().map(|f| f.midi).min().unwrap_or(60) as i32 + tr;
            s.kb_octave = (lo / 12 - 1).clamp(0, 8);
        } else {
            s.kb_inst = None;
        }
        let play_seen = (s.fing_idx, s.fing_tr); // the saved sound stays as you left it
        s.push_to(&h.p);
        let (load_tx, load_rx) = crossbeam_channel::unbounded();
        let sf_paths = sounds::find_soundfonts();
        let (itx, irx) = crossbeam_channel::unbounded();
        let mut app = App {
            p: h.p,
            tx: h.tx,
            rx: h.rx,
            devices: h.devices,
            midi_out_status: h.midi_out_status,
            sound_search: String::new(),
            file_search: String::new(),
            sets: crate::sets::load(),
            set_cur: 0,
            set_paste: String::new(),
            set_pasting: false,
            set_find: None,
            set_find_q: String::new(),
            set_play: None,
            pick_rx: None,
            song_note: None,
            updater: Default::default(),
            ctl_key: String::new(),
            ctl_preset: None,
            learning: None,
            update_open: false,
            score_pending: None,
            search_focused: false,
            blocked: h.blocked,
            sample_rate: h.sample_rate,
            audio_info: h.audio_info,
            engine: h.engine,
            audio: h.audio,
            saved_json: String::new(),
            last_save: 0.0,
            load_tx,
            load_rx,
            loading: None,
            load_err: None,
            sf_paths,
            sf_current: None,
            presets: vec![],
            inst_paths: Default::default(),
            inst_extra: Vec::new(),
            packs_open: std::env::var("NOODLE_SHOW_PACKS").is_ok(),
            chain_open: false,
            fing_auto_key: String::new(),
            dl: Default::default(),
            dl_seen: Default::default(),
            dl_queue: Default::default(),
            dl_bulk: Default::default(),
            inst_cache: Default::default(),
            inst_tx: itx,
            inst_rx: irx,
            category: None,
            t0: Instant::now(),
            bars: Vec::with_capacity(4096),
            held: [[0; 128]; 3],
            keys_down: HashMap::new(),
            mouse_note: None,
            scale_on: s.scale_on,
            walk: false,
            walk_seq: vec![],
            walk_pos: 0,
            walk_laps: 0,
            wrong: [-10.0; 128],
            right: [-10.0; 128],
            song: None,
            song_base: None,
            omr: Default::default(),
            pipe_auto: false,
            browser: None,
            rec_job: None,
            rec_report: None,
            regs_open: false,
            rec_prev_main: None,
            dloop_sent: None,
            dloop_ok: false,
            dloop_native: 0.0,
            regs_sent: None,
            set_drones: Vec::new(),
            set_drones_for: None,
            update_this_run: false,
            rescanned_for: None,
            orn_sent: String::new(),
            orn_mine: 0,
            orn_marks: Vec::new(),
            orn_help: false,
            orn_help_hl: 0,
            orn_help_speed: 1.0,
            orn_help_loop: false,
            orn_play: Arc::new(orn_help::HelpPlay::default()),
            hdr_right_w: 600.0,
            ui_bend: 0.0,
            porta_sent: None,
            card_w: [280.0, 200.0, 210.0, 580.0, 210.0, 330.0],
            chanter_set: None,
            reg_mouse: None,
            reg_mouse_row: None,
            song_key: 0,
            song_files: sounds::find_songs(),
            song_err: None,
            song_user: 0,
            song_wait: false,
            taps: vec![],
            xy: Default::default(),
            trk: Default::default(),
            music_font,
            show_help: false,
            ml3_active: false,
            ml3_seen: false,
            cc_vals: [0; 128],
            cc_seen: [-10.0; 128],
            bend: 0,
            pad_hit: [-10.0; 8],
            wind_active: false,
            wind_learn: None,
            wind_name: String::new(),
            scale_filter: String::new(),
            style_done: false,
            game_mode: std::env::var("NOODLE_GAME").is_ok(),
            acc_mode: false,
            oc_mode: false,
            oc_prev: None,
            oc_prev_oct: 4,
            uil_mode: false,
            arr: None,
            arr_loaded: false,
            synth_edit: None,
            fm_edit: None,
            export: None,
            export_msg: None,
            uil_prev: None,
            uil_reg_mouse: None,
            oc_tr_seen: 0,
            play_prev: None,
            play_set: None,
            play_seen,
            inst_range: None,
            range_chart: None,
            meter: 0.0,
            meter_hot: -10.0,
            acc: None,
            acc_events: Vec::new(),
            game: None,
            show_results: false,
            drone_running: false,
            pipe_picker: false,
            last_live: None,
            show_chart: std::env::var("NOODLE_SHOW_CHART").is_ok(),
            tunes_open: std::env::var("NOODLE_SHOW_TUNES").is_ok(),
            dock: None,
            lib_song: usize::MAX,
            tunes: Default::default(),
            coll: Default::default(),
            coll_q: String::new(),
            coll_kind: String::new(),
            coll_sel: None,
            coll_ver: 0,
            tune_q: std::env::var("NOODLE_TUNE_Q").unwrap_or_default(),
            tune_kind: String::new(),
            tune_sel: None,
            tune_setting: 0,
            tune_tab: std::env::var("NOODLE_TUNE_TAB").ok().and_then(|v| v.parse().ok()).unwrap_or(0),
            abc_paste: String::new(),
            abc_file: Vec::new(),
            tune_info: None,
            last_abc: None,
            s,
        };
        // pick the soundfont: last used if it still exists, else the best one found
        let pick = app.s.soundfont.clone().filter(|p| p.exists()).or_else(|| app.sf_paths.first().cloned());
        match pick {
            Some(p) => app.load_sf(p),
            None => app.load_err = Some(format!(
                "No SoundFont (.sf2) found. Drop one onto this window, or put it in {}",
                sounds::user_dir().join("soundfonts").display()
            )),
        }
        app.add_native_presets();
        app.p.metro_beats.store(app.s.metro_beats, Relaxed);
        if let Some(k) = app.s.drum_chip {
            app.set_drum_kit_chip(Some(k));
        }
        app.p.metro_vol.set(app.s.metro_vol);
        app.rebuild_walk();
        app
    }

    /// Reopen the sound card with a new buffer size. The watchdog keeps the engine
    /// alive during the switch.
    fn game_key(&self) -> String {
        let sc = &SCALES[self.s.scale_idx.min(SCALES.len() - 1)];
        if self.s.g_pattern == 6 {
            format!("Rhythm · {} · {} bpm", game::RHYTHMS[self.s.g_rhythm], self.s.g_bpm as i32)
        } else {
            format!("{} {} · {} · {} · {} oct · {} bpm", ROOTS[self.s.scale_root].0, sc.name, game::PATTERNS[self.s.g_pattern], game::RHYTHMS[self.s.g_rhythm], self.s.g_octaves, self.s.g_bpm as i32)
        }
    }

    fn start_game(&mut self, from_song: bool) {
        self.show_results = false;
        let (chart, mask, name) = if from_song {
            let Some(song) = self.song.clone() else { return };
            if self.song_user == 0 {
                self.song_err = Some("Pick the part you play first (Play along — mute: …)".into());
                return;
            }
            let name = format!("{} · song", song.name);
            (song, self.song_user, name)
        } else {
            let sc = &SCALES[self.s.scale_idx.min(SCALES.len() - 1)];
            let cfg = game::DrillCfg {
                root_pc: ROOTS[self.s.scale_root].1,
                pattern: self.s.g_pattern,
                rhythm: self.s.g_rhythm,
                bpm: self.s.g_bpm,
                octaves: self.s.g_octaves,
                bars: self.s.g_bars,
                bank: self.s.main.0,
                program: self.s.main.1,
            };
            let name = self.game_key();
            let chart = Arc::new(game::make_drill(&cfg, sc, &name));
            // make the drill visible on small keyboards
            if let (Some(lo), Some(hi)) = (chart.notes.iter().map(|n| n.key).min(), chart.notes.iter().map(|n| n.key).max()) {
                if self.s.kb_size < 88 && (lo < self.range().0 || hi > self.range().1) {
                    let span = hi - lo;
                    if span < self.s.kb_size {
                        self.s.kb_lo = (lo / 12) * 12;
                    }
                }
            }
            self.set_song(Some(chart.clone()), if self.s.g_hear { 0 } else { 1 });
            (chart, 1u16, name)
        };
        self.p.song_wait.store(false, Relaxed);
        self.song_wait = false;
        if from_song {
            let _ = self.tx.send(Cmd::SongSeek(0.0));
        }
        self.game = Some(Game::new(chart, mask, self.s.g_any_octave, name));
        let _ = self.tx.send(Cmd::SongPlay(true));
    }

    fn game_tick(&mut self) {
        let now = now_s(&self.t0);
        let pos = self.p.song_pos.get();
        let speed = self.p.song_speed.get() as f64;
        let Some(g) = self.game.as_mut() else { return };
        let was = g.finished;
        g.tick(pos, speed, now);
        if g.finished && !was {
            let acc = g.accuracy();
            let grade = g.grade().to_string();
            let key = g.name.clone();
            let better = self.s.g_best.get(&key).map(|b| acc > b.0).unwrap_or(true);
            if better && g.judged() > 0 {
                self.s.g_best.insert(key, (acc, grade));
            }
            self.show_results = true;
        }
    }

    #[allow(dead_code)]
    fn game_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("🎮 GAME").strong().color(YOURS));
            let sidx = self.s.scale_idx.min(SCALES.len() - 1);
            if self.s.g_pattern != 6 {
                ui.label(RichText::new(format!("{} {}", ROOTS[self.s.scale_root].0, SCALES[sidx].name)).color(text_dim())).on_hover_text("Change root and scale with the Scale controls above");
            }
            egui::ComboBox::from_id_salt("g_pat").selected_text(game::PATTERNS[self.s.g_pattern]).width(140.0).show_ui(ui, |ui| {
                for (i, n) in game::PATTERNS.iter().enumerate() {
                    ui.selectable_value(&mut self.s.g_pattern, i, *n);
                }
            });
            egui::ComboBox::from_id_salt("g_rhy").selected_text(game::RHYTHMS[self.s.g_rhythm]).width(96.0).show_ui(ui, |ui| {
                for (i, n) in game::RHYTHMS.iter().enumerate() {
                    ui.selectable_value(&mut self.s.g_rhythm, i, *n);
                }
            });
            ui.add(egui::DragValue::new(&mut self.s.g_bpm).range(30.0..=240.0).speed(0.5).fixed_decimals(0).suffix(" bpm"));
            if self.s.g_pattern >= 4 {
                ui.add(egui::DragValue::new(&mut self.s.g_bars).range(1..=32).suffix(" bars"));
            }
            if self.s.g_pattern < 6 {
                for o in 1..=2u8 {
                    if ui.selectable_label(self.s.g_octaves == o, format!("{o} oct")).clicked() {
                        self.s.g_octaves = o;
                    }
                }
            }
            ui.toggle_value(&mut self.s.g_any_octave, "Any octave").on_hover_text("Right note in any octave counts — handy on a 25-key keyboard");
            ui.toggle_value(&mut self.s.g_hear, "Hear targets").on_hover_text("Play the target notes too (practice). Off = only you.");
            if big_toggle(ui, false, "▶ START", GOOD, Vec2::new(86.0, 24.0)).on_hover_text("One bar of count-in clicks, then go").clicked() {
                self.start_game(false);
            }
            if self.song.is_some() && self.song_user != 0 && self.song.as_ref().map(|s| s.name != "Scale" && !s.name.contains('·')).unwrap_or(false) {
                if ui.button("▶ Play song as game").clicked() {
                    self.start_game(true);
                }
            }
            if self.game.is_some() && ui.button("■ Stop").clicked() {
                let _ = self.tx.send(Cmd::SongPlay(false));
                self.game = None;
            }
            if let Some(b) = self.s.g_best.get(&self.game_key()) {
                ui.label(RichText::new(format!("best {} · {:.1}%", b.1, b.0 * 100.0)).color(YOURS));
            }
        });
    }

    fn restart_audio(&mut self, frames: u32) {
        self.s.latency = frames;
        self.audio = None; // closes the old stream
        std::thread::sleep(std::time::Duration::from_millis(60));
        match crate::audio::start(self.engine.clone(), self.p.clone(), frames) {
            Ok(a) => {
                self.audio_info = Ok(format!("{} · {} kHz", a.device, a.sample_rate / 1000));
                if a.sample_rate != self.sample_rate {
                    // the synth must run at the card's rate: reload the bank at the new rate
                    self.sample_rate = a.sample_rate;
                    if let Some(sf) = self.sf_current.clone() {
                        self.load_sf(sf);
                    }
                }
                self.audio = Some(a);
            }
            Err(e) => self.audio_info = Err(format!("No audio: {e}")),
        }
    }

    fn load_sf(&mut self, path: PathBuf) {
        let tx = self.load_tx.clone();
        let rate = self.sample_rate;
        self.loading = Some(path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
        self.load_err = None;
        std::thread::spawn(move || {
            let _ = tx.send(sounds::load_soundfont(&path, rate));
        });
    }

    fn preset_name(&self, bp: (i32, i32)) -> String {
        self.presets
            .iter()
            .find(|p| (p.bank, p.prog) == bp)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| if self.presets.is_empty() { "Loading…".into() } else { format!("Bank {} · {}", bp.0, bp.1 + 1) })
    }

    fn filtered(&self) -> Vec<usize> {
        self.presets
            .iter()
            .enumerate()
            .filter(|(_, p)| p.bank < 128 || p.bank >= sounds::SAMPLE_BANK)
            .filter(|(_, p)| match self.category {
                None => true,
                Some(99) => self.s.favorites.contains(&(p.bank, p.prog)),
                Some(f) => sounds::family(p) == f,
            })
            .map(|(i, _)| i)
            .collect()
    }

    fn set_preset(&mut self, layer: bool, bp: (i32, i32)) {
        if layer {
            self.s.layer = bp;
        } else {
            self.s.main = bp;
        }
        match bp.0 {
            sounds::CHIP_BANK => {
                let pt = crate::chip::PATCHES[(bp.1 as usize).min(crate::chip::PATCHES.len() - 1)];
                let inst = Some(Arc::new(crate::native::InstDef::Chip(pt)));
                let _ = self.tx.send(Cmd::Program { layer, bank: 0, prog: 0, inst });
            }
            sounds::SYNTH_BANK | sounds::EURO_BANK | sounds::ITALO_BANK | sounds::HOUSE_BANK => {
                let bank = crate::analog::BANKS[(bp.0 - sounds::SYNTH_BANK) as usize];
                let pt = bank[(bp.1 as usize).min(bank.len() - 1)];
                let inst = Some(Arc::new(crate::native::InstDef::Analog(pt)));
                let _ = self.tx.send(Cmd::Program { layer, bank: 0, prog: 0, inst });
            }
            sounds::FM_BANK => {
                let all = crate::fm::patches();
                if let Some(pt) = all.get(bp.1 as usize).or(all.first()) {
                    let inst = Some(Arc::new(crate::native::InstDef::Fm(pt.patch, pt.gain)));
                    let _ = self.tx.send(Cmd::Program { layer, bank: 0, prog: 0, inst });
                }
            }
            sounds::SAMPLE_BANK => {
                if let Some(i) = self.inst_cache.get(&bp.1) {
                    let _ = self.tx.send(Cmd::Program { layer, bank: 0, prog: 0, inst: Some(i.clone()) });
                } else if let Some(path) = self.inst_paths.get(&bp.1).cloned() {
                    self.loading = Some(path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
                    let tx = self.inst_tx.clone();
                    let id = bp.1;
                    std::thread::spawn(move || {
                        let r = crate::sampler::load(&path).map(|i| Arc::new(crate::native::InstDef::Sampler(Arc::new(i))));
                        let _ = tx.send((layer, id, r));
                    });
                }
            }
            _ => {
                let _ = self.tx.send(Cmd::Program { layer, bank: bp.0, prog: bp.1, inst: None });
            }
        }
    }

    /// (Re)scan sample instruments and add them and the chip voices to the sound list.
    fn add_native_presets(&mut self) {
        self.presets.retain(|p| p.bank < sounds::SAMPLE_BANK);
        let (v, paths) = sounds::native_presets(&self.inst_extra);
        self.presets.extend(v);
        self.inst_paths = paths.into_iter().collect();
    }

    fn step_preset(&mut self, layer: bool, dir: i32) {
        let list = self.filtered();
        if list.is_empty() {
            return;
        }
        let cur = if layer { self.s.layer } else { self.s.main };
        let pos = list.iter().position(|i| (self.presets[*i].bank, self.presets[*i].prog) == cur);
        let next = match pos {
            Some(p) => (p as i32 + dir).rem_euclid(list.len() as i32) as usize,
            None => 0,
        };
        let pr = &self.presets[list[next]];
        let bp = (pr.bank, pr.prog);
        self.set_preset(layer, bp);
    }

    fn range(&self) -> (u8, u8) {
        // in a game, zoom the keys to the notes you have to play (whole octaves, at least two)
        if let Some(g) = self.game.as_ref().filter(|_| self.game_mode) {
            let mine = g.chart.notes.iter().filter(|n| g.mask & (1 << n.ch) != 0 && n.ch != 9).map(|n| n.key);
            let (mut lo, mut hi) = (127u8, 0u8);
            for k in mine {
                lo = lo.min(k);
                hi = hi.max(k);
            }
            if lo <= hi {
                let lo = (lo / 12) * 12;
                let mut hi = (hi / 12) * 12 + 12;
                if hi - lo < 24 {
                    hi = lo + 24;
                }
                return (lo.min(103), hi.min(127));
            }
        }
        if let Some((lo, hi)) = self.inst_range {
            return ((lo / 12) * 12, ((hi / 12) * 12 + 12).min(127));
        }
        let size = self.s.kb_size.clamp(12, 88);
        let lo = self.s.kb_lo.min(127 - size + 1);
        (lo, lo + size - 1)
    }

    fn set_kb_size(&mut self, size: u8) {
        let lo = KB_SIZES.iter().find(|(s, _)| *s == size).map(|(_, l)| *l).unwrap_or(21);
        self.s.kb_size = size;
        self.s.kb_lo = lo;
    }

    /// Slide the on-screen keyboard by octaves so `key` is visible (follows the Oct buttons).
    fn follow(&mut self, key: u8) {
        if !self.s.kb_follow || self.s.kb_size >= 88 {
            return;
        }
        let (mut lo, mut hi) = self.range();
        let size = self.s.kb_size;
        while key < lo && lo >= 12 {
            lo -= 12;
            hi -= 12;
        }
        while key > hi && hi + 12 <= 127 {
            lo += 12;
            hi += 12;
        }
        let _ = size;
        self.s.kb_lo = lo;
    }

    fn apply_controller(&mut self, ctx: &egui::Context) {
        let devs: Vec<String> = self.devices.lock().map(|d| d.iter().filter(|n| !n.starts_with('-')).cloned().collect()).unwrap_or_default();
        let ml3 = devs.iter().any(|d| {
            let l = d.to_lowercase().replace(' ', "");
            l.contains("minilab3") || l.contains("minilabmk3")
        });
        // which mapping: MiniLab 3 (its own, with the card), a ready-made one, or none
        let detected = devs.iter().find_map(|d| crate::controllers::detect(d));
        let (want_ml3, preset) = match self.s.controller {
            1 => (false, None),
            2 => (true, None),
            c if c >= 3 => (false, Some((c - 3) as usize).filter(|i| *i < crate::controllers::PRESETS.len())),
            _ => (ml3, if ml3 { None } else { detected }),
        };
        let key = format!("{want_ml3}{preset:?}{:?}", self.s.learned);
        if key != self.ctl_key {
            self.ctl_key = key;
            self.ml3_active = want_ml3;
            self.ctl_preset = preset;
            for a in self.p.cc_map.iter() {
                a.store(target::NONE, Relaxed);
            }
            if want_ml3 {
                for (cc, t) in MINILAB3_MAP.iter().chain(MINILAB3_DAW_MAP.iter()) {
                    self.p.cc_map[*cc as usize].store(*t, Relaxed);
                }
                for i in 0..8u8 {
                    self.p.cc_map[(102 + i) as usize].store(target::PAD0 + i, Relaxed);
                }
            }
            if let Some(i) = preset {
                for (cc, t) in crate::controllers::map(&crate::controllers::PRESETS[i]) {
                    self.p.cc_map[cc as usize].store(t, Relaxed);
                }
            }
            // what you taught it wins
            for (cc, t) in &self.s.learned {
                for a in self.p.cc_map.iter() {
                    if a.load(Relaxed) == *t {
                        a.store(target::NONE, Relaxed);
                    }
                }
                self.p.cc_map[*cc as usize].store(*t, Relaxed);
            }
        }
        // a knob was right-clicked: listen for the controller
        if let Some(label) = ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::new("learn_req"))) {
            if let Some(t) = crate::controllers::target_for_label(&label) {
                self.learning = Some(t);
                self.p.learn.store(true, Relaxed);
            }
        }
        if let Some(t) = self.learning {
            let mut cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            egui::Area::new(egui::Id::new("learn_banner")).anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 90.0)).order(egui::Order::Foreground).show(ctx, |ui| {
                egui::Frame::new().fill(YOURS).corner_radius(10.0).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("Turn the knob or fader on your controller that should work {}…", target::name(t))).size(15.0).strong().color(Color32::BLACK));
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
            });
            if cancel {
                self.learning = None;
                self.p.learn.store(false, Relaxed);
            }
        }
        // wind controllers
        let wind_dev = devs.iter().find(|d| {
            let l = d.to_lowercase();
            l.contains("ewi") || l.contains("aerophone") || ["ae-30", "ae-20", "ae-10", "ae-05", "ae-01", "ae-5"].iter().any(|m| l.contains(m))
        });
        self.wind_name = wind_dev.cloned().unwrap_or_default();
        let wind = match self.s.wind {
            1 => false,
            2 => true,
            _ => wind_dev.is_some(),
        };
        if wind != self.wind_active {
            self.wind_active = wind;
            self.p.wind_on.store(wind, Relaxed);
            if wind && wind_dev.is_some() && !self.s.wind_setup_done {
                // first time: a breath-friendly sound and the staff in view
                self.s.wind_setup_done = true;
                if self.s.main == (0, 0) {
                    self.set_preset(false, (0, 66)); // GM Tenor Sax
                }
                if self.s.view == 0 {
                    self.s.view = 2;
                }
            }
        }
        // first time we see a MiniLab 3: switch to its layout + 25 keys
        if ml3 && !self.ml3_seen {
            self.ml3_seen = true;
            if self.s.controller == 0 && !self.s.ml3_setup_done {
                self.s.ml3_setup_done = true;
                self.s.layout = 1;
                self.set_kb_size(25);
            }
        }
    }

    fn speller(&self) -> Speller {
        if self.scale_on {
            Speller::for_scale(self.s.scale_root, &SCALES[self.s.scale_idx.min(SCALES.len() - 1)])
        } else {
            Speller::default_sharps()
        }
    }

    fn scale_mask(&self) -> u16 {
        if !self.scale_on {
            return 0;
        }
        theory::scale_mask(ROOTS[self.s.scale_root].1, &SCALES[self.s.scale_idx.min(SCALES.len() - 1)])
    }

    fn rebuild_walk(&mut self) {
        let sc = &SCALES[self.s.scale_idx.min(SCALES.len() - 1)];
        let root = 60 + ROOTS[self.s.scale_root].1;
        let mut up: Vec<u8> = sc.steps.iter().map(|s| root + s).collect();
        up.push(root + 12);
        let mut seq = up.clone();
        seq.extend(up.iter().rev().skip(1));
        self.walk_seq = seq;
        self.walk_pos = 0;
        self.walk_laps = 0;
        let m = self.scale_mask();
        self.p.scale_mask.store(m, Relaxed);
    }

    fn send_note(&self, key: u8, on: bool) {
        let _ = self.tx.send(Cmd::Midi(if on { [0x90, key, 100] } else { [0x80, key, 0] }));
    }

    fn load_song_path(&mut self, path: &std::path::Path) {
        if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("abc")).unwrap_or(false) {
            match std::fs::read(path) {
                Ok(b) => {
                    let text = String::from_utf8_lossy(&b).to_string();
                    let tunes = crate::abc::split_tunes(&text);
                    if tunes.len() == 1 {
                        self.load_abc(&tunes[0].text);
                    } else if tunes.is_empty() {
                        self.song_err = Some("No tunes found in that ABC file.".into());
                    } else {
                        self.abc_file = tunes;
                        self.tune_tab = 2;
                        self.tunes_open = true;
                    }
                }
                Err(e) => self.song_err = Some(e.to_string()),
            }
            return;
        }
        if crate::score::is_score(path) {
            // MuseScore can take a few seconds to convert: do it in the background
            let (tx, rx) = crossbeam_channel::bounded(1);
            let p = path.to_path_buf();
            std::thread::spawn(move || {
                let _ = tx.send(crate::score::load(&p));
            });
            self.score_pending = Some((rx, path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
            self.song_err = None;
            return;
        }
        match song::load(path) {
            Ok(s) => self.set_song(Some(Arc::new(s)), 0),
            Err(e) => self.song_err = Some(e),
        }
    }

    /// Files chosen in "Add files…": zips unpack into the songs folder, other files are copied
    /// there; a single tune opens straight away.
    fn poll_pick(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.pick_rx else { return };
        let picked = match rx.try_recv() {
            Ok(v) => v,
            Err(crossbeam_channel::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
                return;
            }
            Err(_) => Vec::new(),
        };
        self.pick_rx = None;
        let dir = sounds::user_dir().join("songs");
        let _ = std::fs::create_dir_all(&dir);
        let mut tunes = Vec::new();
        for p in picked {
            if p.extension().map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false) {
                self.import_zip(&p);
            } else if let Some(name) = p.file_name() {
                let dest = dir.join(name);
                if dest != p && std::fs::copy(&p, &dest).is_ok() {
                    tunes.push(dest);
                } else {
                    tunes.push(p.clone());
                }
            }
        }
        self.song_files = sounds::find_songs();
        if tunes.len() == 1 {
            self.load_song_path(&tunes[0].clone());
        } else if !tunes.is_empty() {
            self.song_note = Some(format!("✓ Added {} tunes to My files", tunes.len()));
        }
    }

    /// Every start (and every few hours while open): is there a newer Noodle? And the window that shows it.
    fn update_window(&mut self, ctx: &egui::Context) {
        use crate::update::State;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let due = !self.update_this_run || now.saturating_sub(self.s.update_checked) > 6 * 3600;
        if self.s.check_updates && due && matches!(self.updater.get(), State::Idle | State::UpToDate | State::Failed(_)) {
            self.update_this_run = true;
            self.s.update_checked = now;
            self.updater.check(ctx.clone());
        }
        if !self.update_open {
            return;
        }
        let mut open = true;
        egui::Window::new("Update Noodle").open(&mut open).collapsible(false).resizable(true).default_size([520.0, 380.0]).show(ctx, |ui| {
            match self.updater.get() {
                State::Idle | State::Checking => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new());
                        ui.label("Looking for a new version…");
                    });
                }
                State::UpToDate => {
                    ui.label(RichText::new(format!("✓ You have the newest Noodle ({}).", crate::VERSION)).color(GOOD));
                }
                State::Available(r) => {
                    ui.label(RichText::new(format!("Noodle {} is out (you have {}).", r.version, crate::VERSION)).size(15.0).strong());
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        ui.label(RichText::new(if r.notes.trim().is_empty() { "No notes for this one." } else { r.notes.as_str() }).size(12.0));
                    });
                    ui.add_space(6.0);
                    let label = if cfg!(target_os = "macos") || r.asset.is_none() { "Open the download page" } else { "⬇ Update now" };
                    if ui.add(egui::Button::new(RichText::new(label).strong().color(Color32::BLACK)).fill(GOOD)).clicked() {
                        self.updater.install(r, ctx.clone());
                    }
                    if cfg!(target_os = "macos") {
                        ui.label(RichText::new("On a Mac: open the .dmg and drag Noodle onto Applications, replacing the old one.").size(11.5).color(text_dim()));
                    }
                }
                State::Installing(m) => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new());
                        ui.label(m);
                    });
                }
                State::Done(v) => {
                    ui.label(RichText::new(format!("✓ Noodle {v} is installed.")).color(GOOD));
                    if ui.add(egui::Button::new(RichText::new("↻ Restart Noodle now").strong().color(Color32::BLACK)).fill(GOOD)).clicked() {
                        crate::update::restart();
                    }
                }
                State::Failed(e) => {
                    ui.label(RichText::new(e).color(BAD));
                    if ui.button("Open the download page instead").clicked() {
                        crate::update::open_page();
                    }
                }
            }
        });
        if !open {
            self.update_open = false;
        }
    }

    /// A score being converted in the background has finished?
    fn poll_score(&mut self, ctx: &egui::Context) {
        let Some((rx, _)) = &self.score_pending else { return };
        match rx.try_recv() {
            Ok(Ok(s)) => {
                self.score_pending = None;
                self.set_song(Some(Arc::new(s)), 0);
                // a PDF leaves its MusicXML reading next to it: list it
                self.song_files = sounds::find_songs();
            }
            Ok(Err(e)) => {
                self.score_pending = None;
                self.song_err = Some(e);
            }
            Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
        }
    }

    /// Load one ABC tune: play it as a song and set the Scale (and so the drones) to its key.
    fn load_abc(&mut self, text: &str) {
        self.last_abc = Some(text.to_string());
        let opts = crate::abc::Opts { feel: self.s.abc_feel, backing: self.s.abc_backing, backing_prog: self.s.abc_backing_prog };
        let (b, pg) = if self.s.main.0 >= sounds::SAMPLE_BANK { (0, 0) } else { self.s.main };
        match crate::abc::to_song_opts(text, b, pg, opts) {
            Ok((song, info)) => {
                self.set_song(Some(Arc::new(song)), 0);
                self.scale_on = true;
                self.s.scale_idx = theory::scale_index(info.scale);
                if let Some(r) = ROOTS.iter().position(|r| r.1 == info.tonic) {
                    self.s.scale_root = r;
                }
                self.rebuild_walk();
                let m = self.scale_mask();
                self.p.scale_mask.store(m, Relaxed);
                self.tune_info = Some(info);
                // playing as an instrument with a range (pipes, whistle…): bring the tune into it
                if self.instrument_compass().is_some() {
                    self.fit_tune_octave();
                }
            }
            Err(e) => self.song_err = Some(e),
        }
    }

    fn set_song(&mut self, s: Option<Arc<Song>>, user: u16) {
        // load_abc sets this again right after for ABC tunes
        self.tune_info = None;
        self.song_err = None;
        self.song_user = user;
        self.p.song_user.store(user, Relaxed);
        let _ = self.tx.send(Cmd::LoadSong(s.clone()));
        self.song_base = s.clone();
        self.song_key = 0;
        self.song = s;
    }

    /// The range of the instrument you're playing as (the pipes, or Play as), if it has one.
    fn instrument_compass(&self) -> Option<(u8, u8)> {
        let chart = if self.s.drone_mode == 1 {
            crate::fingering::chart_for_pipe(self.s.pipe_idx)
        } else if let Some(n) = self.s.kb_inst.as_deref() {
            crate::fingering::CHARTS.iter().position(|c| c.name == n)
        } else {
            None
        };
        chart.map(|c| self.chart_range(c))
    }

    /// Shift the tune by whole octaves so the most of its melody falls in the instrument's range.
    fn fit_tune_octave(&mut self) {
        let (Some((lo, hi)), Some(base)) = (self.instrument_compass(), self.song_base.clone()) else { return };
        let ch = if base.channels & 1 != 0 { 0 } else { base.channels.trailing_zeros() as u8 };
        let keys: Vec<i32> = base.notes.iter().filter(|n| n.ch == ch).map(|n| n.key as i32).collect();
        if keys.is_empty() {
            return;
        }
        // the smallest move (whole octaves) that puts the tune's middle note in range with at
        // least half of it playable; notes still below come up the octave as players do
        let mut sorted = keys.clone();
        sorted.sort();
        let median = sorted[sorted.len() / 2];
        let semis = self.song_key.rem_euclid(12) - if self.song_key.rem_euclid(12) > 6 { 12 } else { 0 };
        let inside = |sh: i32| keys.iter().filter(|k| (lo as i32..=hi as i32).contains(&(*k + sh))).count();
        let mut cands: Vec<i32> = (-3..=3).map(|o| semis + o * 12).collect();
        cands.sort_by_key(|sh| (sh - semis).abs());
        let best = cands
            .iter()
            .copied()
            .find(|sh| (lo as i32..=hi as i32).contains(&(median + sh)) && inside(*sh) * 2 >= keys.len())
            .or_else(|| cands.iter().copied().max_by_key(|sh| inside(*sh)));
        if let Some(sh) = best {
            self.set_song_key(sh);
        }
    }

    /// Move the loaded song to another key (semitones from how it was written), keeping its place.
    fn set_song_key(&mut self, k: i32) {
        let Some(base) = self.song_base.clone() else { return };
        let k = k.clamp(-36, 36);
        let delta = k - self.song_key;
        if delta == 0 {
            return;
        }
        let mut s = (*base).clone();
        let mv = |key: u8| (key as i32 + k).clamp(0, 127) as u8;
        for e in s.evs.iter_mut() {
            if e.ch != 9 && (e.st == 0x90 || e.st == 0x80) {
                e.d1 = mv(e.d1);
            }
        }
        for n in s.notes.iter_mut() {
            if n.ch != 9 {
                n.key = mv(n.key);
            }
        }
        let pos = self.p.song_pos.get();
        let playing = self.p.song_playing.load(Relaxed);
        let s = Some(Arc::new(s));
        let _ = self.tx.send(Cmd::LoadSong(s.clone()));
        let _ = self.tx.send(Cmd::SongSeek(pos));
        if playing {
            let _ = self.tx.send(Cmd::SongPlay(true));
        }
        self.song = s;
        self.song_key = k;
        // the scale (and so the drones and walk) follows the tune
        if self.tune_info.is_some() {
            self.s.scale_root = (self.s.scale_root as i32 + delta).rem_euclid(12) as usize;
            self.rebuild_walk();
            let m = self.scale_mask();
            self.p.scale_mask.store(m, Relaxed);
        }
    }

    // ---------- event pump ----------
    fn pump(&mut self) {
        let now = now_s(&self.t0);
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                UiEvt::Note { key, vel, src, pos } => {
                    if vel > 0 && src == src::LIVE && self.trk.focus && self.s.play_view == 5 {
                        // a MIDI keyboard types into the tracker
                        self.trk_put_note(key);
                    }
                    if vel > 0 && src == src::LIVE {
                        let speed = self.p.song_speed.get() as f64;
                        if let Some(g) = self.game.as_mut() {
                            if self.p.song_playing.load(Relaxed) && !g.finished {
                                g.press(key, pos, speed, now);
                            }
                        }
                    }
                    let si = (src as usize).min(2);
                    self.held[si][key as usize] = vel;
                    if vel > 0 {
                        self.bars.push(Bar { key, src, vel, start: now, end: None });
                        if src == src::LIVE {
                            self.judge(key, now);
                            self.follow(key);
                            self.last_live = Some(key);
                        }
                    } else if let Some(b) = self.bars.iter_mut().rev().find(|b| b.key == key && b.src == src && b.end.is_none()) {
                        b.end = Some(now);
                    }
                }
                UiEvt::AllOff { src } => {
                    let si = (src as usize).min(2);
                    self.held[si] = [0; 128];
                    for b in self.bars.iter_mut().filter(|b| b.src == src && b.end.is_none()) {
                        b.end = Some(now);
                    }
                }
                UiEvt::Program { bank, prog } => self.s.main = (bank, prog),
                UiEvt::Trash(_) | UiEvt::TrashSong(_) => {} // dropped here, off the audio thread
                UiEvt::Cc { cc, val } => {
                    self.cc_vals[cc as usize] = val;
                    self.cc_seen[cc as usize] = now;
                    // learning a wind controller's bite or button: the first other control that moves
                    if let Some((role, t0)) = self.wind_learn {
                        let breath = self.p.breath_locked.load(Relaxed);
                        if now - t0 > 0.3 && !matches!(cc, 0 | 2 | 7 | 11 | 32 | 64 | 120..=127) && cc != breath && val > 8 {
                            let p = &self.p;
                            // one job per control
                            for a in [&p.wind_bite_cc, &p.wind_cut_cc, &p.wind_roll_cc] {
                                if a.load(Relaxed) == cc {
                                    a.store(0, Relaxed);
                                }
                            }
                            match role {
                                1 => p.wind_bite_cc.store(cc, Relaxed),
                                2 => p.wind_cut_cc.store(cc, Relaxed),
                                _ => p.wind_roll_cc.store(cc, Relaxed),
                            }
                            self.wind_learn = None;
                        }
                    }
                }
                UiEvt::Bend(v) => self.bend = v,
                UiEvt::OutOfRange(k) => self.wrong[k as usize] = now,
                UiEvt::Learned(cc) => {
                    if let Some(t) = self.learning.take() {
                        // one knob per job: drop older bindings of this CC or this target
                        self.s.learned.retain(|(c, tt)| *c != cc && *tt != t);
                        self.s.learned.push((cc, t));
                        self.ctl_key.clear();
                        self.song_note = Some(format!("✓ {} is on CC {cc}", target::name(t)));
                    }
                }
                UiEvt::Pad { note, vel } => {
                    if vel > 0 && (36..44).contains(&note) {
                        self.pad_hit[(note - 36) as usize] = now;
                    }
                }
                UiEvt::Browse(d) => self.step_preset(false, d as i32),
                UiEvt::Category(d) => {
                    let cur = self.category.map(|c| if c == 99 { -1 } else { c as i32 }).unwrap_or(-2);
                    let next = (cur + d as i32).clamp(-2, 15);
                    self.category = match next {
                        -2 => None,
                        -1 => Some(99),
                        n => Some(n as usize),
                    };
                }
            }
        }
        while let Ok((layer, id, res)) = self.inst_rx.try_recv() {
            self.loading = None;
            match res {
                Ok(inst) => {
                    self.inst_cache.insert(id, inst.clone());
                    // only apply if that's still the chosen sound
                    let cur = if layer { self.s.layer } else { self.s.main };
                    if cur == (sounds::SAMPLE_BANK, id) {
                        let _ = self.tx.send(Cmd::Program { layer, bank: 0, prog: 0, inst: Some(inst) });
                    }
                }
                Err(e) => self.load_err = Some(e),
            }
        }
        while let Ok(res) = self.load_rx.try_recv() {
            self.loading = None;
            match res {
                Ok(l) => {
                    self.presets = l.presets;
                    self.add_native_presets();
                    self.sf_current = Some(l.path.clone());
                    self.s.soundfont = Some(l.path.clone());
                    if !self.sf_paths.contains(&l.path) {
                        self.sf_paths.insert(0, l.path);
                    }
                    let _ = self.tx.send(Cmd::Synths(l.synths));
                    for (layer, bp) in [(false, self.s.main), (true, self.s.layer)] {
                        let ok = self.presets.iter().any(|p| (p.bank, p.prog) == bp);
                        let bp = if ok { bp } else { self.presets.iter().find(|p| p.bank < 128).map(|p| (p.bank, p.prog)).unwrap_or((0, 0)) };
                        if bp.0 >= sounds::SAMPLE_BANK {
                            // the SoundFont channel underneath still needs a program
                            let _ = self.tx.send(Cmd::Program { layer, bank: 0, prog: 0, inst: None });
                        }
                        self.set_preset(layer, bp);
                    }
                }
                Err(e) => self.load_err = Some(e),
            }
        }
        // forget old bars
        self.bars.retain(|b| b.end.map(|e| now - e < 30.0).unwrap_or(true));
    }

    fn judge(&mut self, key: u8, now: f64) {
        if !self.scale_on {
            return;
        }
        if self.walk && !self.walk_seq.is_empty() {
            let target = self.walk_seq[self.walk_pos];
            if key == target {
                self.right[key as usize] = now;
                self.walk_pos += 1;
                if self.walk_pos >= self.walk_seq.len() {
                    self.walk_pos = 0;
                    self.walk_laps += 1;
                }
            } else {
                self.wrong[key as usize] = now;
            }
        } else {
            let m = self.scale_mask();
            if m & (1 << (key % 12)) == 0 {
                self.wrong[key as usize] = now;
            } else {
                self.right[key as usize] = now;
            }
        }
    }

    fn keyboard_input(&mut self, ctx: &egui::Context) {
        if self.trk.focus && self.s.play_view == 5 && self.s.page == 0 {
            self.tracker_keys(ctx);
            return;
        }
        if self.acc_mode {
            self.acc_keys(ctx);
            return;
        }
        let focused = ctx.input(|i| i.focused);
        if !focused && !self.keys_down.is_empty() {
            for (_, k) in self.keys_down.drain() {
                let _ = self.tx.send(Cmd::Midi([0x80, k, 0]));
            }
        }
        if std::env::var("NOODLE_KEYDBG").is_ok() {
            let n = ctx.input(|i| i.events.iter().filter(|e| matches!(e, egui::Event::Key { .. })).count());
            if n > 0 {
                eprintln!("keys: {n} events, focused={focused}, wants_kb={}, focus_id={:?}", ctx.wants_keyboard_input(), ctx.memory(|m| m.focused()));
            }
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            let egui::Event::Key { key, pressed, repeat, modifiers, .. } = ev else { continue };
            if modifiers.ctrl || modifiers.command || modifiers.alt {
                continue;
            }
            if let Some((_, off)) = KEYMAP.iter().find(|(k, _)| *k == key) {
                if pressed && !repeat {
                    let note = ((self.s.kb_octave + 1) * 12 + *off as i32).clamp(0, 127) as u8;
                    self.keys_down.insert(key, note);
                    self.send_note(note, true);
                } else if !pressed {
                    if let Some(n) = self.keys_down.remove(&key) {
                        self.send_note(n, false);
                    }
                }
                continue;
            }
            if !pressed || repeat {
                continue;
            }
            match key {
                Key::Z => self.s.kb_octave = (self.s.kb_octave - 1).max(0),
                Key::X => self.s.kb_octave = (self.s.kb_octave + 1).min(8),
                Key::Space => {
                    let on = !self.p.drums_on.load(Relaxed);
                    self.p.drums_on.store(on, Relaxed);
                }
                Key::Escape => {
                    let _ = self.tx.send(Cmd::Panic);
                    let _ = self.tx.send(Cmd::LoopStop);
                    if self.game_mode {
                        // playing → menu → out of Game mode
                        if self.game.is_some() {
                            let _ = self.tx.send(Cmd::SongPlay(false));
                            self.game = None;
                        } else {
                            self.exit_game();
                        }
                    }
                }
                Key::ArrowLeft => self.step_preset(false, -1),
                Key::ArrowRight => self.step_preset(false, 1),
                Key::F1 => self.show_help = !self.show_help,
                Key::F2 => self.s.hide_modules = !self.s.hide_modules,
                Key::V => self.s.view = (self.s.view + 1) % 3,
                Key::F3 => self.s.theme = (self.s.theme + 1) % 3,
                _ => {}
            }
        }
    }

    fn autosave(&mut self, now: f64) {
        if now - self.last_save < 3.0 {
            return;
        }
        self.last_save = now;
        self.s.pull_from(&self.p);
        self.s.scale_on = self.scale_on;
        // Ocarina mode moves the computer keys up for its range: save the octave you had before
        let oct = self.s.kb_octave;
        if self.oc_mode {
            self.s.kb_octave = self.oc_prev_oct;
        }
        if let Ok(j) = serde_json::to_string(&self.s) {
            if j != self.saved_json {
                self.s.save();
                self.saved_json = j;
            }
        }
        self.s.kb_octave = oct;
    }

    // ---------- header ----------
    /// Specialty categories get their own look: (gradient from, gradient to, text).
    pub(super) fn family_style(f: usize) -> Option<(Color32, Color32, Color32)> {
        match f {
            16 => Some((Color32::from_rgb(0x4a, 0x2c, 0x17), Color32::from_rgb(0x9a, 0x62, 0x2c), Color32::from_rgb(0xff, 0xf1, 0xd6))), // Samples: walnut and brass
            17 => Some((Color32::from_rgb(0x0f, 0x38, 0x0f), Color32::from_rgb(0x30, 0x62, 0x30), Color32::from_rgb(0x9b, 0xbc, 0x0f))), // Chiptune: Game Boy screen
            18 => Some((Color32::from_rgb(0xff, 0x3e, 0xa5), Color32::from_rgb(0x9b, 0x5d, 0xe5), Color32::WHITE)), // Synthwave: neon pink → pastel purple
            19 => Some((Color32::from_rgb(0x00, 0x3c, 0xff), Color32::from_rgb(0x00, 0xe5, 0xff), Color32::from_rgb(0xff, 0xf2, 0x00))), // Eurodance: laser blue, yellow
            20 => Some((Color32::from_rgb(0xff, 0x00, 0x6e), Color32::from_rgb(0xff, 0xbe, 0x0b), Color32::WHITE)), // Italo disco: magenta → gold
            21 => Some((Color32::from_rgb(0x2a, 0xb3, 0xa3), Color32::from_rgb(0x6a, 0x2c, 0x22), Color32::WHITE)), // FM: DX7 teal → brown
            22 => Some((Color32::from_rgb(0xff, 0xd8, 0x00), Color32::from_rgb(0xe0, 0x1a, 0x8c), Color32::BLACK)), // 90s house: acid-smiley yellow → magenta
            _ => None,
        }
    }

    fn gradient(p: &egui::Painter, r: Rect, a: Color32, b: Color32) {
        let mut m = egui::Mesh::default();
        m.colored_vertex(r.left_top(), a);
        m.colored_vertex(r.right_top(), b);
        m.colored_vertex(r.right_bottom(), b);
        m.colored_vertex(r.left_bottom(), a);
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(m));
    }

    /// A sound row with its category's colours. Returns true when clicked.
    pub(super) fn styled_row(ui: &mut egui::Ui, label: &str, selected: bool, (a, b, txt): (Color32, Color32, Color32)) -> bool {
        let h = 22.0;
        let w = ui.available_width().max(200.0);
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
        let p = ui.painter_at(r);
        let dim = if resp.hovered() || selected { 1.0 } else { 0.78 };
        Self::gradient(&p, r.shrink2(Vec2::new(0.0, 1.0)), a.gamma_multiply(dim), b.gamma_multiply(dim));
        if selected {
            p.rect_stroke(r.shrink(1.0), 2.0, Stroke::new(2.0_f32, Color32::WHITE), StrokeKind::Inside);
        }
        p.text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(14.0), txt);
        resp.clicked()
    }

    /// The sound box: shows the sound; click opens the sound browser (a resizable window).
    fn preset_combo(&mut self, ui: &mut egui::Ui, layer: bool, width: f32) {
        let cur = if layer { self.s.layer } else { self.s.main };
        let name = self.preset_name(cur);
        let size = if layer { 14.0 } else { 19.0 };
        // the chosen sound wears its category's colour
        let cur_style = self.presets.iter().find(|p| (p.bank, p.prog) == cur).and_then(|p| Self::family_style(sounds::family(p)));
        let name_col = match cur_style {
            Some((a, _, _)) if !layer => a.lerp_to_gamma(Color32::WHITE, 0.15),
            _ => if layer { ARP } else { fg() },
        };
        let open = self.browser == Some(layer);
        let btn = egui::Button::new(RichText::new(format!("{name}  ▾")).size(size).strong().color(name_col)).selected(open).min_size(Vec2::new(width, 0.0)).truncate();
        if ui.add_sized(Vec2::new(width, size + 12.0), btn).on_hover_text("All sounds: search, browse, pick (the window resizes)").clicked() {
            self.browser = if open { None } else { Some(layer) };
            self.search_focused = false;
            self.sound_search.clear();
        }
    }

    /// The sound browser: search and every sound by family, in a window you can size.
    fn sound_browser(&mut self, ctx: &egui::Context) {
        let Some(layer) = self.browser else { return };
        let cur = if layer { self.s.layer } else { self.s.main };
        let list = self.filtered();
        let mut pick = None;
        let search_id = egui::Id::new(if layer { "layer_search" } else { "main_search" });
        let mut open = true;
        egui::Window::new(if layer { "Layer sound" } else { "Sounds" })
            .id(egui::Id::new("sound_browser"))
            .open(&mut open)
            .resizable(true)
            .collapsible(false)
            .default_size(Vec2::new(520.0, 640.0))
            .min_size(Vec2::new(300.0, 240.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                // the keys keep playing while the list is open (to hear each sound); click the box to search
                let te = egui::TextEdit::singleline(&mut self.sound_search).id(search_id).hint_text("🔍 Click here to search all sounds (the keys play while it's not)").desired_width(f32::INFINITY);
                let resp = ui.add(te);
                let q: Vec<String> = self.sound_search.to_lowercase().split_whitespace().map(|w| w.to_string()).collect();
                let list: Vec<usize> = if q.is_empty() {
                    list
                } else {
                    self.presets
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.bank < 128 || p.bank >= sounds::SAMPLE_BANK)
                        .filter(|(_, p)| {
                            let n = format!("{} {}", p.name.to_lowercase(), GM_FAMILIES.get(sounds::family(p)).copied().unwrap_or("").to_lowercase());
                            q.iter().all(|w| n.contains(w.as_str()))
                        })
                        .map(|(i, _)| i)
                        .collect()
                };
                if !q.is_empty() {
                    if list.is_empty() {
                        ui.label(RichText::new("Nothing called that. Get sounds has more recorded instruments.").size(11.5).color(text_dim()));
                    }
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if let Some(&i) = list.first() {
                            pick = Some((self.presets[i].bank, self.presets[i].prog));
                            self.browser = None;
                        }
                    }
                }
                let searching = !q.is_empty();
                let mut fam = usize::MAX;
                for i in list {
                    let pr = &self.presets[i];
                    let f = sounds::family(pr);
                    let style = Self::family_style(f);
                    if self.category.is_none() && !searching && f != fam && (pr.bank == 0 || style.is_some()) {
                        fam = f;
                        match style {
                            Some((a, b, txt)) => {
                                ui.add_space(4.0);
                                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(200.0), 18.0), Sense::hover());
                                let p = ui.painter_at(r);
                                Self::gradient(&p, r, a, b);
                                p.text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, GM_FAMILIES[f].to_uppercase(), FontId::proportional(11.5), txt);
                            }
                            None => {
                                ui.label(RichText::new(GM_FAMILIES[f]).size(11.0).color(text_dim()));
                            }
                        }
                    }
                    let fav = if self.s.favorites.contains(&(pr.bank, pr.prog)) { "★ " } else { "" };
                    let sel = (pr.bank, pr.prog) == cur;
                    let clicked = match style {
                        Some(st) => Self::styled_row(ui, &format!("{fav}{}", pr.name), sel, st),
                        None => {
                            let label = format!("{fav}{:03}  {}{}", pr.prog + 1, pr.name, if pr.bank > 0 { format!("  (bank {})", pr.bank) } else { String::new() });
                            ui.selectable_label(sel, label).clicked()
                        }
                    };
                    if clicked {
                        pick = Some((pr.bank, pr.prog));
                        self.browser = None;
                    }
                }

                });
            });
        if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.browser = None;
        }
        if self.browser.is_none() {
            self.search_focused = false;
            self.sound_search.clear();
        }
        if let Some(bp) = pick {
            self.browser = None;
            self.sound_search.clear();
            self.set_preset(layer, bp);
        }
    }

    /// 0 keyboard, 1 accordion, 2 game, 3 ocarina
    fn set_mode(&mut self, m: usize) {
        // nothing you were holding carries over into the next mode's waterfall
        let now = now_s(&self.t0);
        for b in self.bars.iter_mut().filter(|b| b.src == src::LIVE && b.end.is_none()) {
            b.end = Some(now);
        }
        self.held[0] = [0; 128];
        if self.acc_mode && m != 1 {
            self.exit_accordion();
        }
        if self.oc_mode && m != 3 {
            self.exit_ocarina();
        }
        if self.uil_mode && m != 4 {
            self.exit_uilleann();
        }
        if self.game_mode && m != 2 {
            self.exit_game();
        }
        match m {
            1 => self.enter_accordion(),
            3 => self.enter_ocarina(),
            4 => self.enter_uilleann(),
            2 if !self.game_mode => {
                self.game_mode = true;
                self.scale_on = true;
                self.rebuild_walk();
                if self.s.view == 1 {
                    self.s.view = 2;
                }
            }
            _ => {}
        }
    }

    /// A window that's the page itself this frame: pinned over the page's area, no title bar.
    fn dockable<'a>(&self, w: egui::Window<'a>, who: u8) -> egui::Window<'a> {
        match self.dock {
            Some((d, r)) if d == who => w
                .fixed_rect(r)
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .movable(false)
                .frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::symmetric(4, 4))),
            _ => w,
        }
    }

    fn docked(&self, who: u8) -> bool {
        matches!(self.dock, Some((d, _)) if d == who)
    }

    /// Go to a page. Leaving Learn's game puts the instrument you were playing back.
    fn set_page(&mut self, pg: u8) {
        if self.s.page == pg {
            return;
        }
        self.s.page = pg;
        let want = if pg == 2 && self.s.learn_tab == 0 { 2 } else { self.s.play_view as usize };
        let cur = if self.acc_mode { 1 } else if self.game_mode { 2 } else if self.oc_mode { 3 } else if self.uil_mode { 4 } else { 0 };
        if want != cur && (want == 2 || cur == 2 || pg == 0) {
            self.set_mode(want);
        }
    }

    /// The page tabs, and on Play the instrument it shows.
    fn page_tabs(&mut self, ui: &mut egui::Ui) {
        let mut want = self.s.page;
        egui::Frame::new().fill(card_bg()).corner_radius(8.0).inner_margin(egui::Margin::same(3)).show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (i, n, tip) in [
                (0u8, "Play", "Play your sound: on the keyboard, or as an accordion, ocarina or set of uilleann pipes"),
                (1, "Tunes", "Tunes and songs: the library, the score, Arrange"),
                (2, "Learn", "The game, ornaments and how they're played, fingering charts"),
                (3, "Setup", "Sounds to download, audio and MIDI, wind controllers"),
            ] {
                let on = self.s.page == i;
                let b = egui::Button::new(RichText::new(n).size(15.0).strong().color(if on { Color32::BLACK } else { fg() })).fill(if on { YOURS } else { Color32::TRANSPARENT }).min_size(Vec2::new(0.0, 28.0));
                if ui.add(b).on_hover_text(tip).clicked() {
                    want = i;
                }
            }
        }));
        if want != self.s.page {
            self.set_page(want);
        }
    }

    /// The effects as they stand: reverb, chorus, delay, repeats, filter, resonance, drive, delay time.
    fn fx_now(&self) -> [f32; 8] {
        let p = &self.p;
        [p.reverb.get(), p.chorus.get(), p.delay_mix.get(), p.delay_fb.get(), p.cutoff.get(), p.resonance.get(), p.drive.get(), p.delay_time.load(Relaxed) as f32]
    }

    fn fx_set(&self, f: [f32; 8]) {
        let p = &self.p;
        p.reverb.set(f[0]);
        p.chorus.set(f[1]);
        p.delay_mix.set(f[2]);
        p.delay_fb.set(f[3]);
        p.cutoff.set(f[4]);
        p.resonance.set(f[5]);
        p.drive.set(f[6]);
        p.delay_time.store(f[7] as u8, Relaxed);
    }

    /// The effects with nothing on: a little reverb, the filter open, no drive.
    const FX_CLEAN: [f32; 8] = [0.35, 0.0, 0.0, 0.35, 1.0, 0.1, 0.0, 3.0];

    /// Going between the Synth view and your instruments: each keeps its own effects.
    fn fx_switch(&mut self, to_synth: bool) {
        let now = self.fx_now();
        if to_synth {
            self.s.fx_trad = Some(now);
            self.fx_set(self.s.fx_synth.unwrap_or(now));
        } else {
            self.s.fx_synth = Some(now);
            self.fx_set(self.s.fx_trad.unwrap_or(Self::FX_CLEAN));
        }
    }

    /// Play's instrument views, under the header.
    fn play_tabs(&mut self, ui: &mut egui::Ui) {
        let cur = self.s.play_view;
        let mut pick = cur;
        egui::Frame::new().fill(card_bg()).corner_radius(8.0).inner_margin(egui::Margin::same(3)).show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (i, n, tip) in [
                (0u8, "🎹 Keyboard", "Play your sound from the keyboard, with drones, looper and fingerings"),
                (5, "🕹 Synth", "The fun stuff: drums, arpeggiator, filter and effects, retro and chip sounds"),
                (1, "Accordion", "Turn Noodle into a button accordion: Irish, Scottish, French, English diatonics, C-griff, B-griff, bayan, Finnish. Space is the bellows."),
                (3, "Ocarina", "A big 12-hole ocarina that shows which holes to cover for every note you play, and the next one in a song"),
                (4, "Uilleann", "A full set of uilleann pipes: chanter, drones and regulators, recorded or modelled, all in one place"),
            ] {
                let on = cur == i;
                let b = egui::Button::new(RichText::new(n).size(14.0).color(if on { Color32::BLACK } else { fg() })).fill(if on { LIVE } else { Color32::TRANSPARENT }).min_size(Vec2::new(0.0, 26.0));
                if ui.add(b).on_hover_text(tip).clicked() {
                    pick = i;
                }
            }
        }));
        if pick != cur {
            let is_synth = |b: i32| matches!(b, sounds::SYNTH_BANK | sounds::EURO_BANK | sounds::ITALO_BANK | sounds::HOUSE_BANK | sounds::CHIP_BANK | sounds::FM_BANK);
            if pick == 5 {
                // into the Synth view: your synth sound (a Synthwave one the first time); the
                // instrument you had is kept for when you go back
                if !is_synth(self.s.main.0) {
                    self.s.trad_main = Some(self.s.main);
                    let want = self.s.synth_main.unwrap_or((sounds::SYNTH_BANK, 0));
                    self.set_preset(false, want);
                }
            } else if cur == 5 && is_synth(self.s.main.0) {
                self.s.synth_main = Some(self.s.main);
                if let Some(t) = self.s.trad_main.take() {
                    self.set_preset(false, t);
                }
            }
            if (pick == 5) != (cur == 5) {
                self.fx_switch(pick == 5);
            }
            self.s.play_view = pick;
            self.set_mode(pick as usize);
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        // the rows on the left; the status (MIDI, audio, level, theme, help, panels) in the top
        // right corner, which was empty
        let cw = self.hdr_right_w.max(120.0) + 12.0;
        if ui.available_width() < cw + 770.0 {
            // a narrow window: the status gets its own line along the top, right-aligned
            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), ui.spacing().interact_size.y + 4.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.header_status(ui);
                let used = ui.min_rect().width();
                if (used - self.hdr_right_w).abs() > 1.0 && used < ui.available_width() + used - 1.0 {
                    self.hdr_right_w = used.min(700.0);
                }
            });
            self.header_rows(ui);
            return;
        }
        // the status, pinned to the top-right corner
        let top = ui.cursor().min;
        let total = ui.available_width();
        let h = ui.spacing().interact_size.y + 6.0;
        let rr = Rect::from_min_size(Pos2::new(top.x + total - cw, top.y), Vec2::new(cw, h));
        let mut right = ui.new_child(egui::UiBuilder::new().max_rect(rr).layout(egui::Layout::right_to_left(egui::Align::Center)));
        self.header_status(&mut right);
        let used = right.min_rect().width();
        if (used - self.hdr_right_w).abs() > 1.0 {
            self.hdr_right_w = used;
            ui.ctx().request_repaint();
        }
        // the rows, in the rest of the width
        ui.allocate_ui_with_layout(Vec2::new(total - cw, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_max_width(total - cw);
            self.header_rows(ui);
        });
    }

    fn header_rows(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("NOODLE").size(24.0).strong().color(LIVE));
            // the version, and the update when there is one: right by the name, never off the edge
            match self.updater.get() {
                crate::update::State::Available(r) => {
                    if ui.add(egui::Button::new(RichText::new(format!("⬆ Update to {}", r.version)).strong().color(Color32::BLACK)).fill(GOOD)).on_hover_text("A new Noodle is out: see what's new and update").clicked() {
                        self.update_open = true;
                    }
                }
                crate::update::State::Done(v) => {
                    if ui.add(egui::Button::new(RichText::new(format!("↻ Restart into {v}")).strong().color(Color32::BLACK)).fill(GOOD)).clicked() {
                        crate::update::restart();
                    }
                }
                crate::update::State::Installing(_) => {
                    ui.add(egui::Spinner::new());
                }
                _ => {
                    if ui.add(egui::Button::new(RichText::new(format!("v{}", crate::VERSION)).size(11.0).color(text_dim())).frame(false)).on_hover_text("Check for a newer Noodle").clicked() {
                        self.updater.check(ui.ctx().clone());
                        self.update_open = true;
                    }
                }
            }
            ui.add_space(8.0);
            self.page_tabs(ui);
            if self.s.page == 0 {
                // Play's instruments, right beside it, so they're where the old mode tabs were
                ui.add_space(4.0);
                self.play_tabs(ui);
            }
        });
        ui.horizontal_wrapped(|ui| {
            // the sound: ◀ name ▶ ☆ family, kept together
            ui.horizontal(|ui| {
            if ui.add(egui::Button::new(RichText::new("◀").size(18.0))).on_hover_text("Previous sound (←)").clicked() {
                self.step_preset(false, -1);
            }
            self.preset_combo(ui, false, 300.0);
            // a recorded version of this General MIDI sound exists: offer it right here
            if self.s.main.0 < sounds::SAMPLE_BANK {
                if let Some(pk) = crate::packs::better_for_gm(self.s.main.1) {
                    if crate::packs::installed(pk) {
                        let b = egui::Button::new(RichText::new(format!("★ Use recorded {}", pk.name.split(" (").next().unwrap_or(pk.name).to_lowercase())).color(Color32::BLACK)).fill(GOOD);
                        if ui.add(b).on_hover_text(pk.credit).clicked() {
                            let bp = (sounds::SAMPLE_BANK, sounds::inst_id(&crate::packs::installed_path(pk)));
                            if !self.presets.iter().any(|p| (p.bank, p.prog) == bp) {
                                self.add_native_presets();
                            }
                            self.set_preset(false, bp);
                        }
                    } else {
                        match self.dl.status(pk.name) {
                            Some(crate::packs::Status::Working(n, t)) => {
                                ui.add(egui::ProgressBar::new(n as f32 / t.max(1) as f32).desired_width(110.0).text("recording…"));
                            }
                            _ => {
                                let b = egui::Button::new(RichText::new("⬇ Get the real recording").color(Color32::BLACK)).fill(YOURS);
                                if ui.add(b).on_hover_text(format!("{} — a free recorded instrument ({}). The General MIDI sound you're hearing is a cheap stand-in.", pk.name, pk.credit)).clicked() {
                                    self.dl.start(*pk, ui.ctx().clone());
                                }
                            }
                        }
                    }
                }
            }
            if ui.add(egui::Button::new(RichText::new("▶").size(18.0))).on_hover_text("Next sound (→)").clicked() {
                self.step_preset(false, 1);
            }
            let cur = self.s.main;
            let is_fav = self.s.favorites.contains(&cur);
            if ui
                .add(egui::Button::new(RichText::new(if is_fav { "★" } else { "☆" }).size(18.0).color(if is_fav { YOURS } else { text_dim() })).frame(false))
                .on_hover_text("Favourite this sound")
                .clicked()
            {
                if is_fav {
                    self.s.favorites.retain(|f| *f != cur);
                } else {
                    self.s.favorites.push(cur);
                }
            }
            let cat = match self.category {
                None => "All sounds".to_string(),
                Some(99) => "★ Favourites".to_string(),
                Some(f) => GM_FAMILIES[f].to_string(),
            };
            let cat_col = self.category.and_then(Self::family_style).map(|s| s.0.lerp_to_gamma(Color32::WHITE, 0.15)).unwrap_or(fg());
            egui::ComboBox::from_id_salt("cat").selected_text(RichText::new(cat).color(cat_col)).width(130.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.category, None, "All sounds");
                ui.selectable_value(&mut self.category, Some(99), "★ Favourites");
                ui.separator();
                for (i, f) in GM_FAMILIES.iter().enumerate() {
                    match Self::family_style(i) {
                        Some(st) => {
                            if i == 16 {
                                ui.separator();
                            }
                            if Self::styled_row(ui, f, self.category == Some(i), st) {
                                self.category = Some(i);
                            }
                        }
                        None => {
                            ui.selectable_value(&mut self.category, Some(i), *f);
                        }
                    }
                }
            });
            });
            ui.separator();
            let mut mode = self.p.mode.load(Relaxed);
            for (i, n) in ["Single", "Layer", "Split"].iter().enumerate() {
                if ui.selectable_label(mode == i as u8, RichText::new(*n).size(14.0)).on_hover_text(match i {
                    0 => "One sound across the keyboard",
                    1 => "Two sounds stacked on every key",
                    _ => "Second sound below the split point",
                }).clicked() {
                    mode = i as u8;
                }
            }
            self.p.mode.store(mode, Relaxed);
            if mode > 0 {
                if ui.small_button("◀").clicked() {
                    self.step_preset(true, -1);
                }
                self.preset_combo(ui, true, 200.0);
                if ui.small_button("▶").clicked() {
                    self.step_preset(true, 1);
                }
                let mut lv = self.p.layer_vol.get();
                if ui.add(egui::Slider::new(&mut lv, 0.0..=1.0).show_value(false)).on_hover_text("Second sound volume").changed() {
                    self.p.layer_vol.set(lv);
                }
                if mode == 2 {
                    let mut sp = self.p.split.load(Relaxed) as i32;
                    ui.label(RichText::new("split").color(text_dim()));
                    if ui
                        .add(egui::DragValue::new(&mut sp).range(24..=96).custom_formatter(|v, _| theory::note_name_oct(v as u8)))
                        .on_hover_text("Notes below this go to the second sound")
                        .changed()
                    {
                        self.p.split.store(sp as u8, Relaxed);
                    }
                }
            }
            ui.separator();
            let mut tr = self.p.transpose.load(Relaxed);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Transpose").color(text_dim()));
                if ui.small_button("−8va").clicked() {
                    tr -= 12;
                }
                if ui.small_button("−").clicked() {
                    tr -= 1;
                }
                ui.label(RichText::new(format!("{:+}", tr)).strong().monospace());
                if ui.small_button("+").clicked() {
                    tr += 1;
                }
                if ui.small_button("+8va").clicked() {
                    tr += 12;
                }
            });
            self.p.transpose.store(tr.clamp(-36, 36), Relaxed);
            ui.separator();
            ui.label(RichText::new("Tempo").color(text_dim()));
            let mut bpm = self.p.bpm.get();
            if ui.add(egui::DragValue::new(&mut bpm).range(40.0..=260.0).speed(0.4).fixed_decimals(0).suffix(" bpm")).changed() {
                self.p.bpm.set(bpm);
            }
            if ui.button("Tap").on_hover_text("Tap 3+ times").clicked() {
                self.tap_tempo();
            }
            // metronome: light blinks on the beat (brighter on the bar)
            let on = self.p.metro_on.load(Relaxed);
            let beat = self.p.beat.get();
            let beats = self.p.metro_beats.load(Relaxed).max(1) as i64;
            let frac = beat.fract() as f32;
            let first = (beat.floor() as i64).rem_euclid(beats) == 0;
            let (r, resp) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::click());
            let glow = if on { (1.0 - frac * 3.0).max(0.0) } else { 0.0 };
            ui.painter().circle_filled(r.center(), 5.5, gray(55));
            if glow > 0.0 {
                ui.painter().circle_filled(r.center(), 5.5, if first { LIVE } else { GOOD }.gamma_multiply(glow));
            }
            if resp.clicked() {
                self.p.metro_on.store(!on, Relaxed);
            }
            if ui.selectable_label(on, RichText::new("Metronome").size(12.5)).on_hover_text("Click on every beat (higher on the first beat of the bar)").clicked() {
                self.p.metro_on.store(!on, Relaxed);
            }
            if on {
                let mut b = self.s.metro_beats;
                egui::ComboBox::from_id_salt("metro_beats").selected_text(format!("{b}/4")).width(44.0).show_ui(ui, |ui| {
                    for n in [2u8, 3, 4, 5, 6, 7, 9, 12] {
                        ui.selectable_value(&mut b, n, format!("{n}/4"));
                    }
                });
                if b != self.s.metro_beats {
                    self.s.metro_beats = b;
                    self.p.metro_beats.store(b, Relaxed);
                }
                let mut v = self.s.metro_vol * 100.0;
                if ui.add(egui::DragValue::new(&mut v).range(0.0..=100.0).speed(1.0).suffix("%")).on_hover_text("Click volume").changed() {
                    self.s.metro_vol = v / 100.0;
                    self.p.metro_vol.set(self.s.metro_vol);
                }
            }
            ui.separator();
            if ui.add(egui::Button::new(RichText::new("🎷 Get sounds").strong().color(Color32::BLACK)).fill(YOURS).corner_radius(8.0)).on_hover_text("Free, real-instrument sample libraries: flutes, recorders, whistles' cousins, bagpipe, brass, strings, harps…").clicked() {
                self.packs_open = !self.packs_open;
            }

        });
    }

    fn header_status(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("▦ Panels", |ui| {
            ui.checkbox(&mut self.s.show_loop, "Looper");
            ui.checkbox(&mut self.s.show_drums, "Drums");
            ui.checkbox(&mut self.s.show_arp, "Arpeggiator");
            ui.checkbox(&mut self.s.show_xy, "XY pad");
            ui.checkbox(&mut self.s.show_tracker, "Tracker");
            if ui.checkbox(&mut self.s.show_drone, "Drone · bagpipes · shruti · harmonium").changed() && !self.s.show_drone {
                // nothing keeps sounding from a hidden panel
                self.s.drone_mode = 0;
                self.p.drone_on.store(false, Relaxed);
                self.p.pipe_mode.store(false, Relaxed);
            }
            ui.separator();
            ui.label(RichText::new("Fingering").size(11.0).color(text_dim()));
            ui.radio_value(&mut self.s.fing_mode, 0, "Auto: when the sound has a fingering");
            ui.radio_value(&mut self.s.fing_mode, 1, "Always");
            ui.radio_value(&mut self.s.fing_mode, 2, "Off");
            ui.separator();
            ui.checkbox(&mut self.s.hide_modules, "Hide all panels (F2)");
            ui.separator();
            ui.label(RichText::new(format!("Noodle {}", crate::VERSION)).size(11.0).color(text_dim()));
            ui.checkbox(&mut self.s.check_updates, "Check for updates when Noodle starts");
            if ui.button("Check for updates now").clicked() {
                self.updater.check(ui.ctx().clone());
                self.update_open = true;
            }
        });
        if ui.button("?").on_hover_text("Keys & shortcuts (F1)").clicked() {
            self.show_help = !self.show_help;
        }
        let (icon, tip) = match self.s.theme {
            1 => ("☀", "Light mode — click for follow-system"),
            2 => ("◐", "Following your system theme — click for dark"),
            _ => ("🌙", "Dark mode — click for light"),
        };
        if ui.button(icon).on_hover_text(format!("{tip}  (F3)")).clicked() {
            self.s.theme = (self.s.theme + 1) % 3;
        }
        // output level: shows whether Noodle itself is hitting its limiter
        let pk = self.p.out_peak.get();
        self.p.out_peak.set(0.0);
        let now = now_s(&self.t0);
        self.meter = (self.meter * 0.9).max(pk);
        if pk >= 0.85 {
            self.meter_hot = now;
        }
        let (mr, _) = ui.allocate_exact_size(Vec2::new(54.0, 12.0), Sense::hover());
        let hot = now - self.meter_hot < 2.0;
        let pnt = ui.painter();
        pnt.rect_filled(mr, 3.0, gray(35));
        let w = (self.meter / 1.0).clamp(0.0, 1.0) * mr.width();
        let col = if self.meter >= 0.85 { BAD } else if self.meter >= 0.5 { YOURS } else { GOOD };
        pnt.rect_filled(Rect::from_min_size(mr.min, Vec2::new(w, mr.height())), 3.0, col);
        pnt.line_segment([Pos2::new(mr.left() + mr.width() * 0.85, mr.top()), Pos2::new(mr.left() + mr.width() * 0.85, mr.bottom())], Stroke::new(1.0, Color32::WHITE));
        if hot {
            pnt.rect_stroke(mr, 3.0, Stroke::new(2.0, BAD), StrokeKind::Outside);
        }
        ui.interact(mr, ui.id().with("outmeter"), Sense::hover()).on_hover_text("Noodle's output level. Green and yellow are normal. Red = louder than the ceiling, so the limiter is turning it down (cleanly; the outline stays lit for 2 s). Distortion while this is green or yellow is happening after Noodle: the interface or the speakers.");
        let cpu = self.p.cpu.get();
        ui.label(RichText::new(format!("DSP {:.0}%", cpu * 100.0)).size(11.0).color(if cpu > 0.7 { BAD } else { text_dim() }));
        let ok = self.p.audio_ok.load(Relaxed);
        let frames = self.p.audio_frames.load(Relaxed);
        let sr = self.p.sample_rate.load(Relaxed).max(1);
        let ms = frames as f32 * 1000.0 / sr as f32;
        let label = match (&self.audio_info, ok) {
            (Ok(a), true) => RichText::new(format!("🔊 {a} · {ms:.1} ms ▾")).size(11.0).color(if ms > 12.0 { YOURS } else { text_dim() }),
            (Ok(_), false) => RichText::new("🔇 Audio stalled ▾").size(11.0).color(BAD),
            (Err(_), _) => RichText::new("🔇 No audio output ▾").size(11.0).color(BAD),
        };
        let mut pick = None;
        ui.menu_button(label, |ui| {
            ui.label(RichText::new("Latency (buffer size)").strong());
            ui.label(RichText::new("System = use the buffer your sound system already runs; never changes your sound card's setup (best with Mbox Control & other apps). Smaller numbers feel tighter but change the buffer for every app and can crackle.").size(11.0).color(text_dim()));
            if ui.selectable_label(self.s.latency == 0, "System (recommended)").clicked() {
                pick = Some(0);
                ui.close();
            }
            for f in [32u32, 64, 128, 256, 512, 1024] {
                let txt = format!("{f} samples  ≈ {:.1} ms", f as f32 * 1000.0 / sr as f32);
                if ui.selectable_label(self.s.latency == f, txt).clicked() {
                    pick = Some(f);
                    ui.close();
                }
            }
            ui.separator();
            match &self.audio_info {
                Ok(a) => ui.label(RichText::new(format!("Device: {a}\nSound card asks for {frames} samples at a time.")).size(11.0).color(text_dim())),
                Err(e) => ui.label(RichText::new(e).size(11.0).color(BAD)),
            };
            if ui.button("↻ Reconnect audio").clicked() {
                pick = Some(self.s.latency);
                ui.close();
            }
        });
        if let Some(f) = pick {
            self.restart_audio(f);
        }
        let all = self.devices.lock().map(|d| d.clone()).unwrap_or_default();
        let on: Vec<String> = all.iter().filter(|n| !n.starts_with('-')).cloned().collect();
        let label = if on.is_empty() {
            RichText::new("○ No MIDI keyboard yet ▾").size(12.0).color(text_dim())
        } else {
            RichText::new(format!("● {} ▾", on.join(", "))).size(12.0).color(GOOD)
        };
        let mut toggled = None;
        ui.menu_button(label, |ui| {
            ui.label(RichText::new("MIDI inputs (untick to ignore)").size(11.0).color(text_dim()));
            if all.is_empty() {
                ui.label("Nothing plugged in yet.");
            }
            for n in &all {
                let name = n.trim_start_matches('-').to_string();
                let mut enabled = !n.starts_with('-');
                if ui.checkbox(&mut enabled, &name).changed() {
                    toggled = Some((name, enabled));
                }
            }
            ui.separator();
            ui.label(RichText::new("MIDI out").size(11.0).color(text_dim()));
            let mut out = self.s.midi_out;
            if ui.checkbox(&mut out, "Send what I play to other apps").on_hover_text("Everything you play in Noodle (MIDI keyboard, computer keys, accordion buttons) goes out of a MIDI port called \"Noodle\". In MuseScore: Preferences → I/O → MIDI input: Noodle, then press N and play to enter notes.").changed() {
                self.s.midi_out = out;
                self.p.midi_out.store(out, Relaxed);
            }
            let st = self.midi_out_status.lock().map(|s| s.clone()).unwrap_or_default();
            if self.s.midi_out && !st.is_empty() {
                ui.label(RichText::new(st).size(11.0).color(text_dim()));
            }
        });
        if let Some((name, enabled)) = toggled {
            self.s.midi_off.retain(|x| *x != name);
            if !enabled {
                self.s.midi_off.push(name);
            }
            if let Ok(mut b) = self.blocked.lock() {
                *b = self.s.midi_off.clone();
            }
        }
    }

    // ---------- module cards ----------
    fn rack_device(&mut self, ui: &mut egui::Ui, id: u8) {
        match id {
            9 => self.synth_device(ui),
            0 => self.fx_card(ui),
            1 => self.wind_card(ui),
            2 => self.loop_card(ui),
            3 => self.drum_card(ui),
            6 => self.xy_card(ui),
            7 => self.tracker_card(ui),
            _ => self.arp_card(ui),
        }
    }

    /// The Synth view's rack: the synth across the top, then the smaller devices side by side
    /// in pairs (half-rack units), so nothing sits in a wide empty plate.
    fn rack_body(&mut self, ui: &mut egui::Ui, ids: Vec<u8>, full: f32) {
        let gap = 6.0;
        let half = (full - gap) / 2.0;
        // a bigger rack: text and buttons grow with the knobs
        let k = KNOB_SCALE.with(|k| k.get());
        let fk = k.powf(0.8);
        let st = ui.style_mut();
        for f in st.text_styles.values_mut() {
            f.size *= fk;
        }
        st.spacing.interact_size *= fk;
        st.spacing.button_padding *= fk;
        st.spacing.item_spacing.x *= fk;
        self.rack_device(ui, 9);
        if full < 900.0 {
            for id in ids {
                self.rack_device(ui, id);
            }
            return;
        }
        // devices go in pairs; one that didn't fit in half the width last time it was tried
        // gets the full width (and the next one with it) until the window is wide enough
        let need = |ui: &egui::Ui, id: u8| ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::new(("rack_need", id)))).unwrap_or(0.0);
        let mut rows: Vec<Vec<u8>> = Vec::new();
        let mut i = 0;
        while i < ids.len() {
            let a = ids[i];
            let b = ids.get(i + 1).copied();
            if need(ui, a) > half + 1.0 || b.is_some_and(|b| need(ui, b) > half + 1.0) {
                rows.push(vec![a]);
                i += 1;
            } else {
                rows.push(ids[i..(i + 2).min(ids.len())].to_vec());
                i += 2;
            }
        }
        for (i, pair) in rows.iter().enumerate() {
            if pair.len() == 1 && need(ui, pair[0]) > half + 1.0 {
                self.rack_device(ui, pair[0]);
                ui.add_space(3.0);
                continue;
            }
            // both halves of a row as tall as the taller one (its height from the last frame)
            let hid = egui::Id::new(("rack_row_h", i));
            let row_h = ui.ctx().data(|d| d.get_temp::<f32>(hid)).unwrap_or(0.0);
            let mut nat: f32 = 0.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for id in pair {
                    ui.allocate_ui_with_layout(Vec2::new(half, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(half);
                        RACK_MIN_H.with(|h| h.set(row_h));
                        self.rack_device(ui, *id);
                        RACK_MIN_H.with(|h| h.set(0.0));
                        let w = ui.min_rect().width();
                        let nid = egui::Id::new(("rack_need", *id));
                        if ui.ctx().data(|d| d.get_temp::<f32>(nid)) != Some(w) {
                            ui.ctx().data_mut(|d| d.insert_temp(nid, w));
                            if w > half + 1.0 {
                                ui.ctx().request_repaint();
                            }
                        }
                        nat = nat.max(RACK_NAT_H.with(|h| h.get()));
                    });
                }
            });
            if (nat - row_h).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(hid, nat));
                ui.ctx().request_repaint();
            }
            ui.add_space(3.0);
        }
    }

    fn modules(&mut self, ui: &mut egui::Ui) {
        // the cards in order; each row takes as many as fit the window (widths from the last
        // frame), so a narrow window gets a second row instead of cards running off the edge
        let mut ids: Vec<u8> = vec![0];
        if self.wind_active {
            ids.push(1);
        }
        // trad up front: drums and the arpeggiator live on the Synth view, drones on the Keyboard one
        let synth = self.s.play_view == 5;
        // on the Synth view the XY pad pairs with the effects, drums with the arpeggiator
        for (on, id) in [(self.s.show_xy && synth, 6u8), (self.s.show_drums && synth, 3), (self.s.show_arp && synth, 4), (self.s.show_tracker && synth, 7), (self.s.show_loop, 2), (self.s.show_drone && !synth, 5)] {
            if on {
                ids.push(id);
            }
        }
        if synth {
            // the Synth view: a rack, one device above the other — the synth itself on top
            RACK.with(|r| r.set(true));
            ui.spacing_mut().item_spacing.y = 3.0;
            // like a studio rack: the synth across the top, then the smaller devices side by
            // side in pairs (half-rack units), so nothing sits in a wide empty plate
            let avail = ui.available_width();
            let full = avail.min(2100.0);
            // the knobs grow with the window, so a big screen gets a big rack, not a small
            // one floating in empty space
            // the scale is what fills the window's height, found over a few frames (capped by
            // the width, so nothing runs off the side)
            let avail_h = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::new("rack_avail_h"))).unwrap_or(800.0);
            let kid = egui::Id::new("rack_k");
            let kw = (full / 850.0).clamp(1.0, 2.0);
            let k = ui.ctx().data(|d| d.get_temp::<f32>(kid)).unwrap_or(1.0).clamp(1.0, kw);
            KNOB_SCALE.with(|c| c.set(k));
            let pad = ((avail - full) / 2.0).max(0.0);
            let used = ui
                .horizontal_top(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(full);
                        self.rack_body(ui, ids, full);
                    })
                    .response
                    .rect
                    .height()
                })
                .inner;
            KNOB_SCALE.with(|c| c.set(1.0));
            let ratio = avail_h * 0.97 / used.max(50.0);
            let nk = (k * ratio.powf(0.6)).clamp(1.0, kw);
            if (ratio - 1.0).abs() > 0.04 && (nk - k).abs() > 0.01 {
                ui.ctx().data_mut(|d| d.insert_temp(kid, nk));
                ui.ctx().request_repaint();
            }
            RACK.with(|r| r.set(false));
            return;
        }
        let gap = ui.spacing().item_spacing.x;
        let avail = ui.available_width();
        let mut rows: Vec<Vec<u8>> = vec![Vec::new()];
        let mut x = 0.0;
        for id in ids {
            let w = self.card_w[id as usize].max(120.0);
            if x > 0.0 && x + w > avail {
                rows.push(Vec::new());
                x = 0.0;
            }
            rows.last_mut().unwrap().push(id);
            x += w + gap;
        }
        for row in rows {
            ui.horizontal_top(|ui| {
                for id in row {
                    let x0 = ui.cursor().min.x;
                    match id {
                        0 if self.s.layout == 1 => self.minilab_card(ui),
                        0 => self.fx_card(ui),
                        1 => self.wind_card(ui),
                        2 => self.loop_card(ui),
                        3 => self.drum_card(ui),
                        4 => self.arp_card(ui),
                        _ => self.drone_card(ui),
                    }
                    let w = ui.cursor().min.x - x0 - gap;
                    if w > 10.0 && (w - self.card_w[id as usize]).abs() > 1.0 {
                        self.card_w[id as usize] = w;
                        ui.ctx().request_repaint();
                    }
                }
            });
        }
    }

    fn fx_card(&mut self, ui: &mut egui::Ui) {
        let p = self.p.clone();
        let patch = self.preset_name(self.s.main);
        card(ui, if rack() { "EFFECTS" } else { "SOUND" }, 262.0, |ui| {
            let _ = &patch;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let mut v = p.reverb.get();
                if knob(ui, "Reverb", &mut v, 0.35, GOOD, pct) {
                    p.reverb.set(v)
                }
                let mut v = p.chorus.get();
                if knob(ui, "Chorus", &mut v, 0.0, GOOD, pct) {
                    p.chorus.set(v)
                }
                let mut v = p.delay_mix.get();
                if knob(ui, "Delay", &mut v, 0.0, ARP, pct) {
                    p.delay_mix.set(v)
                }
                let mut v = p.delay_fb.get();
                if knob(ui, "Repeats", &mut v, 0.35, ARP, pct) {
                    p.delay_fb.set(v)
                }
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let mut v = p.cutoff.get();
                if knob(ui, "Filter", &mut v, 1.0, LIVE, |v| if v > 0.995 { "open".into() } else { format!("{:.0} Hz", 40.0 * 500f32.powf(v)) }) {
                    p.cutoff.set(v)
                }
                let mut v = p.resonance.get();
                if knob(ui, "Reso", &mut v, 0.1, LIVE, pct) {
                    p.resonance.set(v)
                }
                let mut v = p.drive.get();
                if knob(ui, "Drive", &mut v, 0.0, BAD, pct) {
                    p.drive.set(v)
                }
                let mut v = p.master.get();
                if knob(ui, "Volume", &mut v, 0.8, fg(), pct) {
                    p.master.set(v)
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Delay time").size(11.0).color(text_dim()));
                let mut dt = p.delay_time.load(Relaxed) as usize;
                for (i, (n, _)) in DELAY_TIMES.iter().enumerate() {
                    if ui.selectable_label(dt == i, RichText::new(*n).size(11.0)).clicked() {
                        dt = i;
                    }
                }
                p.delay_time.store(dt as u8, Relaxed);
            });
            if ui.button("↺ Clean").on_hover_text("Effects off: a little reverb, the filter open, no drive, no delay").clicked() {
                self.fx_set(Self::FX_CLEAN);
            }
            ui.label(RichText::new(if self.s.play_view == 5 { "The Synth view's own effects: your instruments keep theirs." } else { "Your instruments' effects: the Synth view keeps its own." }).size(10.5).color(text_dim()));
        });
    }

    /// Controller-shaped panel laid out like the MiniLab 3's top surface so every
    /// knob, fader, pad and strip sits where it is on the hardware.
    fn minilab_card(&mut self, ui: &mut egui::Ui) {
        let p = self.p.clone();
        let now = now_s(&self.t0);
        let mapped = self.ml3_active;
        let last = (0..128usize).max_by(|a, b| self.cc_seen[*a].partial_cmp(&self.cc_seen[*b]).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0);
        let heard = if self.cc_seen[last] > 0.0 {
            let t = p.cc_map[last].load(Relaxed);
            let to = if t == target::NONE { "not mapped".to_string() } else { format!("→ {}", target::name(t)) };
            format!("  ·  last knob: CC {} = {} {}", last, self.cc_vals[last], to)
        } else {
            "  ·  no knob/fader messages received yet".to_string()
        };
        let title_s = if mapped { format!("MINILAB 3  ·  mapped 1:1{heard}") } else { format!("MINILAB 3 LAYOUT  ·  not detected (Controller: MiniLab 3 to force){heard}") };
        let title = title_s.as_str();
        let cur_name = self.preset_name(self.s.main);
        let cat = match self.category {
            None => "All sounds".to_string(),
            Some(99) => "Favourites".to_string(),
            Some(f) => GM_FAMILIES[f].to_string(),
        };
        let mut browse = 0i32;
        let mut pad_press: Option<(u8, bool)> = None;
        card_h(ui, title, 610.0, 196.0, |ui| {
            let (area, _) = ui.allocate_exact_size(Vec2::new(610.0, 176.0), Sense::hover());
            let o = area.min;
            let painter = ui.painter().clone();
            let hot = |cc: u8| {
                let daw = MINILAB3_MAP.iter().position(|(c, _)| *c == cc).map(|i| MINILAB3_DAW_MAP[i].0);
                now - self.cc_seen[cc as usize] < 0.5 || daw.is_some_and(|d| now - self.cc_seen[d as usize] < 0.5)
            };
            // --- left column: shift/hold, oct, touch strips
            let btn = |r: Rect, label: &str, lit: bool| {
                painter.rect_filled(r, 4.0, if lit { fg() } else { card_hi() });
                painter.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(10.5), if lit { Color32::BLACK } else { text_dim() });
            };
            btn(Rect::from_min_size(o + Vec2::new(0.0, 0.0), Vec2::new(40.0, 18.0)), "Shift", hot(9) && self.cc_vals[9] > 0);
            btn(Rect::from_min_size(o + Vec2::new(46.0, 0.0), Vec2::new(40.0, 18.0)), "Hold", false);
            btn(Rect::from_min_size(o + Vec2::new(0.0, 24.0), Vec2::new(40.0, 18.0)), "Oct −", false);
            btn(Rect::from_min_size(o + Vec2::new(46.0, 24.0), Vec2::new(40.0, 18.0)), "Oct +", false);
            let strip_l = Rect::from_min_size(o + Vec2::new(6.0, 50.0), Vec2::new(28.0, 120.0));
            let strip_r = Rect::from_min_size(o + Vec2::new(52.0, 50.0), Vec2::new(28.0, 120.0));
            for r in [strip_l, strip_r] {
                painter.rect_filled(r, 5.0, gray(38));
            }
            let by = strip_l.center().y - (self.bend as f32 / 8192.0) * (strip_l.height() / 2.0 - 6.0);
            painter.rect_filled(Rect::from_center_size(Pos2::new(strip_l.center().x, by), Vec2::new(24.0, 6.0)), 2.0, if self.bend != 0 { LIVE } else { gray(140) });
            let mv = self.cc_vals[1] as f32 / 127.0;
            painter.rect_filled(Rect::from_min_max(Pos2::new(strip_r.left(), strip_r.bottom() - mv * strip_r.height()), strip_r.max), 5.0, ARP.gamma_multiply(0.8));
            painter.text(strip_l.center_bottom() + Vec2::new(0.0, -8.0), Align2::CENTER_CENTER, "bend", FontId::proportional(9.5), text_dim());
            painter.text(strip_r.center_bottom() + Vec2::new(0.0, -8.0), Align2::CENTER_CENTER, "mod", FontId::proportional(9.5), fg());
            // --- display + main encoder
            let disp = Rect::from_min_size(o + Vec2::new(98.0, 0.0), Vec2::new(84.0, 118.0));
            painter.rect_filled(disp, 6.0, Color32::from_rgb(8, 9, 11));
            let screen = Rect::from_min_size(disp.min + Vec2::new(6.0, 6.0), Vec2::new(72.0, 46.0));
            painter.rect_filled(screen, 3.0, Color32::from_rgb(18, 22, 28));
            let (mut l1, mut l2) = (String::new(), String::new());
            for w in cur_name.split_whitespace() {
                if l2.is_empty() && l1.chars().count() + w.chars().count() < 12 {
                    if !l1.is_empty() {
                        l1.push(' ');
                    }
                    l1.push_str(w);
                } else {
                    if !l2.is_empty() {
                        l2.push(' ');
                    }
                    l2.push_str(w);
                }
            }
            let l2: String = l2.chars().take(13).collect();
            let (l1, l2) = (l1.as_str(), l2.as_str());
            painter.text(screen.min + Vec2::new(4.0, 4.0), Align2::LEFT_TOP, cat.chars().take(12).collect::<String>(), FontId::proportional(8.5), text_dim());
            painter.text(screen.min + Vec2::new(4.0, 17.0), Align2::LEFT_TOP, l1.trim(), FontId::proportional(11.0), Color32::WHITE);
            painter.text(screen.min + Vec2::new(4.0, 30.0), Align2::LEFT_TOP, l2.trim(), FontId::proportional(11.0), Color32::WHITE);
            let enc_c = Pos2::new(disp.center().x, disp.bottom() - 32.0);
            let enc_r = Rect::from_center_size(enc_c, Vec2::splat(44.0));
            let enc = ui.interact(enc_r, ui.id().with("ml3enc"), Sense::click_and_drag());
            painter.circle_filled(enc_c, 18.0, if hot(114) || hot(112) || enc.hovered() { gray(70) } else { gray(40) });
            painter.circle_stroke(enc_c, 18.0, Stroke::new(1.0_f32, gray(90)));
            if enc.dragged() {
                let d = enc.drag_delta();
                let acc = ui.data_mut(|m| {
                    let a = m.get_temp_mut_or_default::<f32>(ui.id().with("ml3acc"));
                    *a += d.x - d.y;
                    let steps = (*a / 24.0).trunc();
                    *a -= steps * 24.0;
                    steps as i32
                });
                browse += acc;
            }
            let sc = if enc.hovered() { ui.input(|i| i.raw_scroll_delta.y) } else { 0.0 };
            if sc.abs() > 0.5 {
                browse += if sc > 0.0 { -1 } else { 1 };
            }
            enc.on_hover_text("Main encoder: browse sounds (Shift + turn on the hardware = category)");
            // --- 8 knobs, 2 rows of 4
            for (i, cc) in ML3_KNOBS.iter().enumerate() {
                let t = p.cc_map[*cc as usize].load(Relaxed);
                let t = if t == target::NONE { MINILAB3_MAP[i].1 } else { t };
                let x = 192.0 + (i % 4) as f32 * 58.0;
                let y = (i / 4) as f32 * 60.0;
                let r = Rect::from_min_size(o + Vec2::new(x, y), Vec2::new(56.0, 62.0));
                if hot(*cc) {
                    painter.circle_filled(r.center_top() + Vec2::new(0.0, 24.0), 23.0, LIVE.gamma_multiply(0.25));
                }
                ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                    let mut v = tget(&p, t);
                    let col = match t {
                        target::FILTER | target::RESO => LIVE,
                        target::DRIVE => BAD,
                        target::DELAY | target::REPEATS | target::ARP_GATE => ARP,
                        _ => GOOD,
                    };
                    if knob(ui, target::name(t), &mut v, tget(&Params::new(), t), col, pct) {
                        tset(&p, t, v);
                    }
                });
            }
            // --- 4 faders
            for (i, cc) in ML3_FADERS.iter().enumerate() {
                let t = MINILAB3_MAP[8 + i].1;
                let r = Rect::from_min_size(o + Vec2::new(434.0 + i as f32 * 42.0, 0.0), Vec2::new(36.0, 120.0));
                ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                    let mut v = tget(&p, t);
                    if fader(ui, target::name(t), &mut v, GOOD, hot(*cc)) {
                        tset(&p, t, v);
                    }
                });
            }
            // --- 8 pads under the knobs/faders
            for i in 0..8usize {
                let r = Rect::from_min_size(o + Vec2::new(98.0 + i as f32 * 63.0, 128.0), Vec2::new(55.0, 44.0));
                let resp = ui.interact(r, ui.id().with(("ml3pad", i)), Sense::click_and_drag());
                let age = (now - self.pad_hit[i]) as f32;
                let glow = (1.0 - age / 0.35).clamp(0.0, 1.0);
                painter.rect_filled(r, 6.0, Color32::from_rgb(14, 15, 18));
                painter.rect_stroke(r, 6.0, Stroke::new(2.0 + 2.0 * glow, YOURS.gamma_multiply(0.35 + 0.65 * glow)), StrokeKind::Inside);
                if glow > 0.0 {
                    painter.rect_filled(r.shrink(3.0), 5.0, YOURS.gamma_multiply(0.5 * glow));
                }
                painter.text(r.center_bottom() + Vec2::new(0.0, -8.0), Align2::CENTER_CENTER, format!("{}", i + 1), FontId::proportional(10.0), text_dim());
                if resp.drag_started() || resp.is_pointer_button_down_on() && !resp.dragged() && resp.clicked() {
                    pad_press = Some((i as u8, true));
                }
                if resp.drag_stopped() {
                    pad_press = Some((i as u8, false));
                }
                resp.on_hover_text("Pad: drum hit (pads send notes on channel 10)");
            }
        });
        if browse != 0 {
            self.step_preset(false, browse.signum());
        }
        if let Some((i, on)) = pad_press {
            let note = 36 + i;
            let _ = self.tx.send(Cmd::Midi(if on { [0x99, note, 110] } else { [0x89, note, 0] }));
        }
    }

    fn select_pipe(&mut self, i: usize) {
        let pp = &crate::pipes::PIPES[i.min(crate::pipes::PIPES.len() - 1)];
        self.s.pipe_idx = i;
        self.s.pipe_closed = false;
        if let Some(c) = crate::fingering::chart_for_pipe(i) {
            self.s.fing_idx = c;
        }
        self.s.pipe_drones = pp.drones.iter().map(|d| d.2).collect();

        self.scale_on = true;
        self.s.scale_idx = theory::scale_index(pp.scale);
        self.s.scale_root = ROOTS.iter().position(|r| r.1 == pp.tonic % 12).unwrap_or(9);
        self.rebuild_walk();
    }

    fn set_drone_mode(&mut self, m: u8) {
        self.pipe_auto = false;
        if self.s.drone_mode == 1 && m != 1 {
            let _ = self.tx.send(Cmd::Panic); // leaving bagpipes: make sure the chanter stops
        }
        self.s.drone_mode = m;
        match m {
            1 => {
                let i = self.s.pipe_idx;
                self.select_pipe(i);
                self.drone_running = true;
            }
            2 => self.drone_running = true,
            3 => {
                self.set_preset(false, (0, 20)); // GM Reed Organ ≈ harmonium
                self.scale_on = true;
                self.rebuild_walk();
            }
            _ => self.drone_running = false,
        }
    }

    /// Push the drone/pipe/harmonium state to the engine every frame (cheap atomics).
    fn apply_drones(&mut self) {
        let p = &self.p;
        let mode = self.s.drone_mode;
        let root_pc = ROOTS[self.s.scale_root].1 as i32;
        let mut cents = [i32::MIN; 13];
        let mut tone = 3u8;
        match mode {
            1 => {
                let pp = &crate::pipes::PIPES[self.s.pipe_idx.min(crate::pipes::PIPES.len() - 1)];
                // tonic follows the Scale key, staying in the pipe's register
                let base = pp.tonic as i32;
                let mut tonic = base - base.rem_euclid(12) + root_pc;
                if tonic - base > 6 {
                    tonic -= 12;
                } else if base - tonic > 6 {
                    tonic += 12;
                }
                p.pipe_tonic.store(tonic.clamp(0, 127) as u8, Relaxed);
                for (i, d) in pp.drones.iter().enumerate().take(4) {
                    if i < 4 && self.s.pipe_drones.get(i).copied().unwrap_or(d.2) {
                        cents[i] = (tonic + d.0 as i32) * 100 + self.s.pipe_tune;
                    }
                }
                tone = pp.tone;
            }
            2 => {
                let sa = if self.s.shruti_low { 48 } else { 60 } + root_pc;
                for semi in 0..=12 {
                    if self.s.shruti_switches & (1 << semi) != 0 {
                        cents[semi] = (sa + semi as i32) * 100;
                    }
                }
            }
            3 => {
                // harmonium drone stops: Sa, Pa, Ma, Sa'
                let sa = 48 + root_pc;
                for (bit, semi) in [(3u8, 0i32), (4, 7), (5, 5), (6, 12)] {
                    if self.s.harm_stops & (1 << bit) != 0 {
                        cents[semi as usize] = (sa + semi) * 100;
                    }
                }
            }
            _ => {}
        }
        self.sync_recorded_regs();
        let mut rec = self.drone_rec_on();
        // a recording stretched more than a couple of semitones (the Scale key moved the pipes
        // far from the set's own key) sounds wrong: modelled drones take that key instead
        if rec > 0 && cents[0] != i32::MIN && (cents[0] as f64 - self.dloop_native).abs() > 250.0 {
            rec = 0;
        }
        // a sample set with its own drones (the FreePats pipe): they play from the set, below its chanter
        let own = mode == 1 && matches!(self.s.pipe_idx, 9 | 10) && self.p.pipe_rec.load(Relaxed);
        let mut want: Vec<(u8, u8)> = Vec::new();
        if own && self.drone_running {
            let vel = (self.s.drone_level.clamp(0.0, 1.0) * 100.0).round().max(1.0) as u8;
            for c in cents.iter().filter(|c| **c != i32::MIN) {
                let mut k = ((*c as f32) / 100.0).round() as i32;
                while k >= 60 {
                    k -= 12; // the set's drones live below its chanter (G2/G3 recordings)
                }
                let k = k.clamp(36, 59) as u8;
                if !want.iter().any(|x| x.0 == k) {
                    want.push((k, vel));
                }
            }
        }
        if own {
            cents = [i32::MIN; 13];
        }
        self.sync_set_drones(want);
        let p = &self.p;
        if rec > 0 && mode == 1 {
            // one recording of the whole set: it sounds at the tenor's pitch, the others ride along
            p.drone_rec_cents.store(cents[0], Relaxed);
            // the drones it holds go quiet as models; any extra one (the smallpipes' fifth) stays modelled
            for c in cents.iter_mut().take(rec) {
                *c = i32::MIN;
            }
        } else {
            p.drone_rec_cents.store(i32::MIN, Relaxed);
        }
        for i in 0..13 {
            p.drone_cents[i].store(cents[i], Relaxed);
        }
        p.chanter_voice.store(self.s.pipe_idx.min(crate::pipes::CHANTERS.len() - 1) as u8, Relaxed);
        p.chanter_level.set(self.s.chanter_level);
        p.harm_octaves.store(self.s.harm_stops & 0b111, Relaxed);
        if mode == 3 {
            self.drone_running = self.s.harm_stops & 0b111_1000 != 0;
        }
        p.drone_tone.store(tone, Relaxed);
        p.drone_level.set(self.s.drone_level);
        p.drone_bass.set(self.s.drone_bass);
        p.drone_strike.store(self.s.drone_strike, Relaxed);
        p.drone_on.store(self.drone_running && mode != 0, Relaxed);
        // in accordion mode the drones sound on their own: no chanter, no harmonium chords
        p.pipe_mode.store(mode == 1 && !self.acc_mode, Relaxed);
        p.pipe_just.store(self.s.pipe_just, Relaxed);
        p.pipe_tune.store(self.s.pipe_tune, Relaxed);
        p.pipe_continuous.store(self.s.pipe_cont, Relaxed);
        p.pipe_closed.store(self.s.pipe_closed || self.s.pipe_idx == 4, Relaxed);
        p.regs_on.store(self.s.regs_on && self.s.drone_mode == 1 && self.s.pipe_idx == 3, Relaxed);
        // the low keys only turn into regulators when you ask, and only with the window open
        p.regs_keys.store(self.s.regs_low_keys && self.regs_open, Relaxed);
        p.regs_pads.store(self.uil_mode, Relaxed);
        // the tune's melody on your sound
        let mine = match (&self.song, self.s.tune_mine) {
            (Some(song), true) if !song.own_sound => {
                // channel 1 holds the melody in tunes (chords go on 2); otherwise the busiest non-drum part
                let mel = if song.channels & 1 != 0 {
                    Some(0)
                } else {
                    (0..16usize).filter(|c| *c != 9 && song.channels & (1 << c) != 0).max_by_key(|c| (song.notes_per_ch[*c], std::cmp::Reverse(*c)))
                };
                mel.map(|c| 1u16 << c).unwrap_or(0)
            }
            _ => 0,
        };
        p.song_mine.store(mine, Relaxed);
        self.orn_mine = mine;
        p.reg_level.set(self.s.reg_level);
        p.chord_on.store(mode == 3 && !self.acc_mode, Relaxed);
        p.chord_kind.store(self.s.chord_kind, Relaxed);
    }

    fn drone_card(&mut self, ui: &mut egui::Ui) {
        let title = match self.s.drone_mode {
            1 => "DRONE · BAGPIPES",
            2 => "DRONE · SHRUTI BOX",
            3 => "DRONE · HARMONIUM",
            _ => "DRONE",
        };
        card(ui, title, 300.0, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for (i, n) in ["Off", "Bagpipes", "Shruti", "Harmonium"].iter().enumerate() {
                    if ui.selectable_label(self.s.drone_mode == i as u8, RichText::new(*n).size(12.5)).clicked() && self.s.drone_mode != i as u8 {
                        self.set_drone_mode(i as u8);
                    }
                }
            });
            let key = ROOTS[self.s.scale_root].0;
            match self.s.drone_mode {
                0 => {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Bagpipes: drones + a just-tuned chanter that never drops out.\nShruti: Sa–Pa drones to sing with.\nHarmonium: one key = the right chord in your Scale key.").size(11.5).color(text_dim()));
                }
                1 => {
                    let pp = &crate::pipes::PIPES[self.s.pipe_idx.min(crate::pipes::PIPES.len() - 1)];
                    let tonic = self.p.pipe_tonic.load(Relaxed);
                    if self.s.pipe_drones.len() != pp.drones.len() {
                        self.s.pipe_drones = pp.drones.iter().map(|d| d.2).collect();

                    }
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(200.0);
                            if ui.button(RichText::new(format!("{} ▾", pp.name)).strong()).on_hover_text("Choose a bagpipe").clicked() {
                                self.pipe_picker = true;
                            }
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                                for (i, d) in pp.drones.iter().enumerate() {
                                    let on = self.s.pipe_drones[i];
                                    let nn = theory::note_name_oct((tonic as i32 + d.0 as i32).clamp(0, 127) as u8);
                                    let txt = RichText::new(format!("{} {}", d.1, nn)).size(11.0).color(if on { Color32::BLACK } else { fg() });
                                    if ui.add(egui::Button::new(txt).fill(if on { GOOD } else { card_hi() }).corner_radius(9.0)).on_hover_text("Drone on/off").clicked() {
                                        self.s.pipe_drones[i] = !on;
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Sound").size(11.5).color(text_dim()));
                                let pi = self.s.pipe_idx;
                                self.pipe_sound_tag(ui, pi);
                            });
                            // chanter: recorded or modelled (pipes that have a recording)
                            let pi = self.s.pipe_idx;
                            if let Some(pk) = Self::rec_pack(pi) {
                                let have = crate::packs::installed(&pk);
                                let busy = matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)));
                                let picked = self.s.pipe_sounds.iter().any(|x| x.0 == pi);
                                let rec = self.rec_wanted(pi) && have && !picked;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    ui.label(RichText::new("Chanter").size(11.5).color(text_dim()));
                                    let lab = if busy { "⬇ Recorded…" } else if have { "Recorded" } else { "⬇ Recorded" };
                                    if ui.selectable_label(rec, lab).on_hover_text(pk.credit).clicked() {
                                        self.set_rec_wanted(pi, true);
                                        self.s.pipe_sounds.retain(|x| x.0 != pi);
                                        if !have && !busy {
                                            self.dl.start(pk, ui.ctx().clone());
                                        }
                                    }
                                    if ui.selectable_label(!rec && !picked, "Modelled").on_hover_text("Synthesised from measurements of real chanters").clicked() {
                                        self.set_rec_wanted(pi, false);
                                        self.s.pipe_sounds.retain(|x| x.0 != pi);
                                    }
                                });
                            }
                            if let Some((pk, n)) = Self::drone_pack(self.s.pipe_idx) {
                                // drones: recorded or modelled
                                let have = crate::packs::installed(&pk);
                                let busy = matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    ui.label(RichText::new("Drones").size(11.5).color(text_dim()));
                                    let pi = self.s.pipe_idx;
                                    let rec = self.drones_rec_wanted(pi) && have;
                                    let lab = if busy { "⬇ Recorded…" } else if have { "Recorded" } else { "⬇ Recorded" };
                                    if ui.selectable_label(rec, lab).on_hover_text(format!("{} — the drones in one recording, so they go on and off together", pk.credit)).clicked() {
                                        self.set_drones_rec_wanted(pi, true);
                                        if !have && !busy {
                                            self.dl.start(pk, ui.ctx().clone());
                                        }
                                    }
                                    if ui.selectable_label(!rec, "Modelled").on_hover_text("Synthesised drones: each one on and off on its own").clicked() {
                                        self.set_drones_rec_wanted(pi, false);
                                    }
                                });
                                if self.drones_rec_wanted(self.s.pipe_idx) && have && !self.s.pipe_drones.iter().take(n).all(|x| *x) {
                                    ui.label(RichText::new("Recorded drones play together — turn those drones on, or this plays modelled ones").size(10.5).color(text_dim()));
                                }
                            }
                            if let Some(st) = Self::orn_style(self.s.pipe_idx) {
                                let (lab, tip) = match st {
                                    crate::ornament::Style::Irish => ("Ornaments: Irish", "Tunes played on these pipes (Hear it) get a piper's ornaments: cuts, taps, rolls, crans. The score stays plain."),
                                    crate::ornament::Style::Highland => ("Ornaments: Highland", "Tunes played on these pipes (Hear it) get gracenotes, doublings, grips, taorluaths, throws and birls. The score stays plain."),
                                    crate::ornament::Style::Klezmer => ("Ornaments: klezmer", "Krekhts, dreydlekh and glitshn"),
                                };
                                ui.checkbox(&mut self.s.pipe_orn, lab).on_hover_text(tip);
                            }
                            ui.checkbox(&mut self.s.pipe_just, "Just tuning").on_hover_text("Chanter notes tuned pure against the drones (5-limit just intonation) instead of piano tuning");
                            ui.checkbox(&mut self.s.pipe_cont, "Never stops").on_hover_text("Chanter keeps sounding with all fingers up, like real pipes. STOP or Esc silences it. (With a wind controller your breath decides.)");
                        });
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(78.0, 92.0), Sense::click());
                        ui.painter().rect_filled(r, 8.0, deep());
                        crate::pipe_art::draw(ui.painter(), r.shrink(4.0), self.s.pipe_idx);
                        if resp.on_hover_text(pp.note).clicked() {
                            self.pipe_picker = true;
                        }
                    });
                }
                2 => {
                    ui.horizontal(|ui| {
                        let mut preset = None;
                        egui::ComboBox::from_id_salt("shruti").selected_text("Presets").width(96.0).show_ui(ui, |ui| {
                            for (i, (n, _)) in crate::pipes::SHRUTI.iter().enumerate() {
                                if ui.selectable_label(false, *n).clicked() {
                                    preset = Some(i);
                                }
                            }
                        });
                        if let Some(i) = preset {
                            self.s.shruti_switches = crate::pipes::SHRUTI[i].1.iter().fold(0u16, |m, r| m | (1 << *r));
                        }
                        ui.label(RichText::new(format!("Sa = {key}")).strong().color(GOOD)).on_hover_text("Follows the Scale key");
                        ui.selectable_value(&mut self.s.shruti_low, true, "Low");
                        ui.selectable_value(&mut self.s.shruti_low, false, "Mid");
                        let lab = if self.s.sargam { "Sa Re" } else { "C D" };
                        ui.toggle_value(&mut self.s.sargam, lab).on_hover_text("Lever labels: sargam or note names");
                    });
                    let labels: [String; 13] = std::array::from_fn(|semi| {
                        if self.s.sargam {
                            ["Sa", "re", "Re", "ga", "Ga", "Ma", "Ma'", "Pa", "dha", "Dha", "ni", "Ni", "Sa'"][semi].to_string()
                        } else {
                            self.speller().name(((ROOTS[self.s.scale_root].1 as usize + semi) % 12) as u8)
                        }
                    });
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(280.0, 104.0), Sense::click());
                    let rects = crate::pipe_art::shruti_lever_rects(r);
                    let hover = resp.hover_pos().and_then(|pos| rects.iter().position(|lr| lr.expand(3.0).contains(pos)));
                    crate::pipe_art::draw_shruti(ui.painter(), r, self.s.shruti_switches, &labels, hover, fg());
                    if resp.clicked() {
                        if let Some(i) = hover {
                            self.s.shruti_switches ^= 1 << crate::pipe_art::SHRUTI_LEVERS[i];
                            self.drone_running = true;
                        }
                    }
                    resp.on_hover_text("Flip a lever to open that reed");
                }
                _ => {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        for (i, n) in crate::pipes::CHORD_TYPES.iter().enumerate() {
                            if ui.selectable_label(self.s.chord_kind == i as u8, RichText::new(*n).size(11.5)).clicked() {
                                self.s.chord_kind = i as u8;
                            }
                        }
                    });
                    let mut lit = [false; 128];
                    for src_h in &self.held {
                        for (k, v) in src_h.iter().enumerate() {
                            if *v > 0 {
                                lit[k] = true;
                            }
                        }
                    }
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(280.0, 104.0), Sense::click());
                    let rects = crate::pipe_art::harmonium_stop_rects(r);
                    let hover = resp.hover_pos().and_then(|pos| rects.iter().position(|sr| sr.contains(pos)));
                    crate::pipe_art::draw_harmonium(ui.painter(), r, self.s.harm_stops, &lit, hover, fg());
                    if resp.clicked() {
                        if let Some(i) = hover {
                            self.s.harm_stops ^= 1 << i;
                        }
                    }
                    resp.on_hover_text("Pull a stop: Bass / Male / Female reeds, or Sa / Pa / Ma / Sa' drones");
                }
            }
            if self.s.drone_mode != 0 {
                ui.horizontal(|ui| {
                    let mut lv = self.s.drone_level;
                    if knob(ui, "Drones", &mut lv, 0.6, GOOD, pct) {
                        self.s.drone_level = lv;
                    }
                    if self.s.drone_mode == 1 {
                        let mut cl = self.s.chanter_level;
                        if knob(ui, "Chanter", &mut cl, 0.7, LIVE, pct) {
                            self.s.chanter_level = cl;
                        }
                        if self.s.pipe_idx == 3 {
                            // the regulators' own volume (same as the Level in the Regulators window)
                            let mut rl = self.s.reg_level;
                            if knob(ui, "Regulators", &mut rl, 0.6, ARP, pct) {
                                self.s.reg_level = rl;
                            }
                        }
                        let mut t = (self.s.pipe_tune as f32 + 100.0) / 200.0;
                        if knob(ui, "Tune", &mut t, 0.5, LIVE, |v| format!("{:+.0} ¢", v * 200.0 - 100.0)) {
                            self.s.pipe_tune = (t * 200.0 - 100.0).round() as i32;
                        }
                    }
                    if self.s.drone_mode != 3 {
                        let on = self.drone_running;
                        let lbl = match (on, self.s.drone_mode) {
                            (false, 1) => "▶ STRIKE IN",
                            (false, _) => "▶ START",
                            (true, _) => "■ STOP",
                        };
                        if big_toggle(ui, on, lbl, GOOD, Vec2::new(110.0, 30.0)).on_hover_text("Drones on / off").clicked() {
                            self.drone_running = !on;
                            if on {
                                let _ = self.tx.send(Cmd::Panic); // also silences the chanter
                            }
                        }
                    }
                    if self.s.drone_mode == 1 && self.s.pipe_idx == 3 {
                        if ui
                            .add(egui::Button::new(RichText::new("🎛 Regulators").strong()).selected(self.regs_open))
                            .on_hover_text("The uilleann regulators: tenor, baritone and bass, struck with the wrist")
                            .clicked()
                        {
                            self.regs_open = !self.regs_open;
                        }
                    }
                });
            }
        });
    }

    /// What note comes next: walk target, next game note, or next note of your part in a song.
    fn next_target(&self) -> Option<u8> {
        if self.scale_on && self.walk {
            return self.walk_seq.get(self.walk_pos).copied();
        }
        let song = self.song.as_ref()?;
        let pos = self.p.song_pos.get();
        let mask = self.game.as_ref().map(|g| g.mask).unwrap_or(self.song_user);
        if mask == 0 {
            return None;
        }
        song.notes.iter().find(|n| n.start >= pos - 0.03 && mask & (1 << n.ch) != 0).map(|n| n.key)
    }

    /// Fingering panel: follows the sound (auto), always shown, or off.
    fn fingering_visible(&mut self) -> bool {
        if self.s.kb_inst.is_some() && !self.acc_mode && !self.oc_mode && !self.game_mode {
            return true;
        }
        match self.s.fing_mode {
            1 => true,
            2 => false,
            _ => {
                // what are we emulating? the bagpipe module wins, then the sound's name
                let want = if self.s.drone_mode == 1 {
                    // the chart you're on if it's for this pipe (open or covered), else the pipe's own
                    if crate::fingering::pipe_for_chart(self.s.fing_idx) == Some(self.s.pipe_idx) {
                        Some((self.s.fing_idx, self.s.fing_tr))
                    } else {
                        crate::fingering::chart_for_pipe(self.s.pipe_idx).map(|c| (c, 0))
                    }
                } else {
                    crate::fingering::chart_for_sound(&self.preset_name(self.s.main))
                };
                let key = format!("{:?}{:?}", self.s.main, want);
                if key != self.fing_auto_key {
                    self.fing_auto_key = key;
                    if let Some((c, t)) = want {
                        self.s.fing_idx = c;
                        self.s.fing_tr = t;
                    }
                }
                want.is_some()
            }
        }
    }

    /// Fingering as a side pane you can open and close: big charts, now and next.
    fn fingering_pane(&mut self, ctx: &egui::Context) {
        use crate::fingering::{lookup, parse, CHARTS};
        // the Uilleann page draws its own fingering
        if self.uil_mode || !self.fingering_visible() {
            return;
        }
        if !self.s.fing_pane {
            egui::SidePanel::right("fing_tab").exact_width(30.0).resizable(false).frame(egui::Frame::new().fill(panel())).show(ctx, |ui| {
                let r = ui.max_rect();
                let resp = ui.allocate_rect(r, Sense::click());
                let p = ui.painter();
                if resp.hovered() {
                    p.rect_filled(r, 0.0, card_hi());
                }
                p.text(Pos2::new(r.center().x, r.top() + 18.0), Align2::CENTER_CENTER, "◂", FontId::proportional(16.0), YOURS);
                let word = "FINGERING";
                for (i, ch) in word.chars().enumerate() {
                    p.text(Pos2::new(r.center().x, r.top() + 44.0 + i as f32 * 15.0), Align2::CENTER_CENTER, ch.to_string(), FontId::proportional(12.0), fg());
                }
                if resp.on_hover_text("Open the fingering pane").clicked() {
                    self.s.fing_pane = true;
                }
            });
            return;
        }
        let idx = self.s.fing_idx.min(CHARTS.len() - 1);
        egui::SidePanel::right("fing_pane").resizable(true).default_width(self.s.fing_pane_w.clamp(260.0, 900.0)).width_range(240.0..=1000.0).frame(egui::Frame::new().fill(panel()).inner_margin(egui::Margin::same(10))).show(ctx, |ui| {
            self.s.fing_pane_w = ui.available_width() + 20.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new("FINGERING").size(13.0).strong().color(text_dim()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("▸ Hide").on_hover_text("Fold the pane away (it stays as a tab on the right)").clicked() {
                        self.s.fing_pane = false;
                    }
                    if ui.button("⊞ Whole chart").clicked() {
                        self.show_chart = !self.show_chart;
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                let mut picked_chart = false;
                egui::ComboBox::from_id_salt("fing").selected_text(CHARTS[idx].name).width(200.0).show_ui(ui, |ui| {
                    for (i, c) in CHARTS.iter().enumerate() {
                        if ui.selectable_value(&mut self.s.fing_idx, i, c.name).on_hover_text(format!("From: {}", c.source)).clicked() {
                            self.s.fing_tr = 0;
                            picked_chart = true;
                        }
                    }
                });
                if picked_chart {
                    self.chart_picked();
                }
                if !CHARTS[idx].trans.is_empty() {
                    let tr = CHARTS[idx].trans;
                    let ti = self.s.fing_tr.min(tr.len() - 1);
                    egui::ComboBox::from_id_salt("fing_tr").selected_text(tr[ti].0).width(110.0).show_ui(ui, |ui| {
                        for (i, t) in tr.iter().enumerate() {
                            ui.selectable_value(&mut self.s.fing_tr, i, t.0);
                        }
                    });
                }
                ui.toggle_value(&mut self.s.fing_any, "any 8va").on_hover_text("Notes outside the instrument's range show the same note in its range");
            });
            if !self.acc_mode && !self.oc_mode {
                self.chart_sound_row(ui, idx);
            }
            let chart = &CHARTS[idx];
            let tr: i8 = chart.trans.get(self.s.fing_tr.min(chart.trans.len().saturating_sub(1))).map(|t| t.1).unwrap_or(0);
            let held = (0..128u8).rev().find(|k| self.held[0][*k as usize] > 0);
            let now_key = held.or(self.last_live);
            let next_key = self.next_target();
            let avail = ui.available_size();
            let foot = 34.0;
            let (r, _) = ui.allocate_exact_size(Vec2::new(avail.x, (avail.y - foot).max(200.0)), Sense::hover());
            // now big on top, next smaller underneath; side by side when the pane is wide
            let wide = r.width() > r.height() * 0.9;
            let (now_r, next_r) = if wide {
                let split = r.left() + r.width() * 0.6;
                (Rect::from_min_max(r.min, Pos2::new(split - 6.0, r.bottom())), Rect::from_min_max(Pos2::new(split + 6.0, r.top() + r.height() * 0.2), r.max))
            } else {
                let split = r.top() + r.height() * 0.62;
                (Rect::from_min_max(r.min, Pos2::new(r.right(), split - 6.0)), Rect::from_min_max(Pos2::new(r.left() + r.width() * 0.15, split + 6.0), Pos2::new(r.right() - r.width() * 0.15, r.bottom())))
            };
            ui.painter().rect_filled(now_r, 12.0, card_bg());
            ui.painter().rect_filled(next_r, 12.0, card_bg().gamma_multiply(0.7));
            let speller = self.speller();
            let mut flagged = false;
            let mut draw = |rect: Rect, key: Option<u8>, ghost: bool, prefix: &str| {
                let rect = rect.shrink(10.0);
                match key {
                    Some(k) => {
                        let found = lookup(chart, k, self.s.fing_any, tr);
                        let name = if tr != 0 && chart.name.starts_with("Sax") { format!("{} wr.", theory::note_name_oct((k as i32 - tr as i32).clamp(0, 127) as u8)) } else { theory::note_name_oct(k) };
                        let label = match found {
                            Some((e, exact)) => {
                                if e.check {
                                    flagged = true;
                                }
                                format!("{prefix}{}{}{}", if speller.name(k % 12).len() > 0 { name } else { String::new() }, if exact { "" } else { " (8va)" }, if e.check { " ?" } else { "" })
                            }
                            None => format!("{prefix}{name} — not on this instrument"),
                        };
                        let st = found.map(|(e, _)| parse(e.states));
                        crate::pipe_art::draw_fingering(ui.painter(), rect, chart, st.as_deref(), &label, ghost, fg());
                    }
                    None => crate::pipe_art::draw_fingering(ui.painter(), rect, chart, None, if ghost { "next —" } else { "play a note" }, ghost, fg()),
                }
            };
            draw(now_r, now_key, false, "");
            if next_key.is_some() {
                draw(next_r, next_key, true, "next ");
            } else {
                ui.painter().text(next_r.center(), Align2::CENTER_CENTER, "Walk it, Game\nor a song shows\nthe next one here", FontId::proportional(12.0), text_dim());
            }
            if flagged {
                ui.label(RichText::new("? = hard to read on the source chart — please confirm").size(11.0).color(YOURS));
            } else if !chart.note.is_empty() {
                ui.label(RichText::new(chart.note).size(11.0).color(text_dim()));
            }
        });
    }

    fn wind_card(&mut self, ui: &mut egui::Ui) {
        let p = self.p.clone();
        let title = if self.wind_name.is_empty() { "WIND".to_string() } else { format!("WIND · {}", midi_short(&self.wind_name)) };
        card(ui, &title, 250.0, |ui| {
            ui.horizontal_top(|ui| {
                // breath meter
                let (r, _) = ui.allocate_exact_size(Vec2::new(30.0, 150.0), Sense::hover());
                let pnt = ui.painter();
                pnt.rect_filled(r, 6.0, gray(35));
                let b = p.breath_val.get().clamp(0.0, 1.0);
                let fill = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - b * r.height()), r.max);
                pnt.rect_filled(fill, 6.0, ARP.lerp_to_gamma(LIVE, b));
                pnt.text(r.center_bottom() + Vec2::new(0.0, -8.0), Align2::CENTER_CENTER, "air", FontId::proportional(10.0), fg());
                ui.vertical(|ui| {
                    let names: [(u8, &str); 5] = [(0, "Auto"), (2, "CC2 Breath"), (11, "CC11 Expression"), (7, "CC7 Volume"), (200, "Aftertouch")];
                    let mut src = p.breath_src.load(Relaxed);
                    let locked = p.breath_locked.load(Relaxed);
                    let cur = names.iter().find(|n| n.0 == src).map(|n| n.1).unwrap_or("Auto");
                    let label = if src == 0 && locked != 0 {
                        format!("Auto → {}", names.iter().find(|n| n.0 == locked).map(|n| n.1).unwrap_or("?"))
                    } else {
                        cur.to_string()
                    };
                    egui::ComboBox::from_id_salt("breath_src").selected_text(label).width(170.0).show_ui(ui, |ui| {
                        for (id, n) in names {
                            ui.selectable_value(&mut src, id, n);
                        }
                    });
                    p.breath_src.store(src, Relaxed);
                    ui.horizontal(|ui| {
                        let mut c = p.breath_curve.get();
                        if knob(ui, "Response", &mut c, 0.5, ARP, |v| if v < 0.4 { "soft".into() } else if v > 0.6 { "hard".into() } else { "linear".into() }) {
                            p.breath_curve.set(c);
                        }
                        let mut f = p.breath_filter.get();
                        if knob(ui, "Air→Filter", &mut f, 0.3, LIVE, pct) {
                            p.breath_filter.set(f);
                        }
                    });
                    ui.label(RichText::new("Breath drives expression; blowing harder also opens the filter.").size(10.5).color(text_dim()));
                    ui.label(RichText::new("Aerophone: MIDI CONTROL on, 'MIDI Ctrl Sound' Off to silence its own sounds.").size(10.5).color(text_dim()));
                });
            });
        });
    }

    fn arp_card(&mut self, ui: &mut egui::Ui) {
        let p = self.p.clone();
        card(ui, "ARPEGGIATOR", 190.0, |ui| {
            ui.horizontal(|ui| {
                let on = p.arp_on.load(Relaxed);
                if big_toggle(ui, on, if on { "ARP ON" } else { "ARP OFF" }, ARP, Vec2::new(90.0, 30.0)).clicked() {
                    p.arp_on.store(!on, Relaxed);
                }
                let mut latch = p.arp_latch.load(Relaxed);
                if ui.checkbox(&mut latch, "Latch").on_hover_text("Keeps playing after you let go").changed() {
                    p.arp_latch.store(latch, Relaxed);
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                let mut m = p.arp_mode.load(Relaxed) as usize;
                for (i, n) in ARP_MODES.iter().enumerate() {
                    if ui.selectable_label(m == i, RichText::new(*n).size(11.5)).clicked() {
                        m = i;
                    }
                }
                p.arp_mode.store(m as u8, Relaxed);
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                let mut how = p.arp_notes.load(Relaxed);
                let sc = SCALES[self.s.scale_idx.min(SCALES.len() - 1)].name;
                let mode_name = if self.scale_on { format!("{} {}", ROOTS[self.s.scale_root].0, sc) } else { "a scale".to_string() };
                for (i, n, tip) in [
                    (0u8, "Keys held", "Plays exactly the keys you hold: the classic arp".to_string()),
                    (1, "Mode chord", format!("Each key you hold becomes its chord in {mode_name} (1-3-5, the scale's own 3rd and 5th)")),
                    (2, "Mode run", format!("Each key you hold runs up {mode_name} for an octave")),
                ] {
                    if ui.selectable_label(how == i, RichText::new(n).size(11.5)).on_hover_text(tip).clicked() {
                        how = i;
                    }
                }
                p.arp_notes.store(how, Relaxed);
                if how != 0 && !self.scale_on {
                    ui.label(RichText::new("← turn Scale on (View bar) to pick the mode").size(10.5).color(YOURS));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                let mut r = p.arp_rate.load(Relaxed) as usize;
                for (i, (n, _)) in ARP_RATES.iter().enumerate() {
                    if ui.selectable_label(r == i, RichText::new(*n).size(11.5)).clicked() {
                        r = i;
                    }
                }
                p.arp_rate.store(r as u8, Relaxed);
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Oct").size(11.5).color(text_dim()));
                let mut o = p.arp_oct.load(Relaxed);
                for i in 1..=4u8 {
                    if ui.selectable_label(o == i, RichText::new(i.to_string()).size(11.5)).clicked() {
                        o = i;
                    }
                }
                p.arp_oct.store(o, Relaxed);
                let mut g = p.arp_gate.get();
                if knob(ui, "Gate", &mut g, 0.6, ARP, pct) {
                    p.arp_gate.set(g.max(0.05));
                }
            });
        });
    }

    /// Tap tempo: three or more taps within a couple of seconds set the BPM.
    fn tap_tempo(&mut self) {
        let t = now_s(&self.t0);
        self.taps.retain(|x| t - x < 2.5);
        self.taps.push(t);
        if self.taps.len() >= 3 {
            let d = (self.taps[self.taps.len() - 1] - self.taps[0]) / (self.taps.len() - 1) as f64;
            self.p.bpm.set((60.0 / d).clamp(40.0, 260.0) as f32);
        }
    }

    /// The drum machine's tempo display: drag it up/down or scroll to change, double-click
    /// for 120, ◀ ▶ nudge by one, TAP to tap it in. The same tempo as the header's.
    fn bpm_lcd(&mut self, ui: &mut egui::Ui) {
        let k = knob_k().powf(0.8);
        let p = self.p.clone();
        let mut bpm = p.bpm.get();
        if ui.small_button("◀").on_hover_text("Slower").clicked() {
            bpm = (bpm.round() - 1.0).max(40.0);
        }
        let (r, resp) = ui.allocate_exact_size(Vec2::new(92.0, 24.0) * k, Sense::click_and_drag());
        let pa = ui.painter();
        pa.rect_filled(r, 3.0, Color32::from_rgb(0x08, 0x16, 0x0c));
        pa.rect_stroke(r, 3.0, Stroke::new(1.0_f32, Color32::from_gray(10)), StrokeKind::Inside);
        // the beat blinks a dot in the corner while the drums play
        let beat = p.beat.get();
        let lit = p.drums_on.load(Relaxed) && beat.fract() < 0.18;
        pa.circle_filled(r.right_top() + Vec2::new(-6.0, 6.0) * k, 2.2 * k, if lit { Color32::from_rgb(0xff, 0x3a, 0x2a) } else { Color32::from_rgb(0x30, 0x12, 0x10) });
        pa.text(r.left_center() + Vec2::new(7.0 * k, 0.0), Align2::LEFT_CENTER, format!("{:>3.0}", bpm), FontId::monospace(15.0 * k), Color32::from_rgb(0x6c, 0xff, 0x8c));
        pa.text(r.right_center() + Vec2::new(-12.0 * k, 2.0 * k), Align2::RIGHT_CENTER, "BPM", FontId::monospace(9.0 * k), Color32::from_rgb(0x3c, 0xa0, 0x55));
        if resp.dragged() {
            bpm -= resp.drag_delta().y * 0.3;
        }
        if resp.hovered() {
            let sc = ui.input(|i| i.raw_scroll_delta.y);
            if sc != 0.0 {
                bpm += sc.signum();
            }
        }
        if resp.double_clicked() {
            bpm = 120.0;
        }
        let resp = resp.on_hover_text("Tempo: drag up/down or scroll · double-click for 120");
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        if ui.small_button("▶").on_hover_text("Faster").clicked() {
            bpm = (bpm.round() + 1.0).min(260.0);
        }
        if ui.button("TAP").on_hover_text("Tap 3+ times on the beat").clicked() {
            self.tap_tempo();
            bpm = p.bpm.get();
        }
        if (bpm - p.bpm.get()).abs() > 0.001 {
            p.bpm.set(bpm.clamp(40.0, 260.0));
        }
        if p.drums_on.load(Relaxed) {
            ui.ctx().request_repaint();
        }
    }

    fn set_drum_kit_chip(&mut self, k: Option<usize>) {
        self.s.drum_chip = k;
        let inst = k.map(|k| Arc::new(if k >= 100 { crate::native::InstDef::TrDrums(k - 100) } else { crate::native::InstDef::ChipDrums(k) }));
        let _ = self.tx.send(Cmd::DrumInst(inst));
    }

    fn drum_card(&mut self, ui: &mut egui::Ui) {
        let p = self.p.clone();
        let t = now_s(&self.t0);
        let pulse = ((t * 6.0).sin() * 0.5 + 0.5) as f32;
        card(ui, "DRUMS", 560.0, |ui| {
            let sel = self.s.drum_sel.min(DRUM_SLOTS - 1);
            let playing = p.drums_on.load(Relaxed);
            ui.horizontal_wrapped(|ui| {
                if big_toggle(ui, playing, if playing { "■ STOP" } else { "▶ PLAY" }, GOOD, Vec2::new(78.0, 26.0)).on_hover_text("Space").clicked() {
                    p.drums_on.store(!playing, Relaxed);
                }
                let rec = p.drum_rec.load(Relaxed);
                let rec_col = if rec && playing { BAD.gamma_multiply(0.55 + 0.45 * pulse) } else { BAD };
                if big_toggle(ui, rec, "● REC", rec_col, Vec2::new(64.0, 26.0))
                    .on_hover_text("Record from your pads: while the pattern plays, each pad hit lands on the nearest step. Hit hard to accent it.")
                    .clicked()
                {
                    p.drum_rec.store(!rec, Relaxed);
                    if !rec && !playing {
                        p.drums_on.store(true, Relaxed);
                    }
                }
                self.bpm_lcd(ui);
                let mut pick = None;
                egui::ComboBox::from_id_salt("pattern").selected_text(format!("{} · {}", (b'A' + sel as u8) as char, self.s.drum_slot_names.get(sel).cloned().unwrap_or_default())).width(150.0).show_ui(ui, |ui| {
                    ui.label(RichText::new(format!("Load a style into slot {}", (b'A' + sel as u8) as char)).size(11.0).color(text_dim()));
                    for (i, (n, _, _)) in PATTERNS.iter().enumerate() {
                        if ui.selectable_label(false, *n).clicked() {
                            pick = Some(i);
                        }
                    }
                });
                if let Some(i) = pick {
                    let (n, rows, len) = PATTERNS[i];
                    for r in 0..DRUM_ROWS {
                        p.drum_bank[sel][r].store(rows[r], Relaxed);
                    }
                    p.drum_bank_len[sel].store(len, Relaxed);
                    p.drum_accent[sel].store(0, Relaxed);
                    if let Some(name) = self.s.drum_slot_names.get_mut(sel) {
                        *name = n.to_string();
                    }
                }
                let kit = p.drum_kit.load(Relaxed);
                let kname = match self.s.drum_chip {
                    Some(k) if k >= 100 => format!("{}", crate::tr::MODELS[(k - 100).min(crate::tr::MODELS.len() - 1)]),
                    Some(k) => format!("👾 {}", crate::chip::DRUM_KITS[k.min(crate::chip::DRUM_KITS.len() - 1)]),
                    None => KITS.iter().find(|k| k.1 == kit).map(|k| k.0).unwrap_or("Kit").to_string(),
                };
                let mut chip_pick: Option<Option<usize>> = None;
                egui::ComboBox::from_id_salt("kit").selected_text(kname).width(120.0).show_ui(ui, |ui| {
                    for (n, prog) in KITS {
                        if ui.selectable_label(self.s.drum_chip.is_none() && kit == *prog, *n).clicked() {
                            p.drum_kit.store(*prog, Relaxed);
                            chip_pick = Some(None);
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new("Synth drum machines (tune & decay each drum)").size(11.0).color(text_dim()));
                    for (i, n) in crate::tr::MODELS.iter().enumerate() {
                        if ui.selectable_label(self.s.drum_chip == Some(100 + i), n.to_string()).clicked() {
                            chip_pick = Some(Some(100 + i));
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new("Chip & 80s kits").size(11.0).color(text_dim()));
                    for (i, n) in crate::chip::DRUM_KITS.iter().enumerate() {
                        if ui.selectable_label(self.s.drum_chip == Some(i), format!("👾 {n}")).clicked() {
                            chip_pick = Some(Some(i));
                        }
                    }
                });
                if let Some(c) = chip_pick {
                    self.set_drum_kit_chip(c);
                }
                // playing a chip voice with a SoundFont kit? offer the matching chip kit
                if self.s.drum_chip.is_none() && (sounds::SYNTH_BANK..=sounds::HOUSE_BANK).contains(&self.s.main.0) {
                    if ui.small_button("🌆 80s drums").on_hover_text("Gated-reverb 80s kit to match the synth").clicked() {
                        self.set_drum_kit_chip(Some(5));
                    }
                }
                if self.s.drum_chip.is_none() && self.s.main.0 == sounds::CHIP_BANK {
                    let chip = crate::chip::PATCHES[(self.s.main.1 as usize).min(crate::chip::PATCHES.len() - 1)].chip;
                    let k = match chip {
                        "NES" => 0,
                        "Game Boy" => 1,
                        "C64 SID" => 2,
                        "Sega Genesis" | "Sega Master System" => 3,
                        _ => 4,
                    };
                    if ui.small_button(format!("👾 {} drums", crate::chip::DRUM_KITS[k])).on_hover_text("Match the drums to your chip sound").clicked() {
                        self.set_drum_kit_chip(Some(k));
                    }
                }
                let mut len = p.drum_bank_len[sel].load(Relaxed);
                for l in [12u8, 16] {
                    if ui.selectable_label(len == l, RichText::new(format!("{l}")).size(11.0)).on_hover_text(if l == 12 { "12 steps: 6/8, 3/4" } else { "16 steps: 4/4" }).clicked() {
                        len = l;
                    }
                }
                p.drum_bank_len[sel].store(len, Relaxed);
            });
            // pattern slots, fill, chain
            let cur = p.drum_cur.load(Relaxed) as usize;
            let queued = p.drum_queue.load(Relaxed) as usize;
            let chain_on = p.chain_on.load(Relaxed);
            ui.horizontal_wrapped(|ui| {
                for i in 0..DRUM_SLOTS {
                    let letter = ((b'A' + i as u8) as char).to_string();
                    let empty = (0..DRUM_ROWS).all(|r| p.drum_bank[i][r].load(Relaxed) == 0);
                    let is_playing = playing && cur == i;
                    let fill = if is_playing {
                        LIVE
                    } else if queued == i && playing {
                        LIVE.gamma_multiply(0.35 + 0.5 * pulse)
                    } else {
                        card_hi()
                    };
                    let txt = RichText::new(letter).strong().size(14.0).color(if is_playing || (queued == i && playing) { Color32::BLACK } else if empty { text_dim() } else { fg() });
                    let mut b = egui::Button::new(txt).fill(fill).corner_radius(6.0).min_size(Vec2::new(28.0, 26.0));
                    if sel == i {
                        b = b.stroke(Stroke::new(2.0_f32, YOURS));
                    }
                    let name = self.s.drum_slot_names.get(i).cloned().unwrap_or_default();
                    let r = ui.add(b).on_hover_text(format!("{name}\nClick: edit this pattern, and switch to it at the next bar while playing"));
                    if r.clicked() {
                        self.s.drum_sel = i;
                        if playing && !chain_on {
                            p.drum_queue.store(i as u8, Relaxed);
                        } else if !playing {
                            p.drum_cur.store(i as u8, Relaxed);
                        }
                    }
                }
                ui.add_space(6.0);
                let fill_now = p.drum_fill_now.load(Relaxed);
                let fill_q = p.drum_fill.load(Relaxed);
                let fcol = if fill_now { BAD } else if fill_q { BAD.gamma_multiply(0.4 + 0.5 * pulse) } else { card_hi() };
                if ui.add(egui::Button::new(RichText::new("FILL").strong().color(if fill_now || fill_q { Color32::BLACK } else { fg() })).fill(fcol).corner_radius(6.0).min_size(Vec2::new(44.0, 26.0))).on_hover_text("A one-bar fill next bar, ending on a crash").clicked() {
                    p.drum_fill.store(true, Relaxed);
                }
                let ccol = if chain_on { ARP } else { card_hi() };
                if ui.add(egui::Button::new(RichText::new("⛓ CHAIN").strong().color(if chain_on { Color32::BLACK } else { fg() })).fill(ccol).corner_radius(6.0).min_size(Vec2::new(0.0, 26.0))).on_hover_text("Play the arrangement: patterns in order, for so many bars each").clicked() {
                    p.chain_on.store(!chain_on, Relaxed);
                }
                if ui.small_button("✎").on_hover_text("Edit the arrangement").clicked() {
                    self.chain_open = !self.chain_open;
                }
                if chain_on && playing {
                    let ci = p.chain_pos.load(Relaxed) as usize;
                    if let Some(e) = self.s.drum_chain.get(ci) {
                        ui.label(RichText::new(format!("{} {}/{}", (b'A' + e.0) as char, p.chain_bar.load(Relaxed) + 1, e.2)).size(12.0).color(ARP));
                    }
                }
            });
            ui.horizontal(|ui| {
                // step grid for the selected slot, drawn like a TR-style groove box: a run of
                // step LEDs on top, pads in four colour groups, step numbers underneath
                let k = knob_k();
                let lw = 62.0 * k.powf(0.8);
                let cw = (22.0 * k).min((ui.available_width() - lw - 80.0 * k) / 16.0).max(19.0);
                let chh = 17.0 * k;
                let led_h = 12.0 * k;
                let num_h = 13.0 * k;
                // the pattern's rows plus an accent row under them
                let nrows = DRUM_ROWS + 1;
                let size = Vec2::new(lw + cw * 16.0, led_h + chh * nrows as f32 + num_h + 3.0);
                let (full, resp) = ui.allocate_exact_size(size, Sense::click());
                let painter = ui.painter_at(full.expand(2.0));
                // the pads' area (clicks are worked out from it)
                let rect = Rect::from_min_size(full.min + Vec2::new(0.0, led_h), Vec2::new(size.x, chh * nrows as f32 + 3.0));
                let accents = p.drum_accent[sel].load(Relaxed);
                let step = if playing && cur == sel { p.drum_step.load(Relaxed) } else { 255 };
                let len = p.drum_bank_len[sel].load(Relaxed) as usize;
                let mute = p.drum_mute.load(Relaxed);
                // the TR colours: red, orange, yellow, cream, a group to each beat
                const TR: [Color32; 4] = [Color32::from_rgb(0xe2, 0x42, 0x2e), Color32::from_rgb(0xf0, 0x8c, 0x22), Color32::from_rgb(0xf2, 0xca, 0x48), Color32::from_rgb(0xf0, 0xe8, 0xd2)];
                let group = |s: usize| if len == 12 { (s / 3) % 4 } else { (s / 4) % 4 };
                let ink = rack_ink();
                // step LEDs
                for s in 0..16 {
                    let c = Pos2::new(rect.left() + lw + (s as f32 + 0.5) * cw, full.top() + led_h * 0.45);
                    let lit = s as u8 == step;
                    let on_col = Color32::from_rgb(0xff, 0x3a, 0x2a);
                    if lit {
                        painter.circle_filled(c, 4.5 * k, on_col.gamma_multiply(0.3));
                    }
                    painter.circle_filled(c, 2.6 * k, if s >= len { gray(30) } else if lit { on_col } else { Color32::from_rgb(0x4a, 0x16, 0x12) });
                }
                for r in 0..nrows {
                    if r == DRUM_ROWS {
                        // accents: steps hit harder (the whole kit), drawn as red keys
                        let y = rect.top() + r as f32 * chh + 3.0;
                        painter.line_segment([Pos2::new(rect.left(), y - 2.0), Pos2::new(rect.right(), y - 2.0)], Stroke::new(1.0_f32, ink.gamma_multiply(0.25)));
                        painter.text(Pos2::new(rect.left(), y + chh / 2.0), Align2::LEFT_CENTER, "ACCENT", FontId::monospace(10.5 * k.powf(0.8)), Color32::from_rgb(0xff, 0x6a, 0x55));
                        for s in 0..16 {
                            let x = rect.left() + lw + s as f32 * cw;
                            let cell = Rect::from_min_size(Pos2::new(x + 1.5, y + 1.5), Vec2::new(cw - 3.0, chh - 3.0));
                            if s >= len {
                                painter.rect_filled(cell, 3.0, gray(22));
                                continue;
                            }
                            let red = Color32::from_rgb(0xe2, 0x2a, 0x1e);
                            if accents & (1 << s) != 0 {
                                painter.rect_filled(cell, 3.0, if s as u8 == step { red.lerp_to_gamma(Color32::WHITE, 0.5) } else { red });
                                painter.text(cell.center(), Align2::CENTER_CENTER, ">", FontId::monospace(10.0 * k.powf(0.8)), Color32::WHITE);
                            } else {
                                painter.rect_filled(cell, 3.0, Color32::from_rgb(0x1c, 0x1c, 0x1e));
                                painter.rect_stroke(cell, 3.0, Stroke::new(1.0_f32, red.gamma_multiply(0.35)), StrokeKind::Inside);
                            }
                        }
                        continue;
                    }
                    let y = rect.top() + r as f32 * chh;
                    let muted = mute & (1 << r) != 0;
                    painter.text(Pos2::new(rect.left(), y + chh / 2.0), Align2::LEFT_CENTER, DRUM_NAMES[r].to_uppercase(), FontId::monospace(10.5 * k.powf(0.8)), if muted { BAD } else { ink.gamma_multiply(0.85) });
                    if muted {
                        painter.line_segment([Pos2::new(rect.left(), y + chh / 2.0), Pos2::new(rect.left() + lw - 6.0, y + chh / 2.0)], Stroke::new(1.5_f32, BAD));
                    }
                    let bits = p.drum_bank[sel][r].load(Relaxed);
                    for s in 0..16 {
                        let x = rect.left() + lw + s as f32 * cw;
                        let cell = Rect::from_min_size(Pos2::new(x + 1.5, y + 1.5), Vec2::new(cw - 3.0, chh - 3.0));
                        let on = bits & (1 << s) != 0;
                        let tr = TR[group(s)];
                        let here = s as u8 == step;
                        if s >= len {
                            painter.rect_filled(cell, 3.0, gray(22));
                            continue;
                        }
                        if on {
                            let mut c = if muted { tr.gamma_multiply(0.35) } else { tr };
                            if here {
                                c = c.lerp_to_gamma(Color32::WHITE, 0.55);
                            }
                            // a lit pad: its colour, a lighter top edge, a dark lip
                            painter.rect_filled(cell.translate(Vec2::new(0.0, 1.0)), 3.0, Color32::from_black_alpha(140));
                            painter.rect_filled(cell, 3.0, c);
                            let top = Rect::from_min_size(cell.min + Vec2::new(2.0, 1.5), Vec2::new(cell.width() - 4.0, (cell.height() * 0.3).max(2.0)));
                            painter.rect_filled(top, 2.0, Color32::from_white_alpha(70));
                        } else {
                            painter.rect_filled(cell, 3.0, Color32::from_rgb(0x1c, 0x1c, 0x1e));
                            painter.rect_stroke(cell, 3.0, Stroke::new(1.0_f32, tr.gamma_multiply(if here { 0.9 } else { 0.28 })), StrokeKind::Inside);
                        }
                    }
                }
                // step numbers under the pads, in their group's colour
                for s in 0..len.min(16) {
                    let c = Pos2::new(rect.left() + lw + (s as f32 + 0.5) * cw, rect.bottom() + num_h * 0.55);
                    painter.text(c, Align2::CENTER_CENTER, format!("{}", s + 1), FontId::monospace(9.0 * k.powf(0.8)), TR[group(s)].gamma_multiply(0.8));
                }
                if resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let r = ((pos.y - rect.top()) / chh).floor();
                        if r as usize == DRUM_ROWS || (pos.y - rect.top()) > chh * DRUM_ROWS as f32 {
                            let s = ((pos.x - rect.left() - lw) / cw).floor();
                            if (0.0..16.0).contains(&s) {
                                p.drum_accent[sel].fetch_xor(1 << s as u16, Relaxed);
                            }
                        } else if pos.x < rect.left() + lw {
                            if r >= 0.0 && (r as usize) < DRUM_ROWS {
                                p.drum_mute.store(mute ^ (1 << r as u8), Relaxed);
                            }
                        } else {
                            let s = ((pos.x - rect.left() - lw) / cw).floor();
                            if s >= 0.0 && s < 16.0 && r >= 0.0 && (r as usize) < DRUM_ROWS {
                                let r = r as usize;
                                let v = p.drum_bank[sel][r].load(Relaxed) ^ (1 << s as u16);
                                p.drum_bank[sel][r].store(v, Relaxed);
                            }
                        }
                    }
                }
                resp.on_hover_text("Click a step to toggle it · click a row name to mute that row · ACCENT steps hit harder");
                ui.vertical(|ui| {
                    let mut sw = p.swing.get();
                    if knob(ui, "Swing", &mut sw, 0.0, GOOD, pct) {
                        p.swing.set(sw);
                    }
                    let mut dv = p.drum_vol.get();
                    if knob(ui, "Level", &mut dv, 0.8, GOOD, pct) {
                        p.drum_vol.set(dv);
                    }
                });
            });
            // the synth drum machines: tune and decay for each drum, like the knobs above each
            // instrument on the real boxes
            if self.s.drum_chip.is_some_and(|k| k >= 100) {
                const SHORT: [&str; DRUM_ROWS] = ["Kick", "Snare", "Clap", "Hat", "Open hat", "Lo tom", "Hi tom", "Crash"];
                let col = Color32::from_rgb(0xf0, 0x8c, 0x22);
                for (name, which) in [("TUNE", 0), ("DECAY", 1)] {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_sized(Vec2::new(62.0 * knob_k().powf(0.8), 40.0), egui::Label::new(RichText::new(name).monospace().size(10.5 * knob_k().powf(0.8)).color(text_dim())));
                        for r in 0..DRUM_ROWS {
                            let a = if which == 0 { &crate::tr::TUNE[r] } else { &crate::tr::DECAY[r] };
                            let mut v = crate::tr::get(a);
                            let ch = if which == 0 {
                                knob(ui, SHORT[r], &mut v, 0.5, col, |v| {
                                    let st = ((v - 0.5) * 24.0).round();
                                    if st == 0.0 { "as built".into() } else { format!("{st:+} semitones") }
                                })
                            } else {
                                knob(ui, SHORT[r], &mut v, 0.5, Color32::from_rgb(0xf2, 0xca, 0x48), |v| format!("×{:.2} length", crate::tr::decay_mul(v)))
                            };
                            if ch {
                                crate::tr::set(a, v);
                            }
                        }
                    });
                }
            }
        });
    }

    fn chain_window(&mut self, ctx: &egui::Context) {
        if !self.chain_open {
            return;
        }
        let p = self.p.clone();
        let mut open = true;
        let mut changed = false;
        egui::Window::new("⛓ Drum arrangement").open(&mut open).collapsible(false).resizable(false).default_width(360.0).show(ctx, |ui| {
            ui.label(RichText::new("Patterns play in this order, each for its number of bars, then it loops. Tick Fill to end that part with a fill.").size(12.0).color(text_dim()));
            ui.add_space(4.0);
            let playing_i = if p.chain_on.load(Relaxed) && p.drums_on.load(Relaxed) { p.chain_pos.load(Relaxed) as usize } else { usize::MAX };
            let mut remove = None;
            let mut up = None;
            egui::Grid::new("chain").num_columns(5).spacing([8.0, 4.0]).show(ui, |ui| {
                for (i, e) in self.s.drum_chain.iter_mut().enumerate() {
                    ui.label(RichText::new(if i == playing_i { "▶" } else { " " }).color(ARP));
                    egui::ComboBox::from_id_salt(("chain_slot", i)).selected_text(((b'A' + e.0) as char).to_string()).width(44.0).show_ui(ui, |ui| {
                        for s in 0..DRUM_SLOTS as u8 {
                            if ui.selectable_value(&mut e.0, s, ((b'A' + s) as char).to_string()).changed() {
                                changed = true;
                            }
                        }
                    });
                    if ui.add(egui::DragValue::new(&mut e.2).range(1..=256).suffix(" bars")).changed() {
                        changed = true;
                    }
                    if ui.checkbox(&mut e.1, "Fill").changed() {
                        changed = true;
                    }
                    ui.horizontal(|ui| {
                        if i > 0 && ui.small_button("▲").clicked() {
                            up = Some(i);
                        }
                        if ui.small_button("✕").clicked() {
                            remove = Some(i);
                        }
                    });
                    ui.end_row();
                }
            });
            if let Some(i) = up {
                self.s.drum_chain.swap(i, i - 1);
                changed = true;
            }
            if let Some(i) = remove {
                self.s.drum_chain.remove(i);
                changed = true;
            }
            ui.horizontal(|ui| {
                if self.s.drum_chain.len() < CHAIN_MAX && ui.button("+ Add part").clicked() {
                    let last = self.s.drum_chain.last().map(|e| e.0).unwrap_or(0);
                    self.s.drum_chain.push(((last + 1) % DRUM_SLOTS as u8, false, 4));
                    changed = true;
                }
                let total: u32 = self.s.drum_chain.iter().map(|e| e.2 as u32).sum();
                ui.label(RichText::new(format!("{total} bars per loop")).color(text_dim()));
            });
        });
        if changed {
            for (i, c) in self.s.drum_chain.iter().enumerate() {
                p.chain[i].store((c.0 as u16 & 7) | if c.1 { 8 } else { 0 } | (c.2.clamp(1, 4095) << 4), Relaxed);
            }
            p.chain_len.store(self.s.drum_chain.len() as u8, Relaxed);
        }
        if !open {
            self.chain_open = false;
        }
    }

    fn loop_card(&mut self, ui: &mut egui::Ui) {
        let p = self.p.clone();
        let tx = self.tx.clone();
        let t = now_s(&self.t0);
        card(ui, "LOOPER", 200.0, |ui| {
            let st = p.loop_state.load(Relaxed);
            let pulse = ((t * 4.0).sin() * 0.5 + 0.5) as f32;
            let passes = p.loop_passes.load(Relaxed);
            let beats = p.loop_beats.get();
            let bars = (beats / 4.0).max(0.25);
            // what's happening, in words
            let (status, scol) = match st {
                lstate::EMPTY => ("Empty".to_string(), text_dim()),
                lstate::REC => ("● RECORDING".to_string(), BAD.gamma_multiply(0.6 + 0.4 * pulse)),
                lstate::PLAY => (format!("▶ Playing · {bars} bar{} · {passes} layer{}", if bars == 1.0 { "" } else { "s" }, if passes == 1 { "" } else { "s" }), GOOD),
                lstate::DUB => ("● Adding a layer".to_string(), LIVE.gamma_multiply(0.6 + 0.4 * pulse)),
                _ => (format!("■ Stopped · {bars} bar{} · {passes} layer{}", if bars == 1.0 { "" } else { "s" }, if passes == 1 { "" } else { "s" }), text_dim()),
            };
            ui.label(RichText::new(status).strong().color(scol));
            // the main action for this state
            let (label, col, tip) = match st {
                lstate::EMPTY => ("● Record a loop", BAD, "Start recording what you play. Press again to finish and hear it repeat."),
                lstate::REC => ("✓ Finish loop", BAD.gamma_multiply(0.6 + 0.4 * pulse), "Stop recording; the loop starts repeating (length rounds to whole bars)"),
                lstate::PLAY => ("+ Add a layer", GOOD, "Record more on top while it plays"),
                lstate::DUB => ("✓ Keep this layer", LIVE.gamma_multiply(0.6 + 0.4 * pulse), "Finish the layer you're adding"),
                _ => ("▶ Play loop", GOOD, "Play the loop from the start"),
            };
            if ui
                .add_sized(Vec2::new(180.0, 40.0), egui::Button::new(RichText::new(label).size(16.0).strong().color(Color32::BLACK)).fill(col).corner_radius(10.0))
                .on_hover_text(tip)
                .clicked()
            {
                let _ = tx.send(Cmd::LoopButton);
            }
            // progress through the loop
            let (r, _) = ui.allocate_exact_size(Vec2::new(180.0, 8.0), Sense::hover());
            ui.painter().rect_filled(r, 4.0, gray(40));
            if st != lstate::EMPTY {
                let mut f = r;
                f.set_width(r.width() * p.loop_pos.get().clamp(0.0, 1.0));
                ui.painter().rect_filled(f, 4.0, if st == lstate::REC { BAD } else { LOOPC });
            }
            // the ways out, named for what they do in this state
            ui.horizontal_wrapped(|ui| {
                match st {
                    lstate::EMPTY => {}
                    lstate::REC => {
                        if ui.button("✕ Cancel").on_hover_text("Throw this recording away").clicked() {
                            let _ = tx.send(Cmd::LoopClear);
                        }
                    }
                    lstate::DUB => {
                        if ui.button("✕ Drop this layer").clicked() {
                            let _ = tx.send(Cmd::LoopUndo);
                        }
                        if ui.button("■ Stop").on_hover_text("Keep the layer and stop playback").clicked() {
                            let _ = tx.send(Cmd::LoopStop);
                        }
                    }
                    lstate::PLAY => {
                        if ui.add(egui::Button::new(RichText::new("■ Stop").strong())).on_hover_text("Stop playback (Esc also stops)").clicked() {
                            let _ = tx.send(Cmd::LoopStop);
                        }
                        if passes > 1 && ui.button("↶ Remove last layer").clicked() {
                            let _ = tx.send(Cmd::LoopUndo);
                        }
                        if ui.button("🗑 Delete loop").clicked() {
                            let _ = tx.send(Cmd::LoopClear);
                        }
                    }
                    _ => {
                        if ui.button("🗑 Delete loop").clicked() {
                            let _ = tx.send(Cmd::LoopClear);
                        }
                    }
                }
            });
            let hint = match st {
                lstate::EMPTY => "Record a few bars, finish, and it repeats while you play over it.",
                lstate::REC => "Play now. Finish when you're done — it rounds to whole bars.",
                _ => "Each layer keeps the sound it was played with.",
            };
            ui.label(RichText::new(hint).size(10.5).color(text_dim()));
        });
    }

    // ---------- learn bar: view, scales, songs ----------
    /// The score / falling notes, by the View setting.
    fn views(&mut self, ui: &mut egui::Ui, rect: Rect) {
        match self.s.view {
            0 => self.waterfall(ui, rect),
            1 => self.score(ui, rect),
            _ => {
                let split = rect.top() + rect.height() * 0.55;
                let top = Rect::from_min_max(rect.min, Pos2::new(rect.right(), split - 2.0));
                let bot = Rect::from_min_max(Pos2::new(rect.left(), split + 2.0), rect.max);
                self.score(ui, top);
                self.waterfall(ui, bot);
            }
        }
    }

    /// On Play: one line for the tune that's loaded, with the way to the Tunes page.
    fn now_playing(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if let Some(song) = self.song.clone() {
                let playing = self.p.song_playing.load(Relaxed);
                if ui.button(if playing { "⏸" } else { "▶" }).clicked() {
                    let _ = self.tx.send(Cmd::SongPlay(!playing));
                }
                ui.label(RichText::new(&song.name).strong());
                let pos = self.p.song_pos.get() as f32;
                let fmt = |t: f32| format!("{}:{:02}", (t / 60.0) as i32, (t % 60.0) as i32);
                ui.label(RichText::new(format!("{} / {}", fmt(pos), fmt(self.play_dur(&song) as f32))).monospace().size(12.0).color(text_dim()));
                if ui.button("Open in Tunes →").on_hover_text("The tune's page: the score, Arrange, the mix, Feel and ornaments").clicked() {
                    self.s.tunes_lib = false;
                    self.set_page(1);
                }
            } else if ui.add(egui::Button::new(RichText::new("🎵 Tunes & songs").strong().color(Color32::BLACK)).fill(YOURS).corner_radius(8.0)).clicked() {
                self.s.tunes_lib = true;
                self.set_page(1);
            }
        });
    }

    fn view_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("View").color(text_dim()));
            for (i, n) in ["Falling notes", "Score", "Both"].iter().enumerate() {
                if ui.selectable_label(self.s.view == i as u8, *n).clicked() {
                    self.s.view = i as u8;
                }
            }
            let lbl = if self.s.score_dark { "🌙 Dark staff" } else { "☀ Paper staff" };
            ui.toggle_value(&mut self.s.score_dark, lbl).on_hover_text("Staff colours");
            if self.s.view != 0 {
                let names = ["Staff: auto", "Treble", "Treble 8 (an octave down)", "Grand staff"];
                let tips = [
                    "A tune's melody on one treble staff (an octave-down treble for low ones), songs with a bass part on the grand staff",
                    "One treble staff; low notes get ledger lines",
                    "Treble clef with an 8 under it: written an octave above where it sounds (low whistle, guitar, tenor voice)",
                    "Treble and bass together, split at middle C",
                ];
                let cur = (self.s.staff_mode as usize).min(3);
                egui::ComboBox::from_id_salt("staff_mode").selected_text(names[cur].split(" (").next().unwrap_or("")).width(96.0).show_ui(ui, |ui| {
                    for i in 0..4 {
                        ui.selectable_value(&mut self.s.staff_mode, i as u8, names[i]).on_hover_text(tips[i]);
                    }
                });
            }
            let w = (self.s.written as usize).min(WRITTEN.len() - 1);
            egui::ComboBox::from_id_salt("written").selected_text(WRITTEN[w].0.split(" (").next().unwrap_or("")).width(118.0).show_ui(ui, |ui| {
                for (i, (n, _)) in WRITTEN.iter().enumerate() {
                    ui.selectable_value(&mut self.s.written, i as u8, *n);
                }
            }).response.on_hover_text("Show the staff in written pitch for your instrument (sax, clarinet, whistle…)");
            ui.separator();
            let was = self.scale_on;
            ui.toggle_value(&mut self.scale_on, RichText::new("🎼 Scale").strong());
            if was != self.scale_on {
                self.rebuild_walk();
                if !self.scale_on {
                    self.walk = false;
                    self.p.scale_snap.store(false, Relaxed);
                }
            }
            let mut changed = false;
            egui::ComboBox::from_id_salt("root").selected_text(ROOTS[self.s.scale_root].0).width(46.0).height(400.0).show_ui(ui, |ui| {
                for (i, r) in ROOTS.iter().enumerate() {
                    changed |= ui.selectable_value(&mut self.s.scale_root, i, r.0).changed();
                }
            });
            let sidx = self.s.scale_idx.min(SCALES.len() - 1);
            egui::ComboBox::from_id_salt("scale").selected_text(SCALES[sidx].name).width(240.0).height(600.0).show_ui(ui, |ui| {
                let te = ui.add(egui::TextEdit::singleline(&mut self.scale_filter).hint_text(format!("🔍 search {} scales & other names…", SCALES.len())).desired_width(200.0));
                if !te.has_focus() && self.scale_filter.is_empty() {
                    te.request_focus(); // type straight away; keys don't play notes while searching
                }
                let f = self.scale_filter.to_lowercase();
                let mut group = "";
                for (i, sc) in SCALES.iter().enumerate() {
                    if !f.is_empty()
                        && !sc.name.to_lowercase().contains(&f)
                        && !sc.aka.to_lowercase().contains(&f)
                        && !sc.group.to_lowercase().contains(&f)
                        && !sc.hint.to_lowercase().contains(&f)
                    {
                        continue;
                    }
                    if sc.group != group {
                        group = sc.group;
                        ui.label(RichText::new(group).size(11.0).color(YOURS));
                    }
                    let label = if sc.aka.is_empty() {
                        egui::text::LayoutJob::simple_singleline(sc.name.into(), FontId::proportional(14.0), fg())
                    } else {
                        let mut j = egui::text::LayoutJob::default();
                        j.append(sc.name, 0.0, egui::TextFormat::simple(FontId::proportional(14.0), fg()));
                        j.append(&format!("   {}", sc.aka), 0.0, egui::TextFormat::simple(FontId::proportional(11.5), text_dim()));
                        j
                    };
                    changed |= ui.selectable_value(&mut self.s.scale_idx, i, label).changed();
                }
            });
            if changed {
                self.scale_on = true;
                self.scale_filter.clear();
                self.rebuild_walk();
            }
            if self.scale_on {
                let mut snap = self.p.scale_snap.load(Relaxed);
                if ui.toggle_value(&mut snap, "Snap").on_hover_text("Wrong notes get bent to the nearest scale note — can't play a bum note").changed() {
                    self.p.scale_snap.store(snap, Relaxed);
                }
                if ui.toggle_value(&mut self.walk, "Walk it").on_hover_text("Play the scale up and down one note at a time; the next note is outlined").changed() {
                    self.walk_pos = 0;
                    self.walk_laps = 0;
                }
                if ui.button("▶ Hear it").clicked() {
                    let sc = &SCALES[sidx];
                    let root = 60 + ROOTS[self.s.scale_root].1;
                    let mut up: Vec<u8> = sc.steps.iter().map(|s| root + s).collect();
                    up.push(root + 12);
                    let s = song::scale_song(&up, self.p.bpm.get(), self.s.main.0, self.s.main.1);
                    self.set_song(Some(Arc::new(s)), 0);
                    let _ = self.tx.send(Cmd::SongPlay(true));
                }
                let sp = self.speller();
                let alt = theory::character(SCALES[sidx].steps).altered;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    for st in SCALES[sidx].steps {
                        let n = sp.name((ROOTS[self.s.scale_root].1 + st) % 12);
                        let c = if *st == 0 { SC_ROOT } else if alt & (1 << st) != 0 { SC_CHAR } else { pick(GOOD, Color32::from_rgb(0x1a, 0x8a, 0x3e)) };
                        ui.label(RichText::new(n).strong().size(15.0).color(c)).on_hover_text(theory::degree_name(SCALES[sidx].steps, *st));
                    }
                });
                let mut keys = self.s.scale_style == 0;
                if ui.toggle_value(&mut keys, "Colour keys").on_hover_text("On: whole keys coloured — red root, purple for the notes that give the scale its character, green for the rest, grey for notes outside the scale. Off: small dots.").changed() {
                    self.s.scale_style = if keys { 0 } else { 1 };
                }
                if self.walk {
                    ui.label(RichText::new(format!("step {}/{} · laps {}", self.walk_pos + 1, self.walk_seq.len(), self.walk_laps)).color(YOURS));
                }
            }
        });
        if self.scale_on {
            let sc = &SCALES[self.s.scale_idx.min(SCALES.len() - 1)];
            let root_pc = ROOTS[self.s.scale_root].1;
            let ch = theory::character(sc.steps);
            let sp = self.speller();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let chip = |ui: &mut egui::Ui, c: Color32, t: String| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                    ui.painter().rect_filled(r, 3.0, c);
                    ui.label(RichText::new(t).size(13.0).strong());
                };
                let short = sc.name.split(" (").next().unwrap_or(sc.name).trim_start_matches("Irish/Scottish: ");
                ui.label(RichText::new(format!("{} {} =", sp.name(root_pc), short)).size(13.0));
                ui.label(RichText::new(theory::describe(sc.steps)).size(13.0).strong().color(fg()));
                ui.add_space(10.0);
                chip(ui, SC_ROOT, format!("root {}", sp.name(root_pc)));
                if ch.altered != 0 {
                    let notes: Vec<String> = (0..12u8).filter(|i| ch.altered & (1 << i) != 0).map(|i| format!("{} ({})", sp.name((root_pc + i) % 12), theory::degree_name(sc.steps, i))).collect();
                    chip(ui, SC_CHAR, format!("what makes it {}: {}", short, notes.join(", ")));
                }
                chip(ui, SC_WHITE, "rest of the scale".into());
            });
            let mut line = String::new();
            if !sc.aka.is_empty() {
                line.push_str(&format!("Also called: {}.  ", sc.aka));
            }
            line.push_str(sc.hint);
            if !line.is_empty() {
                ui.label(RichText::new(line).size(11.5).color(text_dim()));
            }
        }

    }

    /// Tunes page: the tune's controls (transport, key, Feel, ornaments, Arrange, mix, play along).
    fn tune_bar(&mut self, ui: &mut egui::Ui) {
        // song bar
        ui.horizontal_wrapped(|ui| {
            if let Some((_, n)) = &self.score_pending {
                ui.add(egui::Spinner::new());
                let what = if n.to_lowercase().ends_with(".pdf") { format!("Reading the sheet music in {n} (Audiveris, about half a minute)…") } else { format!("Opening {n}…") };
                ui.label(RichText::new(what).color(text_dim()));
            } else if let Some(song) = &self.song {
                ui.label(RichText::new(&song.name).strong().size(14.0));
            } else {
                ui.label(RichText::new("No tune loaded: pick one to play along, Walk it, or play it as a Game").color(text_dim()));
            }
            if let Some(e) = &self.song_err {
                ui.label(RichText::new(e).color(BAD));
            }
            if let Some(n) = &self.song_note {
                ui.label(RichText::new(n).color(GOOD));
            }
            let Some(song) = self.song.clone() else { return };
            let playing = self.p.song_playing.load(Relaxed);
            if ui.button("⏮").clicked() {
                let _ = self.tx.send(Cmd::SongSeek(0.0));
            }
            if big_toggle(ui, playing, if playing { "⏸" } else { "▶" }, GOOD, Vec2::new(40.0, 22.0)).clicked() {
                let _ = self.tx.send(Cmd::SongPlay(!playing));
            }
            let mut pos = self.p.song_pos.get() as f32;
            let fmt = |t: f32| format!("{}:{:02}", (t / 60.0) as u32, (t % 60.0) as u32);
            let pd = self.play_dur(&song) as f32;
            ui.label(RichText::new(format!("{} / {}", fmt(pos), fmt(pd))).monospace().size(12.0));
            if ui.add(egui::Slider::new(&mut pos, 0.0..=pd).show_value(false)).changed() {
                let _ = self.tx.send(Cmd::SongSeek(pos as f64));
            }
            let mut spd = self.p.song_speed.get() * 100.0;
            if ui.add(egui::Slider::new(&mut spd, 25.0..=150.0).suffix("%").integer().text("speed")).changed() {
                self.p.song_speed.set(spd / 100.0);
            }
            let waiting = self.p.song_waiting.load(Relaxed);
            let wlabel = if waiting { "⏳ Waiting for you" } else { "Wait for me" };
            if ui
                .toggle_value(&mut self.song_wait, RichText::new(wlabel).color(if waiting { YOURS } else { fg() }))
                .on_hover_text("Song pauses at each of YOUR notes until you play them")
                .changed()
            {
                self.p.song_wait.store(self.song_wait, Relaxed);
            }
            let mut sv = self.p.song_vol.get();
            if ui.add(egui::Slider::new(&mut sv, 0.0..=1.0).show_value(false)).on_hover_text("Song volume").changed() {
                self.p.song_vol.set(sv);
            }
            if let Some((si, ii)) = self.set_play {
                if let Some(st) = self.sets.get(si) {
                    let pos = st.items[..=ii.min(st.items.len().saturating_sub(1))].iter().filter(|x| !x.heading).count();
                    let n = st.items.iter().filter(|x| !x.heading).count();
                    ui.label(RichText::new(format!("{} · {pos}/{n}", st.name)).size(12.0).color(YOURS));
                    if ui.button("⏭ Next tune").clicked() {
                        self.set_next();
                    }
                }
            }
            if ui.button("✕").on_hover_text("Close song").clicked() {
                self.set_song(None, 0);
            }
        });
        if let Some(song) = self.song.clone() {
            ui.horizontal_wrapped(|ui| {
                if self.song.is_some() {
                    ui.label(RichText::new("Key").color(text_dim())).on_hover_text("Move the whole tune up or down, in semitones. Your keyboard's Transpose is separate.");
                    let k = self.song_key;
                    if ui.small_button("−").on_hover_text("Down a semitone").clicked() {
                        self.set_song_key(k - 1);
                    }
                    let shown = if k == 0 { "as written".to_string() } else { format!("{:+}", k) };
                    if ui.add(egui::Label::new(RichText::new(shown).strong().monospace()).sense(egui::Sense::click())).on_hover_text("Click to put it back as written").clicked() {
                        self.set_song_key(0);
                    }
                    if ui.small_button("+").on_hover_text("Up a semitone").clicked() {
                        self.set_song_key(k + 1);
                    }
                    if ui.small_button("8va↓").on_hover_text("Down an octave").clicked() {
                        self.set_song_key(k - 12);
                    }
                    if ui.small_button("8va↑").on_hover_text("Up an octave").clicked() {
                        self.set_song_key(k + 12);
                    }
                    if let Some((lo, hi)) = self.instrument_compass() {
                        if ui.small_button("⇕ Fit").on_hover_text(format!("Move the tune by octaves into your instrument's range ({}–{}). Tunes from The Session are written where a fiddle plays them; whistles and pipes play most an octave up.", theory::note_name_oct(lo), theory::note_name_oct(hi))).clicked() {
                            self.fit_tune_octave();
                        }
                    }
                    if self.tune_info.is_some() && self.last_abc.is_some() {
                        let has = self.tune_info.as_ref().map(|i| !i.chords.is_empty()).unwrap_or(false);
                        let mut on = self.s.abc_backing;
                        let r = ui.add_enabled(has, egui::Button::new("🎸 Chords").selected(on && has));
                        let r = r.on_hover_text(if has { "Chords on or off" } else { "This tune has no chord symbols" });
                        if r.clicked() {
                            on = !on;
                            self.s.abc_backing = on;
                            let k = self.song_key;
                            let pos = self.p.song_pos.get();
                            let playing = self.p.song_playing.load(Relaxed);
                            let text = self.last_abc.clone().unwrap();
                            self.load_abc(&text);
                            let _ = self.tx.send(Cmd::SongSeek(pos));
                            if playing {
                                let _ = self.tx.send(Cmd::SongPlay(true));
                            }
                            self.set_song_key(k);
                        }
                    }
                    ui.separator();
                }

                // the melody plays on your instrument, or on the tune's own
                ui.checkbox(&mut self.s.tune_feel, "Feel").on_hover_text("Play the melody like a person: a reel's swing, a jig's lilt, a little push and pull through each phrase, and — on whistles, flutes and other winds — accents, swells and breaths. Off: exactly as written.");
                ui.label(RichText::new("Ornaments").color(text_dim()));
                let orn_names = ["Auto", "Irish", "Highland", "Off", "Klezmer"];
                egui::ComboBox::from_id_salt("tune_orn")
                    .selected_text(orn_names[(self.s.tune_orn as usize).min(4)])
                    .width(78.0)
                    .show_ui(ui, |ui| {
                        for (i, (n, tip)) in [
                            ("Auto", "Irish on uilleann pipes, whistles and flutes; Highland on Scottish pipes; nothing on anything else"),
                            ("Irish", "Cuts, taps, rolls, crans and pops on any tune, on any sound"),
                            ("Highland", "Gracenotes, doublings, grips, taorluaths, throws and birls on any tune"),
                            ("Off", "Just the notes"),
                            ("Klezmer", "Krekhts (the sob at the end of a held note), dreydlekh (quick turns) and glitshn (slides up into a note) on any tune"),
                        ]
                        .iter()
                        .enumerate()
                        {
                            ui.selectable_value(&mut self.s.tune_orn, i as u8, *n).on_hover_text(*tip);
                        }
                    });
                if !self.orn_marks.is_empty() {
                    ui.checkbox(&mut self.s.orn_colour, "colour").on_hover_text("Colour each ornament on the staff by kind");
                }
                if ui.button("?").on_hover_text("How the ornaments work and how they're fingered: Irish, and Highland pipe gracings").clicked() {
                    self.orn_help = !self.orn_help;
                    self.orn_help_hl = if self.s.tune_orn == 4 || (self.s.tune_orn == 0 && self.tune_info.as_ref().map(|i| is_klezmer(&i.rhythm, &i.title)).unwrap_or(false)) { 2 } else if self.s.tune_orn == 2 || (self.s.tune_orn == 0 && self.s.drone_mode == 1 && matches!(Self::orn_style(self.s.pipe_idx), Some(crate::ornament::Style::Highland))) { 1 } else { 0 };
                }
                ui.separator();
                self.arrange_ui(ui);
                ui.separator();
                ui.label(RichText::new("Melody on").color(text_dim()));
                let mine = self.s.tune_mine;
                if ui.selectable_label(mine, "your sound").on_hover_text(format!("The tune's melody plays on the instrument you're on ({})", self.preset_name(self.s.main))).clicked() {
                    self.s.tune_mine = true;
                }
                if ui.selectable_label(!mine, "the tune's own").on_hover_text("The tune plays on the instruments written in it").clicked() {
                    self.s.tune_mine = false;
                }
                ui.end_row();
                if self.arr.is_some() {
                    self.arrange_mixer(ui);
                    ui.end_row();
                }
                ui.label(RichText::new("Play along — mute:").color(YOURS)).on_hover_text("Click a part to mute it so YOU play it instead. It turns yellow on the staff and the notes you should hit show there. Turn on \"Wait for me\" and the tune pauses until you hit each note. Click again to hear it played.");
                for ch in 0..16u16 {
                    if song.channels & (1 << ch) == 0 {
                        continue;
                    }
                    let prog = song.programs[ch as usize];
                    let is_tune = self.tune_info.is_some();
                    let inst = if ch == 9 {
                        "Drums".to_string()
                    } else if is_tune && ch == 0 {
                        "Melody".to_string()
                    } else if is_tune && ch == 1 {
                        "Chords".to_string()
                    } else if prog >= 0 {
                        self.presets.iter().find(|p| p.bank == 0 && p.prog == prog as i32).map(|p| p.name.clone()).unwrap_or(format!("Prog {}", prog + 1))
                    } else {
                        "Piano".into()
                    };
                    let on = self.song_user & (1 << ch) != 0;
                    let txt = RichText::new(if self.tune_info.is_some() { format!("{}{}", if on { "🔇 " } else { "" }, inst) } else { format!("{}{} · {} ({})", if on { "🔇 " } else { "" }, ch + 1, inst, song.notes_per_ch[ch as usize]) }).size(11.5).color(if on { Color32::BLACK } else { fg() });
                    if ui.add(egui::Button::new(txt).fill(if on { YOURS } else { card_hi() }).corner_radius(10.0)).clicked() {
                        self.song_user ^= 1 << ch;
                        self.p.song_user.store(self.song_user, Relaxed);
                    }
                }
            });
        }
    }

    // ---------- visualisations ----------
    fn chord_label(&self, painter: &egui::Painter, rect: Rect) {
        let mut keys: Vec<u8> = (0..128u8).filter(|k| self.held[0][*k as usize] > 0).collect();
        if keys.is_empty() {
            keys = (0..128u8).filter(|k| self.held[2][*k as usize] > 0).collect();
        }
        if let Some((big, small)) = theory::name_chord(&keys, &self.speller()) {
            painter.text(rect.left_top() + Vec2::new(14.0, 8.0), Align2::LEFT_TOP, big, FontId::proportional(34.0), fg());
            painter.text(rect.left_top() + Vec2::new(16.0, 50.0), Align2::LEFT_TOP, small, FontId::proportional(14.0), text_dim());
        }
    }

    fn waterfall(&self, ui: &mut egui::Ui, rect: Rect) {
        let (lo, hi) = self.range();
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, deep());
        let now = now_s(&self.t0);
        let mask = self.scale_mask();
        // lanes
        for k in lo..=hi {
            let (x, w, black) = key_x(rect, k, lo, hi);
            if k % 12 == 0 {
                painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0_f32, gray(34)));
            }
            if mask != 0 && mask & (1 << (k % 12)) != 0 {
                let lane = Rect::from_min_max(Pos2::new(x, rect.top()), Pos2::new(x + w, rect.bottom()));
                let c = if k % 12 == ROOTS[self.s.scale_root].1 { GOOD.gamma_multiply(0.13) } else { GOOD.gamma_multiply(if black { 0.06 } else { 0.05 }) };
                painter.rect_filled(lane, 0.0, c);
            }
        }
        if let Some(song) = &self.song {
            // Synthesia style: song notes fall onto the keys
            let pos = self.view_pos();
            let speed = 160.0f64;
            let horizon = rect.height() as f64 / speed;
            let gstate = self.game.as_ref().filter(|g| Arc::ptr_eq(&g.chart, song));
            let now = now_s(&self.t0);
            for (i, n) in song.notes.iter().enumerate() {
                if n.start > pos + horizon {
                    break;
                }
                if n.end < pos - 0.6 || n.key < lo || n.key > hi || n.ch == 9 {
                    continue;
                }
                let (x, w, black) = key_x(rect, n.key, lo, hi);
                let yours = self.song_user & (1 << n.ch) != 0 || gstate.map(|g| g.mask & (1 << n.ch) != 0).unwrap_or(false);
                let judged = gstate.map(|g| g.state[i]).unwrap_or(game::J_PENDING);
                if judged != game::J_PENDING && judged != game::J_MISS {
                    // hit: burst at the hit line, then gone
                    let age = (now - gstate.unwrap().hit_at[i]) as f32;
                    if age < 0.35 {
                        let c = match judged {
                            game::J_PERFECT => YOURS,
                            game::J_GREAT => GOOD,
                            _ => ARP,
                        };
                        let grow = 1.0 + age * 3.0;
                        let r = Rect::from_center_size(Pos2::new(x + w / 2.0, rect.bottom() - 6.0), Vec2::new(w * grow, 18.0 * grow));
                        painter.rect_filled(r, 6.0, c.gamma_multiply(1.0 - age / 0.35));
                    }
                    continue;
                }
                if n.end < pos {
                    continue;
                }
                let yb = rect.bottom() - ((n.start - pos) * speed) as f32;
                let yt = rect.bottom() - ((n.end - pos) * speed) as f32;
                let base = if judged == game::J_MISS { BAD } else if yours { YOURS } else { SONG };
                let col = if black { base.gamma_multiply(0.75) } else { base };
                let r = Rect::from_min_max(Pos2::new(x + 1.0, yt.max(rect.top())), Pos2::new(x + w - 1.0, yb.min(rect.bottom() + 40.0)));
                painter.rect_filled(r, 3.0, if yours { col } else { col.gamma_multiply(0.6) });
                if yours && judged == game::J_PENDING {
                    painter.rect_stroke(r, 3.0, Stroke::new(1.0_f32, fg().gamma_multiply(0.5)), StrokeKind::Inside);
                }
            }
            // hit line (glows in Game mode)
            if self.game.is_some() {
                for i in 0..12 {
                    let h = 3.0 * i as f32;
                    let band = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - h - 3.0), Pos2::new(rect.right(), rect.bottom() - h));
                    painter.rect_filled(band, 0.0, YOURS.gamma_multiply(0.10 * (1.0 - i as f32 / 12.0)));
                }
            }
            painter.line_segment([Pos2::new(rect.left(), rect.bottom() - 1.0), Pos2::new(rect.right(), rect.bottom() - 1.0)], Stroke::new(2.0_f32, YOURS.gamma_multiply(0.5)));
            if let Some(g) = self.game.as_ref() {
                let now = now_s(&self.t0);
                // judgement pop-ups float up from the hit line
                for pp in &g.popups {
                    if pp.key < lo || pp.key > hi {
                        continue;
                    }
                    let (x, w, _) = key_x(rect, pp.key, lo, hi);
                    let age = (now - pp.t) as f32;
                    let c = match pp.kind {
                        game::J_PERFECT => YOURS,
                        game::J_GREAT => GOOD,
                        game::J_GOOD => ARP,
                        _ => BAD,
                    };
                    painter.text(Pos2::new(x + w / 2.0, rect.bottom() - 34.0 - age * 70.0), Align2::CENTER_CENTER, pp.text, FontId::proportional(17.0), c.gamma_multiply((1.0 - age / 0.8).max(0.0)));
                }
                // combo + score
                if g.combo >= 3 {
                    let pulse = if g.combo % 25 == 0 { 1.25 } else { 1.0 };
                    painter.text(rect.center_top() + Vec2::new(0.0, 46.0), Align2::CENTER_CENTER, format!("{}", g.combo), FontId::proportional(54.0 * pulse), YOURS.gamma_multiply(0.9));
                    painter.text(rect.center_top() + Vec2::new(0.0, 84.0), Align2::CENTER_CENTER, "COMBO", FontId::proportional(14.0), text_dim());
                }
                // streak glow
                if g.combo >= 25 {
                    painter.rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(3.0_f32, YOURS.gamma_multiply(0.35)), StrokeKind::Inside);
                }
            }
            // your notes still glow at the bottom
            for b in self.bars.iter().filter(|b| b.end.is_none() && b.key >= lo && b.key <= hi) {
                let (x, w, _) = key_x(rect, b.key, lo, hi);
                let r = Rect::from_min_max(Pos2::new(x, rect.bottom() - 16.0), Pos2::new(x + w, rect.bottom()));
                painter.rect_filled(r, 2.0, SRC_COL[(b.src as usize).min(2)]);
            }
            if self.p.song_waiting.load(Relaxed) {
                painter.text(rect.right_top() + Vec2::new(-14.0, 10.0), Align2::RIGHT_TOP, "⏳ your turn — play the yellow notes", FontId::proportional(18.0), YOURS);
            }
        } else {
            // free play: what you play rises from the keys
            let speed = 110.0f64;
            for b in &self.bars {
                if b.key < lo || b.key > hi {
                    continue;
                }
                let end = b.end.unwrap_or(now);
                let yb = rect.bottom() - ((now - end) * speed) as f32;
                let yt = rect.bottom() - ((now - b.start) * speed) as f32;
                if yb < rect.top() {
                    continue;
                }
                let (x, w, black) = key_x(rect, b.key, lo, hi);
                let mut col = SRC_COL[(b.src as usize).min(2)];
                if mask != 0 && b.src == src::LIVE && mask & (1 << (b.key % 12)) == 0 {
                    col = BAD;
                }
                let a = 0.45 + 0.55 * (b.vel as f32 / 127.0);
                let col = if black { col.gamma_multiply(0.8 * a) } else { col.gamma_multiply(a) };
                let r = Rect::from_min_max(Pos2::new(x + 1.5, yt.max(rect.top())), Pos2::new(x + w - 1.5, yb));
                painter.rect_filled(r, 3.0, col);
            }
        }
        self.chord_label(&painter, rect);
        if self.bars.is_empty() && self.song.is_none() {
            painter.text(rect.center(), Align2::CENTER_CENTER, "Just play.", FontId::proportional(40.0), gray(60));
            painter.text(rect.center() + Vec2::new(0.0, 36.0), Align2::CENTER_CENTER, "No keyboard? Your computer keys A W S E D F T G Y H U J K play notes · Z / X shift octave", FontId::proportional(14.0), gray(80));
        }
    }

    /// Draw a SMuFL glyph (Bravura) with its baseline at `y`. `space` = staff space in px.
    fn glyph(&self, painter: &egui::Painter, ch: char, x: f32, y: f32, space: f32, col: Color32) -> f32 {
        let font = FontId::new(space * 4.0, FontFamily::Name("music".into()));
        let galley = painter.layout_no_wrap(ch.to_string(), font, col);
        let base = galley.rows.first().map(|r| r.pos.y + r.row.glyphs.first().map(|g| g.pos.y).unwrap_or(0.0)).unwrap_or(0.0);
        let w = galley.size().x;
        painter.galley(Pos2::new(x, y - base), galley, col);
        w
    }

    /// (treble staff only, written an octave up on a "treble 8" clef), from the Staff setting:
    /// Auto puts a single melody (a tune) on one treble staff, songs with a bass on the grand staff.
    fn staff_kind(&self) -> (bool, bool) {
        self.staff_kind_of(self.song.as_ref(), false)
    }

    /// The staff for `song` (`part`: one part of an arrangement — always a melody staff).
    fn staff_kind_of(&self, song: Option<&Arc<Song>>, part: bool) -> (bool, bool) {
        let lowest = song.and_then(|s| {
            let ch = if s.channels & 1 != 0 { 0 } else { s.channels.trailing_zeros() as u8 };
            s.notes.iter().filter(|n| n.ch == ch).map(|n| n.key).min()
        });
        match self.s.staff_mode {
            1 => (true, false),
            2 => (true, true),
            3 => (false, false),
            _ => {
                let melody = part || self.tune_info.is_some() || song.map(|s| s.channels.count_ones() == 1).unwrap_or(false);
                match (melody, lowest) {
                    // a low melody (low whistle, cello tunes): written an octave up, as they're printed
                    (true, Some(l)) if l < 50 => (true, true),
                    (true, _) => (true, false),
                    // nothing loaded: what you play goes on the grand staff
                    _ => (false, false),
                }
            }
        }
    }

    fn score(&self, ui: &mut egui::Ui, rect: Rect) {
        // an arrangement: a staff for each part that plays notes (not the drones), top to bottom
        if let (Some(a), true) = (&self.arr, self.arr_loaded) {
            let staves: Vec<(&'static str, Arc<Song>, u8)> = a.parts.iter().filter(|p| p.role != "Drones").filter_map(|p| a.staves.get(&p.ch).cloned().map(|s| (p.role, s, p.ch))).collect();
            if !staves.is_empty() {
                let pos = self.p.song_pos.get();
                let h = rect.height() / staves.len() as f32;
                for (i, (role, st, ch)) in staves.iter().enumerate() {
                    let r = Rect::from_min_size(Pos2::new(rect.left(), rect.top() + i as f32 * h), Vec2::new(rect.width(), h));
                    let mk: &[(f64, f64, u8, crate::ornament::Mark)] = a.marks.get(&ch).map(|v| v.as_slice()).unwrap_or(&[]);
                    self.score_staff(ui, r, Some(st), pos, i == 0, Some(role), mk);
                    if i > 0 {
                        ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.0_f32, text_dim().gamma_multiply(0.4)));
                    }
                }
                return;
            }
        }
        let song = self.song.clone();
        self.score_staff(ui, rect, song.as_ref(), self.view_pos(), true, None, &self.orn_marks);
    }

    /// One staff (or grand staff) of `song`, scrolling with `pos`. `primary`: the tune's own
    /// staff, with its ornaments, chord names and your part; a part of an arrangement otherwise.
    fn score_staff(&self, ui: &mut egui::Ui, rect: Rect, song_in: Option<&Arc<Song>>, pos_in: f64, primary: bool, title: Option<&str>, marks: &[(f64, f64, u8, crate::ornament::Mark)]) {
        let song_opt: Option<Arc<Song>> = song_in.cloned();
        let song_user = if primary && title.is_none() { self.song_user } else { 0 };
        let painter = ui.painter_at(rect);
        let dark = self.s.score_dark;
        painter.rect_filled(rect, 0.0, if dark { Color32::from_rgb(0x14, 0x17, 0x1c) } else { Color32::from_rgb(0xf3, 0xef, 0xe6) });
        let ink = if dark { Color32::from_rgb(0xd6, 0xdb, 0xe3) } else { Color32::from_rgb(0x1c, 0x1c, 0x22) };
        if let Some(t) = title {
            painter.text(rect.left_top() + Vec2::new(16.0, 4.0), Align2::LEFT_TOP, t, FontId::proportional(12.5), ink.gamma_multiply(0.8));
        }
        // which staff: a tune's melody on one treble staff (ledger lines below), a low one on the
        // tenor-style treble an octave down, or the full grand staff for songs with a bass part
        let (treble_only, oct8) = match title {
            // a harp reads a grand staff
            Some("Harp") => (false, false),
            Some(_) => self.staff_kind_of(song_opt.as_ref(), true),
            None => self.staff_kind(),
        };
        // pipe music: every melody stem points down, the gracenotes' up
        let pipe_stems = title.is_none() && !self.orn_marks.is_empty() && (self.s.tune_orn == 2 || (self.s.tune_orn == 0 && self.s.drone_mode == 1 && matches!(Self::orn_style(self.s.pipe_idx), Some(crate::ornament::Style::Highland))));
        let sp = (rect.height() / if treble_only { 15.0 } else { 19.0 }).clamp(6.0, if treble_only { 14.0 } else { 16.0 }); // staff space
        let half = sp / 2.0;
        let cy = rect.center().y + sp * 0.5 + if treble_only { 6.0 * half } else { 0.0 };
        let y_of = |step: i32| cy - step as f32 * half;
        let left = rect.left() + 14.0;
        let right = rect.right() - 10.0;
        let lines: &[i32] = if treble_only { &[2, 4, 6, 8, 10] } else { &[2, 4, 6, 8, 10, -2, -4, -6, -8, -10] };
        let bottom_line = if treble_only { 2 } else { -10 };
        for &s in lines {
            painter.line_segment([Pos2::new(left, y_of(s)), Pos2::new(right, y_of(s))], Stroke::new(1.0_f32, ink.gamma_multiply(0.7)));
        }
        // brace-ish system line
        painter.line_segment([Pos2::new(left, y_of(10)), Pos2::new(left, y_of(bottom_line))], Stroke::new(2.0_f32, ink));
        let clef_x = left + 6.0;
        if self.music_font {
            self.glyph(&painter, if oct8 { '\u{E052}' } else { '\u{E050}' }, clef_x, y_of(4), sp, ink); // G clef on G4 line
            if !treble_only {
                self.glyph(&painter, '\u{E062}', clef_x, y_of(-4), sp, ink); // F clef on F3 line
            }
        } else {
            painter.text(Pos2::new(clef_x, y_of(6)), Align2::LEFT_CENTER, "G", FontId::proportional(sp * 3.0), ink);
            if oct8 {
                painter.text(Pos2::new(clef_x + sp * 0.8, y_of(-1)), Align2::CENTER_CENTER, "8", FontId::proportional(sp * 1.2), ink);
            }
            if !treble_only {
                painter.text(Pos2::new(clef_x, y_of(-6)), Align2::LEFT_CENTER, "F", FontId::proportional(sp * 3.0), ink);
            }
        }
        // a band's parts are each at their own instrument's written pitch (set when the staff was
        // made), not transposed for the instrument you read for
        let woff = if title.is_some() { 0 } else { WRITTEN[(self.s.written as usize).min(WRITTEN.len() - 1)].1 } + if oct8 { 12 } else { 0 };
        let speller = if self.scale_on {
            let pc = ((ROOTS[self.s.scale_root].1 as i32 + woff).rem_euclid(12)) as u8;
            let ri = ROOTS.iter().position(|r| r.1 == pc).unwrap_or(0);
            Speller::for_scale(ri, &SCALES[self.s.scale_idx.min(SCALES.len() - 1)])
        } else {
            Speller::default_sharps()
        };
        let wk = |k: u8| (k as i32 + woff).clamp(0, 127) as u8;
        // key signature from the scale (letters 0 = C … 6 = B); a mixed scale (freygish, harmonic
        // minor) keeps the majority direction and its odd note gets an accidental
        let mut sig = [0i8; 7];
        if self.scale_on {
            for pc in 0..12usize {
                if speller.in_key & (1 << pc) != 0 {
                    let sp_ = speller.table[pc];
                    if sp_.acc != 0 {
                        sig[sp_.letter as usize] = sp_.acc;
                    }
                }
            }
            let sh = sig.iter().filter(|a| **a > 0).count();
            let fl = sig.iter().filter(|a| **a < 0).count();
            if sh > 0 && fl > 0 {
                let keep_sharps = sh > fl;
                for a in sig.iter_mut() {
                    if (*a > 0) != keep_sharps {
                        *a = 0;
                    }
                }
            }
        }
        let n_sig = sig.iter().filter(|a| **a != 0).count();
        {
            const SHARP_ORDER: [(usize, i32); 7] = [(3, 10), (0, 7), (4, 11), (1, 8), (5, 5), (2, 9), (6, 6)];
            const FLAT_ORDER: [(usize, i32); 7] = [(6, 6), (2, 9), (5, 5), (1, 8), (4, 4), (0, 7), (3, 3)];
            let sharps = sig.iter().any(|a| *a > 0);
            let order = if sharps { SHARP_ORDER } else { FLAT_ORDER };
            let mut i = 0;
            for (letter, step) in order {
                if sig[letter] == 0 {
                    continue;
                }
                let x = left + sp * 3.6 + i as f32 * sp * 1.0;
                for st in if treble_only { vec![step] } else { vec![step, step - 14] } {
                    if self.music_font {
                        self.glyph(&painter, if sharps { '\u{E262}' } else { '\u{E260}' }, x, y_of(st), sp, ink);
                    } else {
                        painter.text(Pos2::new(x + sp * 0.4, y_of(st)), Align2::CENTER_CENTER, if sharps { "♯" } else { "♭" }, FontId::proportional(sp * 1.6), ink);
                    }
                }
                i += 1;
            }
        }
        // time signature (from the tune's M: line), after the key signature
        let meter = self.tune_info.as_ref().map(|i| i.meter.trim().to_string()).filter(|m| !m.is_empty() && m != "none");
        let ts_w = if meter.is_some() { sp * 2.4 } else { 0.0 };
        if let Some(m) = &meter {
            let x = left + sp * 4.0 + n_sig as f32 * sp * 1.0 + if n_sig > 0 { sp * 0.6 } else { 0.0 } + sp * 0.9;
            let staves: Vec<i32> = if treble_only { vec![6] } else { vec![6, -6] };
            for mid in staves {
                if let Some((a, b)) = m.split_once('/') {
                    let f = FontId::proportional(sp * 2.7);
                    painter.text(Pos2::new(x, y_of(mid + 2)), Align2::CENTER_CENTER, a.trim(), f.clone(), ink);
                    painter.text(Pos2::new(x, y_of(mid - 2)), Align2::CENTER_CENTER, b.trim(), f, ink);
                } else {
                    // C = common time, C| = cut time
                    let t = if m.starts_with("C|") { "¢" } else { "C" };
                    painter.text(Pos2::new(x, y_of(mid)), Align2::CENTER_CENTER, t, FontId::proportional(sp * 3.0), ink);
                }
            }
        }
        let has_song = song_opt.is_some();
        let now_x = if has_song { left + (right - left) * 0.3 } else { right - 60.0 };
        // room by the beat, not the second: a quarter note gets ~6 staff spaces at any tempo
        let beat_qpm = song_opt.as_ref().map(|s| s.qpm).unwrap_or_else(|| self.p.bpm.get()).clamp(30.0, 300.0);
        let px_per_s = ((sp * 6.0 * beat_qpm / 60.0) as f64).max(90.0);
        let clip_left = left + sp * 4.0 + n_sig as f32 * sp * 1.0 + if n_sig > 0 { sp * 0.8 } else { 0.0 } + ts_w;
        painter.line_segment([Pos2::new(now_x, y_of(14)), Pos2::new(now_x, y_of(-14))], Stroke::new(1.5_f32, LIVE.gamma_multiply(0.5)));

        // note values: how many quarter notes a duration is, to the nearest written value
        // (whole, dotted half, half, dotted quarter, quarter, dotted eighth, eighth, sixteenth)
        let value_of = |beats: f32| -> (u8, u8, bool) {
            // (head: 0 whole 1 half 2 black, flags, dotted)
            const V: [(f32, u8, u8, bool); 8] = [(4.0, 0, 0, false), (3.0, 1, 0, true), (2.0, 1, 0, false), (1.5, 2, 0, true), (1.0, 2, 0, false), (0.75, 2, 1, true), (0.5, 2, 1, false), (0.25, 2, 2, false)];
            let b = beats.clamp(0.2, 8.0);
            let best = V.iter().min_by(|a, c| (b / a.0).ln().abs().partial_cmp(&(b / c.0).ln().abs()).unwrap()).unwrap();
            (best.1, best.2, best.3)
        };
        // beam: Some((stem up, stem tip y)) = part of a beamed group: that stem, no flags
        let draw_note = |key: u8, x: f32, x_end: f32, col: Color32, tail: bool, beats: Option<f32>, beam: Option<(bool, f32)>| {
            if x < clip_left - 4.0 || x > right {
                return;
            }
            let key = wk(key);
            let (step, spelled) = theory::staff_step(&speller, key);
            // only what the key signature doesn't already say; 9 = natural sign
            let acc = if spelled == sig[step.rem_euclid(7) as usize] { 0 } else if spelled == 0 { 9 } else { spelled };
            let treble = treble_only || key >= 60;
            let y = y_of(step);
            // ledger lines
            let mut ledgers: Vec<i32> = vec![];
            if treble {
                if step <= 0 {
                    let mut s = 0;
                    while s >= step {
                        ledgers.push(s);
                        s -= 2;
                    }
                }
                let mut s = 12;
                while s <= step {
                    ledgers.push(s);
                    s += 2;
                }
            } else {
                if step >= 0 {
                    ledgers.push(0);
                }
                let mut s = -12;
                while s >= step {
                    ledgers.push(s);
                    s -= 2;
                }
            }
            for l in ledgers {
                painter.line_segment([Pos2::new(x - sp * 0.95, y_of(l)), Pos2::new(x + sp * 0.95, y_of(l))], Stroke::new(1.2_f32, ink));
            }
            if tail && x_end > x + sp {
                painter.line_segment([Pos2::new(x, y), Pos2::new(x_end.min(right), y)], Stroke::new(sp * 0.45, col.gamma_multiply(0.35)));
            }
            let (head, flags, dot) = beats.map(value_of).unwrap_or((2, 0, false));
            // stems: up below the middle line of each staff, down from it
            let up = beam.map(|b| b.0).unwrap_or(!pipe_stems && if treble { step < 6 } else { step < -6 });
            let has_stem = beats.is_some() && head != 0;
            let hx0 = x - sp * 0.59;
            let hw = if head == 0 { sp * 1.69 } else { sp * 1.18 };
            if has_stem {
                let (sx, mut y1) = if up { (hx0 + hw - 0.6, y - sp * 3.5) } else { (hx0 + 0.6, y + sp * 3.5) };
                if let Some((_, tip)) = beam {
                    y1 = tip;
                }
                painter.line_segment([Pos2::new(sx, y), Pos2::new(sx, y1)], Stroke::new((sp * 0.12).max(1.2), col));
                if flags > 0 && beam.is_none() {
                    if self.music_font {
                        let g = match (flags, up) {
                            (1, true) => '\u{E240}',
                            (1, false) => '\u{E241}',
                            (_, true) => '\u{E242}',
                            (_, false) => '\u{E243}',
                        };
                        self.glyph(&painter, g, sx - 0.6, y1, sp, col);
                    } else {
                        for f in 0..flags {
                            let fy = if up { y1 + f as f32 * sp * 0.8 } else { y1 - f as f32 * sp * 0.8 };
                            painter.line_segment([Pos2::new(sx, fy), Pos2::new(sx + sp, fy + if up { sp } else { -sp })], Stroke::new(1.5_f32, col));
                        }
                    }
                }
            }
            if dot {
                // on a line the dot sits in the space above
                let dy = if step % 2 == 0 { y_of(step + 1) } else { y };
                painter.circle_filled(Pos2::new(hx0 + hw + sp * 0.45, dy), sp * 0.17, col);
            }
            if self.music_font {
                let g = match head {
                    0 => '\u{E0A2}',
                    1 => '\u{E0A3}',
                    _ => '\u{E0A4}',
                };
                self.glyph(&painter, g, hx0, y, sp, col);
                if acc != 0 {
                    let g = match acc {
                        -2 => '\u{E264}',
                        -1 => '\u{E260}',
                        1 => '\u{E262}',
                        9 => '\u{E261}',
                        _ => '\u{E263}',
                    };
                    self.glyph(&painter, g, x - sp * 1.9, y, sp, col);
                }
            } else {
                if head == 2 {
                    painter.circle_filled(Pos2::new(x, y), half * 1.1, col);
                } else {
                    painter.circle_stroke(Pos2::new(x, y), half * 1.0, Stroke::new(1.6_f32, col));
                }
                if acc != 0 {
                    painter.text(Pos2::new(x - sp * 1.4, y), Align2::CENTER_CENTER, if acc == 9 { "♮".to_string() } else { theory::acc_str(acc).to_string() }, FontId::proportional(sp * 1.6), col);
                }
            }
        };

        let now = now_s(&self.t0);
        if let Some(song) = &song_opt {
            let pos = pos_in;
            let back = ((now_x - clip_left) as f64) / px_per_s;
            let ahead = ((right - now_x) as f64) / px_per_s;
            for b in song.bars.iter() {
                let x = now_x + ((*b - pos) * px_per_s) as f32;
                if x > clip_left && x < right {
                    painter.line_segment([Pos2::new(x - sp * 0.9, y_of(10)), Pos2::new(x - sp * 0.9, y_of(bottom_line))], Stroke::new(1.2_f32, ink.gamma_multiply(0.75)));
                }
            }
            if let Some(info) = self.tune_info.as_ref().filter(|_| primary) {
                let shift = self.song_key + woff;
                for (t, name) in info.chords.iter() {
                    let x = now_x + ((*t - pos) * px_per_s) as f32;
                    if x > clip_left && x < right {
                        painter.text(Pos2::new(x - sp * 0.6, y_of(16)), Align2::LEFT_BOTTOM, theory::transpose_chord(name, shift, speller.table[10].acc < 0), FontId::proportional((sp * 1.5).clamp(12.0, 20.0)), ink.gamma_multiply(0.85));
                    }
                }
            }
            // a tune's chord backing is shown as names, not a pile of notes (unless it's your part)
            let melody_only = self.tune_info.is_some() && title.is_none();
            let mut vis: Vec<(f64, u8, f32, f32, Color32, f32)> = Vec::new();
            for n in song.notes.iter() {
                if n.start > pos + ahead {
                    break;
                }
                if n.end < pos - back || n.ch == 9 {
                    continue;
                }
                if melody_only && n.ch != 0 && song_user & (1 << n.ch) == 0 {
                    continue;
                }
                let yours = song_user & (1 << n.ch) != 0;
                if song_user != 0 && !yours {
                    continue; // only show your part when you've picked one
                }
                let x = now_x + ((n.start - pos) * px_per_s) as f32;
                let xe = now_x + ((n.end - pos) * px_per_s) as f32;
                let col = if yours { if dark { YOURS } else { Color32::from_rgb(0xb0, 0x7a, 0x00) } } else { ink };
                vis.push((n.start, n.key, x, xe, col, ((n.end - n.start) as f32 * song.qpm / 60.0).max(0.01)));
            }
            // beam eighths and shorter together a beat at a time (a dotted crotchet in 6/8, 9/8, 12/8),
            // as printed music does; a tune's melody needs no duration bars on top of that
            let compound = song.compound.unwrap_or(false);
            let unit = if compound { 1.5 } else { 1.0 } * 60.0 / song.qpm.max(1.0) as f64;
            let group_of = |t: f64| -> (usize, i64) {
                let bi = song.bars.partition_point(|b| *b <= t + 1e-6);
                let b0 = if bi == 0 { 0.0 } else { song.bars[bi - 1] };
                (bi, ((t - b0 + 1e-4) / unit).floor() as i64)
            };
            let tails = !melody_only;
            let mut i = 0;
            while i < vis.len() {
                let g = group_of(vis[i].0);
                let mut j = i;
                while j < vis.len() && group_of(vis[j].0) == g && value_of(vis[j].5).1 > 0 && (j == i || (vis[j].0 - vis[j - 1].0) > 0.01) {
                    j += 1;
                }
                if j - i >= 2 {
                    // one stem direction for the group: by its average height (pipe music: always down)
                    let steps: Vec<i32> = vis[i..j].iter().map(|v| theory::staff_step(&speller, wk(v.1)).0).collect();
                    let mid = if treble_only || vis[i].1 >= 60 { 6 } else { -6 };
                    let avg = steps.iter().sum::<i32>() as f32 / steps.len() as f32;
                    let up = !pipe_stems && avg < mid as f32;
                    let tip = if up { steps.iter().map(|s| y_of(*s)).fold(f32::MAX, f32::min) - sp * 3.0 } else { steps.iter().map(|s| y_of(*s)).fold(f32::MIN, f32::max) + sp * 3.0 };
                    let mut stems = Vec::new();
                    for v in &vis[i..j] {
                        draw_note(v.1, v.2, v.3, v.4, tails, Some(v.5), Some((up, tip)));
                        let hx0 = v.2 - sp * 0.59;
                        stems.push((if up { hx0 + sp * 1.18 - 0.6 } else { hx0 + 0.6 }, value_of(v.5).1, v.4));
                    }
                    let bw = (sp * 0.45).max(2.5);
                    let dir = if up { 1.0 } else { -1.0 };
                    // the main beam, then a second for runs of sixteenths (a stub for a lone one)
                    painter.line_segment([Pos2::new(stems[0].0, tip), Pos2::new(stems[stems.len() - 1].0, tip)], Stroke::new(bw, stems[0].2));
                    let y2 = tip + dir * sp * 0.75;
                    let mut k = 0;
                    while k < stems.len() {
                        if stems[k].1 >= 2 {
                            let mut e = k;
                            while e + 1 < stems.len() && stems[e + 1].1 >= 2 {
                                e += 1;
                            }
                            let (x0, x1) = if e > k { (stems[k].0, stems[e].0) } else if k + 1 < stems.len() { (stems[k].0, stems[k].0 + sp * 1.1) } else { (stems[k].0 - sp * 1.1, stems[k].0) };
                            painter.line_segment([Pos2::new(x0, y2), Pos2::new(x1, y2)], Stroke::new(bw, stems[k].2));
                            k = e + 1;
                        } else {
                            k += 1;
                        }
                    }
                    i = j;
                } else {
                    let v = vis[i];
                    draw_note(v.1, v.2, v.3, v.4, tails, Some(v.5), None);
                    i += 1;
                }
            }
        }
        // ornaments: small grace notes before the written note, ~ over rolls, ʼ over pops
        if let (Some(_), false) = (&song_opt, marks.is_empty()) {
            let pos = pos_in;
            let mut seen: Vec<&'static str> = Vec::new();
            let highland = self.s.tune_orn == 2 || (self.s.tune_orn == 0 && self.s.drone_mode == 1 && matches!(Self::orn_style(self.s.pipe_idx), Some(crate::ornament::Style::Highland)));
            for (t, t_end, key, mk) in marks.iter() {
                let x = now_x + ((*t - pos) * px_per_s) as f32;
                let x_end = now_x + ((*t_end - pos) * px_per_s) as f32;
                if x < clip_left + sp * 3.0 || x > right {
                    continue;
                }
                let col = if self.s.orn_colour { orn_colour(mk.name, dark) } else { ink.gamma_multiply(0.75) };
                if !seen.contains(&mk.name) {
                    seen.push(mk.name);
                }
                let gs = sp * 0.62; // grace notehead size
                let n = mk.graces.len();
                for (j, g) in mk.graces.iter().enumerate() {
                    let gx = x - sp * 1.5 - (n - 1 - j) as f32 * gs * 1.5;
                    let (step, _) = theory::staff_step(&speller, wk(*g));
                    let gy = y_of(step);
                    if *g >= 60 && step >= 12 {
                        let mut l = 12;
                        while l <= step {
                            painter.line_segment([Pos2::new(gx - gs * 0.9, y_of(l)), Pos2::new(gx + gs * 0.9, y_of(l))], Stroke::new(1.0_f32, ink.gamma_multiply(0.8)));
                            l += 2;
                        }
                    }
                    painter.add(egui::Shape::ellipse_filled(Pos2::new(gx, gy), Vec2::new(gs * 0.55, gs * 0.4), col));
                    let sx = gx + gs * 0.5;
                    let top = y_of(step + 5);
                    painter.line_segment([Pos2::new(sx, gy), Pos2::new(sx, top)], Stroke::new(1.1_f32, col));
                    if n == 1 {
                        if highland {
                            // pipe music: a single gracenote carries three flags, no slash
                            for f in 0..3 {
                                let fy = top + f as f32 * gs * 0.55;
                                painter.line_segment([Pos2::new(sx, fy), Pos2::new(sx + gs * 0.7, fy + gs * 0.8)], Stroke::new(1.1_f32, col));
                            }
                        } else {
                            // a single grace: flag and slash (an acciaccatura)
                            painter.line_segment([Pos2::new(sx, top), Pos2::new(sx + gs * 0.7, top + gs * 0.9)], Stroke::new(1.1_f32, col));
                            painter.line_segment([Pos2::new(sx - gs * 0.6, top + gs * 1.6), Pos2::new(sx + gs * 0.7, top + gs * 0.5)], Stroke::new(1.0_f32, col));
                        }
                    }
                }
                if n > 1 {
                    // several: one beam across their stems
                    let x0 = x - sp * 1.5 - (n - 1) as f32 * gs * 1.5 + gs * 0.5;
                    let x1 = x - sp * 1.5 + gs * 0.5;
                    let top = mk.graces.iter().map(|g| theory::staff_step(&speller, wk(*g)).0 + 5).max().unwrap_or(14);
                    let yb = y_of(top);
                    // two beams; pipe music beams its gracenotes three deep
                    for b in 0..if highland { 3 } else { 2 } {
                        let by = yb + b as f32 * gs * 0.55;
                        painter.line_segment([Pos2::new(x0, by), Pos2::new(x1, by)], Stroke::new(2.0_f32, col));
                    }
                }
                // graces inside the note, where they fall along it: a roll's cut and tap, a cran's
                // cuts — so "dum-dum-DAH-dum" shows as the pulses it is
                for (g, f) in mk.inside.iter() {
                    let gx = x + (x_end - x) * f;
                    let (step, _) = theory::staff_step(&speller, wk(*g));
                    let gy = y_of(step);
                    if *g >= 60 && step >= 12 {
                        let mut l = 12;
                        while l <= step {
                            painter.line_segment([Pos2::new(gx - gs * 0.9, y_of(l)), Pos2::new(gx + gs * 0.9, y_of(l))], Stroke::new(1.0_f32, ink.gamma_multiply(0.8)));
                            l += 2;
                        }
                    }
                    painter.add(egui::Shape::ellipse_filled(Pos2::new(gx, gy), Vec2::new(gs * 0.55, gs * 0.4), col));
                    let sx = gx + gs * 0.5;
                    let top = y_of(step + 5);
                    painter.line_segment([Pos2::new(sx, gy), Pos2::new(sx, top)], Stroke::new(1.1_f32, col));
                    painter.line_segment([Pos2::new(sx, top), Pos2::new(sx + gs * 0.7, top + gs * 0.9)], Stroke::new(1.1_f32, col));
                }
                if let Some(sign) = mk.sign {
                    let (step, _) = theory::staff_step(&speller, wk(*key));
                    painter.text(Pos2::new(x, y_of(step.max(10) + 4)), Align2::CENTER_BOTTOM, sign, FontId::proportional(sp * 2.2), col);
                }
            }
            if self.s.orn_colour && !seen.is_empty() {
                let mut lx = right - 6.0;
                let ly = rect.bottom() - 8.0;
                for nm in seen.iter().rev() {
                    let g = painter.layout_no_wrap(nm.to_string(), FontId::proportional(11.5), orn_colour(nm, dark));
                    lx -= g.size().x;
                    painter.galley(Pos2::new(lx, ly - g.size().y), g, ink);
                    lx -= 12.0;
                }
            }
        }
        for b in &self.bars {
            let end = b.end.unwrap_or(now);
            let x = now_x - ((now - b.start) * px_per_s) as f32;
            let xe = now_x - ((now - end) * px_per_s) as f32;
            if xe < clip_left {
                continue;
            }
            let mut col = match (b.src, dark) {
                (src::LIVE, false) => Color32::from_rgb(0xd9, 0x5f, 0x0e),
                (src::ARP, false) => Color32::from_rgb(0x0a, 0x8c, 0xb0),
                (_, false) => Color32::from_rgb(0x6c, 0x45, 0xc8),
                (src::LIVE, true) => LIVE,
                (src::ARP, true) => ARP,
                (_, true) => LOOPC,
            };
            if self.scale_on && b.src == src::LIVE && self.scale_mask() & (1 << (b.key % 12)) == 0 {
                col = if dark { BAD } else { Color32::from_rgb(0xd0, 0x20, 0x30) };
            }
            // what you play is measured against the tempo (a held note grows as you hold it)
            let qpm = self.p.bpm.get().max(30.0);
            draw_note(b.key, x, xe, col, true, Some(((end - b.start) as f32 * qpm / 60.0).max(0.01)), None);
        }
        if self.scale_on && self.walk && !self.walk_seq.is_empty() {
            let k = self.walk_seq[self.walk_pos];
            let pulse = ((now * 5.0).sin() * 0.5 + 0.5) as f32;
            draw_note(k, now_x + 36.0, now_x + 36.0, (if dark { GOOD } else { Color32::from_rgb(0x2e, 0x9e, 0x4f) }).gamma_multiply(0.55 + 0.45 * pulse), false, None, None);
            painter.text(Pos2::new(now_x + 36.0, y_of(15)), Align2::CENTER_CENTER, format!("next: {}", speller.name(wk(k) % 12)), FontId::proportional(13.0), Color32::from_rgb(0x2e, 0x9e, 0x4f));
        }
        // chord name in ink
        let mut keys: Vec<u8> = (0..128u8).filter(|k| self.held[0][*k as usize] > 0).collect();
        if keys.is_empty() {
            keys = (0..128u8).filter(|k| self.held[2][*k as usize] > 0).collect();
        }
        let keys: Vec<u8> = keys.into_iter().map(wk).collect();
        if woff != 0 {
            painter.text(Pos2::new(right - 8.0, rect.top() + 6.0), Align2::RIGHT_TOP, format!("written for {}", WRITTEN[(self.s.written as usize).min(WRITTEN.len() - 1)].0), FontId::proportional(11.0), ink.gamma_multiply(0.6));
        }
        if let Some((big, small)) = theory::name_chord(&keys, &speller) {
            painter.text(Pos2::new(left + sp * 5.0, rect.top() + 4.0), Align2::LEFT_TOP, big, FontId::proportional(26.0), ink);
            painter.text(Pos2::new(left + sp * 5.0, rect.top() + 34.0), Align2::LEFT_TOP, small, FontId::proportional(12.0), ink.gamma_multiply(0.6));
        }
    }

    fn piano(&mut self, ui: &mut egui::Ui) {
        let (lo, hi) = self.range();
        let mut rect = ui.available_rect_before_wrap();
        if self.s.kb_size < 88 {
            // mini 88-key overview: where the visible keys sit on a full piano
            let strip = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 12.0));
            rect.min.y += 16.0;
            let p = ui.painter();
            for k in 21..=108u8 {
                let (x, w, b) = key_x(strip, k, 21, 108);
                let r = Rect::from_min_size(Pos2::new(x, strip.top()), Vec2::new(w, if b { 7.0 } else { 12.0 }));
                let inside = k >= lo && k <= hi;
                let base = if b { gray(30) } else { Color32::from_gray(if inside { 200 } else { 95 }) };
                let col = if self.held.iter().any(|h| h[k as usize] > 0) { LIVE } else { base };
                p.rect_filled(if b { r } else { r.shrink2(Vec2::new(0.4, 0.0)) }, 1.0, col);
            }
            let (x0, _, _) = key_x(strip, lo, 21, 108);
            let (x1, w1, _) = key_x(strip, hi, 21, 108);
            p.rect_stroke(Rect::from_min_max(Pos2::new(x0 - 1.0, strip.top() - 1.0), Pos2::new(x1 + w1 + 1.0, strip.bottom() + 1.0)), 2.0, Stroke::new(1.5_f32, LIVE), StrokeKind::Outside);
        }
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let now = now_s(&self.t0);
        let mask = self.scale_mask();
        let big = self.s.kb_size <= 37;
        let root_pc = ROOTS[self.s.scale_root].1;
        let sc_steps = SCALES[self.s.scale_idx.min(SCALES.len() - 1)].steps;
        let sc_char = theory::character(sc_steps).altered;
        let speller = self.speller();
        let walk_target = if self.scale_on && self.walk { self.walk_seq.get(self.walk_pos).copied() } else { None };
        let song_now: Vec<(u8, bool)> = match &self.song {
            Some(s) => {
                let pos = self.view_pos();
                s.notes.iter().take_while(|n| n.start <= pos + 0.02).filter(|n| n.end > pos && n.ch != 9).map(|n| (n.key, self.song_user & (1 << n.ch) != 0)).collect()
            }
            None => vec![],
        };
        let state_col = |k: u8| -> Option<Color32> {
            for s in 0..3 {
                if self.held[s][k as usize] > 0 {
                    return Some(SRC_COL[s]);
                }
            }
            if let Some((_, yours)) = song_now.iter().find(|(kk, _)| *kk == k) {
                return Some(if *yours { YOURS } else { SONG });
            }
            None
        };
        let bh = rect.height() * 0.62;
        let oc = self.inst_range;
        for black in [false, true] {
            for k in lo..=hi {
                let (x, w, b) = key_x(rect, k, lo, hi);
                if b != black {
                    continue;
                }
                let r = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w, if b { bh } else { rect.height() }));
                let base = if b { Color32::from_rgb(0x18, 0x19, 0x1c) } else { Color32::from_rgb(0xf4, 0xf1, 0xea) };
                let in_scale = mask != 0 && mask & (1 << (k % 12)) != 0;
                let iv = (k as i32 - root_pc as i32).rem_euclid(12) as u8;
                let role = if !in_scale {
                    None
                } else if iv == 0 {
                    Some(SC_ROOT)
                } else if sc_char & (1 << iv) != 0 {
                    Some(SC_CHAR)
                } else {
                    Some(if b { SC_BLACK } else { SC_WHITE })
                };
                let keys_style = self.s.scale_style == 0 && mask != 0;
                let mut fill = base;
                if keys_style {
                    fill = match role {
                        Some(c) => c,
                        None if !b => SC_OFF_WHITE,
                        None => Color32::from_rgb(0x0e, 0x0e, 0x10),
                    };
                }
                let held = state_col(k);
                if let Some(c) = held {
                    fill = c;
                }
                let wr = (now - self.wrong[k as usize]) as f32;
                if wr < 0.45 {
                    fill = BAD.gamma_multiply(1.0 - wr / 0.45 * 0.5);
                }
                let shrink = if b { 1.0 } else { 0.7 };
                let kr = r.shrink2(Vec2::new(shrink, 0.0));
                painter.rect_filled(kr, if b { 3.0 } else { 4.0 }, fill);
                if !b {
                    painter.rect_stroke(kr, 4.0, Stroke::new(1.0_f32, gray(90)), StrokeKind::Inside);
                }
                if let Some((olo, ohi)) = oc {
                    if k < olo || k > ohi {
                        // the ocarina can't play this one
                        painter.rect_filled(kr, if b { 3.0 } else { 4.0 }, Color32::from_black_alpha(170));
                    } else if k == olo {
                        let pill = Rect::from_center_size(Pos2::new(r.center().x, r.top() + if b { bh * 0.45 } else { rect.height() * 0.7 }), Vec2::new(r.width() - 2.0, 30.0));
                        painter.rect_filled(pill, 6.0, Color32::from_black_alpha(215));
                        painter.text(pill.center(), Align2::CENTER_CENTER, "lowest\nnote", FontId::proportional(9.5), Color32::WHITE);
                    }
                }
                if keys_style && in_scale {
                    // while a key is held its role still shows as a band at the bottom
                    if held.is_some() {
                        let band = Rect::from_min_max(Pos2::new(kr.left() + 2.0, kr.bottom() - 9.0), Pos2::new(kr.right() - 2.0, kr.bottom() - 3.0));
                        painter.rect_filled(band, 2.0, role.unwrap_or(GOOD));
                    }
                    let strong = matches!(role, Some(c) if c == SC_ROOT || c == SC_CHAR) || b;
                    let ink = if strong { Color32::WHITE } else { Color32::from_rgb(0x14, 0x40, 0x22) };
                    let deg = theory::degree_name(sc_steps, iv);
                    if b {
                        painter.text(Pos2::new(r.center().x, r.bottom() - 12.0), Align2::CENTER_CENTER, deg, FontId::proportional(if big { 13.0 } else { 10.0 }), ink);
                    } else {
                        painter.text(Pos2::new(r.center().x, r.bottom() - 30.0), Align2::CENTER_CENTER, deg, FontId::proportional(if big { 15.0 } else { 12.0 }), ink);
                        painter.text(Pos2::new(r.center().x, r.bottom() - 14.0), Align2::CENTER_CENTER, speller.name(k % 12), FontId::proportional(if big { 13.0 } else { 10.5 }), ink.gamma_multiply(0.85));
                    }
                } else if in_scale {
                    // classic dots
                    let is_root = iv == 0;
                    let cy = if b { r.bottom() - 10.0 } else { r.bottom() - 26.0 };
                    let c = Pos2::new(r.center().x, cy);
                    let dot = if is_root { SC_ROOT } else if sc_char & (1 << iv) != 0 { SC_CHAR } else { GOOD };
                    painter.circle_filled(c, if is_root { 6.0 } else { 4.5 }, dot);
                    if !b {
                        painter.text(Pos2::new(r.center().x, r.bottom() - 12.0), Align2::CENTER_CENTER, speller.name(k % 12), FontId::proportional(10.5), Color32::from_rgb(0x1f, 0x7d, 0x3c));
                    }
                } else if !b && k % 12 == 0 {
                    painter.text(Pos2::new(r.center().x, r.bottom() - 10.0), Align2::CENTER_CENTER, format!("C{}", k / 12 - 1), FontId::proportional(if big { 13.0 } else { 10.0 }), gray(110));
                } else if !b && big {
                    painter.text(Pos2::new(r.center().x, r.bottom() - 10.0), Align2::CENTER_CENTER, theory::NOTE_SHARP[(k % 12) as usize], FontId::proportional(12.0), gray(150));
                }
                if Some(k) == walk_target {
                    let pulse = ((now * 5.0).sin() * 0.5 + 0.5) as f32;
                    painter.rect_stroke(r.shrink(1.5), 4.0, Stroke::new(3.0_f32, YOURS.gamma_multiply(0.5 + 0.5 * pulse)), StrokeKind::Inside);
                }
                let rt = (now - self.right[k as usize]) as f32;
                if rt < 0.35 && self.walk {
                    painter.rect_stroke(r.shrink(1.0), 4.0, Stroke::new(3.0_f32, GOOD.gamma_multiply(1.0 - rt / 0.35)), StrokeKind::Inside);
                }
            }
        }
        // mouse playing (with glissando)
        let pointer_key = |pos: Pos2| -> Option<u8> {
            if !rect.contains(pos) {
                return None;
            }
            if pos.y < rect.top() + bh {
                for k in lo..=hi {
                    let (x, w, b) = key_x(rect, k, lo, hi);
                    if b && pos.x >= x && pos.x < x + w {
                        return Some(k);
                    }
                }
            }
            (lo..=hi).find(|&k| {
                let (x, w, b) = key_x(rect, k, lo, hi);
                !b && pos.x >= x && pos.x < x + w
            })
        };
        let down = resp.is_pointer_button_down_on() || resp.dragged();
        let target = if down { resp.interact_pointer_pos().and_then(pointer_key) } else { None };
        if target != self.mouse_note {
            if let Some(k) = self.mouse_note {
                self.send_note(k, false);
            }
            if let Some(k) = target {
                self.send_note(k, true);
            }
            self.mouse_note = target;
        }
    }

    fn chart_window(&mut self, ctx: &egui::Context) {
        use crate::fingering::{parse, CHARTS};
        if !self.show_chart && !self.docked(3) {
            return;
        }
        let idx = self.s.fing_idx.min(CHARTS.len() - 1);
        let chart = &CHARTS[idx];
        let mut open = true;
        self.dockable(egui::Window::new(format!("{} — every note", chart.name)).open(&mut open).collapsible(false).resizable(true).default_width(980.0), 3).show(ctx, |ui| {
            ui.label(RichText::new(format!("Transcribed from: {}.  ? = hard to read on that chart, please confirm.", chart.source)).size(11.0).color(text_dim()));
            let per_row = 12usize;
            egui::ScrollArea::vertical().max_height(ui.ctx().screen_rect().height() - 160.0).show(ui, |ui| {
            for row in chart.fings.chunks(per_row) {
                let (r, _) = ui.allocate_exact_size(Vec2::new(78.0 * per_row as f32, 230.0), Sense::hover());
                for (i, e) in row.iter().enumerate() {
                    let cell = Rect::from_min_size(r.min + Vec2::new(i as f32 * 78.0, 0.0), Vec2::new(76.0, 230.0));
                    let st = parse(e.states);
                    let label = format!("{}{}", theory::note_name_oct(e.midi), if e.check { " ?" } else { "" });
                    let label = if chart.name.starts_with("Sax") { format!("{label} wr.") } else { label };
                    crate::pipe_art::draw_fingering(ui.painter(), cell, chart, Some(&st), &label, false, if e.check { YOURS } else { fg() });
                }
            }
            });
        });
        if !open {
            self.show_chart = false;
        }
    }

    /// A .zip of charts dropped on the window: its tunes go into a folder of their own in the
    /// songs folder (e.g. songs/TKS Bb Charts/), and My files opens.
    fn import_zip(&mut self, zip_path: &std::path::Path) {
        use std::io::Read;
        let name = zip_path.file_stem().map(|n| n.to_string_lossy().replace('_', " ")).unwrap_or_else(|| "Imported".into());
        let dest = sounds::user_dir().join("songs").join(&name);
        let res = (|| -> Result<usize, String> {
            let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
            let mut z = zip::ZipArchive::new(f).map_err(|e| format!("Not a readable zip: {e}"))?;
            std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
            let mut n = 0;
            for i in 0..z.len() {
                let mut e = z.by_index(i).map_err(|e| e.to_string())?;
                if e.is_dir() {
                    continue;
                }
                let Some(inner) = e.enclosed_name() else { continue };
                let Some(fname) = inner.file_name() else { continue };
                let ext = inner.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
                if !["mid", "midi", "kar", "abc", "mscz", "mscx", "musicxml", "mxl", "xml", "pdf"].contains(&ext.as_str()) || fname.to_string_lossy().starts_with("._") {
                    continue;
                }
                let mut buf = Vec::new();
                e.read_to_end(&mut buf).map_err(|e| e.to_string())?;
                std::fs::write(dest.join(fname), buf).map_err(|e| e.to_string())?;
                n += 1;
            }
            Ok(n)
        })();
        match res {
            Ok(n) => {
                self.song_files = sounds::find_songs();
                self.song_note = Some(format!("✓ Added {n} tunes to My files › {name}"));
                self.tune_tab = 4;
                self.tunes_open = true;
            }
            Err(e) => self.song_err = Some(e),
        }
    }

    /// Files worth listing: a PDF whose MusicXML reading sits next to it shows once, as the reading.
    fn visible_songs(&self) -> Vec<PathBuf> {
        self.song_files
            .iter()
            .filter(|p| {
                let pdf = p.extension().map(|e| e.eq_ignore_ascii_case("pdf")).unwrap_or(false);
                !(pdf && (p.with_extension("mxl").exists() || p.with_extension("musicxml").exists()))
            })
            .cloned()
            .collect()
    }

    /// Where a set's tune could come from: your files, the klezmer collection, The Session.
    /// Best first: (score, label, source).
    fn set_candidates(&self, title: &str, limit: usize) -> Vec<(f32, String, crate::sets::Source)> {
        use crate::sets::{score, Source};
        let mut out: Vec<(f32, String, Source)> = Vec::new();
        for f in self.visible_songs() {
            let stem = f.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            // "Galitzaner Tenzil - Bb" → match on the name, not the part
            let name = stem.rsplit_once(" - ").map(|(a, _)| a.to_string()).unwrap_or(stem.clone());
            let sc = score(title, &name.replace('_', "'"));
            if sc > 0.3 {
                let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                out.push((sc + 0.05, format!("📁 {stem} ·{ext}"), Source::File(f.clone())));
            }
        }
        if let Some(book) = self.coll.book() {
            for t in &book.tunes {
                let sc = score(title, &t.name);
                if sc > 0.3 {
                    if let Some(v) = t.versions.first() {
                        out.push((sc, format!("🎻 {} ({}, klezmer collection)", t.name, v.key), Source::Abc("Klezmer collection".into(), v.text.clone())));
                    }
                }
            }
        }
        if let Some(book) = self.tunes.book() {
            for t in &book.tunes {
                let mut sc = score(title, &t.name);
                for a in &t.aliases {
                    sc = sc.max(score(title, a));
                }
                if sc > 0.5 {
                    out.push((sc - 0.05, format!("☘ {} ({}, The Session)", crate::session::display_name(&t.name), t.kind), Source::Abc("The Session".into(), t.abc(0))));
                }
            }
        }
        out.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        out.truncate(limit);
        out
    }

    /// Look up every tune in a set that hasn't got a source yet.
    fn set_match_all(&mut self, si: usize) {
        let titles: Vec<(usize, String)> = self.sets[si].items.iter().enumerate().filter(|(_, it)| !it.heading && it.source.is_none()).map(|(i, it)| (i, it.title.clone())).collect();
        for (i, t) in titles {
            if let Some((sc, _, src)) = self.set_candidates(&t, 1).into_iter().next() {
                if sc >= 0.75 {
                    self.sets[si].items[i].source = Some(src);
                }
            }
        }
        crate::sets::save(&self.sets);
    }

    /// Load a set's tune and remember where we are in the set.
    fn set_open_item(&mut self, si: usize, ii: usize) -> Option<crate::sets::Source> {
        let src = self.sets.get(si)?.items.get(ii)?.source.clone()?;
        self.set_play = Some((si, ii));
        Some(src)
    }

    /// The next tune in the set being practised (skips headings and tunes not found).
    fn set_next(&mut self) {
        let Some((si, ii)) = self.set_play else { return };
        let n = self.sets.get(si).map(|s| s.items.len()).unwrap_or(0);
        for j in ii + 1..n {
            if self.sets[si].items[j].source.is_some() && !self.sets[si].items[j].heading {
                match self.set_open_item(si, j) {
                    Some(crate::sets::Source::File(f)) => self.load_song_path(&f),
                    Some(crate::sets::Source::Abc(_, t)) => self.load_abc(&t),
                    None => {}
                }
                return;
            }
        }
        self.set_play = None;
    }

    /// Tunes & songs › Sets: paste the setlist from the e-mail, Noodle finds the tunes, practise in order.
    fn sets_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> Option<crate::sets::Source> {
        use crate::sets;
        let mut open = None;
        // the collections have to be loaded to be searched
        if matches!(self.coll.status(), crate::collections::Status::Idle) && crate::collections::downloaded(&crate::collections::SOURCES[0]) {
            self.coll.start(&crate::collections::SOURCES[0], false, ctx.clone());
        }
        if matches!(self.tunes.status(), crate::session::Status::Idle) && crate::session::downloaded() {
            self.tunes.start(false, ctx.clone());
        }
        ui.horizontal(|ui| {
            if !self.sets.is_empty() {
                self.set_cur = self.set_cur.min(self.sets.len() - 1);
                egui::ComboBox::from_id_salt("set_pick").selected_text(RichText::new(&self.sets[self.set_cur].name).strong()).width(260.0).show_ui(ui, |ui| {
                    for (i, st) in self.sets.iter().enumerate() {
                        ui.selectable_value(&mut self.set_cur, i, format!("{}  ({} tunes)", st.name, st.items.iter().filter(|x| !x.heading).count()));
                    }
                });
            }
            if ui.add(egui::Button::new(RichText::new("📋 Paste a setlist").strong().color(Color32::BLACK)).fill(YOURS)).on_hover_text("Paste the list from the e-mail: one tune per line, \"First Set:\" lines become headings").clicked() {
                self.set_pasting = !self.set_pasting;
            }
            if !self.sets.is_empty() {
                if ui.button("🔎 Find missing tunes").on_hover_text("Look up every tune that hasn't got a chart yet (after you add files)").clicked() {
                    let c = self.set_cur;
                    self.set_match_all(c);
                }
                if ui.small_button("🗑 Delete set").clicked() {
                    self.sets.remove(self.set_cur);
                    self.set_cur = 0;
                    self.set_play = None;
                    sets::save(&self.sets);
                }
            }
        });
        if self.set_pasting || self.sets.is_empty() {
            ui.label(RichText::new("Paste the setlist (the tune names, one per line). Noodle looks each one up in your files (charts, MuseScore, MIDI), the klezmer collection and The Session.").size(12.0).color(text_dim()));
            ui.add(egui::TextEdit::multiline(&mut self.set_paste).desired_rows(8).desired_width(f32::INFINITY).hint_text("Setlist for Nov. 18th!\nFirst Set:\nGoldenshteyn Freylekhs No. 17\nAi Raci Ku Ne Draci\n…"));
            ui.horizontal(|ui| {
                let make = ui.add(egui::Button::new(RichText::new("Make the set").strong().color(Color32::BLACK)).fill(GOOD)).clicked();
                if make && self.set_paste.trim().is_empty() {
                    self.song_err = Some("The setlist box is empty: click in it and paste (Ctrl+V), then Make the set".into());
                }
                if make && !self.set_paste.trim().is_empty() {
                    let (mut name, items) = sets::parse_setlist(&self.set_paste);
                    if name.is_empty() {
                        name = format!("Set {}", self.sets.len() + 1);
                    }
                    self.sets.push(sets::Set { name, items });
                    self.set_cur = self.sets.len() - 1;
                    let c = self.set_cur;
                    self.set_match_all(c);
                    self.set_paste.clear();
                    self.set_pasting = false;
                    self.song_err = None;
                    self.song_note = Some(format!("✓ Set made: {}", self.sets[c].name));
                }
                if ui.button("Cancel").clicked() {
                    self.set_pasting = false;
                }
                if let Some(e) = &self.song_err {
                    ui.label(RichText::new(e).color(BAD));
                }
            });
            if self.sets.is_empty() {
                return None;
            }
            ui.separator();
        }
        let si = self.set_cur.min(self.sets.len() - 1);
        let total = self.sets[si].items.iter().filter(|x| !x.heading).count();
        let found = self.sets[si].items.iter().filter(|x| !x.heading && x.source.is_some()).count();
        let learned = self.sets[si].items.iter().filter(|x| !x.heading && x.learned).count();
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{found} of {total} tunes found · {learned} learned")).size(12.5));
            if found > 0 && ui.add(egui::Button::new(RichText::new("▶ Practise the set").strong().color(Color32::BLACK)).fill(GOOD)).on_hover_text("Loads the first tune you haven't ticked as learned; ⏭ in the song bar goes to the next").clicked() {
                if let Some(i) = self.sets[si].items.iter().position(|x| !x.heading && x.source.is_some() && !x.learned).or_else(|| self.sets[si].items.iter().position(|x| x.source.is_some())) {
                    open = self.set_open_item(si, i);
                }
            }
        });
        if found < total {
            ui.label(RichText::new("Not found yet? My files › ➕ Add files… (the chart: PDF, MuseScore, MIDI), then 🔍 next to the tune.").size(11.5).color(text_dim()));
        }
        let mut changed = false;
        let mut remove = None;
        let mut swap = None;
        let mut find_pick: Option<(usize, sets::Source)> = None;
        let n_items = self.sets[si].items.len();
        egui::ScrollArea::vertical().max_height(380.0).id_salt("set_items").show(ui, |ui| {
            let mut num = 0;
            for i in 0..n_items {
                let it = self.sets[si].items[i].clone();
                if it.heading {
                    ui.add_space(6.0);
                    ui.label(RichText::new(it.title.to_uppercase()).size(12.5).strong().color(text_dim()));
                    continue;
                }
                num += 1;
                let playing = self.set_play == Some((si, i));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{num:>2}.")).monospace().color(text_dim()));
                    let mut l = it.learned;
                    if ui.checkbox(&mut l, "").on_hover_text("Learned").changed() {
                        self.sets[si].items[i].learned = l;
                        changed = true;
                    }
                    let title = RichText::new(&it.title).size(14.0).strong().color(if playing { YOURS } else { fg() });
                    match &it.source {
                        Some(src) => {
                            if ui.add(egui::Button::new(title).frame(false)).on_hover_text("Play this one").clicked() {
                                open = self.set_open_item(si, i);
                            }
                            let what = match src {
                                sets::Source::File(f) => format!("📁 {}", f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
                                sets::Source::Abc(from, _) => format!("🎻 {from}"),
                            };
                            ui.label(RichText::new(what).size(11.0).color(text_dim()));
                        }
                        None => {
                            ui.label(title);
                            ui.label(RichText::new("not found").size(11.0).color(BAD));
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("✕").on_hover_text("Take it out of the set").clicked() {
                            remove = Some(i);
                        }
                        if ui.small_button("▼").clicked() && i + 1 < n_items {
                            swap = Some((i, i + 1));
                        }
                        if ui.small_button("▲").clicked() && i > 0 {
                            swap = Some((i - 1, i));
                        }
                        if ui.small_button("🔍").on_hover_text("Choose the chart for this tune").clicked() {
                            if self.set_find == Some(i) {
                                self.set_find = None;
                            } else {
                                self.set_find = Some(i);
                                self.set_find_q = it.title.clone();
                            }
                        }
                    });
                });
                if self.set_find == Some(i) {
                    egui::Frame::new().fill(card_bg()).corner_radius(6.0).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.set_find_q).hint_text("search by name").desired_width(280.0));
                        let cands = self.set_candidates(&self.set_find_q.clone(), 10);
                        if cands.is_empty() {
                            ui.label(RichText::new("Nothing by that name in your files or the collections.").size(11.5).color(text_dim()));
                        }
                        for (_, label, src) in cands {
                            if ui.selectable_label(it.source.as_ref() == Some(&src), label).clicked() {
                                find_pick = Some((i, src));
                            }
                        }
                    });
                }
            }
        });
        if let Some((i, src)) = find_pick {
            self.sets[si].items[i].source = Some(src);
            self.set_find = None;
            changed = true;
        }
        if let Some((a, b)) = swap {
            self.sets[si].items.swap(a, b);
            changed = true;
        }
        if let Some(i) = remove {
            self.sets[si].items.remove(i);
            changed = true;
        }
        if changed {
            sets::save(&self.sets);
        }
        open
    }

    /// Tunes & songs › My files: everything in the songs folders, by kind, with a search box.
    fn my_files_tab(&mut self, ui: &mut egui::Ui) -> Option<PathBuf> {
        let mut pick = None;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.file_search).hint_text("🔍 Search your files").desired_width(220.0));
            if ui.add(egui::Button::new(RichText::new("➕ Add files…").strong().color(Color32::BLACK)).fill(YOURS)).on_hover_text("Charts (PDF), MuseScore, MusicXML, MIDI or ABC files, or a .zip of them").clicked() && self.pick_rx.is_none() {
                let (tx, rx) = crossbeam_channel::bounded(1);
                std::thread::spawn(move || {
                    let picked = rfd::FileDialog::new()
                        .set_title("Add tunes to Noodle")
                        .add_filter("Tunes and charts", &["pdf", "mscz", "mscx", "musicxml", "mxl", "xml", "mid", "midi", "kar", "abc", "zip"])
                        .pick_files()
                        .unwrap_or_default();
                    let _ = tx.send(picked);
                });
                self.pick_rx = Some(rx);
            }
            if ui.button("📂 Open the songs folder").on_hover_text("Put .mid, .mscz, .musicxml or .abc files in here").clicked() {
                let dir = sounds::user_dir().join("songs");
                let _ = std::fs::create_dir_all(&dir);
                let opener = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
                let _ = std::process::Command::new(opener).arg(&dir).spawn();
            }
            if ui.button("↻ Rescan").clicked() {
                self.song_files = sounds::find_songs();
            }
        });
        let has_ms = crate::score::musescore().is_some();
        let has_omr = crate::score::audiveris().is_some();
        ui.label(
            RichText::new(if has_ms {
                "MIDI · MuseScore (.mscz) · MusicXML · ABC. Drag files onto the window to add them. MuseScore is installed, so its files open exactly as written."
            } else {
                "MIDI · MusicXML · ABC. Drag files onto the window to add them. MuseScore files (.mscz) open once MuseScore is installed (musescore.org)."
            })
            .size(11.5)
            .color(text_dim()),
        );
        if has_omr {
            ui.label(
                RichText::new("Sheet music PDFs: Audiveris reads them into notes (half a minute or so; check the result against the page — triplets and repeat endings are where it slips).")
                    .size(11.5)
                    .color(text_dim()),
            );
        }
        match self.omr.state() {
            crate::omr::State::Downloading(got, total) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    let mb = |b: u64| b as f32 / 1_048_576.0;
                    let t = if total > 0 { format!("Getting the sheet-music reader… {:.0} of {:.0} MB", mb(got), mb(total)) } else { format!("Getting the sheet-music reader… {:.0} MB", mb(got)) };
                    ui.label(RichText::new(t).color(YOURS));
                });
                if total > 0 {
                    ui.add(egui::ProgressBar::new(got as f32 / total as f32).desired_width(320.0));
                }
            }
            crate::omr::State::Unpacking => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Unpacking the sheet-music reader…").color(YOURS));
                });
            }
            st => {
                if let crate::omr::State::Failed(e) = &st {
                    ui.label(RichText::new(e).color(BAD).size(11.5));
                }
                if st == crate::omr::State::Done {
                    ui.label(RichText::new("✔ Sheet-music reader ready. Click any PDF to read it.").color(GOOD).size(11.5));
                }
                if !has_omr {
                    ui.horizontal(|ui| {
                        if ui
                            .add(egui::Button::new(RichText::new("⬇ Get the sheet-music reader").color(Color32::BLACK).strong()).fill(YOURS))
                            .on_hover_text(format!("Downloads Audiveris {} (free, AGPL) into Noodle's own folder — about 70 MB, no install or admin rights needed.\n{}", crate::omr::VERSION, crate::omr::url()))
                            .clicked()
                        {
                            self.omr.start(Some(ui.ctx().clone()));
                        }
                        ui.label(RichText::new("Needed to turn sheet-music PDFs into notes · about 70 MB, one time").size(11.5).color(text_dim()));
                    });
                }
            }
        }
        ui.add_space(4.0);
        let q = self.file_search.to_lowercase();
        let kind = |p: &PathBuf| -> u8 {
            match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
                "mid" | "midi" | "kar" => 0,
                "abc" => 2,
                "pdf" => 3,
                _ => 1,
            }
        };
        egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
            if self.song_files.is_empty() {
                ui.label(RichText::new(format!("No files yet. Drop some in {}", sounds::user_dir().join("songs").display())).color(text_dim()));
            }
            for (k, head) in [(0u8, "🎹  MIDI"), (1, "🎼  MuseScore & MusicXML"), (3, "📄  Sheet music (PDF): read by Audiveris"), (2, "📜  ABC")] {
                let visible = self.visible_songs();
                let files: Vec<&PathBuf> = visible.iter().filter(|p| kind(p) == k).filter(|p| q.is_empty() || p.file_name().map(|n| n.to_string_lossy().to_lowercase().contains(&q)).unwrap_or(false)).collect();
                if files.is_empty() {
                    continue;
                }
                ui.label(RichText::new(head).size(12.5).strong().color(text_dim()));
                for f in files {
                    let n = f.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let cur = self.song.as_ref().map(|s| s.name == n).unwrap_or(false);
                    let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if ui.selectable_label(cur, RichText::new(format!("   {n}   ·{ext}")).size(13.5)).on_hover_text(f.display().to_string()).clicked() {
                        pick = Some(f.clone());
                    }
                }
                ui.add_space(4.0);
            }
        });
        pick
    }

    /// Highland pipes with the recorded chanter downloaded: the bagpipe module plays it (one note
    /// at a time over the drones) instead of the model; your own sound comes back afterwards.
    /// The recorded chanter for a pipe, if there is one: Highland (0), uilleann (3).
    /// Which pipes have a real recorded sound: (what's recorded, who recorded it).
    fn pipe_recording(pipe: usize) -> Option<(&'static str, &'static str)> {
        match pipe {
            0 => Some(("chanter and drones", "Harmonic Frontier Audio (chanter, CC BY-NC) and Iain McCurdy (drones, CC BY)")),
            1 => Some(("chanter and drones", "Harmonic Frontier Audio, CC BY-NC (free for non-commercial use)")),
            3 => Some(("chanter, drones and regulators", "Fancy Butler, CC0")),
            9 | 10 => Some(("chanter and drones (a bagpipe in G)", "FreePats / Gilles Sadowski, CC0")),
            _ => None,
        }
    }

    /// A small "REAL" / "MODELLED" tag for a pipe, with what it means on hover.
    fn pipe_sound_tag(&self, ui: &mut egui::Ui, pipe: usize) {
        match (Self::pipe_recording(pipe), Self::rec_pack(pipe)) {
            (Some((what, who)), Some(pk)) => {
                let have = crate::packs::installed(&pk);
                let txt = RichText::new(if have { "● REAL" } else { "⬇ REAL" }).size(10.5).strong().color(Color32::BLACK);
                ui.add(egui::Label::new(txt.background_color(GOOD))).on_hover_text(format!(
                    "Recorded from a real instrument: {what} — {who}.{}",
                    if have { "" } else { " Not downloaded yet: pick it and click Recorded (or Get sounds)." }
                ));
            }
            _ => {
                ui.add(egui::Label::new(RichText::new("MODELLED").size(10.5).color(text_dim()))).on_hover_text("No free recording of this pipe exists to ship, so Noodle synthesises it from measurements and descriptions of real ones.");
            }
        }
    }

    fn rec_pack(pipe: usize) -> Option<crate::packs::Pack> {
        let name = match pipe {
            // Highland: the HFA chanter (a pro recording); the older CC0 one if that's what's here
            0 => {
                let find = |n: &str| crate::packs::PACKS.iter().find(|p| p.name == n).copied();
                let hfa = find("Great Highland chanter (HFA)")?;
                let old = find("Great Highland chanter (recorded)")?;
                return Some(if !crate::packs::installed(&hfa) && crate::packs::installed(&old) { old } else { hfa });
            }
            1 => "Scottish smallpipes (recorded)",
            3 => "Uilleann chanter (recorded)",
            // a central-European pipe in G (FreePats): the nearest real thing to these two
            9 | 10 => "Bagpipe in G (with drones)",
            _ => return None,
        };
        crate::packs::PACKS.iter().find(|p| p.name == name).copied()
    }
    fn regs_pack() -> crate::packs::Pack {
        *crate::packs::PACKS.iter().find(|p| p.name == "Uilleann regulators (recorded)").expect("regs pack")
    }
    /// Hand the recorded regulators to the engine when wanted and downloaded (and take them back when not).
    fn sync_recorded_regs(&mut self) {
        let path = crate::packs::installed_path(&Self::regs_pack());
        let want = self.s.uil_regs_rec && path.exists();
        let have = self.regs_sent.is_some();
        if want && self.regs_sent.as_ref() != Some(&path) {
            self.regs_sent = Some(path.clone());
            match crate::drone_rec::load_regs(&path) {
                Ok(r) => {
                    let _ = self.tx.send(Cmd::RegSet(Some(std::sync::Arc::new(r))));
                }
                Err(e) => eprintln!("recorded regulators: {e}"),
            }
        } else if !want && have {
            self.regs_sent = None;
            let _ = self.tx.send(Cmd::RegSet(None));
        }
    }
    /// The pipes' ornament style for this pipe, if it has one.
    fn orn_style(pipe: usize) -> Option<crate::ornament::Style> {
        match pipe {
            3 => Some(crate::ornament::Style::Irish),
            0..=2 => Some(crate::ornament::Style::Highland),
            _ => None,
        }
    }

    /// A tune's melody on your sound gets a player's feel (lilt, push and pull, accents, breaths)
    /// and, on pipes, whistles and flutes, their ornaments — in the sound only; the score stays plain.
    fn sync_ornaments(&mut self, mine: u16) {
        // an arrangement does its own ornaments, part by part
        if self.arr.is_some() {
            return;
        }
        let Some(song) = self.song.clone() else {
            self.orn_sent.clear();
            self.orn_marks.clear();
            return;
        };
        let forced = matches!(self.s.tune_orn, 1 | 2);
        // the melody channel: the one on your sound, or (ornaments asked for by name) the tune's melody
        let ch = if mine != 0 {
            mine.trailing_zeros() as u8
        } else if song.channels & 1 != 0 {
            0
        } else {
            (0..16u8).filter(|c| *c != 9 && song.channels & (1 << c) != 0).max_by_key(|c| song.notes_per_ch[*c as usize]).unwrap_or(0)
        };
        let on_pipes = mine != 0 && self.s.drone_mode == 1 && Self::orn_style(self.s.pipe_idx).is_some();
        let name = self.preset_name(self.s.main).to_lowercase();
        let winds = !on_pipes && (name.contains("whistle") || (name.contains("flute") && !name.contains("pan")));
        use crate::ornament::Style;
        let style = match self.s.tune_orn {
            1 => Some(Style::Irish),
            2 => Some(Style::Highland),
            3 => None,
            4 => Some(Style::Klezmer),
            // a klezmer tune (by its rhythm or name) gets klezmer ornaments on your sound
            _ if mine != 0 && self.tune_info.as_ref().map(|i| is_klezmer(&i.rhythm, &i.title)).unwrap_or(false) => Some(Style::Klezmer),
            _ if mine == 0 => None,
            _ if on_pipes => {
                if self.s.pipe_orn { Self::orn_style(self.s.pipe_idx) } else { None }
            }
            _ if winds && self.s.pipe_orn => Some(Style::Irish),
            _ => None,
        };
        let feel = mine != 0 && self.s.tune_feel;
        let pipe_style = if on_pipes { Self::orn_style(self.s.pipe_idx) } else { None };
        let lo = song.notes.iter().filter(|n| n.ch == ch).map(|n| n.key).min().unwrap_or(62);
        let hi = song.notes.iter().filter(|n| n.ch == ch).map(|n| n.key).max().unwrap_or(81);
        let tonic = if style == Some(Style::Highland) {
            // Highland: pipe music is written with low A = A4 whatever the drones are tuned to,
            // so a tune in the chanter's G4–A5 compass keeps that; anything else takes low A
            // a tone above the low G at or below its lowest note
            // (a tune that dips below the chanter still gets its gracenotes on High G, not a
            // G in the middle of the staff); only a tune pitched a whole octave away moves it
            {
                let mut ks: Vec<i32> = song.notes.iter().filter(|n| n.ch == ch).map(|n| n.key as i32).collect();
                ks.sort();
                let median = ks.get(ks.len() / 2).copied().unwrap_or(74);
                let _ = (lo, hi);
                (69 + 12 * ((median - 74) as f32 / 12.0).round() as i32).clamp(45, 93) as u8
            }
        } else if on_pipes && pipe_style == style {
            self.p.pipe_tonic.load(Relaxed)
        } else {
            // Irish, D chanter / whistle: the D at or below the tune's lowest note
            lo - ((lo as i32 + 12 - 2) % 12) as u8
        };
        let key = format!("{:p}|{:?}|{}|{}|{}|{}|{}", Arc::as_ptr(&song), style, tonic, mine, feel, on_pipes, ch);
        if key == self.orn_sent {
            return;
        }
        let was = self.orn_sent.contains("|true|") || self.orn_sent.contains("Some(");
        self.orn_sent = key;
        self.orn_marks.clear();
        if style.is_none() && !feel {
            if was {
                let _ = self.tx.send(Cmd::SongSwap(song));
            }
            return;
        }
        let seed = song.name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
        let mut s = if feel { crate::ornament::feel(&song, ch, !on_pipes, seed) } else { (*song).clone() };
        if feel && style == Some(Style::Klezmer) {
            s = crate::ornament::klezmer_feel(&s, ch);
        }
        if let Some(st) = style {
            let felt = crate::ornament::melody(&s, ch);
            let (o, marks) = crate::ornament::apply_marked(&s, ch, st, tonic);
            s = o;
            // the staff shows the tune as written: pin each mark to the written note it came from
            // (Feel moves notes a little, and can add or drop a breath, so match by key and time)
            let plain = crate::ornament::melody(&song, ch);
            self.orn_marks = marks
                .into_iter()
                .filter_map(|(i, mk)| {
                    let f = felt.get(i)?;
                    plain
                        .iter()
                        .filter(|n| n.2 == f.2)
                        .min_by(|a, b| (a.0 - f.0).abs().partial_cmp(&(b.0 - f.0).abs()).unwrap())
                        .filter(|n| (n.0 - f.0).abs() < 0.25)
                        .map(|n| (n.0, n.1, n.2, mk))
                })
                .collect();
        }
        let _ = self.tx.send(Cmd::SongSwap(Arc::new(s)));
    }

    /// Hold (or let go of) the sample set's own drone notes; re-strike when the sound changes.
    fn sync_set_drones(&mut self, want: Vec<(u8, u8)>) {
        let main = self.s.main;
        if self.set_drones_for != Some(main) {
            // a new sound on the channel forgot the old notes
            self.set_drones.clear();
            self.set_drones_for = Some(main);
        }
        if want == self.set_drones {
            return;
        }
        for (k, _) in self.set_drones.iter() {
            if !want.iter().any(|w| w.0 == *k) {
                let _ = self.tx.send(Cmd::RawNote { key: *k, vel: 0 });
            }
        }
        for (k, v) in want.iter() {
            if !self.set_drones.iter().any(|w| w == &(*k, *v)) {
                if self.set_drones.iter().any(|w| w.0 == *k) {
                    let _ = self.tx.send(Cmd::RawNote { key: *k, vel: 0 });
                }
                let _ = self.tx.send(Cmd::RawNote { key: *k, vel: *v });
            }
        }
        self.set_drones = want;
    }

    /// A pipe's recorded drones: the pack, and how many of its drones (from the first) the recording holds.
    fn drone_pack(pipe: usize) -> Option<(crate::packs::Pack, usize)> {
        let (name, n) = match pipe {
            0 => ("Highland drones (recorded)", 3),
            1 => ("Scottish smallpipes drones (recorded)", 2),
            3 => ("Uilleann drones (recorded)", 3),
            _ => return None,
        };
        crate::packs::PACKS.iter().find(|p| p.name == name).map(|p| (*p, n))
    }
    fn drones_rec_wanted(&self, pipe: usize) -> bool {
        match pipe {
            0 => self.s.ghb_drones_rec,
            1 => self.s.ssp_drones_rec,
            3 => self.s.uil_drones_rec,
            _ => false,
        }
    }
    fn set_drones_rec_wanted(&mut self, pipe: usize, on: bool) {
        match pipe {
            0 => self.s.ghb_drones_rec = on,
            1 => self.s.ssp_drones_rec = on,
            3 => self.s.uil_drones_rec = on,
            _ => {}
        }
    }
    /// Recorded drones: wanted, downloaded, loaded, and every drone in the recording switched on.
    /// Returns how many drones (from the first) the recording plays, 0 = none.
    fn drone_rec_on(&mut self) -> usize {
        let pi = self.s.pipe_idx;
        let Some((pk, n)) = Self::drone_pack(pi) else { return 0 };
        let want = self.s.drone_mode == 1 && self.drones_rec_wanted(pi);
        let path = crate::packs::installed_path(&pk);
        if want && path.exists() && self.dloop_sent.as_ref() != Some(&path) {
            self.dloop_sent = Some(path.clone());
            match crate::drone_rec::load(&path) {
                Ok(d) => {
                    self.dloop_native = d.cents;
                    let _ = self.tx.send(Cmd::DroneLoop(Some(std::sync::Arc::new(d))));
                    self.dloop_ok = true;
                }
                Err(e) => {
                    eprintln!("recorded drones: {e}");
                    self.dloop_ok = false;
                }
            }
        }
        let all = self.s.pipe_drones.len() >= n && self.s.pipe_drones[..n].iter().all(|x| *x);
        if want && self.dloop_ok && all { n } else { 0 }
    }
    fn rec_wanted(&self, pipe: usize) -> bool {
        match pipe {
            0 => self.s.ghb_rec,
            1 => self.s.ssp_rec,
            3 => self.s.uil_rec,
            9 | 10 => self.s.gpipe_rec,
            _ => false,
        }
    }
    fn set_rec_wanted(&mut self, pipe: usize, on: bool) {
        match pipe {
            0 => self.s.ghb_rec = on,
            1 => self.s.ssp_rec = on,
            3 => self.s.uil_rec = on,
            9 | 10 => self.s.gpipe_rec = on,
            _ => {}
        }
    }

    fn bank_label(&self) -> String {
        self.s.soundfont.as_ref().and_then(|p| std::path::Path::new(p).file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "your sound bank".into())
    }

    fn sync_recorded_chanter(&mut self) {
        let on = self.s.drone_mode == 1 && !self.acc_mode && !self.oc_mode;
        let pi = self.s.pipe_idx;
        let rec_bp = Self::rec_pack(pi).filter(crate::packs::installed).map(|pk| (sounds::SAMPLE_BANK, sounds::inst_id(&crate::packs::installed_path(&pk))));
        // the chanter sound for this pipe: one you picked from your banks, or its recorded one
        let mut picked = self.s.pipe_sounds.iter().find(|x| x.0 == pi).map(|x| (x.1, x.2));
        // you picked another sound while the pipes are up: it becomes the chanter (over the
        // drones), instead of being put back every frame
        if on {
            if let Some(was) = self.chanter_set {
                if self.s.main != was && Some(self.s.main) != picked {
                    let m = self.s.main;
                    self.s.pipe_sounds.retain(|x| x.0 != pi);
                    self.s.pipe_sounds.push((pi, m.0, m.1));
                    picked = Some(m);
                }
            }
        }
        let bp = if !on {
            None
        } else if let Some(bp) = picked {
            Some(bp)
        } else if self.rec_wanted(pi) {
            rec_bp
        } else {
            None
        };
        if let Some(bp) = bp {
            // rescan once for a sound that isn't listed yet — never every frame
            if bp.0 >= sounds::SAMPLE_BANK && !self.presets.iter().any(|p| (p.bank, p.prog) == bp) && self.rescanned_for != Some(bp) {
                self.rescanned_for = Some(bp);
                self.add_native_presets();
            }
            if self.s.main != bp && self.presets.iter().any(|p| (p.bank, p.prog) == bp) {
                if self.rec_prev_main.is_none() {
                    self.rec_prev_main = Some(self.s.main);
                }
                self.set_preset(false, bp);
            }
        } else if let Some(prev) = self.rec_prev_main.take() {
            self.set_preset(false, prev);
        }
        // only once it has actually become the sound: until then (still loading, just downloaded)
        // a different main is not you picking another sound
        self.chanter_set = if on && bp.is_some() && Some(self.s.main) == bp { bp } else { None };
        self.p.pipe_rec.store(bp.is_some() && Some(self.s.main) == bp, Relaxed);
    }

    /// The uilleann regulators: three rows of keys on the stock, struck singly or a row at a time.
    fn regs_window(&mut self, ctx: &egui::Context) {
        use crate::pipes::{REGS, REG_ROWS};
        let usable = self.s.drone_mode == 1 && self.s.pipe_idx == 3 && !self.acc_mode;
        if !self.regs_open || !usable {
            // (the Uilleann page's picture holds its own key down)
            if self.uil_reg_mouse.is_none() {
                for r in 0..3 {
                    self.p.reg_keys[r].store(0, Relaxed);
                }
            }
            self.reg_mouse = None;
            self.reg_mouse_row = None;
            return;
        }
        let mut open = true;
        let tonic = self.p.pipe_tonic.load(Relaxed) as i32;
        // pipers' names: C natural (not B♯) on a D set
        let nm = |pc: u8| ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "G♯", "A", "B♭", "B"][(pc % 12) as usize].to_string();
        egui::Window::new("Uilleann regulators").open(&mut open).resizable(true).default_size(Vec2::new(620.0, 330.0)).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut on = self.s.regs_on;
                if ui.checkbox(&mut on, "Regulators on").changed() {
                    self.s.regs_on = on;
                }
                let mut lv = self.s.reg_level;
                if ui.add(egui::Slider::new(&mut lv, 0.0..=1.0).show_value(false).text("Level")).changed() {
                    self.s.reg_level = lv;
                }
                ui.separator();
                let pk = Self::regs_pack();
                let have = crate::packs::installed(&pk);
                let busy = matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)));
                let rec = self.s.uil_regs_rec && have;
                let lab = if busy { "⬇ Recorded…" } else if have { "Recorded" } else { "⬇ Recorded" };
                if ui.selectable_label(rec, lab).on_hover_text(pk.credit).clicked() {
                    self.s.uil_regs_rec = true;
                    if !have && !busy {
                        self.dl.start(pk, ui.ctx().clone());
                    }
                }
                if ui.selectable_label(!rec, "Modelled").on_hover_text("Synthesised regulators").clicked() {
                    self.s.uil_regs_rec = false;
                }
                ui.separator();
                let mut lk = self.s.regs_low_keys;
                if ui.checkbox(&mut lk, "Low keys play regulators").on_hover_text("Keys below the chanter's low D strike regulator chords instead of nothing. Only while this window is open.").changed() {
                    self.s.regs_low_keys = lk;
                }
                ui.separator();
                ui.label("Stock on the");
                for (v, t) in [(false, "right"), (true, "left")] {
                    if ui.selectable_label(self.s.regs_left == v, t).clicked() {
                        self.s.regs_left = v;
                    }
                }
            });
            ui.label(
                RichText::new("Click a key, or a row's strip underneath for the whole row (the wrist). Computer keys 1–5 strike rows. With \"Low keys play regulators\" on, the keys below the chanter's low note strike rows by letter: C → C/A/C · B → G · A → D · G → G/D · F♯ → F♯.")
                    .size(11.5)
                    .color(text_dim()),
            );
            // rows from the computer keys 1–5
            let num = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
            let typed: Vec<usize> = ui.input(|i| num.iter().enumerate().filter(|(_, k)| i.key_down(**k)).map(|(n, _)| n).collect());

            let avail = ui.available_size();
            let w = avail.x.max(420.0);
            let h = (w * 0.48).min(avail.y.max(220.0));
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
            let pnt = ui.painter_at(rect);
            // wood
            pnt.rect_filled(rect, 8.0, Color32::from_rgb(120, 34, 20));
            for i in 0..14 {
                let y = rect.top() + rect.height() * (i as f32 + 0.5) / 14.0;
                let a = if i % 2 == 0 { 10 } else { 4 };
                pnt.line_segment([Pos2::new(rect.left() + 6.0, y), Pos2::new(rect.right() - 6.0, y + 3.0)], Stroke::new(2.0, Color32::from_rgba_unmultiplied(0, 0, 0, a)));
            }
            let puck_w = h * 0.30;
            let flip = self.s.regs_left;
            let board = if flip { Rect::from_min_max(rect.min + Vec2::new(10.0, 8.0), Pos2::new(rect.right() - puck_w - 10.0, rect.bottom() - 8.0)) } else { Rect::from_min_max(Pos2::new(rect.left() + puck_w + 10.0, rect.top() + 8.0), rect.max - Vec2::new(10.0, 8.0)) };
            let puck_c = if flip { Pos2::new(rect.right() - puck_w * 0.55, rect.bottom() - puck_w * 0.6) } else { Pos2::new(rect.left() + puck_w * 0.55, rect.bottom() - puck_w * 0.6) };
            let puck_r = puck_w * 0.36;
            let strip_h = board.height() * 0.13;
            let row_h = (board.height() - strip_h) / 3.0;
            let col_w = board.width() / 5.0;
            let col_x = |c: usize| if flip { board.right() - col_w * (c as f32 + 0.5) } else { board.left() + col_w * (c as f32 + 0.5) };
            let key_rect = |r: usize, k: usize| Rect::from_center_size(Pos2::new(col_x(k), board.top() + row_h * (r as f32 + 0.5)), Vec2::new(col_w * 0.78, row_h * 0.62));
            let strip_rect = |c: usize| Rect::from_center_size(Pos2::new(col_x(c), board.bottom() - strip_h * 0.5), Vec2::new(col_w * 0.86, strip_h * 0.8));

            // what the mouse is on
            let pos = resp.interact_pointer_pos().or(resp.hover_pos());
            let mut hover_key = None;
            let mut hover_row = None;
            let mut hover_puck = false;
            if let Some(p) = pos {
                for (r, (_, keys)) in REGS.iter().enumerate() {
                    for k in 0..keys.len() {
                        if key_rect(r, k).contains(p) {
                            hover_key = Some((r, k));
                        }
                    }
                }
                for c in 0..5 {
                    if strip_rect(c).contains(p) {
                        hover_row = Some(c);
                    }
                }
                hover_puck = p.distance(puck_c) < puck_r;
            }
            if resp.is_pointer_button_down_on() {
                self.reg_mouse = hover_key;
                self.reg_mouse_row = hover_row;
            } else {
                self.reg_mouse = None;
                self.reg_mouse_row = None;
            }
            if resp.clicked() && hover_puck {
                let on = self.drone_running;
                self.drone_running = !on;
                if on {
                    let _ = self.tx.send(Cmd::Panic);
                }
            }
            // keys down: mouse + rows (typed or the strip)
            let mut bits = [0u8; 3];
            if let Some((r, k)) = self.reg_mouse {
                bits[r] |= 1 << k;
            }
            for row in typed.iter().copied().chain(self.reg_mouse_row) {
                for r in 0..3 {
                    let k = REG_ROWS[row][r];
                    if k >= 0 {
                        bits[r] |= 1 << k;
                    }
                }
            }
            for r in 0..3 {
                self.p.reg_keys[r].store(bits[r], Relaxed);
            }
            // draw: regulator bodies, keys, strips, puck
            for (r, (name, keys)) in REGS.iter().enumerate() {
                let y = board.top() + row_h * (r as f32 + 0.5);
                let x0 = if flip { col_x(keys.len() - 1) - col_w * 0.5 } else { col_x(0) - col_w * 0.5 };
                let x1 = if flip { col_x(0) + col_w * 0.5 } else { col_x(keys.len() - 1) + col_w * 0.5 };
                pnt.rect_filled(Rect::from_min_max(Pos2::new(x0, y - row_h * 0.16), Pos2::new(x1, y + row_h * 0.16)), 4.0, Color32::from_rgb(28, 36, 58));
                pnt.text(Pos2::new(if flip { x1 - 4.0 } else { x0 + 4.0 }, y - row_h * 0.42), if flip { Align2::RIGHT_TOP } else { Align2::LEFT_TOP }, *name, FontId::proportional(11.0), Color32::from_rgba_unmultiplied(255, 230, 200, 150));
                let sounding = self.p.reg_sounding[r].load(Relaxed);
                for (k, off) in keys.iter().enumerate() {
                    let kr = key_rect(r, k);
                    let note = (tonic + *off as i32).clamp(0, 127) as u8;
                    let down = bits[r] & (1 << k) != 0;
                    let lit = sounding == note;
                    let ivory = if lit { YOURS } else if down { Color32::from_rgb(214, 200, 170) } else if hover_key == Some((r, k)) { Color32::from_rgb(250, 244, 226) } else { Color32::from_rgb(236, 226, 200) };
                    // key: a lever with a round touch at its end
                    let lever = Rect::from_center_size(kr.center(), Vec2::new(kr.width(), kr.height() * 0.42));
                    pnt.rect_filled(lever, kr.height() * 0.2, ivory);
                    let head = Pos2::new(if flip { kr.right() - kr.height() * 0.34 } else { kr.left() + kr.height() * 0.34 }, kr.center().y);
                    pnt.circle_filled(head, kr.height() * 0.42, ivory);
                    pnt.circle_stroke(head, kr.height() * 0.42, Stroke::new(1.0, Color32::from_rgb(150, 130, 100)));
                    pnt.text(head, Align2::CENTER_CENTER, nm(note % 12), FontId::proportional((kr.height() * 0.36).clamp(10.0, 18.0)), Color32::from_rgb(60, 40, 25));
                }
            }
            for c in 0..5 {
                let sr_ = strip_rect(c);
                let down = typed.contains(&c) || self.reg_mouse_row == Some(c);
                let names: Vec<String> = (0..3).filter_map(|r| {
                    let k = REG_ROWS[c][r];
                    (k >= 0).then(|| nm(((tonic + REGS[r].1[k as usize] as i32).rem_euclid(12)) as u8))
                }).collect();
                let fill = if down { YOURS } else if hover_row == Some(c) { Color32::from_rgba_unmultiplied(255, 255, 255, 50) } else { Color32::from_rgba_unmultiplied(0, 0, 0, 70) };
                pnt.rect_filled(sr_, 5.0, fill);
                pnt.text(sr_.center(), Align2::CENTER_CENTER, format!("{} · {}", c + 1, names.join("/")), FontId::proportional(11.5), if down { Color32::BLACK } else { Color32::from_rgb(255, 235, 210) });
            }
            // drone puck
            let on = self.drone_running;
            pnt.circle_filled(puck_c, puck_r, Color32::from_rgb(232, 222, 196));
            pnt.circle_filled(puck_c, puck_r * 0.72, Color32::from_rgb(40, 34, 30));
            pnt.circle_filled(puck_c, puck_r * 0.5, if on { GOOD } else { Color32::from_rgb(220, 205, 170) });
            pnt.circle_filled(puck_c, puck_r * 0.2, Color32::from_rgb(40, 34, 30));
            pnt.text(puck_c + Vec2::new(0.0, puck_r + 4.0), Align2::CENTER_TOP, if on { "drones on" } else { "drones" }, FontId::proportional(11.0), Color32::from_rgb(255, 235, 210));
            if hover_puck {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            ctx.request_repaint();
        });
        if !open {
            self.regs_open = false;
        }
    }

    fn tunes_window(&mut self, ctx: &egui::Context) {
        use crate::session::{self, Status};
        if !self.docked(1) {
            return;
        }
        if matches!(self.tunes.status(), Status::Idle) && session::downloaded() {
            self.tunes.start(false, ctx.clone());
        }
        let mut open = true;
        let mut load: Option<String> = None;
        self.dockable(egui::Window::new("🎵 Tunes & songs").open(&mut open).collapsible(false).resizable(true).default_size([860.0, 560.0]), 1).show(ctx, |ui| {
            // how ABC tunes play back (not for your MIDI/MuseScore files)
            if self.tune_tab != 4 && self.tune_tab != 5 { ui.horizontal(|ui| {
                let mut changed = false;
                changed |= ui.toggle_value(&mut self.s.abc_feel, "♩ Feel").on_hover_text("Accents and swing that fit the tune type: jig lilt, reel drive, hornpipe swing, waltz one, mazurka two").changed();
                changed |= ui.toggle_value(&mut self.s.abc_backing, "🎸 Backing").on_hover_text("Play the tune's chord symbols as an accompaniment, in the style of its time signature").changed();
                if self.s.abc_backing {
                    const BACK: [(&str, i32); 7] = [("Guitar", 25), ("Nylon guitar", 24), ("Piano", 0), ("Accordion", 21), ("Harp", 46), ("Banjo", 105), ("Strings", 48)];
                    let cur = BACK.iter().find(|b| b.1 == self.s.abc_backing_prog).map(|b| b.0).unwrap_or("Guitar");
                    egui::ComboBox::from_id_salt("backing_prog").selected_text(cur).width(110.0).show_ui(ui, |ui| {
                        for (n, p) in BACK {
                            if ui.selectable_value(&mut self.s.abc_backing_prog, p, n).changed() {
                                changed = true;
                            }
                        }
                    });
                }
                if let Some(i) = &self.tune_info {
                    if !i.chords.is_empty() {
                        ui.label(RichText::new(format!("{} chord changes", i.chords.len())).size(11.0).color(text_dim()));
                    } else {
                        ui.label(RichText::new("this tune has no chord symbols").size(11.0).color(text_dim()));
                    }
                }
                if changed {
                    if let Some(t) = self.last_abc.clone() {
                        load = Some(t);
                    }
                }
            }); }
            ui.horizontal(|ui| {
                for (t, n) in [(5u8, "🗂 Sets".to_string()), (4u8, "📁 My files".to_string()), (0, "☘ The Session".to_string()), (3, format!("🎻 {}", crate::collections::SOURCES[0].tab)), (1, "✎ Paste ABC".to_string())] {
                    if ui.selectable_label(self.tune_tab == t, RichText::new(n).size(14.0)).clicked() {
                        self.tune_tab = t;
                    }
                }
                if !self.abc_file.is_empty() {
                    ui.selectable_value(&mut self.tune_tab, 2, RichText::new(format!("ABC file ({})", self.abc_file.len())).size(14.0));
                }
            });
            ui.label(RichText::new("Pick a tune → it loads in the song bar → press ▶, turn on Walk it, or play it in Game mode.").size(11.5).color(text_dim()));
            ui.separator();
            match self.tune_tab {
                5 => {
                    if let Some(src) = self.sets_tab(ui, ctx) {
                        match src {
                            crate::sets::Source::File(f) => self.load_song_path(&f),
                            crate::sets::Source::Abc(_, t) => load = Some(t),
                        }
                    }
                }
                4 => {
                    if let Some(f) = self.my_files_tab(ui) {
                        self.load_song_path(&f);
                    }
                }
                1 => {
                    ui.label(RichText::new("Paste a tune in ABC notation — from abcnotation.com, Norbeck's, FolkWiki, John Chambers' klezmer collection, a tune book, anywhere. Several tunes at once is fine.").size(12.0).color(text_dim()));
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        ui.add(egui::TextEdit::multiline(&mut self.abc_paste).font(egui::TextStyle::Monospace).desired_rows(16).desired_width(f32::INFINITY).hint_text("X:1\nT:Name\nM:6/8\nK:D\n|:FAA dAA|…"));
                    });
                    ui.horizontal(|ui| {
                        if ui.button("▶ Load").clicked() {
                            let tunes = crate::abc::split_tunes(&self.abc_paste);
                            if tunes.len() > 1 {
                                self.abc_file = tunes;
                                self.tune_tab = 2;
                            } else if let Some(t) = tunes.first() {
                                load = Some(t.text.clone());
                            }
                        }
                        if ui.button("Clear").clicked() {
                            self.abc_paste.clear();
                        }
                    });
                }
                3 => {
                    if let Some(t) = self.collection_tab(ui, ctx) {
                        load = Some(t);
                    }
                }
                2 => {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for t in &self.abc_file {
                            if ui.selectable_label(false, &t.title).clicked() {
                                load = Some(t.text.clone());
                            }
                        }
                    });
                }
                _ => match self.tunes.status() {
                    Status::Idle | Status::Failed(_) if !session::downloaded() || matches!(self.tunes.status(), Status::Failed(_)) => {
                        if let Status::Failed(e) = self.tunes.status() {
                            ui.label(RichText::new(e).color(BAD));
                        }
                        ui.label("The Session (thesession.org) is the big community tune book for Irish, Scottish and English trad: 11,000+ tunes, most with several settings, searchable by every name they go by.");
                        ui.label(RichText::new(format!("Noodle downloads its public data export (about 27 MB) once into\n{}\nUpdate it whenever you like; it's refreshed weekly.", session::dir().display())).size(12.0).color(text_dim()));
                        if ui.button(RichText::new("⬇ Download The Session's tunes").size(15.0)).clicked() {
                            self.tunes.start(true, ctx.clone());
                        }
                    }
                    Status::Working(msg) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(msg);
                        });
                    }
                    _ => {
                        let Some(book) = self.tunes.book() else {
                            ui.spinner();
                            return;
                        };
                        ui.horizontal(|ui| {
                            let te = ui.add(egui::TextEdit::singleline(&mut self.tune_q).hint_text(format!("🔍 search {} tunes and their other names…", book.tunes.len())).desired_width(300.0));
                            if te.changed() {
                                self.tune_sel = None;
                            }
                            let kind_label = if self.tune_kind.is_empty() { "All types".to_string() } else { self.tune_kind.clone() };
                            egui::ComboBox::from_id_salt("tune_kind").selected_text(kind_label).show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.tune_kind, String::new(), "All types");
                                for k in session::KINDS {
                                    ui.selectable_value(&mut self.tune_kind, k.to_string(), k);
                                }
                            });
                        });
                        let hits = session::search(&book, &self.tune_q, &self.tune_kind, 400);
                        if self.tune_sel.is_none() {
                            self.tune_sel = hits.first().copied();
                            self.tune_setting = 0;
                        }
                        let avail = (ui.available_height() - 40.0).max(300.0);
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(380.0);
                                egui::ScrollArea::vertical().id_salt("tune_list").max_height(avail).show(ui, |ui| {
                                    if hits.is_empty() {
                                        ui.label(RichText::new("No tunes match.").color(text_dim()));
                                    }
                                    for &i in &hits {
                                        let t = &book.tunes[i];
                                        let key = t.settings.first().map(|s| session::pretty_mode(&s.mode)).unwrap_or_default();
                                        let sel = self.tune_sel == Some(i);
                                        let r = ui.selectable_label(sel, RichText::new(format!("{}   ·  {} · {}", session::display_name(&t.name), t.kind, key)));
                                        if r.clicked() {
                                            self.tune_sel = Some(i);
                                            self.tune_setting = 0;
                                        }
                                        if r.double_clicked() {
                                            load = Some(t.abc(0));
                                        }
                                    }
                                });
                            });
                            ui.separator();
                            ui.vertical(|ui| {
                                let Some(t) = self.tune_sel.and_then(|i| book.tunes.get(i)) else { return };
                                ui.label(RichText::new(session::display_name(&t.name)).size(20.0).strong());
                                if !t.aliases.is_empty() {
                                    let a: Vec<&str> = t.aliases.iter().take(6).map(|s| s.as_str()).collect();
                                    ui.label(RichText::new(format!("Also: {}{}", a.join(" · "), if t.aliases.len() > 6 { " …" } else { "" })).size(12.0).color(text_dim()));
                                }
                                ui.label(format!("{} · {} · in {} tunebooks", t.kind, t.meter, t.pop));
                                let si = self.tune_setting.min(t.settings.len() - 1);
                                let s = &t.settings[si];
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt("tune_setting").selected_text(format!("Setting {} of {} · {}", si + 1, t.settings.len(), session::pretty_mode(&s.mode))).width(260.0).show_ui(ui, |ui| {
                                        for (k, st) in t.settings.iter().enumerate() {
                                            ui.selectable_value(&mut self.tune_setting, k, format!("Setting {} · {} · {}", k + 1, session::pretty_mode(&st.mode), st.by));
                                        }
                                    });
                                    if ui.button(RichText::new("▶ Load").size(15.0)).clicked() {
                                        load = Some(t.abc(si));
                                    }
                                });
                                ui.hyperlink_to("Open on thesession.org", format!("https://thesession.org/tunes/{}#setting{}", t.id, s.id));
                                egui::ScrollArea::vertical().id_salt("tune_abc").max_height(avail - 110.0).show(ui, |ui| {
                                    ui.label(RichText::new(t.abc(si)).monospace().size(11.5));
                                });
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("Tunes from The Session, shared by its community · data to {}", book.updated)).size(11.0).color(text_dim()));
                            if ui.small_button("↻ Update").clicked() {
                                self.tunes.start(true, ctx.clone());
                            }
                            ui.hyperlink_to(RichText::new("♥ Support The Session").size(11.0), "https://thesession.org/donate");
                        });
                    }
                },
            }
        });
        if let Some(text) = load {
            self.load_abc(&text);
        }
        if !open {
            self.tunes_open = false;
        }
    }

    /// A downloaded ABC collection (John Chambers' klezmer tunes): returns ABC to load.
    fn collection_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> Option<String> {
        use crate::collections::{self as coll, Status, SOURCES};
        let src = &SOURCES[0];
        let mut load = None;
        if matches!(self.coll.status(), Status::Idle) && coll::downloaded(src) {
            self.coll.start(src, false, ctx.clone());
        }
        match self.coll.status() {
            Status::Idle | Status::Failed(_) if !coll::downloaded(src) || matches!(self.coll.status(), Status::Failed(_)) => {
                if let Status::Failed(e) = self.coll.status() {
                    ui.label(RichText::new(e).color(BAD));
                }
                ui.label(src.blurb);
                ui.label(RichText::new(format!("Noodle downloads the tune files (a few hundred small text files, about 1 MB) straight from the collection's site at MIT into\n{}", coll::dir(src).display())).size(12.0).color(text_dim()));
                if ui.button(RichText::new("⬇ Download the klezmer tunes").size(15.0)).clicked() {
                    self.coll.start(src, true, ctx.clone());
                }
            }
            Status::Working(msg) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(msg);
                });
            }
            _ => {
                let Some(book) = self.coll.book() else {
                    ui.spinner();
                    return None;
                };
                ui.horizontal(|ui| {
                    if ui.add(egui::TextEdit::singleline(&mut self.coll_q).hint_text(format!("🔍 search {} klezmer tunes…", book.tunes.len())).desired_width(300.0)).changed() {
                        self.coll_sel = None;
                    }
                    let kl = if self.coll_kind.is_empty() { "All types".to_string() } else { self.coll_kind.clone() };
                    egui::ComboBox::from_id_salt("coll_kind").selected_text(kl).show_ui(ui, |ui| {
                        if ui.selectable_value(&mut self.coll_kind, String::new(), "All types").changed() {
                            self.coll_sel = None;
                        }
                        for k in &book.kinds {
                            if ui.selectable_value(&mut self.coll_kind, k.clone(), k).changed() {
                                self.coll_sel = None;
                            }
                        }
                    });
                });
                let hits = coll::search(&book, &self.coll_q, &self.coll_kind, 600);
                if self.coll_sel.is_none() {
                    self.coll_sel = hits.first().copied();
                    self.coll_ver = 0;
                }
                let avail = 430.0;
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(380.0);
                        egui::ScrollArea::vertical().id_salt("coll_list").max_height(avail).show(ui, |ui| {
                            if hits.is_empty() {
                                ui.label(RichText::new("No tunes match.").color(text_dim()));
                            }
                            for &i in &hits {
                                let t = &book.tunes[i];
                                let key = t.versions.first().map(|v| v.key.as_str()).unwrap_or("");
                                let kind = if t.kind.is_empty() { String::new() } else { format!("  ·  {}", t.kind) };
                                let r = ui.selectable_label(self.coll_sel == Some(i), format!("{}{} · {}", t.name, kind, key));
                                if r.clicked() {
                                    self.coll_sel = Some(i);
                                    self.coll_ver = 0;
                                }
                                if r.double_clicked() {
                                    load = Some(t.versions[0].text.clone());
                                }
                            }
                        });
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        let Some(t) = self.coll_sel.and_then(|i| book.tunes.get(i)) else { return };
                        ui.label(RichText::new(&t.name).size(20.0).strong());
                        let mut line = vec![];
                        if !t.kind.is_empty() {
                            line.push(t.kind.clone());
                        }
                        if !t.meter.is_empty() {
                            line.push(t.meter.clone());
                        }
                        ui.label(line.join(" · "));
                        if !t.source.is_empty() {
                            ui.label(RichText::new(&t.source).size(12.0).color(text_dim()));
                        }
                        let vi = self.coll_ver.min(t.versions.len() - 1);
                        let v = &t.versions[vi];
                        ui.horizontal(|ui| {
                            if t.versions.len() > 1 {
                                egui::ComboBox::from_id_salt("coll_ver").selected_text(format!("Version {} of {} · K: {}", vi + 1, t.versions.len(), v.key)).width(260.0).show_ui(ui, |ui| {
                                    for (k, x) in t.versions.iter().enumerate() {
                                        ui.selectable_value(&mut self.coll_ver, k, format!("Version {} · K: {} · {}", k + 1, x.key, x.file));
                                    }
                                });
                            }
                            if ui.button(RichText::new("▶ Load").size(15.0)).clicked() {
                                load = Some(v.text.clone());
                            }
                        });
                        egui::ScrollArea::vertical().id_salt("coll_abc").max_height(avail - 110.0).show(ui, |ui| {
                            ui.label(RichText::new(&v.text).monospace().size(11.5));
                        });
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} · {} files", src.credit, book.files)).size(11.0).color(text_dim()));
                    if ui.small_button("↻ Update").clicked() {
                        self.coll.start(src, true, ctx.clone());
                    }
                    ui.hyperlink_to(RichText::new("Collection home").size(11.0), src.home);
                });
            }
        }
        load
    }

    fn packs_window(&mut self, ctx: &egui::Context) {
        use crate::packs::{self, Status, PACKS};
        // finished downloads: list them and switch to the new sound
        // Download all: keep two going until the queue is empty
        let busy = PACKS.iter().filter(|p| matches!(self.dl.status(p.name), Some(Status::Working(..)))).count();
        for _ in busy..2 {
            match self.dl_queue.pop_front() {
                Some(p) if !packs::installed(p) => self.dl.start(*p, ctx.clone()),
                Some(_) => {}
                None => break,
            }
        }
        for p in PACKS {
            if let Some(Status::Done(path)) = self.dl.status(p.name) {
                if !self.dl_seen.insert(p.name) {
                    continue;
                }
                if self.dl_bulk.contains(p.name) {
                    // part of Download all: just make it available
                    if matches!(p.src, packs::Src::Sf2(..)) {
                        self.sf_paths = sounds::find_soundfonts();
                    } else {
                        self.add_native_presets();
                    }
                } else if matches!(p.src, packs::Src::Sf2(..)) {
                    self.s.soundfont = Some(path.clone());
                    self.load_sf(path);
                } else {
                    self.add_native_presets();
                    self.category = Some(16);
                    self.set_preset(false, (sounds::SAMPLE_BANK, sounds::inst_id(&path)));
                }
            }
        }
        // a recording turned into an instrument: list it, switch to it
        let done = self.rec_job.as_ref().and_then(|j| j.lock().unwrap().take());
        if let Some(r) = done {
            self.rec_job = None;
            match r {
                Ok((path, report)) => {
                    self.add_native_presets();
                    self.set_preset(false, (sounds::SAMPLE_BANK, sounds::inst_id(&path)));
                    let mut rep = vec![format!("✓ Made {}", path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())];
                    rep.extend(report);
                    self.rec_report = Some(rep);
                }
                Err(e) => self.rec_report = Some(vec![format!("✕ {e}")]),
            }
        }
        if !self.packs_open && !self.docked(4) {
            return;
        }
        let mut open = true;
        let mut play: Option<(i32, i32)> = None;
        let mut sf: Option<PathBuf> = None;
        self.dockable(egui::Window::new("🎷 Get sounds").open(&mut open).collapsible(false).resizable(true).default_size([620.0, 600.0]).max_height(if self.docked(4) { 4000.0 } else { 700.0 }), 4).show(ctx, |ui| {
            ui.label(RichText::new("Real recorded instruments, free to download and use. Each one downloads on its own (5–150 MB each; pianos and basses are the big ones), straight from its makers. They appear under Samples in the sound list.").size(12.5).color(text_dim()));
            ui.label(RichText::new(format!("Saved in {}", packs::root().display())).size(11.0).color(text_dim()));
            ui.horizontal(|ui| {
                let missing: Vec<&'static packs::Pack> = PACKS.iter().filter(|p| !packs::installed(p)).collect();
                let queued = self.dl_queue.len();
                let busy = PACKS.iter().filter(|p| matches!(self.dl.status(p.name), Some(Status::Working(..)))).count();
                if queued + busy > 0 {
                    ui.add(egui::Spinner::new());
                    ui.label(RichText::new(format!("Downloading: {busy} now, {queued} waiting")).size(12.5));
                    if ui.button("Stop the rest").on_hover_text("Lets the current ones finish, cancels the waiting ones").clicked() {
                        self.dl_queue.clear();
                    }
                } else if missing.is_empty() {
                    ui.label(RichText::new("✓ You have every sound").color(GOOD));
                } else if ui
                    .add(egui::Button::new(RichText::new(format!("⬇ Download all ({} sounds)", missing.len())).strong().color(Color32::BLACK)).fill(YOURS))
                    .on_hover_text("Fetches every sound you don't have yet, two at a time. Several GB in total: on a fast connection, plan on a while.")
                    .clicked()
                {
                    for p in missing {
                        self.dl_bulk.insert(p.name);
                        self.dl_queue.push_back(p);
                    }
                }
            });
            // your own instrument from one recording of a scale
            ui.horizontal_wrapped(|ui| {
                let busy = self.rec_job.as_ref().map(|j| j.lock().unwrap().is_none()).unwrap_or(false);
                if busy {
                    ui.add(egui::Spinner::new());
                    ui.label("Listening through the recording…");
                } else if ui
                    .button(RichText::new("🎤 Make an instrument from a recording…").strong())
                    .on_hover_text("Recordings of an instrument playing its scale, one steady note at a time (half a second or more each); pick several to combine sessions. Noodle finds the notes, keeps the best take of each, loops them and adds the instrument under Samples. It stays on this computer.")
                    .clicked()
                {
                    if let Some(files) = rfd::FileDialog::new().set_title("One or more recordings of the same instrument").add_filter("Audio", &["wav", "flac", "mp3", "ogg", "m4a", "mp4", "aac"]).pick_files() {
                        let f = files[0].clone();
                        let name = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "My instrument".into());
                        let job = std::sync::Arc::new(std::sync::Mutex::new(None));
                        self.rec_job = Some(job.clone());
                        let c = ctx.clone();
                        std::thread::spawn(move || {
                            let refs: Vec<&std::path::Path> = files.iter().map(|p| p.as_path()).collect();
                            let r = crate::rec_build::build_many(&refs, &name, &sounds::user_dir().join("instruments"), 70.0, 1600.0);
                            *job.lock().unwrap() = Some(r);
                            c.request_repaint();
                        });
                    }
                }
                ui.label(RichText::new("WAV, FLAC, MP3, OGG or M4A").size(11.0).color(text_dim()));
            });
            if let Some(rep) = &self.rec_report {
                for (i, l) in rep.iter().enumerate() {
                    ui.label(RichText::new(l).size(11.5).color(if i == 0 { GOOD } else { text_dim() }));
                }
            }
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut group = "";
                for p in PACKS {
                    if p.group != group {
                        group = p.group;
                        ui.add_space(6.0);
                        ui.label(RichText::new(group.to_uppercase()).size(12.0).strong().color(text_dim()));
                    }
                    ui.horizontal(|ui| {
                        let installed = packs::installed(p);
                        let st = self.dl.status(p.name);
                        ui.vertical(|ui| {
                            ui.set_width(390.0);
                            ui.label(RichText::new(p.name).size(14.5).strong());
                            ui.label(RichText::new(p.credit).size(11.0).color(text_dim()));
                        });
                        match st {
                            Some(Status::Working(n, t)) => {
                                ui.add(egui::ProgressBar::new(n as f32 / t.max(1) as f32).desired_width(150.0).text(format!("{n} / {t}")));
                            }
                            Some(Status::Failed(e)) if !installed => {
                                if ui.button("↻ Retry").on_hover_text(e.clone()).clicked() {
                                    self.dl.start(*p, ctx.clone());
                                }
                                ui.label(RichText::new("failed").color(BAD)).on_hover_text(e);
                            }
                            _ if installed => {
                                let path = packs::installed_path(p);
                                if ui.add(egui::Button::new(RichText::new("▶ Play").color(Color32::BLACK)).fill(GOOD)).clicked() {
                                    if matches!(p.src, packs::Src::Sf2(..)) {
                                        sf = Some(path.clone());
                                    } else {
                                        play = Some((sounds::SAMPLE_BANK, sounds::inst_id(&path)));
                                    }
                                }
                                ui.label(RichText::new("✓").color(GOOD));
                                if ui.small_button("🗑").on_hover_text("Remove").clicked() {
                                    packs::remove(p);
                                    self.dl_seen.remove(p.name);
                                    self.add_native_presets();
                                }
                            }
                            _ => {
                                if ui.button("⬇ Get").clicked() {
                                    self.dl.start(*p, ctx.clone());
                                }
                            }
                        }
                    });
                }
                ui.add_space(10.0);
                ui.label(RichText::new("Got other instruments? Drop any .sfz or Decent Sampler .dspreset onto Noodle, or put them in the folder above. Pianobook's free Decent Sampler instruments (Irish Tin Whistle and friends) work too — download them from pianobook.co.uk.").size(12.0).color(text_dim()));
            });
        });
        if let Some(bp) = play {
            if !self.presets.iter().any(|p| (p.bank, p.prog) == bp) {
                self.add_native_presets();
            }
            self.category = Some(16);
            self.set_preset(false, bp);
        }
        if let Some(p) = sf {
            self.s.soundfont = Some(p.clone());
            self.load_sf(p);
        }
        if !open {
            self.packs_open = false;
        }
    }

    fn pipe_picker(&mut self, ctx: &egui::Context) {
        if !self.pipe_picker {
            return;
        }
        let mut open = true;
        let mut pick = None;
        egui::Window::new("Choose your pipes").collapsible(false).resizable(false).open(&mut open).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            egui::Grid::new("pipes_grid").spacing([10.0, 10.0]).show(ui, |ui| {
                for (i, pp) in crate::pipes::PIPES.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(150.0, 172.0), Sense::click());
                    let sel = i == self.s.pipe_idx;
                    let bgc = if resp.hovered() { card_hi() } else { card_bg() };
                    ui.painter().rect_filled(r, 10.0, bgc);
                    if sel {
                        ui.painter().rect_stroke(r, 10.0, Stroke::new(2.5_f32, LIVE), StrokeKind::Inside);
                    }
                    let art = Rect::from_min_size(r.min + Vec2::new(15.0, 8.0), Vec2::new(120.0, 120.0));
                    ui.painter().rect_filled(art, 8.0, deep());
                    crate::pipe_art::draw(ui.painter(), art.shrink(6.0), i);
                    if let (Some(_), Some(pk)) = (Self::pipe_recording(i), Self::rec_pack(i)) {
                        let have = crate::packs::installed(&pk);
                        let tag = Rect::from_min_size(Pos2::new(art.right() - 50.0, art.top() + 4.0), Vec2::new(46.0, 16.0));
                        ui.painter().rect_filled(tag, 8.0, if have { GOOD } else { GOOD.gamma_multiply(0.55) });
                        ui.painter().text(tag.center(), Align2::CENTER_CENTER, if have { "REAL" } else { "⬇ REAL" }, FontId::proportional(10.0), Color32::BLACK);
                    }
                    ui.painter().text(Pos2::new(r.center().x, r.bottom() - 34.0), Align2::CENTER_CENTER, pp.name, FontId::proportional(12.5), fg());
                    let drones = pp.drones.iter().filter(|d| d.2).count();
                    let key = if matches!(pp.tonic % 12, 1 | 3 | 8 | 10) { theory::NOTE_FLAT[(pp.tonic % 12) as usize] } else { theory::NOTE_SHARP[(pp.tonic % 12) as usize] };
                    ui.painter().text(Pos2::new(r.center().x, r.bottom() - 16.0), Align2::CENTER_CENTER, format!("{key} · {drones} drone{}", if drones == 1 { "" } else { "s" }), FontId::proportional(11.0), text_dim());
                    let tip = match Self::pipe_recording(i) {
                        Some((what, who)) => format!("{}\n\nREAL: recorded {what} — {who}.", pp.note),
                        None => format!("{}\n\nModelled: no free recording of this pipe exists to ship.", pp.note),
                    };
                    if resp.on_hover_text(tip).clicked() {
                        pick = Some(i);
                    }
                    if i % 4 == 3 {
                        ui.end_row();
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new("REAL = recorded from a real set of pipes (⬇ = not downloaded yet; pick it and click Recorded).  The rest are modelled: no free recording of them exists to ship.").size(11.5).color(text_dim()));
        });
        if let Some(i) = pick {
            self.select_pipe(i);
            self.pipe_picker = false;
        } else if !open {
            self.pipe_picker = false;
        }
    }

    #[allow(dead_code)]
    fn results(&mut self, ctx: &egui::Context) {
        if !self.show_results {
            return;
        }
        let Some(g) = self.game.as_ref() else { return };
        let (grade, acc, score, maxc, counts, wrong, total, name) = (g.grade(), g.accuracy(), g.score, g.max_combo, g.counts, g.wrong, g.total, g.name.clone());
        let best = self.s.g_best.get(&name).cloned();
        let mut again = false;
        let mut faster = false;
        let mut close = false;
        egui::Window::new("Results").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.set_min_width(320.0);
            ui.vertical_centered(|ui| {
                let gc = match grade {
                    "S+" | "S" => YOURS,
                    "A" => GOOD,
                    "B" => ARP,
                    _ => BAD,
                };
                ui.label(RichText::new(grade).size(72.0).strong().color(gc));
                ui.label(RichText::new(format!("{:.1}%", acc * 100.0)).size(24.0));
                ui.label(RichText::new(&name).size(12.0).color(text_dim()));
            });
            ui.add_space(8.0);
            egui::Grid::new("res").num_columns(2).spacing([30.0, 4.0]).show(ui, |ui| {
                for (lbl, v, c) in [
                    ("Perfect", counts[1], YOURS),
                    ("Great", counts[2], GOOD),
                    ("Good", counts[3], ARP),
                    ("Miss", counts[4], BAD),
                    ("Wrong notes", wrong, BAD),
                ] {
                    ui.label(RichText::new(lbl).color(c));
                    ui.label(RichText::new(v.to_string()).monospace());
                    ui.end_row();
                }
                ui.label("Max combo");
                ui.label(RichText::new(format!("{maxc} / {total}")).monospace());
                ui.end_row();
                ui.label("Score");
                ui.label(RichText::new(score.to_string()).monospace());
                ui.end_row();
            });
            if let Some((b, bg)) = best {
                ui.label(RichText::new(format!("Personal best: {bg} · {:.1}%", b * 100.0)).color(YOURS));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                again = ui.button("↻ Again").clicked();
                faster = ui.button("⏩ Again, +5 bpm").clicked();
                close = ui.button("Done").clicked();
            });
        });
        let from_song = name.ends_with("· song");
        if again || faster {
            if faster {
                if from_song {
                    let sp = (self.p.song_speed.get() + 0.05).min(2.0);
                    self.p.song_speed.set(sp);
                } else {
                    self.s.g_bpm = (self.s.g_bpm + 5.0).min(240.0);
                }
            }
            self.start_game(from_song);
        } else if close {
            self.show_results = false;
        }
    }

    /// The chart's range, sounding pitch (lowest..highest fingering + transposition).
    fn chart_range(&self, idx: usize) -> (u8, u8) {
        let c = &crate::fingering::CHARTS[idx.min(crate::fingering::CHARTS.len() - 1)];
        let tr = c.trans.get(self.s.fing_tr.min(c.trans.len().saturating_sub(1))).map(|t| t.1).unwrap_or(0) as i32;
        let lo = c.fings.iter().map(|f| f.midi).min().unwrap_or(0) as i32 + tr;
        let hi = c.fings.iter().map(|f| f.midi).max().unwrap_or(127) as i32 + tr;
        (lo.clamp(0, 127) as u8, hi.clamp(0, 127) as u8)
    }

    /// Free play vs real range: which instrument range to show on the keys and refuse outside of.
    fn apply_range(&mut self) {
        let chart = if self.oc_mode || (!self.acc_mode && !self.game_mode && self.fingering_visible()) { Some(self.s.fing_idx) } else { None };
        let real = if self.oc_mode { self.s.real_range } else { self.s.kb_inst.is_some() };
        self.inst_range = match chart {
            Some(c) if self.oc_mode || real => Some(self.chart_range(c)),
            _ => None,
        };
        let (lo, hi) = match self.inst_range {
            Some(r) if real => r,
            _ => (0, 127),
        };
        self.p.range_lo.store(lo, Relaxed);
        self.p.range_hi.store(hi, Relaxed);
        self.range_chart = chart;
    }

    /// Free play | Real range switch (only when the sound has a fingering chart).
    fn range_switch(&mut self, ui: &mut egui::Ui) {
        let Some(c) = self.range_chart else { return };
        let name = crate::fingering::CHARTS[c].name.split(" (").next().unwrap_or("").to_string();
        let (lo, hi) = self.chart_range(c);
        let mut real = self.s.real_range;
        ui.selectable_value(&mut real, false, "Free play").on_hover_text("Every key sounds, like a synth. Fingerings for notes out of range show the same note an octave in.");
        ui.selectable_value(&mut real, true, format!("{name} range")).on_hover_text(format!("Only the notes a real {} plays ({}–{}) sound; the rest flash red. Fingerings exact.", name.to_lowercase(), theory::note_name_oct(lo), theory::note_name_oct(hi)));
        if real != self.s.real_range {
            self.s.real_range = real;
            self.s.fing_any = !real;
        }
    }

    /// The best sound we have for a General MIDI program: the recorded pack if it's installed.
    pub(super) fn best_sound(&mut self, gm: i32) -> (i32, i32) {
        let rec = crate::packs::better_for_gm(gm).filter(|pk| crate::packs::installed(pk)).map(|pk| (sounds::SAMPLE_BANK, sounds::inst_id(&crate::packs::installed_path(pk))));
        match rec {
            Some(bp) => {
                if !self.presets.iter().any(|p| (p.bank, p.prog) == bp) {
                    self.add_native_presets();
                }
                bp
            }
            None => (0, gm),
        }
    }

    /// A chart was picked in the fingering pane: the sound follows (that instrument's sound,
    /// the recorded one if downloaded) unless "Keep my own sound". In Real instrument mode
    /// sync_play_as already does this.
    fn chart_picked(&mut self) {
        if self.s.kb_inst.is_some() || self.acc_mode || self.oc_mode || self.game_mode {
            return;
        }
        let c = self.s.fing_idx.min(crate::fingering::CHARTS.len() - 1);
        let t = self.s.fing_tr;
        self.apply_chart_sound(c, t);
        // the chart stays what you picked even if the sound's own name points elsewhere
        // (a sopilka chart on the GM recorder sound, say); with a sound that has no chart
        // at all (kept your piano) the pane switches to always-on so it doesn't vanish
        if crate::fingering::chart_for_sound(&self.preset_name(self.s.main)).is_none() && self.s.drone_mode != 1 && self.s.fing_mode == 0 {
            self.s.fing_mode = 1;
        }
        self.fing_auto_key = format!("{:?}{:?}", self.s.main, crate::fingering::chart_for_sound(&self.preset_name(self.s.main)));
    }

    /// The sound you chose for this chart, if you chose one.
    fn chart_sound_pick(&self, c: usize) -> Option<(i32, i32)> {
        let n = crate::fingering::CHARTS.get(c)?.name;
        self.s.chart_sounds.iter().find(|x| x.0 == n).map(|x| (x.1, x.2)).filter(|bp| self.presets.iter().any(|p| (p.bank, p.prog) == *bp))
    }

    fn remember_chart_sound(&mut self, c: usize, bp: Option<(i32, i32)>) {
        let n = crate::fingering::CHARTS[c.min(crate::fingering::CHARTS.len() - 1)].name.to_string();
        self.s.chart_sounds.retain(|x| x.0 != n);
        if let Some(bp) = bp {
            self.s.chart_sounds.push((n, bp.0, bp.1));
        }
    }

    /// Put on the chart's sound: the one you picked for it before; else for bagpipe charts the
    /// modelled pipe, for the rest the recorded instrument if downloaded (General MIDI otherwise).
    /// Nothing changes with "Keep my own sound", or while you run the bagpipe module yourself.
    fn apply_chart_sound(&mut self, c: usize, t: usize) {
        use crate::fingering::{chart_for_sound, chart_is_closed, gm_for_chart, pipe_for_chart};
        if self.s.keep_sound {
            return;
        }
        let picked = self.chart_sound_pick(c);
        if let (Some(pi), None) = (pipe_for_chart(c), picked) {
            if self.s.drone_mode != 1 {
                self.pipe_auto = true;
                self.s.drone_mode = 1; // chanter on; the drones wait for STRIKE IN
            }
            if self.pipe_auto || self.s.pipe_idx != pi {
                let keep = (self.s.fing_idx, self.s.fing_tr);
                if self.s.pipe_idx != pi {
                    self.select_pipe(pi);
                }
                self.s.fing_idx = keep.0;
                self.s.fing_tr = keep.1;
            }
            self.s.pipe_closed = chart_is_closed(c);
            return;
        }
        if self.s.drone_mode == 1 {
            if !self.pipe_auto {
                return; // your own bagpipe session: leave it alone
            }
            self.set_drone_mode(0);
            self.pipe_auto = false;
        }
        let bp = match picked {
            Some(bp) => bp,
            None => {
                if chart_for_sound(&self.preset_name(self.s.main)) == Some((c, t)) {
                    return; // already on a sound for this very instrument and key
                }
                // a recording made for this very instrument and key (your low D whistle) comes first
                let own = self.presets.iter().find(|p| p.bank == sounds::SAMPLE_BANK && p.name.contains("(recorded)") && chart_for_sound(&p.name) == Some((c, t))).map(|p| (p.bank, p.prog));
                match own {
                    Some(bp) => bp,
                    None => self.best_sound(gm_for_chart(c, t)),
                }
            }
        };
        if bp != self.s.main {
            self.set_preset(false, bp);
        }
    }

    /// Under the chart: the sounds for this instrument, one click each, plus "keep my own sound".
    fn chart_sound_row(&mut self, ui: &mut egui::Ui, idx: usize) {
        use crate::fingering::{chart_for_sound, gm_for_chart, pipe_for_chart};
        let gm = gm_for_chart(idx, self.s.fing_tr);
        let mut opts: Vec<(i32, i32)> = self.presets.iter().filter(|p| chart_for_sound(&p.name).map(|x| x.0) == Some(idx)).map(|p| (p.bank, p.prog)).collect();
        if !opts.contains(&(0, gm)) && self.presets.iter().any(|p| (p.bank, p.prog) == (0, gm)) {
            opts.insert(0, (0, gm));
        }
        let pipe = pipe_for_chart(idx);
        let on_pipe = pipe.is_some() && self.s.drone_mode == 1 && Some(self.s.pipe_idx) == pipe;
        let cur = self.s.main;
        // None = the modelled pipe
        let mut pick: Option<Option<(i32, i32)>> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Sound").size(12.0).color(text_dim()));
            let label = if on_pipe && self.p.pipe_rec.load(Relaxed) {
                {
                    let n = self.preset_name(self.s.main);
                    if n.contains("chanter") { n } else { format!("{n} (chanter)") }
                }
            } else if on_pipe {
                format!("Modelled {}", crate::pipes::PIPES[self.s.pipe_idx].name)
            } else if opts.contains(&cur) {
                self.preset_name(cur)
            } else {
                format!("{} (your own)", self.preset_name(cur))
            };
            egui::ComboBox::from_id_salt("chart_sound").selected_text(label).width(220.0).show_ui(ui, |ui| {
                let rec_pk = pipe.and_then(Self::rec_pack);
                if let (Some(pi), Some(pk)) = (pipe, rec_pk) {
                    let have = crate::packs::installed(&pk);
                    let on = on_pipe && self.rec_wanted(pi) && have && !self.s.pipe_sounds.iter().any(|x| x.0 == pi);
                    let label = if have { format!("★ {}", pk.name.replace(" (recorded)", ", recorded")) } else { format!("⬇ {} (download)", pk.name) };
                    if ui.selectable_label(on, label).on_hover_text(pk.credit).clicked() {
                        if !have {
                            self.dl.start(pk, ui.ctx().clone());
                        }
                        self.set_rec_wanted(pi, true);
                        self.s.pipe_sounds.retain(|x| x.0 != pi);
                        pick = Some(None);
                    }
                }
                if let Some(pi) = pipe {
                    let modelled_on = on_pipe && !self.p.pipe_rec.load(Relaxed);
                    if ui
                        .selectable_label(modelled_on, format!("{}Modelled {}", if Self::rec_pack(pi).is_some() { "" } else { "★ " }, crate::pipes::PIPES[pi].name))
                        .on_hover_text("This pipe's own chanter, built from measurements of real ones; drones from the Drone panel (STRIKE IN)")
                        .clicked()
                    {
                        self.set_rec_wanted(pi, false);
                        self.s.pipe_sounds.retain(|x| x.0 != pi);
                        pick = Some(None);
                    }
                }
                let rec_bp = rec_pk.map(|pk| (sounds::SAMPLE_BANK, sounds::inst_id(&crate::packs::installed_path(&pk))));
                if let Some(pi) = pipe {
                    // any bagpipe in your banks can be this pipe's chanter (one note at a time, over the drones)
                    let cands: Vec<(i32, i32, String)> = self
                        .presets
                        .iter()
                        .filter(|p| Some((p.bank, p.prog)) != rec_bp)
                        // the recorded chanters are listed above as themselves
                        .filter(|p| !p.name.contains("chanter (recorded)"))
                        .filter(|p| {
                            let n = p.name.to_lowercase();
                            (p.bank < 128 && p.prog == 109) || ((n.contains("pipe") || n.contains("chanter") || n.contains("uilleann")) && !n.contains("pan") && !n.contains("organ"))
                        })
                        .map(|p| (p.bank, p.prog, p.name.clone()))
                        .collect();
                    if !cands.is_empty() {
                        ui.separator();
                        ui.label(RichText::new(format!("As the chanter — from {}", self.bank_label())).size(11.5).color(text_dim()));
                    }
                    let chosen = self.s.pipe_sounds.iter().find(|x| x.0 == pi).map(|x| (x.1, x.2));
                    for (b, pr, name) in cands {
                        if ui.selectable_label(on_pipe && chosen == Some((b, pr)), format!("{name} (chanter)")).on_hover_text("Played one note at a time over Noodle's drones. If this sound has its own drones built in, turn Noodle's off.").clicked() {
                            self.s.pipe_sounds.retain(|x| x.0 != pi);
                            self.s.pipe_sounds.push((pi, b, pr));
                            pick = Some(None);
                        }
                    }
                    ui.separator();
                }
                for bp in opts.iter().filter(|bp| Some(**bp) != rec_bp) {
                    let rec = bp.0 >= sounds::SAMPLE_BANK;
                    let name = format!("{}{}", if rec { "★ " } else { "" }, self.preset_name(*bp));
                    if ui.selectable_label(!on_pipe && *bp == cur, name).on_hover_text(if rec { "Recorded instrument" } else { "From the sound bank" }).clicked() {
                        pick = Some(Some(*bp));
                    }
                }
                if opts.is_empty() && pipe.is_none() {
                    ui.label(RichText::new("No sound named for this instrument").color(text_dim()));
                }
                ui.separator();
                ui.label(RichText::new("Whatever you pick here sticks to this instrument").size(11.5).color(text_dim()));
            });
            let mut keep = self.s.keep_sound;
            if ui.checkbox(&mut keep, "Keep my own sound").on_hover_text("Picking a chart leaves the sound alone").changed() {
                self.s.keep_sound = keep;
            }
        });
        if let Some(p) = pick {
            // locks this instrument's sound: next time you pick the chart, this is what you get
            match p {
                None => self.remember_chart_sound(idx, None),
                Some(bp) => {
                    if pipe.is_some() || Some(bp) != Some(self.best_sound(gm)) {
                        self.remember_chart_sound(idx, Some(bp));
                    } else {
                        self.remember_chart_sound(idx, None);
                    }
                }
            }
            let keep = self.s.keep_sound;
            self.s.keep_sound = false;
            self.apply_chart_sound(idx, self.s.fing_tr);
            self.s.keep_sound = keep;
            self.fing_auto_key = format!("{:?}{:?}", self.s.main, chart_for_sound(&self.preset_name(self.s.main)));
        }
    }

    /// Computer keys: start A on the C at or below the instrument's lowest note, so they all land in its range.
    fn kb_keys_on_chart(&mut self, c: usize) {
        let (lo, _) = self.chart_range(c);
        self.s.kb_octave = (lo as i32 / 12 - 1).clamp(0, 8);
    }

    /// Keyboard mode: free play (None) or play a real instrument (chart, transposition).
    fn play_as(&mut self, pick: Option<(usize, usize)>) {
        use crate::fingering::CHARTS;
        match pick {
            Some((c, t)) => {
                let c = c.min(CHARTS.len() - 1);
                if self.s.kb_inst.is_none() {
                    self.play_prev = Some(self.s.main);
                }
                self.s.kb_inst = Some(CHARTS[c].name.to_string());
                self.s.kb_inst_tr = t;
                self.s.fing_idx = c;
                self.s.fing_tr = t;
                self.s.fing_any = false;
                self.s.fing_pane = true;
                self.play_seen = (c, t);
                self.kb_keys_on_chart(c);
                self.play_sound();
            }
            None => {
                self.s.kb_inst = None;
                self.s.fing_any = true;
                self.fing_auto_key.clear();
                if self.pipe_auto && self.s.drone_mode == 1 {
                    self.set_drone_mode(0);
                    self.pipe_auto = false;
                }
                // put back the sound you had, unless you've picked another since
                if let (Some(prev), Some(set)) = (self.play_prev, self.play_set) {
                    if self.s.main == set {
                        self.set_preset(false, prev);
                    }
                }
                self.play_prev = None;
                self.play_set = None;
            }
        }
    }

    /// Switch to the instrument's own sound (unless "keep my sound", or your own bagpipe session).
    fn play_sound(&mut self) {
        let (c, t) = self.play_seen;
        self.apply_chart_sound(c, t);
        self.play_set = Some(self.s.main);
    }

    /// The chart or its key changed somewhere else (fingering pane, bagpipe module): follow it.
    fn sync_play_as(&mut self) {
        if self.s.kb_inst.is_none() {
            return;
        }
        let now = (self.s.fing_idx.min(crate::fingering::CHARTS.len() - 1), self.s.fing_tr);
        if now != self.play_seen {
            let sound_changes = crate::fingering::gm_for_chart(now.0, now.1) != crate::fingering::gm_for_chart(self.play_seen.0, self.play_seen.1)
                || crate::fingering::pipe_for_chart(now.0) != crate::fingering::pipe_for_chart(self.play_seen.0)
                || self.chart_sound_pick(now.0).is_some();
            self.play_seen = now;
            self.s.kb_inst = Some(crate::fingering::CHARTS[now.0].name.to_string());
            self.s.kb_inst_tr = now.1;
            if sound_changes {
                self.play_sound();
            }
        }
    }

    /// One place to choose: free play like a synth, or a real instrument's range with live fingerings.
    fn play_as_row(&mut self, ui: &mut egui::Ui) {
        use crate::fingering::CHARTS;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("PLAY AS").size(13.0).strong().color(text_dim()));
            let inst = self.s.kb_inst.is_some();
            let mut want = inst;
            egui::Frame::new().fill(card_bg()).corner_radius(8.0).inner_margin(egui::Margin::same(3)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (v, n, tip) in [
                    (false, "Free play", "Every key sounds, any sound you like: a regular synth"),
                    (true, "Real instrument", "Only the notes a real instrument has; its fingering shows live as you play, and the sound switches to it"),
                ] {
                    let on = inst == v;
                    let b = egui::Button::new(RichText::new(n).size(14.0).strong().color(if on { Color32::BLACK } else { fg() })).fill(if on { YOURS } else { Color32::TRANSPARENT }).min_size(Vec2::new(0.0, 24.0));
                    if ui.add(b).on_hover_text(tip).clicked() {
                        want = v;
                    }
                }
            });
            if want != inst {
                if want {
                    // start from what the sound already is, if it has a chart
                    let guess = crate::fingering::chart_for_sound(&self.preset_name(self.s.main)).unwrap_or((self.s.fing_idx.min(CHARTS.len() - 1), 0));
                    self.play_as(Some(guess));
                } else {
                    self.play_as(None);
                }
            }
            if let Some(_) = self.s.kb_inst {
                let (c, t) = self.play_seen;
                let mut pick = (c, t);
                egui::ComboBox::from_id_salt("play_as").selected_text(CHARTS[c].name).width(230.0).show_ui(ui, |ui| {
                    for (i, ch) in CHARTS.iter().enumerate() {
                        if ui.selectable_label(i == c, ch.name).on_hover_text(format!("From: {}", ch.source)).clicked() {
                            pick = (i, 0);
                        }
                    }
                });
                let tr = CHARTS[c].trans;
                if !tr.is_empty() {
                    let ti = t.min(tr.len() - 1);
                    egui::ComboBox::from_id_salt("play_as_tr").selected_text(tr[ti].0).width(150.0).show_ui(ui, |ui| {
                        for (i, x) in tr.iter().enumerate() {
                            if ui.selectable_label(i == ti, x.0).clicked() {
                                pick = (c, i);
                            }
                        }
                    });
                }
                if pick != (c, t) {
                    self.play_as(Some(pick));
                }
                let (lo, hi) = self.chart_range(c);
                ui.label(RichText::new(format!("{}–{} · fingering live on the right · other keys flash red", theory::note_name_oct(lo), theory::note_name_oct(hi))).size(12.5).color(fg()));
                let mut keep = self.s.keep_sound;
                if ui.checkbox(&mut keep, "Keep my own sound").on_hover_text("Leave the sound alone when you pick an instrument (off: it switches to the instrument's sound, the recorded one if you have it)").changed() {
                    self.s.keep_sound = keep;
                    if !keep {
                        self.play_sound();
                    }
                }
            } else {
                let hint = if self.s.drone_mode == 1 && !self.acc_mode {
                    if self.p.pipe_rec.load(Relaxed) {
                        format!("Keys play {} as the {} chanter, one note at a time. Drones: STRIKE IN on the Drone panel.", self.preset_name(self.s.main), crate::pipes::PIPES[self.s.pipe_idx.min(crate::pipes::PIPES.len() - 1)].name)
                    } else {
                        format!("Keys play the modelled {} chanter (the sound box above is resting). Drones: STRIKE IN on the Drone panel.", crate::pipes::PIPES[self.s.pipe_idx.min(crate::pipes::PIPES.len() - 1)].name)
                    }
                } else { match crate::fingering::chart_for_sound(&self.preset_name(self.s.main)) {
                    Some((c, _)) => format!("Every key sounds. This sound has a {} chart: fingerings show, an octave in where needed.", CHARTS[c].name.split(" (").next().unwrap_or("").to_lowercase()),
                    None => "Every key sounds, any sound: a regular synth. Pick Real instrument for a whistle, sax, flute… range with live fingerings.".into(),
                } };
                ui.label(RichText::new(hint).size(12.5).color(text_dim()));
            }
        });
    }

    fn kb_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Keys").color(text_dim()));
            for (size, _) in KB_SIZES {
                if ui.selectable_label(self.s.kb_size == size, RichText::new(size.to_string()).size(12.5)).clicked() {
                    self.set_kb_size(size);
                }
            }
            if self.s.kb_size < 88 {
                if ui.small_button("◀ oct").clicked() && self.s.kb_lo >= 12 {
                    self.s.kb_lo -= 12;
                }
                if ui.small_button("oct ▶").clicked() && self.range().1 + 12 <= 127 {
                    self.s.kb_lo += 12;
                }
                ui.toggle_value(&mut self.s.kb_follow, "Follow").on_hover_text("Slide along when you play outside the visible keys (e.g. after Oct +/−)");
                let (lo, hi) = self.range();
                ui.label(RichText::new(format!("{} – {}", theory::note_name_oct(lo), theory::note_name_oct(hi))).monospace().size(12.0).color(text_dim()));
            }
            ui.separator();
            // the computer keys' octave: A is this C (Z / X move it)
            ui.label(RichText::new("⌨ A =").color(text_dim())).on_hover_text("Your computer keys: A W S E D F T G Y H U J K… play notes from this C. Z / X move them an octave.");
            if ui.small_button("◀").on_hover_text("Computer keys down an octave (Z)").clicked() {
                self.s.kb_octave = (self.s.kb_octave - 1).max(0);
            }
            ui.label(RichText::new(format!("C{}", self.s.kb_octave)).monospace().size(12.5).strong());
            if ui.small_button("▶").on_hover_text("Computer keys up an octave (X)").clicked() {
                self.s.kb_octave = (self.s.kb_octave + 1).min(8);
            }
            ui.separator();
            // on-screen wheels: what a keyboard's bend and mod wheels, an expression pedal and a
            // portamento switch would send, for when there's no controller (or it has none)
            ui.label(RichText::new("Bend").color(text_dim()));
            let mut b = self.ui_bend;
            let r = ui.add(egui::Slider::new(&mut b, -1.0..=1.0).show_value(false).trailing_fill(false)).on_hover_text("Pitch bend, ±2 semitones: drag and let go, it springs back");
            if r.drag_stopped() || (!r.dragged() && b != 0.0 && !r.changed()) {
                b = 0.0;
            }
            if b != self.ui_bend {
                self.ui_bend = b;
                let v = (8192.0 + b * 8191.0).round().clamp(0.0, 16383.0) as u16;
                let _ = self.tx.send(Cmd::Midi([0xE0, (v & 0x7F) as u8, (v >> 7) as u8]));
            }
            for (label, cc, tip) in [("Mod", 1u8, "Mod wheel: vibrato"), ("Expr", 11u8, "Expression: how loud, under the volume (a swell pedal, a breath)")] {
                ui.label(RichText::new(label).color(text_dim()));
                let cur = if cc == 1 { &mut self.s.ui_mod } else { &mut self.s.ui_expr };
                let before = *cur;
                ui.add(egui::Slider::new(cur, 0..=127).show_value(false)).on_hover_text(tip);
                if *cur != before {
                    let v = *cur;
                    let _ = self.tx.send(Cmd::Midi([0xB0, cc, v]));
                }
            }
            let was = (self.s.porta, self.s.porta_time);
            ui.toggle_value(&mut self.s.porta, "Glide").on_hover_text("Portamento: each note slides in from the last one (recorded and built-in sounds)");
            if self.s.porta {
                ui.add(egui::Slider::new(&mut self.s.porta_time, 0..=127).show_value(false)).on_hover_text("Glide time");
            }
            if self.porta_sent.is_none() {
                // first frame: the saved wheels into the synths
                let _ = self.tx.send(Cmd::Midi([0xB0, 1, self.s.ui_mod]));
                let _ = self.tx.send(Cmd::Midi([0xB0, 11, self.s.ui_expr]));
            }
            if was != (self.s.porta, self.s.porta_time) || self.porta_sent != Some((self.s.porta, self.s.porta_time)) {
                self.porta_sent = Some((self.s.porta, self.s.porta_time));
                let _ = self.tx.send(Cmd::Midi([0xB0, 65, if self.s.porta { 127 } else { 0 }]));
                let _ = self.tx.send(Cmd::Midi([0xB0, 5, self.s.porta_time]));
            }
            ui.separator();
            ui.label(RichText::new("Layout").color(text_dim()));
            for (i, n) in ["Classic", "MiniLab 3"].iter().enumerate() {
                if ui.selectable_label(self.s.layout == i as u8, *n).clicked() {
                    self.s.layout = i as u8;
                    if i == 1 && self.s.kb_size == 88 {
                        self.set_kb_size(25);
                    }
                }
            }
            ui.separator();
            ui.label(RichText::new("Controller").color(text_dim()));
            let mut names: Vec<&str> = vec!["Auto-detect", "Off (raw MIDI)", "Arturia MiniLab 3"];
            names.extend(crate::controllers::PRESETS.iter().map(|p| p.name));
            egui::ComboBox::from_id_salt("ctrl").selected_text(names[(self.s.controller as usize).min(names.len() - 1)]).width(150.0).show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(&mut self.s.controller, i as u8, *n);
                }
                ui.separator();
                ui.label(RichText::new("Not listed? Right-click any knob in Noodle and turn one on your controller.").size(11.0).color(text_dim()));
            });
            if self.ml3_active {
                ui.label(RichText::new("● MiniLab 3 mapped").size(11.5).color(GOOD)).on_hover_text("Knobs, faders, pads and the main encoder are mapped 1:1");
            } else if let Some(i) = self.ctl_preset {
                let p = &crate::controllers::PRESETS[i];
                let mut tip = String::new();
                for (n, (cc, t)) in crate::controllers::map(p).into_iter().enumerate() {
                    let what = if n < p.knobs.len() { format!("Knob {}", n + 1) } else { format!("Fader {}", n - p.knobs.len() + 1) };
                    tip += &format!("{what} (CC {cc}) → {}\n", target::name(t));
                }
                if !p.note.is_empty() {
                    tip += &format!("\nOn the controller: {}", p.note);
                }
                ui.label(RichText::new(format!("● {} mapped", p.name.split(" (").next().unwrap_or(p.name))).size(11.5).color(GOOD)).on_hover_text(tip);
            }
            if !self.s.learned.is_empty() {
                let tip: String = self.s.learned.iter().map(|(c, t)| format!("CC {c} → {}\n", target::name(*t))).collect();
                if ui.small_button(format!("{} learned ✕", self.s.learned.len())).on_hover_text(format!("{tip}\nClick to forget them")).clicked() {
                    self.s.learned.clear();
                }
            }
            ui.separator();
            ui.label(RichText::new("Wind").color(text_dim()));
            let wn = ["Auto-detect", "Off", "On"];
            egui::ComboBox::from_id_salt("wind").selected_text(wn[self.s.wind.min(2) as usize]).width(96.0).show_ui(ui, |ui| {
                for (i, n) in wn.iter().enumerate() {
                    ui.selectable_value(&mut self.s.wind, i as u8, *n);
                }
            }).response.on_hover_text("EWI / Aerophone / any breath controller: breath → expression");
            if self.wind_active {
                ui.label(RichText::new("● breath").size(11.5).color(ARP));
            }
            ui.label(RichText::new("V view · F2 panels · F1 help").size(11.0).color(text_dim()));
        });
    }

    fn help(&mut self, ctx: &egui::Context) {
        if !self.show_help {
            return;
        }
        egui::Window::new("Keys & shortcuts").collapsible(false).resizable(false).open(&mut self.show_help).show(ctx, |ui| {
            egui::Grid::new("help").num_columns(2).spacing([20.0, 6.0]).show(ui, |ui| {
                for (k, v) in [
                    ("A W S E D F T G Y H U J K O L P ;", "play notes (piano layout on your computer keys)"),
                    ("Z / X", "octave down / up for computer keys"),
                    ("← / →", "previous / next sound"),
                    ("Space", "drums play / stop"),
                    ("Esc", "panic: all notes off, stop loop"),
                    ("V", "cycle view: falling notes → score → both"),
                    ("F3 / ☀🌙 button", "dark / light / follow system theme"),
                    ("F2", "hide / show the sound, arp, drum and looper panels"),
                    ("Drag & drop", ".mid songs or .sf2 sound banks onto the window"),
                    ("Knobs", "drag up/down, scroll, Shift = fine, double-click = reset"),
                    ("MIDI", "any keyboard is picked up automatically, even if you plug it in later. Pads on channel 10 play drums. Program Change switches sounds."),
                ] {
                    ui.label(RichText::new(k).strong().monospace());
                    ui.label(v);
                    ui.end_row();
                }
            });
        });
    }
}

/// scale teaching colours: root, the notes that give the scale its character, the rest
const SC_ROOT: Color32 = Color32::from_rgb(0xe8, 0x4a, 0x3c);
const SC_CHAR: Color32 = Color32::from_rgb(0x9b, 0x5d, 0xe5);
const SC_WHITE: Color32 = Color32::from_rgb(0xc4, 0xea, 0xce);
const SC_BLACK: Color32 = Color32::from_rgb(0x2e, 0x7d, 0x4f);
const SC_OFF_WHITE: Color32 = Color32::from_rgb(0xa9, 0xa6, 0x9f);

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if !self.acc_mode || ctx.wants_keyboard_input() {
            return;
        }
        // Tab would move focus, Space would press the focused button, arrows move focus:
        // take every key away from egui and give it to the accordion
        let mut keep = Vec::with_capacity(raw.events.len());
        for e in raw.events.drain(..) {
            match e {
                egui::Event::Key { .. } => self.acc_events.push(e),
                egui::Event::Text(_) => {}
                other => keep.push(other),
            }
        }
        raw.events = keep;
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let want_light = match self.s.theme {
            1 => true,
            2 => ctx.system_theme() == Some(egui::Theme::Light),
            _ => false,
        };
        if want_light != light() || !self.style_done {
            LIGHT.store(want_light, Relaxed);
            setup_style(ctx);
            self.style_done = true;
        }
        {
            static ACC_ENV: std::sync::Once = std::sync::Once::new();
            ACC_ENV.call_once(|| {
                if let Ok(f) = std::env::var("NOODLE_SET_PASTE") {
                    // screenshots/tests: make a set from a pasted-setlist file
                    if let Ok(t) = std::fs::read_to_string(f) {
                        let (name, items) = crate::sets::parse_setlist(&t);
                        self.sets.push(crate::sets::Set { name, items });
                        self.set_cur = self.sets.len() - 1;
                        let c = self.set_cur;
                        self.set_match_all(c);
                    }
                }
                if let Ok(f) = std::env::var("NOODLE_ABC") {
                    // screenshots/tests: load an ABC tune, optionally moved to another key
                    if let Ok(t) = std::fs::read_to_string(f) {
                        self.load_abc(&t);
                        if let Some(k) = std::env::var("NOODLE_SONG_KEY").ok().and_then(|v| v.parse().ok()) {
                            self.set_song_key(k);
                        }
                        if let Some(i) = std::env::var("NOODLE_ARRANGE").ok().and_then(|v| v.parse::<usize>().ok()) {
                            self.arr_start(crate::arrange::STYLES[i.min(3)].0, 5, ctx.clone());
                        }
                    }
                }
                // the instrument you were playing on Play, back as it was
                if matches!(self.s.play_view, 1 | 3 | 4) {
                    let v = self.s.play_view as usize;
                    self.set_mode(v);
                }
                if let Ok(v) = std::env::var("NOODLE_PAGE") {
                    // screenshots/tests: "page[,sub]"
                    let n: Vec<u8> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                    if let Some(&pg) = n.first() {
                        match (pg, n.get(1)) {
                            (1, Some(&t)) => self.s.tunes_lib = t == 0,
                            (2, Some(&t)) => self.s.learn_tab = t,
                            (3, Some(&t)) => self.s.setup_tab = t,
                            (0, Some(&t)) => self.s.play_view = t,
                            _ => {}
                        }
                        self.s.page = pg;
                        if self.s.play_view == 5 && !matches!(self.s.main.0, sounds::SYNTH_BANK | sounds::EURO_BANK | sounds::ITALO_BANK | sounds::HOUSE_BANK | sounds::CHIP_BANK | sounds::FM_BANK) {
                            self.set_preset(false, self.s.synth_main.unwrap_or((sounds::SYNTH_BANK, 0)));
                        }
                    }
                }
                if let Some(v) = std::env::var("NOODLE_VIEW").ok().and_then(|v| v.parse().ok()) {
                    self.s.view = v;
                }
                if let Ok(v) = std::env::var("NOODLE_PIPE_SOUND") {
                    // tests: "pipe,bank,prog" as that pipe's chanter
                    let n: Vec<i32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                    if n.len() == 3 {
                        self.s.pipe_sounds.retain(|x| x.0 != n[0] as usize);
                        self.s.pipe_sounds.push((n[0] as usize, n[1], n[2]));
                    }
                }
                if std::env::var("NOODLE_BROWSER").is_ok() {
                    self.browser = Some(false);
                }
                if std::env::var("NOODLE_REGS").is_ok() {
                    self.regs_open = true;
                }
                if let Ok(f) = std::env::var("NOODLE_PICK_CHART") {
                    // screenshots/tests: pick a chart as if from the fingering pane
                    if let Some(i) = crate::fingering::CHARTS.iter().position(|c| c.name.starts_with(f.as_str())) {
                        self.s.fing_idx = i;
                        self.s.fing_tr = 0;
                        self.chart_picked();
                    }
                }
                if std::env::var("NOODLE_OCARINA").is_ok() {
                    self.set_mode(3);
                }
                if let Some(f) = std::env::var("NOODLE_ACC_FINISH").ok().and_then(|v| v.parse().ok()) {
                    self.s.acc_finish = f;
                    self.s.acc_round = true;
                }
                if let Ok(v) = std::env::var("NOODLE_ACC") {
                    self.s.acc_inst = v.parse().unwrap_or(0);
                    self.enter_accordion();
                }
            });
        }
        self.apply_controller(ctx);
        self.apply_drones();
        self.arr_poll(ctx);
        let mine = self.orn_mine;
        self.sync_ornaments(mine);
        self.sync_recorded_chanter();
        self.apply_range();
        self.poll_score(ctx);
        self.poll_pick(ctx);
        self.update_window(ctx);
        self.pump();
        self.keyboard_input(ctx);
        // drag & drop
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            if let Some(p) = f.path {
                let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                match ext.as_str() {
                    "zip" => self.import_zip(&p),
                    "sf2" => self.load_sf(p),
                    "sfz" | "dspreset" => {
                        if !self.inst_extra.contains(&p) {
                            self.inst_extra.push(p.clone());
                        }
                        self.add_native_presets();
                        let id = sounds::inst_id(&p);
                        self.set_preset(false, (sounds::SAMPLE_BANK, id));
                    }
                    "mid" | "midi" | "kar" | "abc" | "mscz" | "mscx" | "musicxml" | "mxl" | "xml" | "pdf" => {
                        self.load_song_path(&p);
                        if !self.song_files.contains(&p) {
                            self.song_files.insert(0, p);
                        }
                    }
                    "mscz" | "musicxml" | "mxl" => self.song_err = Some("MuseScore files: use File › Export › MIDI for now (MusicXML import is planned)".into()),
                    _ => {}
                }
            }
        }

        let page = self.s.page;
        // Tunes & songs asked for from anywhere: that's the Tunes page's library now
        if self.tunes_open {
            self.tunes_open = false;
            self.s.tunes_lib = true;
            self.set_page(1);
        }
        if self.packs_open {
            self.packs_open = false;
            self.s.setup_tab = 0;
            self.set_page(3);
        }
        self.dock = None;
        egui::TopBottomPanel::top("header").frame(egui::Frame::new().fill(panel()).inner_margin(egui::Margin::symmetric(10, 8))).show(ctx, |ui| {
            self.header(ui);
            if page == 0 && !self.acc_mode && !self.oc_mode && !self.uil_mode && self.s.play_view != 5 {
                self.sync_play_as();
                self.play_as_row(ui);
            }
            if let Some(e) = &self.load_err {
                ui.label(RichText::new(e).color(BAD));
            }
        });
        if page == 0 && self.acc_mode {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::symmetric(10, 6))).show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                ui.allocate_rect(rect, Sense::hover());
                self.acc_screen(ui, rect);
            });
            self.help(ctx);
            self.sound_browser(ctx);
            let now = now_s(&self.t0);
            self.autosave(now);
            ctx.request_repaint();
            return;
        }
        if page != 3 {
            egui::TopBottomPanel::bottom("kbbar").frame(egui::Frame::new().fill(panel()).inner_margin(egui::Margin { left: 10, right: 10, top: 5, bottom: 0 })).show(ctx, |ui| {
                self.kb_bar(ui);
            });
            egui::TopBottomPanel::bottom("piano")
                .exact_height(if self.s.kb_size <= 37 { 170.0 } else { 140.0 })
                .frame(egui::Frame::new().fill(panel()).inner_margin(egui::Margin { left: 10, right: 10, top: 4, bottom: 8 }))
                .show(ctx, |ui| self.piano(ui));
        }
        let synth_rack = page == 0 && self.s.play_view == 5 && !self.oc_mode && !self.uil_mode && !self.acc_mode;
        if page == 0 && !self.s.hide_modules && !self.oc_mode && !self.uil_mode && !synth_rack {
            // the panels in a rail down the left: they tile into as many columns as the rail is
            // wide, scroll when they don't fit, and the staff keeps its full height
            // room left for the staff: the window less the fingering pane and ~480 px of music
            let w = ctx.content_rect().width();
            let fing = if self.s.fing_mode != 2 { 380.0 } else { 0.0 };
            let room = w - fing - 480.0;
            if room < 260.0 {
                // too narrow for a rail: the panels go across the top, as before, capped
                egui::TopBottomPanel::top("modules").frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::symmetric(10, 8))).show(ctx, |ui| {
                    let maxh = (ctx.content_rect().height() * 0.35).max(180.0);
                    egui::ScrollArea::vertical().max_height(maxh).min_scrolled_height(maxh).auto_shrink([false, true]).show(ui, |ui| {
                        self.modules(ui);
                    });
                });
            } else {
            egui::SidePanel::left("rail")
                .resizable(true)
                .default_width((w * 0.34).clamp(280.0, 600.0).min(room))
                .max_width(room.max(280.0))
                .frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::symmetric(8, 6)))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        self.modules(ui);
                    });
                });
            }
        }
        if (page == 0 && !self.oc_mode) || page == 1 || (page == 2 && self.s.learn_tab == 0 && false) {
            self.fingering_pane(ctx);
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin { left: 10, right: 10, top: 4, bottom: 0 })).show(ctx, |ui| match page {
            1 => self.tunes_page(ui),
            2 => self.learn_page(ui),
            3 => self.setup_page(ui),
            _ => {
                if self.oc_mode {
                    let rect = ui.available_rect_before_wrap();
                    ui.allocate_rect(rect, Sense::hover());
                    self.oc_screen(ui, rect);
                    return;
                }
                if self.uil_mode {
                    let rect = ui.available_rect_before_wrap();
                    ui.allocate_rect(rect, Sense::hover());
                    self.uil_screen(ui, rect);
                    return;
                }
                if synth_rack {
                    // the Synth view is a rack: devices stacked between rails, the way the gear
                    // would sit in a studio
                    let full = ui.available_rect_before_wrap();
                    let p = ui.painter();
                    p.rect_filled(full, 0.0, Color32::from_rgb(0x10, 0x11, 0x13));
                    for x in [full.left(), full.right() - 10.0] {
                        let rail = Rect::from_min_size(Pos2::new(x, full.top()), Vec2::new(10.0, full.height()));
                        p.rect_filled(rail, 0.0, Color32::from_gray(52));
                        let mut y = full.top() + 8.0;
                        while y < full.bottom() {
                            p.rect_filled(Rect::from_center_size(Pos2::new(rail.center().x, y), Vec2::new(4.0, 6.0)), 1.0, Color32::from_gray(14));
                            y += 16.0;
                        }
                    }
                    let inner = full.shrink2(Vec2::new(14.0, 4.0));
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("rack_avail_h"), inner.height()));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            self.modules(ui);
                        });
                    });
                    return;
                }
                self.view_bar(ui);
                self.now_playing(ui);
                ui.add_space(4.0);
                let rect = ui.available_rect_before_wrap();
                ui.allocate_rect(rect, Sense::hover());
                self.views(ui, rect);
            }
        });
        self.help(ctx);
        self.game_tick();
        self.pipe_picker(ctx);
        self.chart_window(ctx);
        self.tunes_window(ctx);
        self.sound_browser(ctx);
        self.regs_window(ctx);
        self.orn_help_window(ctx);
        self.packs_window(ctx);
        self.chain_window(ctx);
        let now = now_s(&self.t0);
        self.autosave(now);
        ctx.request_repaint();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // leave Uilleann mode as it found things (it isn't saved, the sound it set up would be)
        self.exit_uilleann();
        self.s.pull_from(&self.p);
        self.s.scale_on = self.scale_on;
        if self.oc_mode {
            self.s.kb_octave = self.oc_prev_oct;
        }
        self.s.save();
    }
}

fn setup_style(ctx: &egui::Context) {
    let mut v = if light() { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = bg();
    v.window_fill = panel();
    v.extreme_bg_color = deep();
    v.widgets.inactive.weak_bg_fill = card_hi();
    v.widgets.inactive.bg_fill = card_hi();
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x38, 0x3e, 0x48);
    v.selection.bg_fill = LIVE.gamma_multiply(0.85);
    v.selection.stroke = Stroke::new(1.0_f32, Color32::BLACK);
    if light() {
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xd4, 0xd8, 0xdf);
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(6.0, 5.0);
        s.spacing.button_padding = Vec2::new(7.0, 3.0);
    });
}

/// Bravura (SIL OFL) for clefs/noteheads, plus a system symbol font for ♯ ♭ in text.
fn setup_fonts(ctx: &egui::Context) -> bool {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("bravura".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/Bravura.otf"))));
    fonts.families.insert(FontFamily::Name("music".into()), vec!["bravura".into()]);
    let candidates = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/noto/NotoSansSymbols-Regular.ttf",
        "C:\\Windows\\Fonts\\seguisym.ttf",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/Library/Fonts/Arial Unicode.ttf",
        "/System/Library/Fonts/Apple Symbols.ttf",
    ];
    let mut added = false;
    for c in candidates {
        if let Ok(bytes) = std::fs::read(c) {
            fonts.font_data.insert("symbols".into(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts.families.entry(FontFamily::Proportional).or_default().push("symbols".into());
            added = true;
            break;
        }
    }
    let _ = added;
    fonts.families.entry(FontFamily::Proportional).or_default().push("bravura".into());
    ctx.set_fonts(fonts);
    true
}

/// Each ornament's colour on the staff and in the how-to.
pub(crate) fn orn_colour(name: &str, dark: bool) -> Color32 {
    let (r, g, b) = match name {
        "cut" | "gracenote" | "G gracenote" => (0xe8, 0x6a, 0x1c),
        "D gracenote" | "E gracenote" | "A gracenote" => (0xd8, 0x8e, 0x2a),
        "strike" => (0x6a, 0x6a, 0xd8),
        "tap" | "doubling" => (0x2f, 0x7f, 0xe0),
        "roll" | "grip" => (0x2f, 0xa8, 0x4f),
        "short roll" | "throw on D" => (0x14, 0xa3, 0x9a),
        "cran" | "taorluath" => (0x9a, 0x4f, 0xd8),
        "pop" | "birl" => (0xd8, 0x3f, 0x8a),
        "slide" => (0xb8, 0x9a, 0x10),
        "krekhts" => (0xd8, 0x3f, 0x5a),
        "trill" => (0xe0, 0x9a, 0x20),
        "bend" => (0x8a, 0x6a, 0xe0),
        "fall-off" => (0x5a, 0xa0, 0xa0),
        "dreydl" => (0x2f, 0x9f, 0xd0),
        "glitsh" => (0x9a, 0xc8, 0x3a),
        _ => (0x80, 0x80, 0x80),
    };
    let c = Color32::from_rgb(r, g, b);
    if dark { c } else { c.gamma_multiply(0.9) }
}

/// Is this a klezmer tune, by its ABC rhythm (R:) or its name?
pub(crate) fn is_klezmer(rhythm: &str, title: &str) -> bool {
    let r = format!("{} {}", rhythm.to_lowercase(), title.to_lowercase());
    ["freylekh", "freilach", "frailach", "bulgar", "bulgarish", "hora", "zhok", "doina", "doyne", "terkish", "sher", "khosidl", "hasapiko", "kolomeyke", "nigun", "niggun", "klezmer", "skotshne", "volekh", "taksim", "mazltov", "kale bazetsn", "mekhutonim"]
        .iter()
        .any(|w| r.contains(w))
}
