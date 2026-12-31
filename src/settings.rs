// Noodle — remembers how you left it.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use crate::engine::{Params, DRUM_ROWS};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub soundfont: Option<PathBuf>,
    pub main: (i32, i32),
    pub layer: (i32, i32),
    pub mode: u8,
    pub split: u8,
    pub layer_vol: f32,
    /// Layer as a stack: 0 both always, 1 by velocity, 2 with the mod wheel
    pub blend: u8,
    pub transpose: i32,
    pub master: f32,
    pub reverb: f32,
    pub chorus: f32,
    pub delay_mix: f32,
    pub delay_fb: f32,
    pub delay_time: u8,
    pub cutoff: f32,
    pub resonance: f32,
    pub drive: f32,
    pub bpm: f32,
    pub arp_mode: u8,
    pub arp_rate: u8,
    pub arp_oct: u8,
    pub arp_gate: f32,
    pub arp_latch: bool,
    /// 0 the keys you hold, 1 the mode's chord on each held key, 2 a run up the mode
    pub arp_notes: u8,
    /// send what you play out of the "Noodle" MIDI port (MuseScore note input etc.)
    pub midi_out: bool,
    /// where MIDI out goes on a phone: "", "dev:<name>" or "net:<addr>|<name>" (link.rs)
    pub midi_out_to: String,
    /// the computer answers Noodle on phones (Wi-Fi link)
    pub link_listen: bool,
    /// accordion mode volume (gain, 1 = level with the piano; default +4 dB, as reeds
    /// played without velocity sound smaller than a keyboard played hard)
    pub acc_vol: f32,
    /// accordion button note names: 0 player's (C♯ E♭ F♯ A♭ B♭), 1 row's key, 2 sharps, 3 flats
    pub acc_spell: u8,
    /// tremolo in cents (−1 = the layout's own)
    pub acc_trem: i32,
    /// accordion finish: 0 the box's own, 1 cherry & pearl, 2 cherry & chrome
    pub acc_finish: u8,
    /// look for a new Noodle once a day
    pub check_updates: bool,
    /// knobs taught with MIDI learn: (cc, target); these win over a ready-made mapping
    pub learned: Vec<(u8, u8)>,
    /// when it last looked (unix seconds)
    pub update_checked: u64,
    pub drum_rows: [u16; DRUM_ROWS],
    /// pattern slots A–H: (rows, steps)
    pub drum_slots: Vec<([u16; DRUM_ROWS], u8)>,
    pub drum_slot_names: Vec<String>,
    /// accent steps per slot
    pub drum_accents: Vec<u16>,
    /// each slot's step extras (two bits a step, a u32 a row): odds, ratchets, pitch locks
    pub drum_odds: Vec<[u32; DRUM_ROWS]>,
    pub drum_ratch: Vec<[u32; DRUM_ROWS]>,
    pub drum_pitch: Vec<[u32; DRUM_ROWS]>,
    /// what a click on a lit step does: 0 toggles it, 1 odds, 2 repeats, 3 pitch
    pub drum_tool: u8,
    /// per slot: steps are 8ths (odd meters), and how the beats group (e.g. 2+2+3)
    pub drum_eighths: Vec<bool>,
    pub drum_groups: Vec<Vec<u8>>,
    /// the synth drum machines' tune and decay per row (0..1, 0.5 = as designed)
    pub drum_tune: [f32; DRUM_ROWS],
    pub drum_decay: [f32; DRUM_ROWS],
    pub drum_sel: usize,
    /// arrangement: (slot, fill on last bar, bars)
    pub drum_chain: Vec<(u8, bool, u16)>,
    pub drum_chip: Option<usize>,
    pub drum_len: u8,
    pub drum_kit: u8,
    pub drum_vol: f32,
    pub swing: f32,
    pub drum_pattern: usize,
    pub view: u8,
    /// the page: 0 Play, 1 Tunes, 2 Learn, 3 Setup
    #[serde(default)]
    pub page: u8,
    /// Play's instrument view: 0 keyboard, 1 accordion, 3 ocarina, 4 uilleann (the old modes)
    #[serde(default)]
    pub play_view: u8,
    /// Tunes: the library (true) or the score
    #[serde(default)]
    pub tunes_lib: bool,
    /// Learn: 0 game, 1 ornaments, 2 fingering charts
    #[serde(default)]
    pub learn_tab: u8,
    /// the last page picked under Learn › Theory and Learn › Instruments
    #[serde(default = "theory_first")]
    pub learn_theory: u8,
    #[serde(default = "inst_first")]
    pub learn_inst: u8,
    /// Setup: 0 sounds, 1 audio & MIDI, 2 controllers
    #[serde(default)]
    pub setup_tab: u8,
    pub scale_root: usize,
    pub scale_idx: usize,
    pub scale_on: bool,
    pub scale_snap: bool,
    pub kb_octave: i32,
    pub favorites: Vec<(i32, i32)>,
    /// the sounds played lately, newest first
    pub recent: Vec<(i32, i32)>,
    /// your quick banks: A, B, C of 8 slots each ((-1, -1) = empty), and which bank shows
    pub quick: Vec<(i32, i32)>,
    pub quick_bank: u8,
    /// the sound browser's filter chip (0 all, 1 favourites, 2 recent, 3 mine, 4.. kinds)
    pub chip: u8,
    pub kb_size: u8,
    pub kb_lo: u8,
    pub kb_follow: bool,
    /// true: play only the notes the instrument (its fingering chart) really has
    pub real_range: bool,
    /// Keyboard mode "Play as": None = free play, Some(chart name) = play that real instrument
    pub kb_inst: Option<String>,
    pub kb_inst_tr: usize,
    /// "Play as" leaves the sound alone instead of switching to the instrument's
    pub keep_sound: bool,
    /// the sound you picked for each fingering chart (chart name, bank, program); a bagpipe
    /// chart with no entry plays its modelled chanter
    pub chart_sounds: Vec<(String, i32, i32)>,
    pub layout: u8,     // 0 classic, 1 MiniLab 3
    pub controller: u8, // 0 auto-detect, 1 off, 2 MiniLab 3
    pub score_dark: bool,
    /// read the score as jianpu (numbered notation) instead of the staff
    pub jianpu: bool,
    /// jianpu: where "1" is (pitch class), -1 = from the tune's key
    pub jianpu_do: i8,
    /// dizi chart: show trill fingerings for this interval (1–4 semitones), 0 = the notes
    pub dizi_trill: u8,
    /// the Grains device (granular on recorded instruments): shown, on, and its knobs
    pub show_grain: bool,
    /// the Orb: shown, on, the dot (angle from the top, distance), spin speed (−1..1), and each
    /// compass point's setting (filter, reso, drive, delay, reverb, repeats, chorus, blend)
    pub show_orb: bool,
    /// Live mode: up to eight sounds lined up to jump between mid-tune, and which one is up
    pub show_live: bool,
    /// Pocket, the phone-sized Noodle: 0 by itself on phones, 1 always, 2 never; its tab, the
    /// keyboard's lowest note, one or two rows; pads' broken chords (ms between notes, 0 = off)
    pub pocket: u8,
    pub pocket_tab: u8,
    /// on the phone, a rack device opened on a page of its own (255: none)
    pub pocket_solo: u8,
    /// scan pages with Noodle's own scanner, not Google's
    pub own_scanner: bool,
    #[serde(default = "pocket_base")]
    pub pocket_base: u8,
    #[serde(default = "one")]
    pub pocket_rows: u8,
    pub pads_strum: u8,
    /// Pocket keys: 0 all keys, 1 only the scale's notes, 2 the scale's chords
    pub pocket_scale: u8,
    /// how Scale notes / Scale chords look: 0 piano keys, 1 round buttons
    pub pocket_scale_look: u8,
    /// Pocket's arpeggiator is on (it only plays on the Arp tab)
    pub pocket_arp: bool,
    /// Hex (isomorphic keyboard): layout, button size, scale-only, lowest note
    pub hex_layout: u8,
    pub hex_size: u8,
    pub hex_lock: u8,
    pub hex_base: u8,
    /// Hex's tuning (HEX_TUNINGS): 0 ordinary equal temperament
    pub hex_tuning: u8,
    /// chord sheets: the instrument for the chord boxes (255 = piano), its tuning, the play-along's
    /// tempo and beats per chord, and the size of the words
    pub chord_inst: u8,
    pub chord_tuning: u8,
    pub chord_bpm: u16,
    pub chord_beats: u8,
    pub sheet_font: f32,
    pub sheet_boxes: bool,
    /// the accordion full screen, Noodle's bars hidden
    pub acc_full: bool,
    /// the Page view's tab line: an instrument (255: none) and its tuning
    pub tab_inst: u8,
    pub tab_tuning: u8,
    /// the tab line's capo (frets written from it)
    pub tab_capo: u8,
    /// Pocket: the instruments played lately (tab numbers, newest first), for quick switching
    pub pocket_recent: Vec<u8>,
    /// Pocket: each instrument's own sound (tab, bank, program), so the stylophone's buzz stays
    /// on the stylophone and the pads keep a sound that plays chords
    pub surf_sound: Vec<(u8, i32, i32)>,
    /// the stylophone's voice no longer left behind on the other instruments (0.121.1)
    pub stylo_kept: bool,
    /// Harpejji: strings, lowest note, markers in piano colours (0) or scale colours (1), names
    pub harp_strings: u8,
    pub harp_base: u8,
    pub harp_look: u8,
    pub harp_names: bool,
    /// Omnichord: the chord on the strumplate (root pitch class, 0 major 1 minor 2 seventh), whether
    /// a button also sounds its chord, the plate's notes and where it starts
    pub omni_root: u8,
    pub omni_kind: u8,
    pub omni_voice: bool,
    pub omni_zones: u8,
    pub omni_base: u8,
    /// the Synth view's four knobs: which page (Sound, Filter, Space, Groove)
    pub four_page: u8,
    /// where FM patches are sent (a hardware synth's MIDI port: an FM-1, a DX7)
    pub fm_send_to: String,
    /// how notes are named on the keys: 0 C D E, 1 Do Re Mi (C is Do), 2 numbers from the scale's
    /// root (1 2 3, ♭3…), 3 Sa Re Ga (from the root), 4 no names; and octave numbers on every key
    pub note_names: u8,
    pub note_oct: bool,
    /// accordion: moving a held finger up and down shakes the bellows
    pub acc_shake: bool,
    /// the mixer: its EQ (five bands, dB), and whether it's on the Synth view
    pub eq: [f32; 5],
    pub show_mixer: bool,
    /// the controller drawing (rack device 21), and your controller's layout
    pub show_ctl: bool,
    pub ctl_layout: crate::ui::ctl_ui::CtlLayout,
    /// the desktop's Touch view: which of the touch instruments (Pocket's tab numbers)
    pub desk_surface: u8,
    /// the accordion's layout, yours: button size, spacing, and where it sits (fractions of the
    /// screen)
    pub acc_zoom: f32,
    pub acc_spread: f32,
    pub acc_dx: f32,
    pub acc_dy: f32,
    /// accordion automatic basses: the style (0 off), and one touch keeps it going
    pub acc_auto: u8,
    pub acc_auto_latch: bool,
    /// ear training: intervals / chords / scales, the level of each, how it's played
    pub ear_kind: u8,
    pub ear_level: Vec<u8>,
    /// the Ear kinds whose How-it-works card has been shown (it opens by itself the first time)
    pub ear_intro_seen: u16,
    /// the Learn pages whose how-to card was put away
    pub learn_intro_hidden: u32,
    pub ear_style: u8,
    /// Wave keyboard: lowest note, notes across, how pitch follows a slide (0 free, 1 settles on
    /// notes, 2 scale notes only), and how strongly pressing/sliding up shapes the sound
    pub wave_base: u8,
    pub wave_span: u8,
    pub wave_glide: u8,
    pub wave_slide: bool,
    /// an MPE controller (Seaboard…) is plugged in: channels 2–16 are its notes
    pub mpe_in: bool,
    /// the playing synth's Character and Movement (Shape), on top of its preset
    pub shape: Shape,
    /// how strong each pedal is when it's on (Grit, Crush, Fold, Chorus, Flanger, Echo, Room, Squash)
    pub pedal_amt: [f32; 8],
    /// sounds saved as your own: a preset, shaped, with its pedals
    pub my_sounds: Vec<MySound>,
    /// Flex-mod: up to six wires from a moving thing (LFO, mod wheel, breath…) to a control
    pub show_flex: bool,
    /// Tombola: on the Synth view's rack, its shape's sides, spin, gravity and bounce
    pub show_tombola: bool,
    /// the 4-track tape on the Synth view's rack
    pub show_deck: bool,
    pub tomb_sides: u8,
    pub tomb_spin: f32,
    pub tomb_grav: f32,
    pub tomb_bounce: f32,
    pub flex_on: bool,
    pub flex: Vec<FlexWire>,
    #[serde(default = "flex_lfo")]
    pub flex_lfo: [f32; 3],
    pub live: Vec<LiveSlot>,
    pub live_cur: usize,
    pub orb_on: bool,
    pub orb_a: f32,
    #[serde(default = "orb_r")]
    pub orb_r: f32,
    pub orb_spin: f32,
    #[serde(default = "orb_corners")]
    pub orb_corners: [[f32; 8]; 4],
    pub gran_on: bool,
    #[serde(default = "gran_default")]
    pub gran: [f32; 7],
    pub hide_modules: bool,
    pub show_loop: bool,
    pub show_drums: bool,
    pub show_arp: bool,
    /// the XY pad: shown, key, scale, lowest octave, how many octaves across, hold
    pub show_xy: bool,
    pub show_tracker: bool,
    /// the lo-fi tape: shown, on, the cozy knob, and wow, noise, crunch, warmth, pump
    pub show_tape: bool,
    /// Synth rack: the stylus keyboard, its octave (0 low, 1 middle, 2 high) and vibrato
    #[serde(default = "yes")]
    pub show_stylo: bool,
    /// Synth rack: the GROOVE transport strip
    #[serde(default = "yes")]
    pub show_groove: bool,
    /// the GROOVE strip's ▶ PLAY starts the tracker song too
    #[serde(default)]
    pub groove_trk: bool,
    /// the tracker in a window of its own (not in the rack)
    pub trk_window: bool,
    /// where the tracker window's panels go (orders, macros, generate, piano)
    pub trk_dock: [u8; 4],
    /// rack devices popped out into windows of their own (their ids)
    pub popped: Vec<u8>,
    /// while the song plays: jump to the place it's at (orders) and keep its row in view (pattern)
    pub trk_follow_ord: bool,
    pub trk_follow_pat: bool,
    /// the bass sequencer: on, its pattern, length, root key, sound, knobs and level
    pub show_bass: bool,
    /// chord pads: shown, on, where they come from (0 = a key, 1 = a genre's progression), the
    /// key and major/minor, the genre and progression, the zone's octave (C2 = 36 …)
    pub show_pads: bool,
    /// Jam: a hand-drum part under the tune
    pub jam_drums: bool,
    /// the welcome has been seen (or dismissed)
    pub welcomed: bool,
    /// Learn › Harmonica: the tuning, the harp's key, tab instead of note names
    pub harp_tuning: usize,
    pub harp_key: u8,
    pub harp_tab: bool,
    /// the groove's MIDI export: how many bars
    pub export_bars: u8,
    /// eight scene slots: snapshots of the groove
    pub scenes: Vec<Option<crate::ui::scenes_ui::Scene>>,
    pub pads_on: bool,
    pub pads_src: u8,
    pub pads_key: u8,
    pub pads_minor: bool,
    pub pads_genre: usize,
    pub pads_prog: usize,
    pub pads_zone: u8,
    pub pads_sevenths: bool,
    pub bass_on: bool,
    pub bass_steps: Vec<crate::bass::Step>,
    pub bass_len: u8,
    pub bass_root: u8,
    pub bass_sound: u8,
    pub bass_knobs: [f32; 5],
    pub bass_vol: f32,
    pub bass_seed: u64,
    /// the GROOVE mixer: the synth's level, mute and solo bits, the sidechain pump
    pub mix_synth: f32,
    pub mix_mute: u8,
    pub mix_solo: u8,
    pub pump: f32,
    #[serde(default = "one_u8")]
    pub stylo_oct: u8,
    #[serde(default)]
    pub stylo_vib: bool,
    /// which stylophone voice (stylo_ui's VOICES)
    pub stylo_voice: u8,
    /// the pen goes through the arpeggiator / chord modes (off: plain notes, like the real thing)
    #[serde(default)]
    pub stylo_arp: bool,
    /// play with game controllers
    pub gamepad_on: bool,
    pub tape_on: bool,
    pub tape_drums: bool,
    /// the drums' own filter (0.5 open)
    pub drum_filter: f32,
    pub tape_cozy: f32,
    pub tape_knobs: [f32; 5],
    /// the tracker's song
    pub tracker: crate::tracker::Song,
    pub xy_key: u8,
    pub xy_scale: usize,
    pub xy_oct: u8,
    pub xy_span: u8,
    pub xy_hold: bool,
    pub show_drone: bool,
    /// fingering panel: 0 auto (follows the sound), 1 always, 2 off
    pub fing_mode: u8,
    pub fing_pane: bool,
    /// 0 = colour whole keys by role, 1 = dots
    pub scale_style: u8,
    pub fing_pane_w: f32,
    pub acc_inst: usize,
    pub acc_reg: usize,
    pub acc_space_pull: bool,
    pub acc_names: bool,
    pub acc_drone_last: u8,
    /// accordion look: round buttons on the case (else plain key caps)
    pub acc_round: bool,
    pub oc_glaze: u8,
    /// accordion sound: recorded reeds (when downloaded) or the synth
    pub acc_real: bool,
    /// what the real reeds are made of: 0 harmonica, 1 your uilleann chanter, 2 the Highland chanter
    pub acc_reed_src: u8,
    pub ml3_setup_done: bool,
    pub wind: u8, // 0 auto-detect, 1 off, 2 on
    pub breath_src: u8,
    pub breath_curve: f32,
    pub breath_filter: f32,
    pub wind_setup_done: bool,
    /// wind controller: the bite's CC (vibrato), its depth, the cut and roll buttons' CCs (0 = none)
    #[serde(default)]
    pub wind_bite_cc: u8,
    #[serde(default = "default_bite_depth")]
    pub wind_bite_depth: f32,
    #[serde(default)]
    pub wind_cut_cc: u8,
    #[serde(default)]
    pub wind_roll_cc: u8,
    pub written: u8, // staff transposition preset
    pub theme: u8,   // 0 dark, 1 light, 2 follow system
    pub midi_off: Vec<String>,
    pub latency: u32, // frames per buffer, 0 = system
    /// one-time settings fixes already applied
    pub fixes: u32,
    pub g_pattern: usize,
    pub g_rhythm: usize,
    pub g_bpm: f32,
    pub g_octaves: u8,
    pub g_bars: u8,
    pub g_any_octave: bool,
    pub g_hear: bool,
    /// the game shows the staff above the falling notes
    pub g_staff: bool,
    /// the game listens through the mic (an acoustic piano, a wind instrument)
    pub g_mic: bool,
    /// Bagpipes mode: the chanter you had last (uilleann at first)
    pub bag_pipe: usize,
    /// Tunes › Practice: playback speed (the pitch stays)
    pub prac_speed: f32,
    /// Learn › Tuner: chromatic / strings / intonation check, how to read notes, the tuning, a locked string
    pub tuner_mode: u8,
    pub tuner_trans: usize,
    pub tuner_tuning: usize,
    pub tuner_string: Option<usize>,
    /// Learn › Tuner: the turning dial instead of the needle
    #[serde(default)]
    pub tuner_dial: bool,
    /// Learn › Scales: root and group shown
    pub scales_root: usize,
    pub scales_group: String,
    /// Learn › Scales: piano fingering under each scale
    pub scales_piano: bool,
    /// Learn › Fingering charts: the chart you're looking at (your instrument's if none)
    pub learn_chart: Option<usize>,
    /// Learn's sound when no instrument chart is up (a grand piano unless you pick another)
    #[serde(default)]
    pub learn_main: (i32, i32),
    /// Learn: which version of a transposing instrument (B♭ / A clarinet…)
    pub learn_tr: usize,
    /// Learn › Chords and the chord drill: genre, progression, key (None = the genre's usual), speed, times through
    pub chords_genre: usize,
    pub chords_prog: usize,
    pub chords_key: Option<u8>,
    pub chords_speed: f32,
    pub chords_times: u8,
    /// Learn › Strings: instrument, and the chord shown; Chords: shapes for which instrument
    pub strung: usize,
    pub strung_root: u8,
    pub strung_q: String,
    /// Learn › Strings: each instrument's tuning (missing = its standard one), the scale on the
    /// neck (index, root, shown), dot labels (0 note, 1 degree, 2 finger), position (−1 whole neck)
    pub strung_tune: std::collections::BTreeMap<usize, Vec<u8>>,
    pub strung_sc: usize,
    pub strung_sc_root: u8,
    pub strung_sc_on: bool,
    pub strung_label: u8,
    pub strung_pos: i8,
    pub chords_shapes: Option<usize>,
    /// the tuner's input and reference pitch
    pub mic_name: Option<String>,
    pub a4: f32,
    pub g_best: std::collections::HashMap<String, (f64, String)>,
    pub drone_mode: u8, // 0 off, 1 bagpipes, 2 shruti box, 3 harmonium
    pub pipe_idx: usize,
    pub pipe_drones: Vec<bool>,
    pub pipe_tune: i32,
    pub pipe_just: bool,
    pub pipe_cont: bool,
    /// closed (covered) fingering: notes come out detached
    pub pipe_closed: bool,
    /// uilleann regulators
    pub regs_on: bool,
    pub reg_level: f32,
    pub regs_left: bool,
    /// low keys strike the regulators (only while the Regulators window is open)
    pub regs_low_keys: bool,
    /// a tune's melody plays on your sound (off: on the tune's own instruments)
    pub tune_mine: bool,
    /// Ocarina mode plays the sound bank's ocarina instead of the recorded one
    pub oc_bank: bool,
    /// tunes played on the pipes get the pipes' ornaments (Irish on uilleann, Highland on Scottish pipes)
    pub pipe_orn: bool,
    /// a tune's melody on your sound gets a player's feel: lilt, push and pull, accents, breaths
    pub tune_feel: bool,
    /// ornaments on a tune's melody: 0 = by instrument (pipes, whistles, flutes), 1 = Irish, 2 = Highland, 3 = none
    pub tune_orn: u8,
    /// the staff colours each ornament by kind
    pub orn_colour: bool,
    /// staff: 0 auto, 1 treble, 2 treble an octave down (8 under the clef), 3 grand staff
    pub staff_mode: u8,
    /// on-screen mod wheel and expression (MIDI values), portamento on and its time
    pub ui_mod: u8,
    pub ui_expr: u8,
    pub porta: bool,
    pub porta_time: u8,
    /// Highland pipes use the recorded chanter when it's downloaded
    pub ghb_rec: bool,
    /// uilleann pipes use the recorded chanter when it's downloaded
    pub uil_rec: bool,
    /// uilleann pipes use the recorded drones when they're downloaded
    pub uil_drones_rec: bool,
    /// Scottish smallpipes use the recorded chanter / drones when downloaded
    pub ssp_rec: bool,
    pub ssp_drones_rec: bool,
    /// Highland pipes use the recorded drones when downloaded
    pub ghb_drones_rec: bool,
    /// Medieval market pipes and Hümmelchen use the FreePats bagpipe in G (chanter and drones)
    pub gpipe_rec: bool,
    /// uilleann regulators use the recorded ones when they're downloaded
    pub uil_regs_rec: bool,
    /// a sound from your banks used as a pipe's chanter (pipe index, bank, program)
    pub pipe_sounds: Vec<(usize, i32, i32)>,
    /// 1 = pipe_sounds cleaned of the picks 0.36–0.38 recorded by mistake (a sound still loading)
    #[serde(default)]
    pub pipe_sounds_v: u8,
    pub drone_level: f32,
    /// recorded drones: how far the baritone and bass are lifted under the tenor (0–1)
    pub drone_bass: f32,
    /// recorded drones start a little flat and come up to pitch, as when they're struck in
    #[serde(default = "yes")]
    pub drone_strike: bool,
    /// the Synth view's sound, and the one you had before going into it
    /// the effects (reverb, chorus, delay, repeats, filter, resonance, drive, delay time) kept
    /// apart for the Synth view and for your instruments, so a synth's drive and filter never
    /// follow you onto the pipes
    #[serde(default)]
    pub fx_synth: Option<[f32; 8]>,
    #[serde(default)]
    pub fx_trad: Option<[f32; 8]>,
    #[serde(default)]
    pub synth_main: Option<(i32, i32)>,
    #[serde(default)]
    pub trad_main: Option<(i32, i32)>,
    /// Arrange: each part's level by its role ("Low D whistle" → 0.8), and the level before a mute
    #[serde(default)]
    pub part_vol: std::collections::HashMap<String, f32>,
    #[serde(default)]
    pub part_vol_last: std::collections::HashMap<String, f32>,
    pub shruti_pat: usize,
    pub shruti_low: bool,
    pub chord_kind: u8,
    pub harm_drone: bool,
    pub shruti_switches: u16,
    pub harm_stops: u8,
    pub sargam: bool,
    pub chanter_level: f32,
    pub fing_idx: usize,
    pub fing_any: bool,
    pub fing_tr: usize,
    pub metro_beats: u8,
    pub abc_feel: bool,
    pub abc_backing: bool,
    pub abc_backing_prog: i32,
    /// melody against the band, -1..1 (0 even)
    pub abc_balance: f32,
    /// swing in percent (0 straight, 100 triplet), or -1: the tune type's own
    pub abc_swing: i32,
    /// backing style (abc::BACKING_STYLES)
    pub abc_style: u8,
    /// ▶ PLAY counts a bar in first
    pub count_in: bool,
    /// Cozy: its key, progression, whether the band plays it, and the lo-fi sound
    pub cozy_key: u8,
    pub cozy_prog: usize,
    pub cozy_band: bool,
    pub cozy_sound: u8,
    pub metro_vol: f32,
}

impl Default for Settings {
    fn default() -> Self {
        let p = Params::new();
        Settings {
            soundfont: None,
            main: (0, 0),
            layer: (0, 48),
            mode: 0,
            split: 60,
            layer_vol: 0.8,
            blend: 0,
            transpose: 0,
            master: p.master.get(),
            reverb: p.reverb.get(),
            chorus: p.chorus.get(),
            delay_mix: 0.0,
            delay_fb: 0.35,
            delay_time: 3,
            cutoff: 1.0,
            resonance: 0.1,
            drive: 0.0,
            bpm: 110.0,
            arp_mode: 0,
            arp_rate: 3,
            arp_oct: 1,
            arp_gate: 0.6,
            arp_latch: false,
            arp_notes: 0,
            midi_out: false,
            midi_out_to: String::new(),
            link_listen: true,
            acc_vol: 1.6,
            acc_spell: 0,
            acc_trem: -1,
            acc_finish: 0,
            check_updates: true,
            learned: Vec::new(),
            update_checked: 0,
            drum_rows: crate::drums::PATTERNS[1].1,
            drum_slots: Vec::new(),
            drum_slot_names: Vec::new(),
            drum_sel: 0,
            drum_chain: vec![(0, false, 4), (1, true, 4)],
            drum_chip: None,
            drum_accents: Vec::new(),
            drum_odds: Vec::new(),
            drum_ratch: Vec::new(),
            drum_pitch: Vec::new(),
            drum_tool: 0,
            drum_eighths: Vec::new(),
            drum_groups: Vec::new(),
            drum_tune: [0.5; DRUM_ROWS],
            drum_decay: [0.5; DRUM_ROWS],
            drum_len: 16,
            drum_kit: 0,
            drum_vol: 0.8,
            swing: 0.0,
            drum_pattern: 1,
            view: 2,
            page: 0,
            play_view: 0,
            tunes_lib: true,
            learn_tab: 0,
            learn_theory: 9,
            learn_inst: 2,
            setup_tab: 0,
            scale_root: 2,
            scale_idx: 0,
            scale_on: false,
            scale_snap: false,
            kb_octave: 4,
            favorites: vec![],
            recent: Vec::new(),
            quick: vec![(-1, -1); 24],
            quick_bank: 0,
            chip: 0,
            kb_size: 88,
            kb_lo: 21,
            kb_follow: true,
            real_range: false,
            kb_inst: None,
            kb_inst_tr: 0,
            keep_sound: false,
            chart_sounds: Vec::new(),
            layout: 0,
            controller: 0,
            score_dark: false,
            jianpu: false,
            jianpu_do: -1,
            dizi_trill: 0,
            show_grain: false,
            show_orb: false,
            show_live: false,
            pocket: 0,
            pocket_tab: 0,
            pocket_solo: 255,
            own_scanner: false,
            pocket_base: pocket_base(),
            pocket_rows: 1,
            pads_strum: 0,
            pocket_scale: 0,
            pocket_scale_look: 0,
            pocket_arp: false,
            hex_layout: 0,
            hex_size: 1,
            hex_lock: 0,
            hex_base: 41,
            hex_tuning: 0,
            chord_inst: 0,
            chord_tuning: 0,
            chord_bpm: 96,
            chord_beats: 4,
            sheet_font: 17.0,
            sheet_boxes: true,
            acc_full: false,
            tab_inst: 255,
            tab_tuning: 0,
            tab_capo: 0,
            pocket_recent: Vec::new(),
            surf_sound: Vec::new(),
            stylo_kept: false,
            harp_strings: 16,
            harp_base: 36,
            harp_look: 0,
            harp_names: true,
            omni_root: 0,
            omni_kind: 0,
            omni_voice: true,
            omni_zones: 13,
            omni_base: 55,
            four_page: 0,
            fm_send_to: String::new(),
            note_names: 0,
            note_oct: false,
            acc_shake: true,
            eq: [0.0; 5],
            show_mixer: false,
            show_ctl: false,
            ctl_layout: Default::default(),
            desk_surface: 6,
            acc_zoom: 1.0,
            acc_spread: 1.0,
            acc_dx: 0.0,
            acc_dy: 0.0,
            acc_auto: 0,
            acc_auto_latch: false,
            ear_kind: 0,
            ear_level: vec![1; 8],
            ear_intro_seen: 0,
            learn_intro_hidden: 0,
            ear_style: 0,
            wave_base: 48,
            wave_span: 18,
            wave_glide: 1,
            wave_slide: true,
            mpe_in: false,
            shape: Shape::default(),
            pedal_amt: [0.35, 0.5, 0.4, 0.5, 0.5, 0.3, 0.35, 0.5],
            my_sounds: Vec::new(),
            show_flex: false,
            show_tombola: false,
            show_deck: false,
            tomb_sides: 6,
            tomb_spin: 0.4,
            tomb_grav: 1.0,
            tomb_bounce: 0.85,
            flex_on: true,
            flex: Vec::new(),
            flex_lfo: flex_lfo(),
            live: Vec::new(),
            live_cur: 0,
            orb_on: false,
            orb_a: 0.0,
            orb_r: orb_r(),
            orb_spin: 0.0,
            orb_corners: orb_corners(),
            gran_on: false,
            gran: gran_default(),
            hide_modules: false,
            show_loop: true,
            show_drums: true,
            show_arp: true,
            show_xy: true,
            show_tracker: true,
            show_tape: true,
            show_stylo: true,
            show_groove: true,
            groove_trk: false,
            trk_window: false,
            trk_dock: [1, 2, 2, 3],
            popped: Vec::new(),
            trk_follow_ord: true,
            trk_follow_pat: true,
            show_bass: true,
            show_pads: true,
            jam_drums: true,
            welcomed: false,
            harp_tuning: 0,
            harp_key: 0,
            harp_tab: false,
            export_bars: 4,
            scenes: vec![None; 8],
            pads_on: false,
            pads_src: 1,
            pads_key: 0,
            pads_minor: false,
            pads_genre: 0,
            pads_prog: 0,
            pads_zone: 48,
            pads_sevenths: false,
            bass_on: false,
            bass_steps: default_bass(),
            bass_len: 16,
            bass_root: 36,
            bass_sound: 0,
            bass_knobs: [0.35, 0.7, 0.6, 0.35, 0.5],
            bass_vol: 0.8,
            bass_seed: 1,
            mix_synth: 1.0,
            mix_mute: 0,
            mix_solo: 0,
            pump: 0.0,
            stylo_oct: 1,
            stylo_vib: false,
            stylo_voice: 0,
            stylo_arp: false,
            gamepad_on: true,
            tape_on: false,
            tape_drums: true,
            drum_filter: 0.5,
            tape_cozy: 0.6,
            tape_knobs: [0.42, 0.33, 0.24, 0.51, 0.36],
            tracker: crate::tracker::demo(),
            xy_key: 9,
            xy_scale: 0,
            xy_oct: 3,
            xy_span: 2,
            xy_hold: false,
            show_drone: true,
            fing_mode: 0,
            fing_pane: true,
            scale_style: 0,
            fing_pane_w: 380.0,
            acc_inst: 0,
            acc_reg: 0,
            acc_space_pull: false,
            acc_names: true,
            acc_drone_last: 2,
            acc_round: true,
            oc_glaze: 0,
            acc_real: true,
            acc_reed_src: 0,
            ml3_setup_done: false,
            wind: 0,
            breath_src: 0,
            breath_curve: 0.5,
            wind_bite_cc: 0,
            wind_bite_depth: 0.6,
            wind_cut_cc: 0,
            wind_roll_cc: 0,
            breath_filter: 0.3,
            wind_setup_done: false,
            written: 0,
            theme: 0,
            midi_off: vec![],
            latency: 0,
            fixes: 0,
            g_pattern: 0,
            g_rhythm: 1,
            g_bpm: 80.0,
            g_octaves: 1,
            g_bars: 4,
            g_any_octave: false,
            g_hear: false,
            g_staff: true,
            g_mic: false,
            bag_pipe: 3,
            prac_speed: 1.0,
            tuner_mode: 0,
            tuner_dial: false,
            tuner_trans: 0,
            tuner_tuning: 0,
            tuner_string: None,
            scales_root: 2,
            scales_group: String::new(),
            scales_piano: false,
            learn_chart: None,
            learn_main: (0, 0),
            learn_tr: 0,
            chords_genre: 0,
            chords_prog: 0,
            chords_key: None,
            chords_speed: 1.0,
            chords_times: 2,
            strung: 0,
            strung_root: 0,
            strung_q: String::new(),
            strung_tune: Default::default(),
            strung_sc: 0,
            strung_sc_root: 7,
            strung_sc_on: true,
            strung_label: 0,
            strung_pos: -1,
            chords_shapes: None,
            mic_name: None,
            a4: 440.0,
            g_best: Default::default(),
            drone_mode: 0,
            pipe_idx: 0,
            pipe_drones: vec![],
            pipe_tune: 0,
            pipe_just: true,
            pipe_cont: false,
            pipe_closed: false,
            regs_on: true,
            reg_level: 0.6,
            regs_left: false,
            regs_low_keys: false,
            tune_mine: true,
            oc_bank: false,
            pipe_orn: true,
            tune_feel: true,
            tune_orn: 0,
            orn_colour: true,
            staff_mode: 0,
            ui_mod: 0,
            ui_expr: 127,
            porta: false,
            porta_time: 40,
            ghb_rec: true,
            uil_rec: true,
            uil_drones_rec: true,
            ssp_rec: true,
            ssp_drones_rec: true,
            ghb_drones_rec: true,
            gpipe_rec: true,
            uil_regs_rec: true,
            pipe_sounds: Vec::new(),
            pipe_sounds_v: 1,
            drone_level: 0.6,
            drone_bass: 0.5,
            drone_strike: true,
            synth_main: None,
            fx_synth: None,
            fx_trad: None,
            trad_main: None,
            part_vol: Default::default(),
            part_vol_last: Default::default(),
            shruti_pat: 0,
            shruti_low: true,
            chord_kind: 0,
            harm_drone: false,
            shruti_switches: (1 << 0) | (1 << 7) | (1 << 12),
            harm_stops: 0b0000_0010,
            sargam: true,
            chanter_level: 0.7,
            fing_idx: 0,
            fing_any: true,
            fing_tr: 0,
            metro_beats: 4,
            abc_feel: true,
            abc_backing: true,
            abc_backing_prog: 25,
            abc_balance: 0.0,
            abc_swing: -1,
            abc_style: 0,
            count_in: false,
            cozy_key: 5,
            cozy_prog: 0,
            cozy_band: true,
            cozy_sound: 0,
            metro_vol: 0.6,
        }
    }
}

fn path() -> PathBuf {
    if let Some(b) = crate::platform::base_dir() {
        return b.join("settings.json");
    }
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("noodle").join("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        let mut s: Self = std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        s.migrate();
        s
    }

    fn migrate(&mut self) {
        if self.fixes < 1 {
            // 0.9: stop changing PipeWire's buffer for every app by default
            self.latency = 0;
            self.fixes = 1;
        }
        if self.drum_slots.len() != crate::engine::DRUM_SLOTS {
            // first run with slots: your old pattern becomes A, styles fill the rest
            let defaults = crate::drums::default_slots();
            let mut v: Vec<([u16; DRUM_ROWS], u8)> = defaults.iter().map(|d| (d.1, d.2)).collect();
            v[0] = (self.drum_rows, self.drum_len.max(1));
            self.drum_slot_names = defaults.iter().map(|d| d.0.to_string()).collect();
            if self.drum_rows != crate::drums::PATTERNS[1].1 {
                self.drum_slot_names[0] = "Yours".into();
            }
            self.drum_slots = v;
        }
        while self.drum_slot_names.len() < crate::engine::DRUM_SLOTS {
            self.drum_slot_names.push(String::new());
        }
    }

    pub fn save(&self) {
        let p = path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(tmp, p);
            }
        }
    }

    pub fn push_to(&self, p: &Params) {
        p.mode.store(self.mode, Relaxed);
        p.split.store(self.split, Relaxed);
        p.layer_vol.set(self.layer_vol);
        p.blend.store(self.blend, Relaxed);
        p.transpose.store(self.transpose, Relaxed);
        p.master.set(self.master);
        for (i, g) in self.eq.iter().enumerate() {
            p.eq[i].set(*g);
        }
        p.reverb.set(self.reverb);
        p.chorus.set(self.chorus);
        p.delay_mix.set(self.delay_mix);
        p.delay_fb.set(self.delay_fb);
        p.delay_time.store(self.delay_time, Relaxed);
        p.cutoff.set(self.cutoff);
        p.resonance.set(self.resonance);
        p.drive.set(self.drive);
        p.bpm.set(self.bpm);
        p.arp_mode.store(self.arp_mode, Relaxed);
        p.arp_rate.store(self.arp_rate, Relaxed);
        p.arp_oct.store(self.arp_oct, Relaxed);
        p.arp_gate.set(self.arp_gate);
        p.arp_latch.store(self.arp_latch, Relaxed);
        p.arp_notes.store(self.arp_notes, Relaxed);
        p.midi_out.store(self.midi_out, Relaxed);
        p.mpe_in.store(self.mpe_in, Relaxed);
        p.acc_vol.set(self.acc_vol);
        for (k, (rows, len)) in self.drum_slots.iter().enumerate() {
            for i in 0..DRUM_ROWS {
                p.drum_bank[k][i].store(rows[i], Relaxed);
            }
            p.drum_bank_len[k].store(*len, Relaxed);
        }
        for (store, from) in [(&p.drum_odds, &self.drum_odds), (&p.drum_ratch, &self.drum_ratch), (&p.drum_pitch, &self.drum_pitch)] {
            for (k, rows) in from.iter().enumerate().take(crate::engine::DRUM_SLOTS) {
                for (r, v) in rows.iter().enumerate() {
                    store[k][r].store(*v, Relaxed);
                }
            }
        }
        for (k, a) in self.drum_accents.iter().enumerate().take(crate::engine::DRUM_SLOTS) {
            p.drum_accent[k].store(*a, Relaxed);
        }
        for (k, e) in self.drum_eighths.iter().enumerate().take(crate::engine::DRUM_SLOTS) {
            p.drum_eighth[k].store(*e, Relaxed);
        }
        for r in 0..DRUM_ROWS {
            crate::tr::set(&crate::tr::TUNE[r], self.drum_tune[r]);
            crate::tr::set(&crate::tr::DECAY[r], self.drum_decay[r]);
        }
        p.tape_on.store(self.tape_on, Relaxed);
        p.tape_drums.store(self.tape_drums, Relaxed);
        p.drum_filter.set(self.drum_filter);
        for (i, v) in self.tape_knobs.iter().enumerate() {
            p.tape[i].set(*v);
        }
        p.drum_cur.store(self.drum_sel.min(7) as u8, Relaxed);
        for (i, c) in self.drum_chain.iter().take(crate::engine::CHAIN_MAX).enumerate() {
            p.chain[i].store((c.0 as u16 & 7) | if c.1 { 8 } else { 0 } | (c.2.clamp(1, 4095) << 4), Relaxed);
        }
        p.chain_len.store(self.drum_chain.len().min(crate::engine::CHAIN_MAX) as u8, Relaxed);
        p.drum_kit.store(self.drum_kit, Relaxed);
        p.drum_vol.set(self.drum_vol);
        p.bass_on.store(self.bass_on, Relaxed);
        for i in 0..16 {
            p.bass_steps[i].store(self.bass_steps.get(i).copied().unwrap_or_default().pack(), Relaxed);
        }
        p.bass_len.store(self.bass_len.clamp(1, 16), Relaxed);
        p.bass_root.store(self.bass_root, Relaxed);
        p.bass_patch.store(self.bass_sound, Relaxed);
        for (i, k) in self.bass_knobs.iter().enumerate() {
            p.bass_knobs[i].set(*k);
        }
        p.bass_vol.set(self.bass_vol);
        p.mix_synth.set(self.mix_synth);
        p.mix_mute.store(self.mix_mute, Relaxed);
        p.mix_solo.store(self.mix_solo, Relaxed);
        p.pump.set(self.pump);
        p.swing.set(self.swing);
        p.scale_snap.store(self.scale_snap, Relaxed);
        p.breath_src.store(self.breath_src, Relaxed);
        p.breath_curve.set(self.breath_curve);
        p.wind_bite_cc.store(self.wind_bite_cc, Relaxed);
        p.wind_bite_depth.set(self.wind_bite_depth);
        p.wind_cut_cc.store(self.wind_cut_cc, Relaxed);
        p.wind_roll_cc.store(self.wind_roll_cc, Relaxed);
        p.breath_filter.set(self.breath_filter);
    }

    pub fn pull_from(&mut self, p: &Params) {
        self.mode = p.mode.load(Relaxed);
        self.split = p.split.load(Relaxed);
        self.layer_vol = p.layer_vol.get();
        self.blend = p.blend.load(Relaxed);
        self.transpose = p.transpose.load(Relaxed);
        self.master = p.master.get();
        self.eq = std::array::from_fn(|i| p.eq[i].get());
        self.reverb = p.reverb.get();
        self.chorus = p.chorus.get();
        self.delay_mix = p.delay_mix.get();
        self.delay_fb = p.delay_fb.get();
        self.delay_time = p.delay_time.load(Relaxed);
        self.cutoff = p.cutoff.get();
        self.resonance = p.resonance.get();
        self.drive = p.drive.get();
        self.bpm = p.bpm.get();
        self.arp_mode = p.arp_mode.load(Relaxed);
        self.arp_rate = p.arp_rate.load(Relaxed);
        self.arp_oct = p.arp_oct.load(Relaxed);
        self.arp_gate = p.arp_gate.get();
        self.arp_latch = p.arp_latch.load(Relaxed);
        self.arp_notes = p.arp_notes.load(Relaxed);
        for (k, slot) in self.drum_slots.iter_mut().enumerate() {
            for i in 0..DRUM_ROWS {
                slot.0[i] = p.drum_bank[k][i].load(Relaxed);
            }
            slot.1 = p.drum_bank_len[k].load(Relaxed);
        }
        self.drum_accents = p.drum_accent.iter().map(|a| a.load(Relaxed)).collect();
        let grab = |s: &[[AtomicU32; DRUM_ROWS]; crate::engine::DRUM_SLOTS]| s.iter().map(|rows| std::array::from_fn(|r| rows[r].load(Relaxed))).collect::<Vec<[u32; DRUM_ROWS]>>();
        self.drum_odds = grab(&p.drum_odds);
        self.drum_ratch = grab(&p.drum_ratch);
        self.drum_pitch = grab(&p.drum_pitch);
        self.drum_eighths = p.drum_eighth.iter().map(|a| a.load(Relaxed)).collect();
        for r in 0..DRUM_ROWS {
            self.drum_tune[r] = crate::tr::get(&crate::tr::TUNE[r]);
            self.drum_decay[r] = crate::tr::get(&crate::tr::DECAY[r]);
        }
        self.drum_kit = p.drum_kit.load(Relaxed);
        self.drum_vol = p.drum_vol.get();
        self.swing = p.swing.get();
        self.scale_snap = p.scale_snap.load(Relaxed);
        self.breath_src = p.breath_src.load(Relaxed);
        self.breath_curve = p.breath_curve.get();
        self.wind_bite_cc = p.wind_bite_cc.load(Relaxed);
        self.wind_bite_depth = p.wind_bite_depth.get();
        self.wind_cut_cc = p.wind_cut_cc.load(Relaxed);
        self.wind_roll_cc = p.wind_roll_cc.load(Relaxed);
        self.breath_filter = p.breath_filter.get();
    }
}

fn default_bite_depth() -> f32 {
    0.6
}

fn yes() -> bool {
    true
}

fn one_u8() -> u8 {
    1
}

/// The bassline you start with: a little acid line in C minor.
fn default_bass() -> Vec<crate::bass::Step> {
    use crate::bass::Step;
    let n = |x: i8, slide: bool, accent: bool| Step { note: Some(x), slide, accent };
    let r = Step::default();
    vec![n(0, false, true), r, n(0, false, false), n(12, true, false), n(0, false, false), r, n(10, false, false), n(0, false, true), r, n(7, false, false), n(0, false, false), n(12, false, true), r, n(3, true, false), n(5, false, false), n(7, false, false)]
}

fn theory_first() -> u8 {
    9
}

fn inst_first() -> u8 {
    2
}

/// knob positions (0–1): position, scan, size, density, spray, detune, width
fn gran_default() -> [f32; 7] {
    [0.3, 0.0, 0.64, 0.36, 0.08, 0.16, 0.6]
}

fn orb_r() -> f32 {
    0.6
}

/// The Orb's four places to start from: N bright and dry, E dark and roomy, S driven with
/// echoes, W chorused and wide — and the blend going round from the first sound to the second.
fn orb_corners() -> [[f32; 8]; 4] {
    [
        [0.95, 0.35, 0.1, 0.05, 0.15, 0.2, 0.1, 0.0],
        [0.35, 0.2, 0.05, 0.15, 0.7, 0.3, 0.3, 0.5],
        [0.6, 0.55, 0.6, 0.5, 0.3, 0.6, 0.1, 1.0],
        [0.7, 0.25, 0.1, 0.2, 0.45, 0.35, 0.8, 0.5],
    ]
}

/// One of Live mode's sounds: the sound (and the layered one), how they're set up, its name.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LiveSlot {
    pub name: String,
    pub main: (i32, i32),
    pub layer: (i32, i32),
    pub mode: u8,
    pub blend: u8,
    pub transpose: i32,
}

/// LFO A rate, LFO B rate (both 0..1 → 0.05..8 Hz), LFO B shape (0 triangle, 0.5 square, 1 random steps)
fn flex_lfo() -> [f32; 3] {
    [0.35, 0.6, 1.0]
}

/// One Flex-mod wire: what moves, what it moves, and how far (−1 … +1).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FlexWire {
    pub src: u8,
    pub tgt: u8,
    pub depth: f32,
}

impl Default for FlexWire {
    fn default() -> Self {
        FlexWire { src: 1, tgt: 1, depth: 0.4 }
    }
}

fn one() -> u8 {
    1
}

fn pocket_base() -> u8 {
    60
}

/// A synth preset reshaped in plain words: Character (each -1..1, 0 = as made) and Movement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shape {
    pub bright: f32,
    pub fat: f32,
    pub punch: f32,
    pub long: f32,
    /// 0 as made, 1 still, 2 vibrato, 3 wobble, 4 wah, 5 pulse, 6 sweep
    pub movement: u8,
    /// 0..1, slow to fast
    pub speed: f32,
}

/// A sound of your own: which preset it starts from, how it's shaped, its pedals (each pedal's
/// amount, 0 = off), its name and what kind of sound it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MySound {
    pub name: String,
    pub kind: String,
    pub base: (i32, i32),
    pub shape: Shape,
    pub pedals: [f32; 8],
}
