// Noodle — the user interface.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use crate::drums::{BALKAN, BALKAN_EVEN, KITS, PATTERNS};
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

#[path = "page_export.rs"]
pub(crate) mod page_export;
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
#[path = "scales_ui.rs"]
mod scales_ui;
#[path = "tuner_ui.rs"]
mod tuner_ui;
#[path = "chords_ui.rs"]
mod chords_ui;
#[path = "sheets_ui.rs"]
mod sheets_ui;
#[path = "strings_ui.rs"]
mod strings_ui;
#[path = "practice_ui.rs"]
mod practice_ui;
#[path = "tuner_page.rs"]
mod tuner_page;
#[path = "synth_ui.rs"]
mod synth_ui;
#[path = "xy_ui.rs"]
mod xy_ui;
#[path = "stylo_ui.rs"]
mod stylo_ui;
#[path = "groove_ui.rs"]
mod groove_ui;
#[path = "bass_ui.rs"]
mod bass_ui;
#[path = "pads_ui.rs"]
mod pads_ui;
#[path = "harp_ui.rs"]
mod harp_ui;
#[path = "welcome_ui.rs"]
mod welcome_ui;
#[path = "jam_ui.rs"]
mod jam_ui;
#[path = "write_ui.rs"]
mod write_ui;
#[path = "jianpu_ui.rs"]
mod jianpu_ui;
#[path = "theory_ui.rs"]
mod theory_ui;
#[path = "grain_ui.rs"]
mod grain_ui;
#[path = "orb_ui.rs"]
mod orb_ui;
#[path = "live_ui.rs"]
mod live_ui;
#[path = "flex_ui.rs"]
mod flex_ui;
#[path = "jp_read_ui.rs"]
mod jp_read_ui;
#[path = "pocket_ui.rs"]
mod pocket_ui;
#[path = "link_ui.rs"]
mod link_ui;
#[path = "hex_ui.rs"]
mod hex_ui;
#[path = "cozy_ui.rs"]
mod cozy_ui;
#[path = "ctl_ui.rs"]
pub(crate) mod ctl_ui;
#[path = "harpejji_ui.rs"]
mod harpejji_ui;
#[path = "omnichord_ui.rs"]
mod omnichord_ui;
#[path = "four_ui.rs"]
mod four_ui;
#[path = "tombola_ui.rs"]
mod tombola_ui;
#[path = "deck_ui.rs"]
mod deck_ui;
#[path = "mixer_ui.rs"]
mod mixer_ui;
#[path = "ear_ui.rs"]
mod ear_ui;
#[path = "wave_ui.rs"]
mod wave_ui;
#[path = "shape_ui.rs"]
mod shape_ui;
#[path = "scenes_ui.rs"]
pub(crate) mod scenes_ui;
#[path = "tracker_ui.rs"]
mod tracker_ui;
#[path = "lofi_ui.rs"]
mod lofi_ui;
#[path = "gamepad_ui.rs"]
mod gamepad_ui;
#[path = "game_ui.rs"]
mod game_ui;
#[path = "header_ui.rs"]
mod header_ui;
#[path = "rack_ui.rs"]
mod rack_ui;
#[path = "pipes_ui.rs"]
mod pipes_ui;
#[path = "score_ui.rs"]
mod score_ui;
#[path = "fingering_ui.rs"]
mod fingering_ui;
#[path = "library_ui.rs"]
mod library_ui;
#[path = "sounds_ui.rs"]
mod sounds_ui;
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
    pub pads: Arc<crate::gamepad::Shared>,
}

pub struct App {
    /// Learn › Tuner
    tuner: tuner_page::TunerState,
    /// Tunes › Practice: the recording player
    prac: practice_ui::PracUi,
    tunes_prac: bool,
    /// the mic tuner: what it hears, the open mic, the note you're aiming for, since when in tune
    heard: Arc<crate::tuner::Heard>,
    mic: Option<crate::tuner::Listening>,
    tune_target: Option<u8>,
    tune_since: Option<f64>,
    /// the game through the mic: the note last pressed, and the level it had sunk to
    mic_last: Option<u8>,
    mic_floor: f32,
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
    set_list_name: String,
    set_pasting: bool,
    /// item whose "find" list is open, and its search text
    set_find: Option<usize>,
    set_find_q: String,
    /// practising: (set, item) now loaded
    set_play: Option<(usize, usize)>,
    /// files picked in the "Add files…" dialog (it runs on its own thread)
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
    /// no SoundFont anywhere at first start: Noodle is fetching GeneralUser GS by itself
    sf_auto: bool,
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
    /// a recorded drum kit being fetched, to switch to when it arrives
    kit_pending: Option<usize>,
    pads: Arc<crate::gamepad::Shared>,
    /// keeping the sound going: since when it's been silent, the last reconnect, bugs seen
    audio_bad_since: Option<f64>,
    last_audio_restart: f64,
    panics_seen: u32,
    /// a short notice over whatever page is up: the text, until when, and its colour
    toast: Option<(String, f64, Color32)>,
    egui_ctx: egui::Context,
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
    /// fingers on the on-screen keyboard: touch id → the key it holds
    touch_keys: std::collections::HashMap<u64, Option<u8>>,
    touch_seen: bool,
    /// every finger on the screen now: touch id → where
    touches: std::collections::HashMap<u64, Pos2>,
    /// fingers that landed on a menu (or while one was open): not the instrument's
    touch_menu: std::collections::HashSet<u64>,
    /// the Page view's line now playing (to keep it in view as it moves on)
    page_line: Option<usize>,
    /// each Page line's mapping from x to time, as last drawn: (rect, x of its start, px per s, start)
    page_map: std::cell::RefCell<Vec<(Rect, f32, f64, f64, f32)>>,
    /// the Page view's loop: from the note you tapped to the end of the one you held
    page_loop: Option<(f64, f64)>,
    page_from: f64,
    /// a chord being written on the page: (when, in seconds; the text; where to show the box)
    page_edit: Option<(f64, String, Pos2)>,
    /// 📄 Page being saved as a PDF and a picture, and the note after
    page_shot: Option<page_export::PageShot>,
    page_saved: Option<String>,
    /// each finger's pressure, where the screen reports it (0..1)
    touch_force: std::collections::HashMap<u64, f32>,
    pocket: pocket_ui::Pocket,
    /// drawing Pocket this frame (screens shared with Full Noodle lay out for a phone)
    pocket_now: bool,
    /// full screen: 0 normal, 1 just play (the instrument alone), 2 the phone layout (F11 / Ctrl+F cycle)
    stage: u8,
    /// when the Chord Pads panel was last on screen: its PADS ON only works while you can see it
    pads_seen: Option<std::time::Instant>,
    /// when Hex was last on screen, and the tuning last sent for it ((tuning, key root); None =
    /// plain equal temperament): its tuning only holds while Hex is being played
    hex_seen: Option<std::time::Instant>,
    /// Hex's guide to its layouts and tunings is open
    hex_guide: bool,
    /// Cozy: the chord the band is holding (its notes, the bar it began), and a pad held down
    cozy_band_notes: Vec<u8>,
    cozy_band_at: i64,
    cozy_pad: Option<(usize, Vec<u8>)>,
    /// the phone's Cozy tab has set its groove up
    cozy_ready: bool,
    /// the controller drawing's Learn / Move state
    ctl: ctl_ui::CtlUi,
    hex_tune_sent: Option<(u8, u8)>,
    /// Hex's held buttons in an equal-steps tuning: (step, the key lent to it), and when each
    /// key was last let go (a key just released is still ringing at its old pitch)
    hex_down: Vec<(i32, u8)>,
    /// Tunes › Chord sheets: showing, and its state
    tunes_sheets: bool,
    cs: sheets_ui::Sheets,
    hex_freed: [Option<std::time::Instant>; 128],
    /// a controller knob just turned one of the four (which, when), to show its value
    four_touched: Option<(usize, f64)>,
    /// when the punch-in pads were last drawn: an effect held when they vanish lets go
    punch_seen: Option<std::time::Instant>,
    tomb: tombola_ui::Tombola,
    /// the Shape page's creature: playing last frame, and when the latest note started
    cartoon_was: bool,
    cartoon_hit: f32,
    /// the Shape page's spectrum: each bar's level and its falling cap, and the last frame's time
    spec: Vec<f32>,
    spec_cap: Vec<f32>,
    spec_t: f32,
    deck: deck_ui::DeckUi,
    /// the latency in the header: (ms shown, when it was set)
    lat_shown: (f32, f64),
    ear: ear_ui::Ear,
    wave: wave_ui::Wave,
    shape_hist: shape_ui::ShapeHist,
    /// what went wrong last time Noodle stopped, if it crashed (shown once, to send in)
    last_crash: Option<String>,
    /// Noodle's own log is showing (Setup → Noodle's log)
    show_log: bool,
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
    /// Learn has a sound of its own: Play's sound and bagpipes (drone mode), kept while you're
    /// there, and the chart (and key) Learn's sound is for (None = the piano; outer None = not set)
    learn_stash: Option<((i32, i32), u8)>,
    learn_snd: Option<Option<(usize, usize)>>,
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
    card_w: [f32; 24],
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
    stylo: stylo_ui::StyloState,
    cpads: pads_ui::PadState,
    scenes: scenes_ui::SceneState,
    jam: jam_ui::JamState,
    orb: orb_ui::OrbState,
    flex: flex_ui::FlexState,
    str_walk: Option<strings_ui::StrWalk>,
    write: write_ui::WriteState,
    /// the bounce being recorded, its save running, and the last export's message
    grec: Option<groove_ui::GrooveRec>,
    grec_done: Option<std::sync::Arc<std::sync::Mutex<Option<String>>>>,
    groove_msg: Option<String>,
    trk: tracker_ui::TrkUi,
    drum_hist: crate::history::History<Vec<([u16; DRUM_ROWS], u8, u16)>>,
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
    /// one loader per downloadable collection (collections::SOURCES)
    coll: [crate::collections::Loader; 2],
    /// which collection the shared browser state (search, selection) belongs to
    coll_src: usize,
    /// the selected collection tune as jianpu text: ((collection, tune, version), text)
    coll_jp: Option<((usize, usize, usize), String)>,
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
    jpr: jp_read_ui::JpReader,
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

thread_local! {
    /// The Synth view draws its panels as a rack of hardware (set while its panels are drawn).
    static RACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
fn rack() -> bool {
    RACK.with(|r| r.get())
}

thread_local! {
    /// the rack device being drawn (its id), so its faceplate can offer to pop it out into a
    /// window of its own; and a device asked to pop out this frame, with its name
    static POP_DEV: std::cell::Cell<Option<u8>> = const { std::cell::Cell::new(None) };
    static POP_REQ: std::cell::Cell<Option<u8>> = const { std::cell::Cell::new(None) };
    /// drawing a popped-out device in its window (no pop-out button there)
    static POP_IN_WINDOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static POP_NAMES: std::cell::RefCell<std::collections::HashMap<u8, String>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

thread_local! {
    /// a card's width when the rail stacks the cards one per row: they all fill the rail
    static CARD_FILL: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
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
        "LO-FI TAPE" => (Color32::from_rgb(0x4a, 0x3a, 0x30), Color32::from_rgb(0xf0, 0xe4, 0xc8)),
        "GROOVE" => (Color32::from_rgb(0x16, 0x17, 0x1a), Color32::from_gray(225)),
        "BASS" => (Color32::from_rgb(0x1c, 0x26, 0x30), Color32::from_rgb(0xd8, 0xec, 0xf6)),
        "CHORD PADS" => (Color32::from_rgb(0x2e, 0x22, 0x34), Color32::from_rgb(0xf0, 0xe0, 0xf6)),
        "STYLOPHONE" => (Color32::from_rgb(0x30, 0x30, 0x34), Color32::from_gray(225)),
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
        "LO-FI TAPE" => Color32::from_rgb(0xe8, 0xa8, 0x5a),
        "GROOVE" => GOOD,
        "BASS" => Color32::from_rgb(0x4d, 0xc8, 0xff),
        "CHORD PADS" => Color32::from_rgb(0xd0, 0x7c, 0xff),
        "STYLOPHONE" => Color32::from_rgb(0xe8, 0xc0, 0x50),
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

/// A synth-style knob. Drag up/down (or scroll) to change, double-click to reset.
/// What each knob does, for its tooltip (by its label, any case).
fn knob_hint(label: &str) -> Option<&'static str> {
    let l = label.to_lowercase();
    Some(match l.as_str() {
        "a" | "attack" => "Attack: how quickly the note fades in when you press the key",
        "d" | "decay" => "Decay: how quickly it falls from its first peak to the sustain level",
        "s" | "sustain" => "Sustain: the level it holds at while the key stays down",
        "r" | "release" => "Release: how long it rings on after you let go",
        "air→filter" => "How much your breath (or the mod wheel) opens the filter",
        "air→tone" => "How much your breath (or the mod wheel) brightens the tone",
        "b shape" => "The second oscillator's wave shape",
        "bend in" => "How far below the note it scoops up from",
        "bend time" => "How long the scoop up to the note takes",
        "chanter" => "How loud the chanter (the melody pipe) is",
        "chorus" => "Chorus: a shimmering, doubled sound, like several players at once",
        "cozy" => "How lo-fi it gets: more tape wobble, crackle and dusty drums",
        "cutoff" | "filter" => "Filter: turn down to make it darker and muffled, up for bright and buzzy",
        "delay" | "echo" | "echo mix" => "Echo: how loud the repeats are",
        "density" => "How many grains play at once: sparse to a thick cloud",
        "depth" => "How strong the wobble is",
        "detune" => "Pulls the oscillators slightly out of tune with each other: thicker, wider",
        "drive" => "Drive: overdrive, from warm to dirty and distorted",
        "drones" => "How loud the drones are",
        "env" => "How far the filter opens on each note (the squelch)",
        "feedback" | "repeats" => "How many times the echo repeats before it dies away",
        "fine" => "Fine tuning, in cents",
        "gate" => "How long each arpeggiator note lasts: short and plucky to smooth",
        "glide" => "Portamento: how long each note slides into the next",
        "key" => "How much the filter follows the keyboard (brighter as you go up)",
        "lfo a" | "lfo b" => "A slow wobble you can route to pitch, filter or volume",
        "level" | "volume" => "How loud",
        "mix" => "The balance between the dry sound and the effect",
        "noise" => "How much hiss or noise is mixed in",
        "pwm" => "Pulse-width wobble: a moving, chorused square wave",
        "position" => "Where in the sample the grains are taken from",
        "pump" => "Sidechain pumping: the sound ducks on every beat",
        "rate" => "How fast it goes",
        "ratio" => "The FM ratio: how the modulator's pitch relates to the note (bells to brass)",
        "regulators" => "How loud the uilleann regulators' chords are",
        "reso" | "resonance" => "Resonance: a whistling peak at the filter's edge (squelchy at the top)",
        "response" => "How hard you have to play for full volume",
        "reverb" => "Reverb: the room it's in, from dry to a big hall",
        "scan" => "Moves through the wavetable, changing the timbre",
        "semi" => "Tuning, in semitones",
        "size" => "How big each grain (or the room) is",
        "spin" => "How fast the rotating speaker spins",
        "spray" => "How much the grains wander around the position",
        "spread" => "How wide across the stereo field",
        "sub" => "A sub-oscillator an octave down: more weight",
        "swing" => "Swing: from straight to a lilting shuffle",
        "tune" => "Tuning",
        "vel" => "How much how hard you play changes the sound",
        "vibrato" => "Vibrato: a gentle wobble in pitch",
        "width" => "How wide the stereo is",
        "bright" => "Darker to brighter",
        "fat" => "Thinner to fatter",
        "punch" => "Softer to punchier attack",
        "long" => "Shorter to longer notes",
        "squash" => "Squash: compression, evening out loud and quiet",
        "tempo" => "Tempo",
        "drums" => "How loud the drums are",
        "bass" => "How loud the bass is",
        "accent" => "How much harder the accented steps hit",
        "wow" => "Tape wow: slow pitch wobble",
        "crunch" => "Bit-crushed grit",
        "warmth" => "Rolls off the top end, like old tape",
        "kick" | "snare" | "clap" | "hat" | "open hat" | "lo tom" | "hi tom" | "crash" => "This drum's volume",
        _ => return None,
    })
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
    let how = if crate::controllers::target_for_label(label).is_some() {
        if resp.secondary_clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("learn_req"), label.to_string()));
        }
        "Drag or scroll · Shift for fine · double-click resets · right-click: learn a knob on your controller"
    } else {
        "Drag or scroll · Shift for fine · double-click resets"
    };
    // (the hint without its own "Swing:" when the label already says it)
    let what = knob_hint(label).map(|h| h.split_once(": ").filter(|(a, _)| a.eq_ignore_ascii_case(label)).map(|x| x.1).unwrap_or(h)).map(|h| format!("{h}\n")).unwrap_or_default();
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
        resp.on_hover_text(format!("{label}: {}\n{what}{how}", fmt(*v)));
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
    resp.on_hover_text(format!("{label}: {}\n{what}{how}", fmt(*v)));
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
            ui.set_width(width.max(CARD_FILL.with(|c| c.get())));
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
    let title_r = p.text(Pos2::new(led.x + 12.0, led.y), Align2::LEFT_CENTER, format!("{} {title}", if folded { "▸" } else { "▾" }), FontId::monospace(13.0), ink);
    p.text(Pos2::new(rect.right() - ear - 12.0, led.y), Align2::RIGHT_CENTER, "NOODLE", FontId::monospace(10.0), ink.gamma_multiply(0.55));
    // ↗: this device in a window of its own (beside Noodle, or on another screen)
    if let Some(dev) = POP_DEV.with(|d| d.get()) {
        POP_NAMES.with(|n| n.borrow_mut().insert(dev, title.to_string()));
        if !POP_IN_WINDOW.with(|w| w.get()) && dev != 9 {
            // (beside its name, where it's on screen even when the faceplate is wider than a phone)
            let r = Rect::from_center_size(Pos2::new(title_r.right() + 18.0, led.y), Vec2::new(24.0, 20.0));
            let resp = ui.interact(r, fid.with("pop"), Sense::click()).on_hover_text("Pop out: this device in a window of its own (close the window to put it back); on a phone, on a page of its own");
            let c = if resp.hovered() { ink } else { ink.gamma_multiply(0.6) };
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "↗", FontId::proportional(15.0), c);
            if resp.clicked() {
                POP_REQ.with(|q| q.set(Some(dev)));
            }
        }
    }
    let hit = Rect::from_min_max(Pos2::new(led.x - 8.0, rect.top() + 4.0), Pos2::new(title_r.right() + 4.0, rect.top() + 24.0));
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
        crate::pick::set_ctx(&cc.egui_ctx);
        let music_font = setup_fonts(&cc.egui_ctx);
        setup_style(&cc.egui_ctx);
        let mut s = Settings::load();
        if stylo_ui::is_stylo_voice(s.main) {
            // before 0.131 the stylophone played through your sound: give the keys theirs back
            s.main = s.recent.iter().copied().find(|p| !stylo_ui::is_stylo_voice(*p)).unwrap_or((0, 0));
        }
        if !s.stylo_kept {
            // before 0.121.1 the stylophone's voice stayed on whatever you switched to after it
            // and got remembered as that instrument's sound: forget those
            s.surf_sound.retain(|x| x.0 == 4 || !stylo_ui::is_stylo_voice((x.1, x.2)));
            s.stylo_kept = true;
        }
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
            pads: h.pads,
            sound_search: String::new(),
            file_search: String::new(),
            sets: crate::sets::load(),
            set_cur: 0,
            set_paste: String::new(),
            set_list_name: String::new(),
            set_pasting: false,
            set_find: None,
            set_find_q: String::new(),
            set_play: None,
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
            sf_auto: false,
            sf_paths,
            sf_current: None,
            presets: vec![],
            inst_paths: Default::default(),
            inst_extra: Vec::new(),
            packs_open: std::env::var("NOODLE_SHOW_PACKS").is_ok(),
            chain_open: false,
            fing_auto_key: String::new(),
            dl: Default::default(),
            kit_pending: None,
            audio_bad_since: None,
            last_audio_restart: 0.0,
            panics_seen: 0,
            toast: None,
            egui_ctx: cc.egui_ctx.clone(),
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
            touch_keys: Default::default(),
            touch_seen: false,
            touches: Default::default(),
            touch_menu: Default::default(),
            page_line: None,
            page_map: Default::default(),
            page_loop: None,
            page_from: 0.0,
            page_edit: None,
            page_shot: None,
            page_saved: None,
            touch_force: Default::default(),
            pocket: Default::default(),
            pocket_now: false,
            stage: 0,
            pads_seen: None,
            hex_seen: None,
            hex_guide: false,
            cozy_band_notes: Vec::new(),
            cozy_band_at: -1,
            cozy_pad: None,
            cozy_ready: false,
            ctl: ctl_ui::CtlUi::default(),
            hex_tune_sent: None,
            hex_down: Vec::new(),
            tunes_sheets: false,
            cs: Default::default(),
            hex_freed: [None; 128],
            four_touched: None,
            punch_seen: None,
            tomb: Default::default(),
            cartoon_was: false,
            cartoon_hit: -10.0,
            spec: Vec::new(),
            spec_cap: Vec::new(),
            spec_t: 0.0,
            deck: Default::default(),
            lat_shown: (0.0, -10.0),
            ear: Default::default(),
            wave: Default::default(),
            shape_hist: Default::default(),
            show_log: false,
            last_crash: std::fs::read_to_string(crate::sounds::user_dir().join("last-crash.txt")).ok().filter(|s| !s.trim().is_empty()),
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
            learn_stash: None,
            learn_snd: None,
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
            heard: Default::default(),
            prac: Default::default(),
            tuner: Default::default(),
            tunes_prac: false,
            mic: None,
            tune_target: None,
            tune_since: None,
            mic_last: None,
            mic_floor: 0.0,
            orn_help_speed: 1.0,
            orn_help_loop: false,
            orn_play: Arc::new(orn_help::HelpPlay::default()),
            hdr_right_w: 600.0,
            ui_bend: 0.0,
            porta_sent: None,
            card_w: [280.0, 200.0, 210.0, 580.0, 210.0, 330.0, 300.0, 300.0, 300.0, 300.0, 300.0, 300.0, 300.0, 300.0, 560.0, 300.0, 900.0, 300.0, 300.0, 300.0, 300.0, 300.0, 300.0, 300.0],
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
            stylo: Default::default(),
            cpads: Default::default(),
            scenes: Default::default(),
            jam: Default::default(),
            orb: Default::default(),
            flex: Default::default(),
            str_walk: None,
            write: Default::default(),
            grec: None,
            grec_done: None,
            groove_msg: None,
            trk: Default::default(),
            drum_hist: Default::default(),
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
            coll_src: 0,
            coll_jp: None,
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
            jpr: Default::default(),
            abc_file: Vec::new(),
            tune_info: None,
            last_abc: None,
            s,
        };
        // the on-screen wheels start at rest: yesterday's vibrato shouldn't greet you today
        app.s.ui_mod = 0;
        app.s.ui_expr = 127;
        // pick the soundfont: last used if it still exists, else the best one found
        let pick = app.s.soundfont.clone().filter(|p| p.exists()).or_else(|| app.sf_paths.first().cloned());
        match pick {
            // only the starter bank (a fresh phone): play it now, and fetch the recommended bank
            // meanwhile, which takes over when it lands
            Some(p) if app.s.soundfont.is_none() && sounds::is_starter(&p) && !crate::packs::installed(&crate::packs::PACKS[0]) => {
                app.load_sf(p);
                app.sf_auto = true;
                app.dl.start(crate::packs::PACKS[0], app.egui_ctx.clone());
            }
            Some(p) => app.load_sf(p),
            // a fresh install with no sound bank anywhere (Arch, CachyOS and friends ship none):
            // fetch the recommended free one straight away rather than greet you with silence
            None => {
                app.sf_auto = true;
                app.dl.start(crate::packs::PACKS[0], app.egui_ctx.clone());
            }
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

    /// If the sound card stops (a driver hiccup, the device dropping out), reconnect it — the
    /// watchdog keeps the screen alive, but only a new stream brings the sound back. And say so
    /// if the engine hit a bug and recovered.
    fn audio_guard(&mut self) {
        let now = now_s(&self.t0);
        let panics = self.p.engine_panics.load(Relaxed);
        if panics > self.panics_seen {
            self.panics_seen = panics;
            self.notice(format!("⚠ The sound engine hit a bug and recovered (all notes off). Details are in {} — please send it to Fancy Butler.", crate::sounds::user_dir().join("noodle-errors.log").display()), BAD, 12.0);
        }
        if self.audio.is_none() {
            self.audio_bad_since = None;
            return;
        }
        let err = self.p.audio_err.swap(false, Relaxed);
        let ok = self.p.audio_ok.load(Relaxed) && !err;
        if ok {
            self.audio_bad_since = None;
            return;
        }
        let since = *self.audio_bad_since.get_or_insert(now);
        if (err || now - since > 1.5) && now - self.last_audio_restart > 5.0 {
            self.last_audio_restart = now;
            self.audio_bad_since = None;
            eprintln!("noodle: the sound card stopped — reconnecting");
            let frames = self.s.latency;
            self.restart_audio(frames);
            self.notice("🔊 The sound card stopped — reconnected it.".into(), GOOD, 6.0);
        }
        ctx_repaint_soon(&self.egui_ctx);
    }

    /// A short notice over whatever page is up.
    pub(super) fn notice(&mut self, text: String, col: Color32, secs: f64) {
        self.toast = Some((text, now_s(&self.t0) + secs, col));
    }

    fn draw_toast(&mut self, ctx: &egui::Context) {
        let Some((text, until, col)) = self.toast.clone() else { return };
        let now = now_s(&self.t0);
        if now > until {
            self.toast = None;
            return;
        }
        let mut close = false;
        egui::Area::new(egui::Id::new("toast")).anchor(Align2::CENTER_TOP, Vec2::new(0.0, 96.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::new().fill(card_hi()).stroke(Stroke::new(1.5_f32, col)).corner_radius(8.0).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.set_max_width(640.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&text).size(14.0).color(fg()));
                    if ui.small_button("✕").on_hover_text("Dismiss").clicked() {
                        close = true;
                    }
                });
            });
        });
        if close {
            self.toast = None;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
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
                    // (one still loading is caught when it arrives: its rate won't match)
                    self.sample_rate = a.sample_rate;
                    if let (Some(sf), None) = (self.sf_current.clone(), self.loading.as_ref()) {
                        self.load_sf(sf);
                    }
                }
                self.audio = Some(a);
            }
            Err(e) => self.audio_info = Err(format!("No audio: {e}")),
        }
    }

    /// First start with no sound bank: say it's on its way, or why it isn't.
    fn sf_auto_row(&mut self, ui: &mut egui::Ui) {
        use crate::packs::{Status, PACKS};
        let gu = PACKS[0];
        match self.dl.status(gu.name) {
            Some(Status::Done(_)) | None if self.loading.is_none() => self.sf_auto = false,
            // (with the starter sounds playing, a failed fetch is no emergency: try again later)
            Some(Status::Failed(_)) if self.sf_current.as_deref().is_some_and(sounds::is_starter) => self.sf_auto = false,
            Some(Status::Failed(e)) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("No sound bank yet, and getting one failed ({e}).")).color(BAD));
                    if ui.button("↻ Try again").on_hover_text("Try again").clicked() {
                        self.dl.start(gu, ui.ctx().clone());
                    }
                    ui.label(
                        RichText::new(format!(
                            "Or drop any .sf2 on this window, put one in {}, or install your system's (Arch/CachyOS: sudo pacman -S soundfont-fluid).",
                            sounds::user_dir().join("soundfonts").display()
                        ))
                        .size(12.0)
                        .color(text_dim()),
                    );
                });
            }
            _ => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    if self.sf_current.as_deref().is_some_and(sounds::is_starter) {
                        ui.label(RichText::new("Playing the starter sounds; the better free bank, GeneralUser GS, is downloading (about 30 MB, first start only) and takes over when it's here…").size(12.0).color(text_dim()));
                    } else {
                        ui.label(RichText::new("Getting your sounds ready — downloading the free GeneralUser GS sound bank (about 30 MB, first start only)…").color(YOURS));
                    }
                });
            }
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
            if bp != self.s.main && bp.0 != sounds::MY_BANK {
                // a new sound starts as it was made (a sound of your own brings its own shape)
                self.s.shape = Default::default();
            }
            self.s.main = bp;
            // remembered for the Recent chip, newest first
            self.s.recent.retain(|r| *r != bp);
            self.s.recent.insert(0, bp);
            self.s.recent.truncate(16);
        }
        match bp.0 {
            sounds::MY_BANK => self.my_sound_load(layer, bp.1 as usize),
            sounds::CHIP_BANK => {
                let pt = crate::chip::PATCHES[(bp.1 as usize).min(crate::chip::PATCHES.len() - 1)];
                let inst = Some(Arc::new(crate::native::InstDef::Chip(pt)));
                let _ = self.tx.send(Cmd::Program { layer, bank: 0, prog: 0, inst });
            }
            sounds::SYNTH_BANK | sounds::EURO_BANK | sounds::ITALO_BANK | sounds::HOUSE_BANK | sounds::BALKAN_BANK | sounds::LOFI_BANK => {
                let bank = crate::analog::BANKS[(bp.0 - sounds::SYNTH_BANK) as usize];
                let pt = bank[(bp.1 as usize).min(bank.len() - 1)];
                let inst = Some(Arc::new(crate::native::InstDef::Analog(pt)));
                let _ = self.tx.send(Cmd::Program { layer, bank: 0, prog: 0, inst });
            }
            sounds::FM_BANK => {
                let all = crate::fm::patches();
                if let Some(pt) = all.get(bp.1 as usize).or(all.first()) {
                    let inst = Some(Arc::new(crate::native::InstDef::Fm(pt.patch, pt.gain * crate::levels::native(&pt.name))));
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
        // every sound at about the same level: SoundFont presets by the bank's table (built-in
        // synths carry their own trim)
        let trim = if bp.0 < sounds::SAMPLE_BANK && bp.0 != sounds::MY_BANK { crate::levels::sf2(self.sf_current.as_deref(), bp.0, bp.1) } else { 1.0 };
        if layer { self.p.layer_trim.set(trim) } else { self.p.main_trim.set(trim) }
    }

    /// (Re)scan sample instruments and add them and the chip voices to the sound list.
    fn add_native_presets(&mut self) {
        self.presets.retain(|p| p.bank < sounds::SAMPLE_BANK);
        let (v, paths) = sounds::native_presets(&self.inst_extra);
        self.presets.extend(v);
        for (i, m) in self.s.my_sounds.iter().enumerate() {
            self.presets.push(sounds::PresetInfo { bank: sounds::MY_BANK, prog: i as i32, name: m.name.clone() });
        }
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
        let four = if self.pocket_now { self.s.pocket_tab == 13 } else { self.s.play_view == 5 && self.s.page == 0 };
        let key = format!("{want_ml3}{preset:?}{:?}{four}", self.s.learned);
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
            // the Synth view: the controller's first four knobs are the four knobs (unless you
            // picked others for them)
            if four {
                let first: Vec<u8> = if want_ml3 { vec![74, 71, 76, 77] } else { preset.map(|i| crate::controllers::PRESETS[i].knobs.iter().take(4).copied().collect()).unwrap_or_default() };
                for (i, cc) in first.iter().enumerate() {
                    if !self.s.learned.iter().any(|l| l.1 == target::FOUR0 + i as u8) {
                        self.p.cc_map[*cc as usize & 127].store(target::FOUR0 + i as u8, Relaxed);
                    }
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
                        if ui.button("Cancel").on_hover_text("Don't").clicked() {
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
        let _ = ctx;
        let Some(picked) = crate::pick::take(crate::pick::Kind::Tunes) else { return };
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
                    if ui.add(egui::Button::new(RichText::new(label).strong().color(Color32::BLACK)).fill(GOOD)).on_hover_text("Get the new version").clicked() {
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
                    if ui.add(egui::Button::new(RichText::new("↻ Restart Noodle now").strong().color(Color32::BLACK)).fill(GOOD)).on_hover_text("Restart Noodle now to use the new version").clicked() {
                        crate::update::restart();
                    }
                }
                State::Failed(e) => {
                    ui.label(RichText::new(e).color(BAD));
                    if ui.button("Open the download page instead").on_hover_text("Get the new version from its download page").clicked() {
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
        let opts = crate::abc::Opts { feel: self.s.abc_feel, backing: self.s.abc_backing || self.jam.on, backing_prog: self.s.abc_backing_prog, guess: self.jam.on, drums: self.jam.on && self.s.jam_drums, swing: (self.s.abc_swing >= 0).then(|| self.s.abc_swing as f64 / 100.0), style: self.s.abc_style };
        let (b, pg) = if self.s.main.0 >= sounds::SAMPLE_BANK { (0, 0) } else { self.s.main };
        // your own chords for it (saved), or ones that came with it (a shared tune)
        let own = Self::abc_key(text).and_then(|k| Self::arrangements().remove(&k)).or_else(|| crate::abc::noodle_chords(text));
        match crate::abc::to_song_with(text, b, pg, opts, own.as_deref()) {
            Ok((song, info)) => {
                self.set_song(Some(Arc::new(song)), 0);
                self.p.tune_bal.set(self.s.abc_balance);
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
        // load_abc sets these again right after for ABC tunes
        self.tune_info = None;
        self.p.tune_bal.set(0.0);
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
                    if vel > 0 && src == src::LIVE {
                        self.ctl_heard(1, key, now);
                    }
                    if let Some(r) = self.grec.as_mut() {
                        r.note(now, key, vel, src);
                    }
                    if vel > 0 && src == src::LIVE && self.trk.focus && self.s.play_view == 5 {
                        // a MIDI keyboard types into the tracker
                        self.trk_put_note(key);
                    }
                    if vel > 0 && src == src::LIVE {
                        self.tombola_note(key);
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
                UiEvt::Trash(_) | UiEvt::TrashSong(_) | UiEvt::DeckTrash(_, None) => {} // dropped here, off the audio thread
                UiEvt::DeckTrash(t, Some(used)) => self.deck_save(t, used),
                UiEvt::DeckPeak(t, i, v) => self.deck_peak(t, i, v),
                UiEvt::Cc { cc, val } => {
                    self.ctl_heard(2, cc, now);
                    let t = self.p.cc_map[cc as usize & 127].load(Relaxed);
                    if (target::FOUR0..target::FOUR0 + 4).contains(&t) {
                        self.four_cc((t - target::FOUR0) as usize, val);
                    }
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
                UiEvt::Bounce(pcm, sr) => self.bounce_done(pcm, sr),
                UiEvt::ChordPad(i, on) => {
                    if (i as usize) < 8 {
                        self.cpads.lit[i as usize] = on;
                    }
                }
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
                    if vel > 0 {
                        self.ctl_heard(1, note, now);
                    }
                    if vel > 0 && (36..44).contains(&note) {
                        self.pad_hit[(note - 36) as usize] = now;
                    }
                }
                UiEvt::Browse(d) => self.step_preset(false, d as i32),
                UiEvt::LiveNext => self.live_step(1),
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
                // the sound card changed rate while this was loading (it reconnected at
                // startup, say): synths made for the old rate play out of tune and warbly —
                // load it again at the card's rate instead of using it
                Ok(l) if l.rate != self.sample_rate => {
                    eprintln!("noodle: bank loaded at {} Hz but the card is at {} Hz — reloading", l.rate, self.sample_rate);
                    self.load_sf(l.path);
                }
                Ok(l) => {
                    self.presets = l.presets;
                    self.add_native_presets();
                    self.sf_current = Some(l.path.clone());
                    self.s.soundfont = Some(l.path.clone());
                    if !self.sf_paths.contains(&l.path) {
                        self.sf_paths.insert(0, l.path);
                    }
                    let _ = self.tx.send(Cmd::Synths(l.synths));
                    let _ = self.tx.send(Cmd::Tracker(crate::tracker::Msg::SoundFont(l.sf.clone())));
                    // new synths start with every controller at rest: send the wheels and the
                    // glide again so they match what the screen shows
                    self.porta_sent = None;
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

    fn keyboard_input(&mut self, ctx: &egui::Context) {
        if self.trk.focus && (self.s.trk_window || (self.pocket_now && self.s.pocket_tab == 14)) {
            // (the tracker's own window takes its keys there; the phone tab, here)
            if self.pocket_now {
                self.tracker_keys(ctx);
            }
            return;
        }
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
            // Ctrl+Z / Ctrl+Y on the Synth view: the drum patterns
            if pressed && modifiers.command && self.s.play_view == 5 && matches!(key, Key::Z | Key::Y) {
                self.drum_undo(key == Key::Y || modifiers.shift);
                continue;
            }
            if modifiers.ctrl || modifiers.command || modifiers.alt {
                continue;
            }
            if self.pad_key(key, pressed, repeat) {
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

    /// The effects with nothing on: a little reverb, the filter open, no drive.
    const FX_CLEAN: [f32; 8] = [0.35, 0.0, 0.0, 0.35, 1.0, 0.1, 0.0, 3.0];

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
        // Android: Noodle got as far as drawing a few screens, so the door's "starting" mark
        // goes (if it's still there next time, the door shows the crash log instead)
        #[cfg(target_os = "android")]
        {
            static FRAMES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            if FRAMES.fetch_add(1, Relaxed) == 3 {
                if let Some(files) = crate::platform::base_dir().and_then(|d| d.parent()) {
                    let _ = std::fs::remove_file(files.join("starting"));
                }
            }
        }
        // Android: the screen is laid out for ~1100 points across (landscape), whatever the
        // phone's density — at its own density a phone gives only ~400 points, too few for Noodle
        #[cfg(target_os = "android")]
        #[allow(deprecated)]
        {
            let px = ctx.input(|i| i.screen_rect().width()) * ctx.pixels_per_point();
            let native = ctx.input(|i| i.viewport().native_pixels_per_point.unwrap_or(1.0));
            // Pocket (a phone) keeps the phone's own size of things, so fingers fit the buttons
            // (at least ~780 points across); Full Noodle is laid out for ~1100 across
            let want = if self.pocket_on(ctx) { native.min(px / 780.0) } else { px / 1100.0 }.clamp(0.8, 4.0);
            if px > 0.0 && (ctx.pixels_per_point() - want).abs() > 0.05 {
                ctx.set_pixels_per_point(want);
            }
        }
        // Hex's microtonal tuning: on while Hex is on screen, plain again when it isn't
        self.hex_tune_tick();
        self.sheets_tick();
        // fingers on the screen: kept here for every touch-played surface
        // (a finger that lands while a menu is open, or on anything over the instrument — a menu,
        // a window, a tooltip — is the menu's until it lifts: scrolling a list of sounds doesn't
        // play the keys under it)
        let touches: Vec<(u64, egui::TouchPhase, egui::Pos2, Option<f32>)> = ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Touch { id, phase, pos, force, .. } = e { Some((id.0, *phase, *pos, *force)) } else { None }).collect());
        let menu_open = egui::Popup::is_any_open(ctx);
        for (id, phase, pos, force) in touches {
            self.touch_seen = true;
            match phase {
                egui::TouchPhase::Start | egui::TouchPhase::Move => {
                    if phase == egui::TouchPhase::Start && (menu_open || ctx.layer_id_at(pos).is_some_and(|l| l.order != egui::Order::Background)) {
                        self.touch_menu.insert(id);
                    }
                    if self.touch_menu.contains(&id) {
                        continue;
                    }
                    self.touches.insert(id, pos);
                    if let Some(f) = force {
                        self.touch_force.insert(id, f);
                    }
                }
                _ => {
                    self.touch_menu.remove(&id);
                    self.touches.remove(&id);
                    self.touch_force.remove(&id);
                }
            }
        }
        self.gamepad_sync();
        self.audio_guard();
        self.draw_toast(ctx);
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
                if std::env::var_os("NOODLE_JIANPU").is_some() {
                    // screenshots: the score in jianpu
                    self.s.jianpu = true;
                    self.s.view = 2;
                }
                if let Ok(f) = std::env::var("NOODLE_ABC") {
                    // screenshots/tests: load an ABC tune (or typed jianpu), optionally moved to another key
                    if let Ok(t) = std::fs::read_to_string(f) {
                        let t = if crate::jianpu::looks_like(&t) { crate::jianpu::to_abc(&t).unwrap_or(t) } else { t };
                        self.load_abc(&t);
                        if let Some(k) = std::env::var("NOODLE_SONG_KEY").ok().and_then(|v| v.parse().ok()) {
                            self.set_song_key(k);
                        }
                        if std::env::var_os("NOODLE_JAM").is_some() {
                            self.jam_toggle();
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
                if let Ok(f) = std::env::var("NOODLE_SHEET") {
                    // NOODLE_SHEET=file.cho, or "example" (with NOODLE_POCKET=7 or NOODLE_PAGE=1)
                    self.tunes_sheets = true;
                    if f == "example" {
                        self.cs.sheet = Some(crate::chordsheet::parse(sheets_ui::EXAMPLE));
                    } else {
                        self.sheet_open(std::path::Path::new(&f));
                    }
                    if let Some(i) = std::env::var("NOODLE_SHEET_INST").ok().and_then(|v| v.parse().ok()) {
                        self.s.chord_inst = i;
                    }
                }
                if let Ok(v) = std::env::var("NOODLE_PAGE") {
                    // screenshots/tests: "page[,sub]" (and no welcome in the way)
                    self.s.welcomed = std::env::var_os("NOODLE_WELCOME").is_none();
                    let n: Vec<u8> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                    if let Some(&pg) = n.first() {
                        match (pg, n.get(1)) {
                            (1, Some(&t)) => {
                                self.s.tunes_lib = t == 0;
                                self.tunes_prac = t == 2;
                                self.tunes_sheets = t == 3;
                                // "1,0,5": the library's Sets
                                if let Some(&tt) = n.get(2) {
                                    self.tune_tab = tt;
                                }
                            }
                            (2, Some(&t)) => self.s.learn_tab = t,
                            (3, Some(&t)) => self.s.setup_tab = t,
                            (0, Some(&t)) => {
                                self.s.play_view = t;
                                if matches!(t, 1 | 3 | 4) {
                                    if let Some(pi) = std::env::var("NOODLE_PIPE").ok().and_then(|v| v.parse().ok()) {
                                        self.s.bag_pipe = pi;
                                    }
                                    self.set_mode(t as usize);
                                }
                            }
                            _ => {}
                        }
                        self.s.page = pg;
                        if self.s.play_view == 5 && !matches!(self.s.main.0, sounds::SYNTH_BANK | sounds::EURO_BANK | sounds::ITALO_BANK | sounds::HOUSE_BANK | sounds::BALKAN_BANK | sounds::LOFI_BANK | sounds::CHIP_BANK | sounds::FM_BANK) {
                            self.set_preset(false, self.s.synth_main.unwrap_or((sounds::SYNTH_BANK, 0)));
                        }
                    }
                }
                if let Some(v) = std::env::var("NOODLE_VIEW").ok().and_then(|v| v.parse().ok()) {
                    self.s.view = v;
                }
                if let Some(c) = std::env::var("NOODLE_CHART").ok().and_then(|v| v.parse().ok()) {
                    self.s.learn_chart = Some(c);
                }
                if std::env::var_os("NOODLE_GRAIN").is_some() {
                    self.s.show_grain = true;
                    self.s.gran_on = true;
                }
                if let Some(v) = std::env::var("NOODLE_POCKET").ok().and_then(|v| v.parse::<u8>().ok()) {
                    // NOODLE_POCKET=tab (0 Keys … 5 Record); +10: two rows; +20 scale notes, +30 scale chords
                    self.s.pocket = 1;
                    if std::env::var("NOODLE_BROWSE").is_ok() {
                        self.browser = Some(false);
                        self.s.quick[0] = (0, 0);
                        self.s.quick[1] = (sounds::SYNTH_BANK, 3);
                        self.s.favorites.push((0, 48));
                    }
                    if std::env::var("NOODLE_SHAPE").is_ok() {
                        self.pocket.shape_open = true;
                        self.set_preset(false, (sounds::SYNTH_BANK, 3));
                        self.s.shape = crate::settings::Shape { bright: 0.4, fat: 0.6, punch: 0.2, long: -0.2, movement: 3, speed: 0.4 };
                        self.p.flanger.set(0.5);
                    }
                    if v >= 100 {
                        // +100: the MIDI card open, already looking for Noodle on the network
                        self.pocket.midi_open = true;
                        crate::link::discover();
                    }
                    let v = v % 100;
                    if let Some(l) = std::env::var("NOODLE_PLOOK").ok().and_then(|l| l.parse().ok()) {
                        self.s.pocket_scale_look = l;
                    }
                    self.s.pocket_tab = if (6..=13).contains(&v) { v } else { v % 10 };
                    if std::env::var_os("NOODLE_GALLERY").is_some() {
                        self.pocket.gallery = true;
                    }
                    if let Some(h) = std::env::var("NOODLE_HEX").ok().and_then(|h| h.parse().ok()) {
                        // NOODLE_HEX=tuning (with NOODLE_POCKET=6)
                        self.s.hex_tuning = h;
                    }
                    if v == 8 {
                        let k: u8 = std::env::var("NOODLE_EARKIND").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
                        self.s.ear_kind = k;
                        self.s.ear_level.resize(5, 1);
                        self.s.ear_level[k as usize] = 3;
                        self.ear_new();
                    }
                    self.s.pocket_rows = if v / 10 == 1 { 2 } else { 1 };
                    self.s.pocket_scale = match v / 10 { 2 => 1, 3 => 2, _ => 0 };
                    if self.s.pocket_scale > 0 {
                        self.s.scale_idx = crate::theory::SCALES.iter().position(|s| s.name.contains("Freygish")).unwrap_or(0);
                        self.s.scale_root = 2;
                    }
                }
                if let Ok(f) = std::env::var("NOODLE_JPREAD") {
                    self.tune_tab = 1;
                    self.jp_read_start(f.into(), ctx);
                }
                if let Ok(v) = std::env::var("NOODLE_STRUNG") {
                    // instrument,scale,root,label,position[,tuning index]
                    let f: Vec<i32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if f.len() >= 5 {
                        self.s.strung = f[0] as usize;
                        self.s.strung_sc = f[1] as usize;
                        self.s.strung_sc_root = f[2] as u8;
                        self.s.strung_label = f[3] as u8;
                        self.s.strung_pos = f[4] as i8;
                    }
                    if let Some(ti) = f.get(5) {
                        if let Some(tu) = crate::fretboard::tunings(self.s.strung).get(*ti as usize) {
                            self.s.strung_tune.insert(self.s.strung, tu.1.to_vec());
                        }
                    }
                }
                if std::env::var_os("NOODLE_FLEX").is_some() {
                    self.s.show_flex = true;
                    self.s.flex = vec![
                        crate::settings::FlexWire { src: 1, tgt: target::FILTER, depth: 0.35 },
                        crate::settings::FlexWire { src: 6, tgt: target::DRIVE, depth: 0.5 },
                        crate::settings::FlexWire { src: 4, tgt: target::REVERB, depth: -0.3 },
                    ];
                }
                if std::env::var_os("NOODLE_ORB").is_some() {
                    self.s.show_orb = true;
                    self.s.orb_on = true;
                    self.s.show_live = true;
                    let a = self.live_demo();
                    self.s.live = a;
                }
                if let Some(t) = std::env::var("NOODLE_TRILL").ok().and_then(|v| v.parse().ok()) {
                    self.s.dizi_trill = t;
                }
                if let Some(i) = std::env::var("NOODLE_SHAPES").ok().and_then(|v| v.parse().ok()) {
                    self.s.chords_shapes = Some(i);
                    self.s.strung = i;
                }
                if let Some(pi) = std::env::var("NOODLE_PIPE").ok().and_then(|v| v.parse().ok()) {
                    self.s.bag_pipe = pi;
                }
                if let Ok(f) = std::env::var("NOODLE_PRACTICE") {
                    self.prac_open(std::path::PathBuf::from(f));
                }
                if let Some(k) = std::env::var("NOODLE_HOLD").ok().and_then(|v| v.parse::<usize>().ok()) {
                    self.held[0][k.min(127)] = 100;
                }
                if let Ok(v) = std::env::var("NOODLE_HARP") {
                    let n: Vec<usize> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                    self.s.harp_tuning = n.first().copied().unwrap_or(0);
                    self.s.harp_key = n.get(1).copied().unwrap_or(0) as u8;
                    self.s.harp_tab = n.get(2) == Some(&1);
                }
                if std::env::var("NOODLE_DIAL").is_ok() {
                    self.s.tuner_dial = true;
                }
                if let Some(m) = std::env::var("NOODLE_TUNER_MODE").ok().and_then(|v| v.parse().ok()) {
                    self.s.tuner_mode = m;
                }
                if std::env::var("NOODLE_INTON").is_ok() {
                    // screenshots: an alto sopilka read as C, about 14 cents flat all over, one hole off
                    self.s.tuner_trans = 8;
                    for (i, k) in [55u8, 57, 59, 60, 62, 64, 66, 67, 69, 71, 72, 74].iter().enumerate() {
                        let c = -14.0 + ((i * 7) % 5) as f32 - 2.0 + if *k == 64 { 19.0 } else { 0.0 };
                        self.tuner.inton.insert(*k, vec![c; 8]);
                    }
                }
                if std::env::var("NOODLE_PIANO_FING").is_ok() {
                    self.s.scales_piano = true;
                }
                if std::env::var("NOODLE_SCALE_ON").is_ok() {
                    self.scale_on = true;
                }
                if let Some(g) = std::env::var("NOODLE_GENRE").ok().and_then(|v| v.parse().ok()) {
                    self.s.chords_genre = g;
                }
                if std::env::var("NOODLE_CHORD_GAME").is_ok() {
                    let g = self.s.chords_genre;
                    self.start_chord_drill(g, 0);
                }
                if let Some(t) = std::env::var("NOODLE_AIM").ok().and_then(|v| v.parse().ok()) {
                    self.tune_target = Some(t);
                }
                if std::env::var("NOODLE_LIVE_DEMO").is_ok() {
                    // screenshots: chords (pressed a few ms apart, like hands do), then single notes
                    let t = now_s(&self.t0);
                    let mut add = |keys: &[u8], at: f64, len: f64| {
                        for (i, k) in keys.iter().enumerate() {
                            self.bars.push(Bar { key: *k, src: src::LIVE, vel: 90, start: t + at + i as f64 * 0.012, end: Some(t + at + len) });
                        }
                    };
                    add(&[60, 64, 67], -3.0, 0.5);
                    add(&[62, 65, 69], -2.4, 0.5);
                    add(&[55, 59, 62, 65], -1.8, 1.0);
                    add(&[72], -0.7, 0.25);
                    add(&[74], -0.42, 0.25);
                    add(&[48, 60], -0.1, 0.0);
                }
                if std::env::var("NOODLE_GAME").is_ok() {
                    // screenshots: a scale drill under way
                    self.s.learn_tab = 0;
                    self.set_mode(2);
                    self.start_game(false);
                }
                if let Some(st) = std::env::var("NOODLE_GEN").ok().and_then(|v| v.parse::<usize>().ok()) {
                    // screenshots: the tracker with its Generate panel open and a song rolled
                    self.s.show_tracker = true;
                    self.trk_gen_screenshot(st);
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
        self.stage_keys(ctx);
        self.keyboard_input(ctx);
        self.tracker_window(ctx);
        self.popped_windows(ctx);
        self.scenes_tick();
        self.jam_tick();
        self.groove_push();
        self.flex_tick(ctx);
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
                    // a chord sheet: open it in Tunes › Chord sheets
                    "cho" | "chopro" | "chordpro" | "crd" => {
                        self.sheet_open(&p);
                        self.tunes_sheets = true;
                        self.tunes_prac = false;
                        self.set_page(1);
                    }
                    // a photo or scan of a page of music: to the page reader, as if just taken
                    "jpg" | "jpeg" | "png" | "webp" | "tif" | "tiff" | "bmp" => crate::pick::deliver(crate::pick::Kind::Camera, vec![p.clone()]),
                    "mid" | "midi" | "kar" | "abc" | "mscz" | "mscx" | "musicxml" | "mxl" | "xml" | "pdf" => {
                        self.load_song_path(&p);
                        if !self.song_files.contains(&p) {
                            self.song_files.insert(0, p);
                        }
                    }
                    _ => {}
                }
            }
        }

        self.crash_window(ctx);
        self.log_window(ctx);
        self.jp_camera_in(ctx);
        for n in crate::platform::notes_take() {
            self.notice(n, YOURS, 8.0);
        }
        self.pocket_now = self.pocket_on(ctx);
        if self.pocket_now {
            self.pocket(ctx);
            self.sound_browser(ctx);
            let now = now_s(&self.t0);
            self.autosave(now);
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
            return;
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
        let acc_full = page == 0 && self.acc_mode && self.s.acc_full;
        // just play (full screen): the instrument alone, a small bar floating over it
        let bare = self.stage == 1 && page == 0 && !self.pocket_now;
        if bare {
            self.stage_bar(ctx);
        }
        if !acc_full && !bare {
        egui::TopBottomPanel::top("header").frame(egui::Frame::new().fill(panel()).inner_margin(egui::Margin::symmetric(10, 8))).show(ctx, |ui| {
            self.header(ui);
            if page == 0 && !self.acc_mode && !self.oc_mode && !self.uil_mode && self.s.play_view != 5 {
                self.sync_play_as();
                self.play_as_row(ui);
            }
            if self.sf_auto {
                self.sf_auto_row(ui);
            } else if let Some(e) = &self.load_err {
                ui.label(RichText::new(e).color(BAD));
            }
        });
        }
        if page == 0 && self.acc_mode {
            let m = if acc_full || bare { 2 } else { 10 };
            egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::symmetric(m, if acc_full { 2 } else { 6 }))).show(ctx, |ui| {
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
        let desk_stylo = page == 0 && self.s.play_view == 6 && !self.acc_mode && !self.oc_mode && !self.uil_mode && self.s.desk_surface == 4;
        if !desk_stylo && !self.s.show_stylo && self.stylo_loaded() {
            // off the stylophone (and its panel shut): its voice stays with it, yours comes back
            self.stylo_leave();
        }
        if page == 0 && self.s.play_view == 7 && !self.acc_mode && !self.oc_mode && !self.uil_mode {
            // Cozy: lo-fi in one place
            egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::symmetric(12, 8))).show(ctx, |ui| self.cozy_screen(ui));
            self.help(ctx);
            self.sound_browser(ctx);
            let now = now_s(&self.t0);
            self.autosave(now);
            return;
        }
        if page == 0 && self.s.play_view == 6 && !self.acc_mode && !self.oc_mode && !self.uil_mode {
            // the Touch view: a touch instrument fills the window (no piano or panels under it)
            egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::symmetric(10, 6))).show(ctx, |ui| self.desk_touch(ui));
            self.help(ctx);
            self.sound_browser(ctx);
            let now = now_s(&self.t0);
            self.autosave(now);
            self.tombola_tick();
            ctx.request_repaint();
            return;
        }
        if page != 3 && !bare {
            egui::TopBottomPanel::bottom("kbbar").frame(egui::Frame::new().fill(panel()).inner_margin(egui::Margin { left: 10, right: 10, top: 5, bottom: 0 })).show(ctx, |ui| {
                self.kb_bar(ui);
            });
        }
        if page != 3 {
            // (just play: a bigger keyboard, for fingers)
            egui::TopBottomPanel::bottom("piano")
                .exact_height(if bare { (ctx.content_rect().height() * 0.34).clamp(170.0, 320.0) } else if self.s.kb_size <= 37 { 170.0 } else { 140.0 })
                .frame(egui::Frame::new().fill(panel()).inner_margin(egui::Margin { left: 10, right: 10, top: 4, bottom: 8 }))
                .show(ctx, |ui| self.piano(ui));
        }
        let synth_rack = page == 0 && self.s.play_view == 5 && !self.oc_mode && !self.uil_mode && !self.acc_mode;
        if page == 0 && !self.s.hide_modules && !self.oc_mode && !self.uil_mode && !synth_rack && !bare {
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
        self.tombola_tick();
        if self.p.punch.load(Relaxed) != 0 && !self.punch_seen.is_some_and(|t| t.elapsed().as_secs_f32() < 0.25) {
            self.p.punch.store(0, Relaxed);
        }
        // Learn's own sound, however the page was reached or left
        if self.s.page == 2 && self.learn_stash.is_none() {
            self.learn_enter();
        } else if self.s.page != 2 && self.learn_stash.is_some() {
            self.learn_leave();
        }
        if ((page == 0 && !self.oc_mode) || page == 1 || (page == 2 && self.s.learn_tab == 0 && false)) && !bare {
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
                    // Bagpipes: the chanter picker, then the uilleann set or any other pipe
                    self.bag_row(ui);
                    ui.add_space(4.0);
                    let rect = ui.available_rect_before_wrap();
                    ui.allocate_rect(rect, Sense::hover());
                    if self.s.pipe_idx == 3 {
                        self.uil_screen(ui, rect);
                    } else {
                        self.bag_screen(ui, rect);
                    }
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
        self.welcome(ctx);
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
    // fallbacks for symbols (and, on Android, Chinese): the first font found of each group
    let groups: [&[&str]; 3] = [
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/noto/NotoSansSymbols-Regular.ttf",
            "C:\\Windows\\Fonts\\seguisym.ttf",
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
            "/Library/Fonts/Arial Unicode.ttf",
            "/System/Library/Fonts/Apple Symbols.ttf",
            "/system/fonts/NotoSansSymbols-Regular-Subsetted.ttf",
        ],
        &["/system/fonts/NotoSansSymbols-Regular-Subsetted2.ttf"],
        &["/system/fonts/NotoSansCJK-Regular.ttc"],
    ];
    let mut added = false;
    for (gi, g) in groups.iter().enumerate() {
        for c in g.iter() {
            if let Ok(bytes) = std::fs::read(c) {
                let name = format!("symbols{gi}");
                fonts.font_data.insert(name.clone(), Arc::new(egui::FontData::from_owned(bytes)));
                fonts.families.entry(FontFamily::Proportional).or_default().push(name);
                added = true;
                break;
            }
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

/// Check back soon (a problem is being watched).
fn ctx_repaint_soon(ctx: &egui::Context) {
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
}
