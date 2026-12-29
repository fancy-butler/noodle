// Noodle — real-time audio engine.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// Everything in `Engine::process` runs on the audio thread: no allocation,
// no locks. The UI talks to it through atomics (continuous params) and a
// bounded channel (discrete commands).

use crate::song::Song;
use crossbeam_channel::{Receiver, Sender};
use rustysynth::Synthesizer;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU16, AtomicU32, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::Arc;

/// The practice player's messages.
pub enum Prac {
    Load(Arc<crate::stretch::Track>),
    Play(bool),
    Seek(f64),
    Speed(f32),
    Loop(Option<(f64, f64)>),
    Unload,
}

pub struct AF32(AtomicU32);
impl AF32 {
    pub fn new(v: f32) -> Self {
        Self(AtomicU32::new(v.to_bits()))
    }
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
    pub fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Relaxed)
    }
}
pub struct AF64(AtomicU64);
impl AF64 {
    pub fn new(v: f64) -> Self {
        Self(AtomicU64::new(v.to_bits()))
    }
    pub fn get(&self) -> f64 {
        f64::from_bits(self.0.load(Relaxed))
    }
    pub fn set(&self, v: f64) {
        self.0.store(v.to_bits(), Relaxed)
    }
}

pub const MAIN_CH: i32 = 0;
pub const LAYER_CH: i32 = 1;
pub const DRUM_CH: i32 = 9;
/// the accordion (both hands) lives on this otherwise unused channel
pub const ACC_CH: i32 = 8;
/// the stylophone's own voice: a channel past the sixteen MIDI ones, so it never takes your sound
pub const STYLO_CH: i32 = 16;
/// Each looper overdub pass gets its own channel pair, so every layer of the
/// loop keeps the instrument it was recorded with.
pub const PASS_CH: [(u8, u8); 6] = [(2, 3), (4, 5), (6, 7), (10, 11), (12, 13), (14, 15)];
pub const MAX_PASSES: usize = PASS_CH.len();

pub const DRUM_ROWS: usize = 8;
pub const DRUM_SLOTS: usize = 8;
pub const CHAIN_MAX: usize = 16;
pub const DRUM_NOTES: [u8; DRUM_ROWS] = [36, 38, 39, 42, 46, 45, 50, 49];
pub const DRUM_NAMES: [&str; DRUM_ROWS] = ["Kick", "Snare", "Clap", "Hat", "Open hat", "Low tom", "Hi tom", "Crash"];
const DRUM_VEL: [i32; DRUM_ROWS] = [118, 108, 100, 82, 90, 100, 100, 96];

pub const ARP_RATES: [(&str, f64); 6] = [("1/4", 1.0), ("1/8", 0.5), ("1/8T", 1.0 / 3.0), ("1/16", 0.25), ("1/16T", 1.0 / 6.0), ("1/32", 0.125)];
pub const ARP_MODES: [&str; 5] = ["Up", "Down", "Up-Down", "Random", "Chord"];
pub const DELAY_TIMES: [(&str, f64); 5] = [("1/16", 0.25), ("1/8", 0.5), ("1/8T", 1.0 / 3.0), ("1/8.", 0.75), ("1/4", 1.0)];

pub mod src {
    pub const LIVE: u8 = 0;
    pub const ARP: u8 = 1;
    pub const LOOP: u8 = 2;
}

/// What a mapped MIDI CC controls (Params::cc_map).
pub mod target {
    pub const NONE: u8 = 0;
    pub const FILTER: u8 = 1;
    pub const RESO: u8 = 2;
    pub const DRIVE: u8 = 3;
    pub const DELAY: u8 = 4;
    pub const REVERB: u8 = 5;
    pub const REPEATS: u8 = 6;
    pub const CHORUS: u8 = 7;
    pub const ARP_GATE: u8 = 8;
    pub const MASTER: u8 = 9;
    pub const LAYER_VOL: u8 = 10;
    pub const DRUM_VOL: u8 = 11;
    pub const SONG_VOL: u8 = 12;
    pub const SWING: u8 = 13;
    pub const BROWSE: u8 = 20;
    pub const CATEGORY: u8 = 21;
    /// a footswitch (or button) that steps Live mode to its next sound
    pub const LIVE: u8 = 22;
    pub const PAD0: u8 = 30; // 30..37 → drum rows
    /// the Synth view's four knobs (blue, green, white, orange): what they turn is up to the page
    pub const FOUR0: u8 = 40; // 40..43

    pub fn name(t: u8) -> &'static str {
        match t {
            FILTER => "Filter",
            RESO => "Reso",
            DRIVE => "Drive",
            DELAY => "Delay",
            REVERB => "Reverb",
            REPEATS => "Repeats",
            CHORUS => "Chorus",
            ARP_GATE => "Arp gate",
            MASTER => "Volume",
            LAYER_VOL => "Layer",
            DRUM_VOL => "Drums",
            SONG_VOL => "Song",
            SWING => "Swing",
            BROWSE => "Sounds",
            CATEGORY => "Category",
            LIVE => "Live: next sound",
            40 => "Knob 1 (blue)",
            41 => "Knob 2 (green)",
            42 => "Knob 3 (white)",
            43 => "Knob 4 (orange)",
            _ => "—",
        }
    }
}

pub mod lstate {
    pub const EMPTY: u8 = 0;
    pub const REC: u8 = 1;
    pub const PLAY: u8 = 2;
    pub const DUB: u8 = 3;
    pub const STOPPED: u8 = 4;
}

pub struct Params {
    // sound
    pub master: AF32,
    pub reverb: AF32,
    pub chorus: AF32,
    pub delay_mix: AF32,
    pub delay_fb: AF32,
    pub delay_time: AtomicU8,
    pub cutoff: AF32,
    /// loudest output sample (before the soft clipper) since the UI last looked
    pub out_peak: AF32,
    pub resonance: AF32,
    pub drive: AF32,
    /// the pedals beside Grit (drive): Squash (compressor), Fold (wavefolder), Crush (bits and
    /// sample rate), Flanger — each 0 = off
    pub squash: AF32,
    /// the punch-in effect held right now (crate::punch::PUNCHES index + 1; 0 none)
    pub punch: AtomicU8,
    /// the mixer's EQ on the whole mix, five bands in dB (±12)
    pub eq: [AF32; 5],
    /// the 4-track tape: playing, recording (onto the armed track), speed, levels, loop, and
    /// where the head is and how long the tape is (samples; for the UI)
    pub deck_play: AtomicBool,
    pub deck_rec: AtomicBool,
    pub deck_arm: AtomicU8,
    pub deck_speed: AF32,
    pub deck_level: [AF32; 4],
    pub deck_loop: AtomicBool,
    pub deck_loop_a: AtomicU32,
    pub deck_loop_b: AtomicU32,
    pub deck_head: AtomicU32,
    pub deck_len: AtomicU32,
    pub fold: AF32,
    pub crush: AF32,
    pub flanger: AF32,
    pub bpm: AF32,
    pub metro_on: AtomicBool,
    pub metro_beats: AtomicU8,
    pub metro_vol: AF32,
    // keyboard
    pub mode: AtomicU8, // 0 single, 1 layer, 2 split
    pub split: AtomicU8,
    pub layer_vol: AF32,
    /// the main and layer sounds' loudness trims (levels.rs), as gains, for SoundFont presets
    pub main_trim: AF32,
    pub layer_trim: AF32,
    /// Layer mode as a stack (Omnisphere-style): 0 both sounds always, 1 crossfade by how
    /// hard you play (soft = first sound, hard = second), 2 crossfade with the mod wheel
    pub blend: AtomicU8,
    /// the mod-wheel blend's position, 0 = all first sound, 1 = all second (also the Orb's)
    pub blend_x: AF32,
    pub transpose: AtomicI32, // semitones
    pub scale_mask: AtomicU16,
    pub scale_snap: AtomicBool,
    // arp
    pub arp_on: AtomicBool,
    pub arp_mode: AtomicU8,
    pub arp_rate: AtomicU8,
    pub arp_oct: AtomicU8,
    pub arp_latch: AtomicBool,
    /// what the arp plays: 0 held keys, 1 the scale's chord on each held key, 2 a scale run
    pub arp_notes: AtomicU8,
    /// send what you play out of the "Noodle" MIDI port
    pub midi_out: AtomicBool,
    /// an MPE controller is plugged in: MIDI channels 2–16 are its notes (channel 10 too, not drums)
    pub mpe_in: AtomicBool,
    /// accordion mode volume (gain on the accordion channel)
    pub acc_vol: AF32,
    /// MIDI learn: the next CC is reported, not used
    pub learn: AtomicBool,
    pub arp_gate: AF32,
    // drums
    pub drums_on: AtomicBool,
    /// 8 pattern slots (A–H): rows and length
    pub drum_bank: [[AtomicU16; DRUM_ROWS]; DRUM_SLOTS],
    pub drum_bank_len: [AtomicU8; DRUM_SLOTS],
    /// accented steps per slot (hit harder)
    pub drum_accent: [AtomicU16; DRUM_SLOTS],
    /// slots whose steps are 8ths, not 16ths (the odd meters: 7/8, 9/8, 11/8 …)
    pub drum_eighth: [AtomicBool; DRUM_SLOTS],
    /// each step's extras, two bits a step for each row of each slot: the odds it plays
    /// (always, 75 %, 50 %, 25 %), how many times it hits (1–4, a ratchet), and its pitch
    /// (as set, up, down, an octave up; on the synth drum kits)
    pub drum_odds: [[AtomicU32; DRUM_ROWS]; DRUM_SLOTS],
    pub drum_ratch: [[AtomicU32; DRUM_ROWS]; DRUM_SLOTS],
    pub drum_pitch: [[AtomicU32; DRUM_ROWS]; DRUM_SLOTS],
    /// pads write into the pattern while it plays
    pub drum_rec: AtomicBool,
    /// the tracker: where it is (order << 16 | row), whether it's playing, its level
    pub trk_pos: AtomicU32,
    /// the tracker's channels for the scopes: each one's latest wave, and the note it's on
    pub trk_scope: [[AF32; crate::tracker::SCOPE_PTS]; crate::tracker::MAX_CHANS],
    pub trk_note: [AtomicU8; crate::tracker::MAX_CHANS],
    pub trk_playing: AtomicBool,
    /// the practice player: where it is (s), playing, its level
    pub prac_pos: AF32,
    pub prac_playing: AtomicBool,
    pub prac_vol: AF32,
    pub trk_vol: AF32,
    /// the lo-fi tape on the whole mix: on, and wow, noise, crunch, warmth, pump
    pub tape_on: AtomicBool,
    /// the tape on the drums too (off: it's on the music only)
    pub tape_drums: AtomicBool,
    /// the drums' own filter: 0.5 open, below a low-pass sweeping down, above a high-pass
    pub drum_filter: AF32,
    pub tape: [AF32; 5],
    /// the GROOVE mixer: levels (synth, drums are drum_vol, bass, tracker is trk_vol), a mute
    /// and a solo bit per part (MIX_SYNTH, MIX_DRUMS, MIX_BASS, MIX_TRK), and the sidechain pump
    pub mix_synth: AF32,
    pub mix_mute: AtomicU8,
    pub mix_solo: AtomicU8,
    pub pump: AF32,
    /// the Grains device: granular playback of the recorded instrument (sampler::Gran) —
    /// on, then position, scan, size (s), density (grains/s), spray, detune (cents), width
    pub gran_on: AtomicBool,
    pub gran: [AF32; 7],
    /// the bass sequencer: on, the pattern (bass_step encodings), its length, the root key, the
    /// sound, and its knobs (cutoff, resonance, env mod, decay, accent); the step playing now
    pub bass_on: AtomicBool,
    pub bass_steps: [AtomicU16; 16],
    pub bass_len: AtomicU8,
    pub bass_root: AtomicU8,
    pub bass_patch: AtomicU8,
    pub bass_knobs: [AF32; 5],
    pub bass_vol: AF32,
    pub bass_pos: AtomicU8,
    /// the bounce: frames recorded so far (0 when not recording)
    pub bounce_frames: AtomicU32,
    /// chord pads: on, the first key of the pad zone (eight white keys from a C), and each
    /// pad's notes (255 = none)
    pub pads_on: AtomicBool,
    /// broken chords: a pad rolls its chord up, this many ms between notes (0 = all at once)
    pub pads_strum: AtomicU8,
    pub pads_zone: AtomicU8,
    pub pad_notes: [[AtomicU8; 4]; 8],
    /// slot playing now (engine writes while playing; UI sets it when stopped)
    pub drum_cur: AtomicU8,
    /// slot to switch to at the next bar (255 = none)
    pub drum_queue: AtomicU8,
    /// play a fill in the next bar
    pub drum_fill: AtomicBool,
    pub drum_fill_now: AtomicBool,
    /// rows silenced (bit per row)
    pub drum_mute: AtomicU8,
    /// arrangement: slot (bits 0-2), fill on last bar (bit 3), bars (bits 4-15)
    pub chain: [AtomicU16; CHAIN_MAX],
    pub chain_len: AtomicU8,
    pub chain_on: AtomicBool,
    pub chain_pos: AtomicU8,
    pub chain_bar: AtomicU16,
    pub drum_kit: AtomicU8,
    pub drum_vol: AF32,
    pub swing: AF32,
    // song
    pub song_speed: AF32,
    pub song_user: AtomicU16, // channels the user plays (muted in playback)
    /// channels of the song that play on the player's own sound (the tune's melody)
    pub song_mine: AtomicU16,
    pub song_wait: AtomicBool,
    pub song_vol: AF32,
    /// a tune's melody against its band (backing and drums): -1 melody only … 0 even … 1 band only
    pub tune_bal: AF32,
    /// an arrangement's parts, each its own level (by song channel)
    pub part_vol: [AF32; 16],
    // engine → UI
    pub drum_step: AtomicU8,
    pub loop_state: AtomicU8,
    pub loop_pos: AF32,
    pub loop_beats: AF32,
    pub loop_passes: AtomicU8,
    pub song_pos: AF64,
    pub song_playing: AtomicBool,
    pub song_waiting: AtomicBool,
    pub cpu: AF32,
    pub sample_rate: AtomicU32,
    pub synth_ready: AtomicBool,
    pub beat: AF64,
    /// the shared bar grid everything that keeps time starts on: the beat of its first downbeat
    /// (NaN when nothing's running) and the beats in a bar
    pub grid_origin: AF64,
    pub grid_bar: AF32,
    /// beats left in a count-in (0: none)
    pub count_in_left: AtomicU8,
    pub cc_map: [AtomicU8; 128],
    // wind controllers (EWI, Aerophone…): breath → expression
    pub wind_on: AtomicBool,
    /// wind controller extras (0 = not assigned): the bite's CC → vibrato, two buttons' CCs →
    /// a cut / a roll on the next note
    pub wind_bite_cc: AtomicU8,
    pub wind_bite_depth: AF32,
    pub wind_cut_cc: AtomicU8,
    pub wind_roll_cc: AtomicU8,
    /// engine → UI: the bite (0–1) and which ornament is armed (0 none, 1 cut, 2 roll)
    pub wind_bite_val: AF32,
    pub wind_armed: AtomicU8,
    pub breath_src: AtomicU8, // 0 auto, 2/7/11 = that CC, 200 = aftertouch
    pub breath_curve: AF32,   // 0 soft … 0.5 linear … 1 hard
    pub breath_filter: AF32,  // how much breath opens the filter
    pub breath_val: AF32,     // engine → UI
    pub breath_locked: AtomicU8,
    /// incremented by the sound card callback; the watchdog checks it
    pub audio_beats: AtomicU64,
    pub audio_ok: AtomicBool,
    /// the sound card reported an error (the stream may have stopped)
    pub audio_err: AtomicBool,
    /// times the engine hit a bug and the audio thread recovered
    pub engine_panics: AtomicU32,
    /// frames per sound-card callback (for the latency readout)
    pub audio_frames: AtomicU32,
    // drones (bagpipes / shruti): absolute pitch in cents (MIDI note × 100), i32::MIN = off
    pub drone_on: AtomicBool,
    pub drone_cents: [AtomicI32; 13],
    pub drone_level: AF32,
    /// recorded drones' low end, 0–1: brings the baritone and bass up under the tenor
    pub drone_bass: AF32,
    pub drone_strike: AtomicBool,
    /// recorded drone set: absolute cents of its top drone, i32::MIN = use the synthesised drones
    pub drone_rec_cents: AtomicI32,
    pub drone_tone: AtomicU8, // 0 bright pipe, 1 medium pipe, 2 sweet pipe, 3 reed (shruti/harmonium)
    // bagpipe chanter
    pub pipe_mode: AtomicBool,
    /// accordion mode: keyboard notes go to the accordion's treble
    pub acc_on: AtomicBool,
    /// "real range" mode: live notes outside range_lo..=range_hi (sounding pitch) are refused
    pub range_lo: AtomicU8,
    pub range_hi: AtomicU8,
    pub pipe_tonic: AtomicU8,
    pub pipe_just: AtomicBool,
    pub pipe_tune: AtomicI32, // cents
    pub pipe_continuous: AtomicBool,
    /// closed fingering (Northumbrian, covered smallpipes): a short silence between notes
    pub pipe_closed: AtomicBool,
    /// the chanter is a recorded instrument on the main sound (one note at a time), not the model
    pub pipe_rec: AtomicBool,
    // harmonium: one key → chord in the current scale
    pub chord_on: AtomicBool,
    pub chord_kind: AtomicU8,
    /// synthesised chanter voice (index into pipes::CHANTERS)
    pub chanter_voice: AtomicU8,
    pub chanter_level: AF32,
    /// uilleann regulators: on, level, keys held on screen (bit per key, per regulator),
    /// and what each one is sounding (255 = silent) for the screen to show
    pub regs_on: AtomicBool,
    /// keys below the chanter's low note strike regulator rows (off: they're just out of range)
    pub regs_keys: AtomicBool,
    /// on the Uilleann page with the regulators on: drum pads (MiniLab's 36–40) strike regulator rows
    pub regs_pads: AtomicBool,
    pub reg_level: AF32,
    pub reg_keys: [AtomicU8; 3],
    pub reg_sounding: [AtomicU8; 3],
    /// harmonium reed stops: bit0 bass (-8va), bit1 male (8'), bit2 female (+8va)
    pub harm_octaves: AtomicU8,
}

impl Params {
    pub fn new() -> Self {
        Params {
            master: AF32::new(0.8),
            reverb: AF32::new(0.35),
            chorus: AF32::new(0.0),
            delay_mix: AF32::new(0.0),
            delay_fb: AF32::new(0.35),
            delay_time: AtomicU8::new(3),
            cutoff: AF32::new(1.0),
            out_peak: AF32::new(0.0),
            resonance: AF32::new(0.1),
            drive: AF32::new(0.0),
            squash: AF32::new(0.0),
            punch: AtomicU8::new(0),
            eq: std::array::from_fn(|_| AF32::new(0.0)),
            deck_play: AtomicBool::new(false),
            deck_rec: AtomicBool::new(false),
            deck_arm: AtomicU8::new(0),
            deck_speed: AF32::new(1.0),
            deck_level: std::array::from_fn(|_| AF32::new(0.8)),
            deck_loop: AtomicBool::new(false),
            deck_loop_a: AtomicU32::new(0),
            deck_loop_b: AtomicU32::new(0),
            deck_head: AtomicU32::new(0),
            deck_len: AtomicU32::new(0),
            fold: AF32::new(0.0),
            crush: AF32::new(0.0),
            flanger: AF32::new(0.0),
            bpm: AF32::new(110.0),
            metro_on: AtomicBool::new(false),
            metro_beats: AtomicU8::new(4),
            metro_vol: AF32::new(0.6),
            mode: AtomicU8::new(0),
            split: AtomicU8::new(60),
            layer_vol: AF32::new(0.8),
            main_trim: AF32::new(1.0),
            layer_trim: AF32::new(1.0),
            blend: AtomicU8::new(0),
            blend_x: AF32::new(0.0),
            transpose: AtomicI32::new(0),
            scale_mask: AtomicU16::new(0),
            scale_snap: AtomicBool::new(false),
            arp_on: AtomicBool::new(false),
            arp_mode: AtomicU8::new(0),
            arp_rate: AtomicU8::new(3),
            arp_oct: AtomicU8::new(1),
            arp_latch: AtomicBool::new(false),
            arp_notes: AtomicU8::new(0),
            midi_out: AtomicBool::new(false),
            mpe_in: AtomicBool::new(false),
            acc_vol: AF32::new(1.6),
            learn: AtomicBool::new(false),
            arp_gate: AF32::new(0.6),
            drums_on: AtomicBool::new(false),
            drum_bank: Default::default(),
            drum_bank_len: std::array::from_fn(|_| AtomicU8::new(16)),
            drum_accent: Default::default(),
            drum_eighth: Default::default(),
            drum_odds: Default::default(),
            drum_ratch: Default::default(),
            drum_pitch: Default::default(),
            drum_rec: AtomicBool::new(false),
            trk_pos: AtomicU32::new(0),
            trk_playing: AtomicBool::new(false),
            trk_scope: std::array::from_fn(|_| std::array::from_fn(|_| AF32::new(0.0))),
            trk_note: std::array::from_fn(|_| AtomicU8::new(0)),
            prac_pos: AF32::new(0.0),
            prac_playing: AtomicBool::new(false),
            prac_vol: AF32::new(0.8),
            trk_vol: AF32::new(0.8),
            tape_on: AtomicBool::new(false),
            tape_drums: AtomicBool::new(true),
            drum_filter: AF32::new(0.5),
            tape: std::array::from_fn(|_| AF32::new(0.0)),
            mix_synth: AF32::new(1.0),
            mix_mute: AtomicU8::new(0),
            mix_solo: AtomicU8::new(0),
            pump: AF32::new(0.0),
            gran_on: AtomicBool::new(false),
            gran: [AF32::new(0.3), AF32::new(0.0), AF32::new(0.12), AF32::new(30.0), AF32::new(0.04), AF32::new(8.0), AF32::new(0.6)],
            bass_on: AtomicBool::new(false),
            bass_steps: std::array::from_fn(|_| AtomicU16::new(0)),
            bass_len: AtomicU8::new(16),
            bass_root: AtomicU8::new(36),
            bass_patch: AtomicU8::new(0),
            bass_knobs: [AF32::new(0.35), AF32::new(0.7), AF32::new(0.6), AF32::new(0.35), AF32::new(0.5)],
            bass_vol: AF32::new(0.8),
            bass_pos: AtomicU8::new(255),
            bounce_frames: AtomicU32::new(0),
            pads_on: AtomicBool::new(false),
            pads_strum: AtomicU8::new(0),
            pads_zone: AtomicU8::new(48),
            pad_notes: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU8::new(255))),
            drum_cur: AtomicU8::new(0),
            drum_queue: AtomicU8::new(255),
            drum_fill: AtomicBool::new(false),
            drum_fill_now: AtomicBool::new(false),
            drum_mute: AtomicU8::new(0),
            chain: Default::default(),
            chain_len: AtomicU8::new(0),
            chain_on: AtomicBool::new(false),
            chain_pos: AtomicU8::new(0),
            chain_bar: AtomicU16::new(0),
            drum_kit: AtomicU8::new(0),
            drum_vol: AF32::new(0.8),
            swing: AF32::new(0.0),
            song_speed: AF32::new(1.0),
            song_user: AtomicU16::new(0),
            song_mine: AtomicU16::new(0),
            song_wait: AtomicBool::new(false),
            song_vol: AF32::new(0.8),
            tune_bal: AF32::new(0.0),
            part_vol: std::array::from_fn(|_| AF32::new(1.0)),
            drum_step: AtomicU8::new(255),
            loop_state: AtomicU8::new(0),
            loop_pos: AF32::new(0.0),
            loop_beats: AF32::new(0.0),
            loop_passes: AtomicU8::new(0),
            song_pos: AF64::new(0.0),
            song_playing: AtomicBool::new(false),
            song_waiting: AtomicBool::new(false),
            cpu: AF32::new(0.0),
            sample_rate: AtomicU32::new(48000),
            synth_ready: AtomicBool::new(false),
            beat: AF64::new(0.0),
            grid_origin: AF64::new(f64::NAN),
            grid_bar: AF32::new(4.0),
            count_in_left: AtomicU8::new(0),
            cc_map: std::array::from_fn(|_| AtomicU8::new(0)),
            wind_on: AtomicBool::new(false),
            wind_bite_cc: AtomicU8::new(0),
            wind_bite_depth: AF32::new(0.6),
            wind_cut_cc: AtomicU8::new(0),
            wind_roll_cc: AtomicU8::new(0),
            wind_bite_val: AF32::new(0.0),
            wind_armed: AtomicU8::new(0),
            breath_src: AtomicU8::new(0),
            breath_curve: AF32::new(0.5),
            breath_filter: AF32::new(0.0),
            breath_val: AF32::new(1.0),
            breath_locked: AtomicU8::new(0),
            audio_beats: AtomicU64::new(0),
            audio_ok: AtomicBool::new(true),
            audio_err: AtomicBool::new(false),
            engine_panics: AtomicU32::new(0),
            audio_frames: AtomicU32::new(0),
            drone_on: AtomicBool::new(false),
            drone_cents: std::array::from_fn(|_| AtomicI32::new(i32::MIN)),
            chanter_voice: AtomicU8::new(0),
            chanter_level: AF32::new(0.7),
            regs_on: AtomicBool::new(false),
            regs_keys: AtomicBool::new(false),
            regs_pads: AtomicBool::new(false),
            reg_level: AF32::new(0.6),
            reg_keys: Default::default(),
            reg_sounding: [AtomicU8::new(255), AtomicU8::new(255), AtomicU8::new(255)],
            harm_octaves: AtomicU8::new(0b010),
            drone_level: AF32::new(0.6),
            drone_bass: AF32::new(0.5),
            drone_strike: AtomicBool::new(true),
            drone_rec_cents: AtomicI32::new(i32::MIN),
            drone_tone: AtomicU8::new(0),
            pipe_mode: AtomicBool::new(false),
            acc_on: AtomicBool::new(false),
            range_lo: AtomicU8::new(0),
            range_hi: AtomicU8::new(127),
            pipe_tonic: AtomicU8::new(69),
            pipe_just: AtomicBool::new(true),
            pipe_tune: AtomicI32::new(0),
            pipe_continuous: AtomicBool::new(false),
            pipe_closed: AtomicBool::new(false),
            pipe_rec: AtomicBool::new(false),
            chord_on: AtomicBool::new(false),
            chord_kind: AtomicU8::new(0),
        }
    }
}

pub struct SynthPair {
    pub main: Synthesizer,
    pub song: Synthesizer,
    /// the drum machine's SoundFont kit: on its own bus, past the effects
    pub drums: Synthesizer,
}

pub enum Cmd {
    /// Raw MIDI from a keyboard (or the computer keys / mouse).
    Midi([u8; 3]),
    Program { layer: bool, bank: i32, prog: i32, inst: Option<Arc<crate::native::InstDef>> },
    /// the Synth view's knobs: the main sound's synth patch, edited (voices keep playing)
    SynthEdit(crate::analog::Patch),
    FmEdit(dx7::Patch, f32),
    /// the 4-track tape
    Deck(crate::deck::DeckMsg),
    LoopButton,
    LoopStop,
    LoopClear,
    LoopUndo,
    Panic,
    Synths(Box<SynthPair>),
    LoadSong(Option<Arc<Song>>),
    /// the loaded song with other events (ornaments): keep the place and play state
    SongSwap(Arc<Song>),
    /// a chip drum kit on the drum channel (None = back to the SoundFont kit)
    DrumInst(Option<Arc<crate::native::InstDef>>),
    Tracker(crate::tracker::Msg),
    Practice(Prac),
    /// the bounce: a buffer to record the output into (made on the UI thread, never here),
    /// or None to stop and hand it back (UiEvt::Bounce)
    Bounce(Option<Vec<i16>>),
    SongPlay(bool),
    /// a note heard through the mic (the song's pitch): counts for "Wait for me" without sounding
    Heard(u8),
    SongSeek(f64),
    Acc(AccMsg),
    /// a recorded drone set (None = put it away)
    DroneLoop(Option<Arc<crate::drone_rec::DroneLoop>>),
    /// a note straight to the main sound, bypassing the keyboard (a sample set's own drones)
    RawNote { key: u8, vel: u8 },
    /// start things together, on the same downbeat: after a bar of clicks (count-in) or at once
    Transport { count_in: bool, drums: bool, tracker: bool, looper: bool },
    /// the stylophone's voice (None: free it)
    StyloVoice(Option<Arc<crate::native::InstDef>>),
    /// a stylophone pen note, on its own voice
    StyloNote { key: u8, vel: u8 },
    /// a note with its own expression (the Wave keyboard): like a keyboard note, but on MIDI out
    /// it gets a channel of its own (MPE), so its bends and swells stay its own
    ExprNote { key: u8, vel: u8 },
    /// a sounding note's expression: bend (semitones), timbre and pressure (0..1, 0.5 = as played)
    Expr { key: u8, bend: f32, timbre: f32, press: f32 },
    /// recorded regulators (None = the modelled ones)
    RegSet(Option<Arc<crate::drone_rec::RegSet>>),
    /// an arrangement part: this song channel plays on its own sound (a recorded instrument),
    /// not the song's SoundFont (None = back to the SoundFont)
    SongPart { ch: u8, inst: Option<Arc<crate::native::InstDef>> },
    /// each key of the keyboard's sound tuned on its own: semitones off its equal-tempered pitch
    /// (a microtonal Hex layout; None = ordinary equal temperament)
    KeyTune(Option<Box<[f32; 128]>>),
    /// one key's tuning (semitones off its equal-tempered pitch): Hex lends a key to each button
    /// of an equal-steps tuning as it's pressed
    KeyTuneOne { key: u8, semis: f32 },
}

pub enum AccMsg {
    /// load an accordion (None = put it away)
    Setup(Option<(crate::reed::Register, &'static [crate::reed::Rank], crate::reed::Tuning, Option<Arc<crate::sampler::Instrument>>)>),
    Register(crate::reed::Register),
    Treble { id: u16, note: u8, on: bool },
    Bass { id: u16, notes: [u8; 3], n: u8, chord: bool, on: bool },
    Bellows(bool),
    /// automatic basses: the style (0 off, else AUTO_STYLES[style-1]) and whether one touch keeps
    /// it going (a press latches until the next press or Stop)
    Auto { style: u8, latch: bool },
}

/// Automatic bass styles: (name, the pattern in eighth notes: B bass, A alternate bass (the
/// fifth), C chord, - rest).
pub const AUTO_STYLES: [(&str, &str); 7] = [
    ("Waltz", "B-C-C-"),
    ("Polka", "B-C-A-C-"),
    ("March", "B-C-A-C-B-C-A-C-"),
    ("Tango", "B--AC-C-"),
    ("Bulgar", "B-CA-CBC"),
    ("Rumba", "B--A--C-"),
    ("Swing", "B-C-A-C-"),
];

/// The automatic basses' state: the style, the bass and chord buttons held (or latched), and
/// the next step's time and number, and the notes to stop when.
#[derive(Default)]
struct AutoBass {
    style: u8,
    latch: bool,
    bass: Option<u8>,
    chord: Option<([u8; 3], u8)>,
    held: Vec<u16>,
    next: u64,
    step: usize,
    off: Vec<(u64, u16)>,
}

pub enum UiEvt {
    /// `pos` = song position (s) when the engine handled it — used for game timing
    Note { key: u8, vel: u8, src: u8, pos: f64 },
    AllOff { src: u8 },
    Program { bank: i32, prog: i32 },
    /// handed back so the UI thread frees it, never the audio thread
    #[allow(dead_code)]
    Trash(Box<SynthPair>),
    /// the 4-track's old tape, to be let go of off the audio thread
    /// the 4-track's tape: an old one to let go of off the audio thread, or (lent) the tape
    /// itself to save, with how much of each track is used
    DeckTrash(Box<[Vec<i16>; 4]>, Option<[usize; 4]>),
    /// the 4-track: an overview point of a track being recorded (track, index, peak)
    DeckPeak(u8, u32, f32),
    #[allow(dead_code)]
    TrashSong(Arc<Song>),
    /// every incoming CC (for the controller view)
    Cc { cc: u8, val: u8 },
    Bend(i16),
    /// drum pad hit: note number on channel 10, or mapped pad index
    Pad { note: u8, vel: u8 },
    /// a chord pad sounding (true) or let go
    ChordPad(u8, bool),
    /// the bounce, finished: interleaved stereo 16-bit, and the sample rate
    Bounce(Vec<i16>, u32),
    /// relative encoder: browse sounds / categories
    Browse(i8),
    /// Live mode: step to the next sound (a footswitch press)
    LiveNext,
    Category(i8),
    /// a live note the instrument can't play (real range mode)
    OutOfRange(u8),
    /// MIDI learn: this CC moved while Noodle was listening for one
    Learned(u8),
}

#[derive(Clone, Copy, Default)]
struct DroneVoice {
    phase: f64,
    phase2: f64,
    gain: f32,
    lp: [f32; 2],
    bp: [f32; 2],
    glide: f32, // strike-in pitch envelope (cents below target, decays to 0)
    cents: i32,
}

const CH_TAB: usize = 2048;
const CH_CACHE: usize = 16;

/// Chanter: one wavetable per (pipe, note, octave), built from the pipe's harmonic levels.
struct ChanterVoice {
    phase: f64,
    cents: f64,
    target_cents: f64,
    gain: f32,
    target: f32,
    /// the note whose table should be playing
    key: u8,
    /// cache: tables and what each one is for (voice, key, upper octave)
    tabs: Vec<Vec<f32>>,
    tab_for: [Option<(u8, u8, bool)>; CH_CACHE],
    tab_age: [u32; CH_CACHE],
    age: u32,
    cur: usize,
    old: usize,
    /// crossfade from the old table, 1 → 0
    xf: f32,
    jit: f32,
    jit2: f32,
    level_note: f32,
    harm: Vec<f32>,
    /// samples of silence left (closed fingering between notes)
    gap: u32,
}

impl Default for ChanterVoice {
    fn default() -> Self {
        ChanterVoice {
            phase: 0.0,
            cents: 6900.0,
            target_cents: 6900.0,
            gain: 0.0,
            target: 0.0,
            key: 69,
            tabs: vec![vec![0.0; CH_TAB + 1]; CH_CACHE],
            tab_for: [None; CH_CACHE],
            tab_age: [0; CH_CACHE],
            age: 0,
            cur: 0,
            old: 0,
            xf: 0.0,
            jit: 0.0,
            jit2: 0.0,
            level_note: 1.0,
            harm: Vec::with_capacity(200),
            gap: 0,
        }
    }
}

impl ChanterVoice {
    /// Table index for this voice and note: from the cache, or built now (well under a millisecond).
    fn table(&mut self, voice: u8, key: u8, upper: bool, sr: f32) -> usize {
        self.age = self.age.wrapping_add(1);
        let want = Some((voice, key, upper));
        if let Some(i) = self.tab_for.iter().position(|t| *t == want) {
            self.tab_age[i] = self.age;
            return i;
        }
        // reuse the least recently used slot that isn't sounding
        let mut slot = 0;
        let mut best = u32::MAX;
        for i in 0..CH_CACHE {
            if i == self.cur || i == self.old {
                continue;
            }
            let a = if self.tab_for[i].is_none() { 0 } else { self.tab_age[i] };
            if a < best {
                best = a;
                slot = i;
            }
        }
        let freq = 440.0 * 2f32.powf((key as f32 - 69.0) / 12.0);
        let mut harm = std::mem::take(&mut self.harm);
        crate::pipes::harmonics(voice as usize, freq, sr, upper, &mut harm);
        let t = &mut self.tabs[slot];
        t.iter_mut().for_each(|x| *x = 0.0);
        let mut pow = 0.0f32;
        for (i, a) in harm.iter().enumerate() {
            let n = (i + 1) as f32;
            pow += a * a;
            // fixed, spread-out phases: a reed's waveform, not a buzz-saw spike
            let ph = n * n * 0.71;
            let w = std::f32::consts::TAU * n / CH_TAB as f32;
            // rotate a phasor instead of calling sin() for every sample
            let (mut sn, mut cs) = ph.sin_cos();
            let (ds, dc) = w.sin_cos();
            for x in t.iter_mut().take(CH_TAB) {
                *x += a * sn;
                let ns = sn * dc + cs * ds;
                cs = cs * dc - sn * ds;
                sn = ns;
            }
        }
        let norm = 1.0 / pow.max(1e-6).sqrt();
        t.iter_mut().take(CH_TAB).for_each(|x| *x *= norm);
        t[CH_TAB] = t[0];
        self.harm = harm;
        self.tab_for[slot] = want;
        self.tab_age[slot] = self.age;
        slot
    }
}

#[inline]
fn polyblep(t: f64, dt: f64) -> f64 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

#[derive(Clone, Copy)]
struct LoopEv {
    t: u32,
    ch: u8,
    st: u8,
    d1: u8,
    d2: u8,
    pass: u8,
}

const SLICE: usize = 32;

/// The GROOVE mixer's parts (bits in mix_mute / mix_solo).
pub const MIX_SYNTH: u8 = 1;
pub const MIX_DRUMS: u8 = 2;
pub const MIX_BASS: u8 = 4;
pub const MIX_TRK: u8 = 8;

/// Whether a part is heard, from the mute and solo bits.
pub fn audible(part: u8, mute: u8, solo: u8) -> bool {
    mute & part == 0 && (solo == 0 || solo & part != 0)
}
const LOOP_CAP: usize = 60_000;

pub struct Engine {
    p: Arc<Params>,
    rx: Receiver<Cmd>,
    tx: Sender<UiEvt>,
    /// live notes out to other programs (MuseScore note input…), when Params.midi_out is on
    midi_out: Option<Sender<[u8; 3]>>,
    synths: Option<Box<SynthPair>>,
    sr: f32,
    bl: Vec<f32>,
    /// the dry bus: drums and the metronome, mixed in after the effects
    xl: Vec<f32>,
    xr: Vec<f32>,
    br: Vec<f32>,
    sl: Vec<f32>,
    srr: Vec<f32>,
    // fx
    dl: Vec<f32>,
    dr: Vec<f32>,
    dpos: usize,
    svf: [[f32; 2]; 2],
    /// pedal state: the compressor's level, the crusher's held sample and count, the flanger's
    /// lines, write point and sweep
    sq_env: f32,
    cr_hold: [f32; 2],
    cr_n: f32,
    fl_buf: [Vec<f32>; 2],
    punch: crate::punch::Punch,
    eq: crate::eq::Eq,
    /// ratchets: the repeat hits to come (beat, row, velocity, pitch), and the dice for the odds
    drum_q: Vec<(f64, usize, i32, u32)>,
    dice: u64,
    deck: crate::deck::Deck,
    fl_pos: usize,
    fl_ph: f32,
    cut_s: f32,
    applied: [f32; 4], // reverb, chorus, layer vol, drum vol
    /// the mod-wheel blend last sent to the first sound's volume (−1 = not blending)
    blend_applied: f32,
    /// the main and layer trims last sent (as channel volume)
    trim_applied: [f32; 2],
    applied_kit: i32,
    // programs
    main_prog: (i32, i32),
    layer_prog: (i32, i32),
    main_inst: Option<Arc<crate::native::InstDef>>,
    layer_inst: Option<Arc<crate::native::InstDef>>,
    native: [Option<crate::native::Native>; 17],
    /// song channels playing on their own sounds (an arrangement's parts)
    parts: [Option<crate::native::Native>; 16],
    nl: Vec<f32>,
    nr: Vec<f32>,
    /// one native instrument's block, before its loudness trim
    tl: Vec<f32>,
    tr: Vec<f32>,
    verb: crate::native::Reverb,
    click: (f32, f32, f32), // phase, freq, remaining gain
    // clock
    beat: f64,
    // live input
    sounded_for: [i16; 128],
    to_arp: [bool; 128],
    raw_held: [bool; 128],
    // arp
    arp_keys: [(u8, u8); 32],
    arp_n: usize,
    arp_phys: usize,
    arp_i: usize,
    arp_next: f64,
    arp_off_at: f64,
    arp_cur: [i16; 32],
    arp_cur_n: usize,
    arp_running: bool,
    rng: u32,
    // drums
    drums_were_on: bool,
    drum_origin: f64,
    drum_k: u64,
    /// when step `drum_k` falls (before swing), and how long the step before it was
    drum_t: f64,
    /// when the current drum bar began, and how long it is (beats)
    drum_bar: (f64, f64),
    /// the shared bar grid (first downbeat, beats per bar): set by whatever starts first, so
    /// whatever starts next waits for its next bar; gone when nothing keeps time
    grid: Option<(f64, f64)>,
    /// samples since the tracker's scopes were last published
    scope_n: u32,
    /// a count-in under way: (its last beat, start the drums, start the tracker, play the loop)
    count_in: Option<(f64, bool, bool, bool)>,
    drum_bar_k: u64,
    drum_slot: usize,
    /// the beat the current audio block starts on (pad recording quantizes against it)
    drum_now: f64,
    rec_skip: [Option<u64>; DRUM_ROWS],
    fill_active: bool,
    crash_next: bool,
    chain_i: usize,
    chain_b: u32,
    drum_inst: Option<Arc<crate::native::InstDef>>,
    trk: crate::tracker::Seq,
    prac: Option<crate::stretch::Stretcher>,
    prac_play: bool,
    tape: crate::lofi::Tape,
    /// a key's chord pad went to the arpeggiator
    pad_arp: [bool; 128],
    /// broken-chord notes still to come: (when, in samples on `clock`; note; velocity)
    strum_q: Vec<(u64, u8, u8)>,
    /// the bounce being recorded (it never grows past what it was made with)
    bounce: Option<Vec<i16>>,
    /// the bass sequencer's voice, its buffers, and the sidechain pump's duck (1 on a kick)
    bass: crate::bass::Bass,
    bassl: Vec<f32>,
    bassr: Vec<f32>,
    sc_duck: f32,
    /// the drum bus filter's state (per channel) and its smoothed setting
    dfilt: [[f32; 2]; 2],
    dfilt_s: f32,
    // looper
    lp_evs: Vec<LoopEv>,
    lp_sorted: usize,
    lp_state: u8,
    lp_len: u32,
    lp_pos: u32,
    lp_elapsed: u32,
    lp_pass: usize,
    lp_cursor: usize,
    lp_active: [[bool; 128]; 16],
    // song
    song: Option<Arc<Song>>,
    song_cursor: usize,
    song_pos: f64,
    song_playing: bool,
    wait_keys: [bool; 128],
    own_held: [bool; 128],
    waiting: bool,
    wait_done_t: f64,
    enc_last: [u8; 128],
    breath_lock: u8,
    /// ornaments from a wind controller's buttons: notes to play/stop a moment from now
    /// (sample time, key the player is holding, note on (vel) / off (0), the key it sounds)
    orn_pend: Vec<(u64, u8, u8, u8)>,
    clock: u64,
    wind_was: bool,
    /// bagpipes on a wind controller: breath (0–1), the chanter's gate, the bag's fill
    pipe_breath: f32,
    pipe_gate: f32,
    bag: f32,
    gate_cc_sent: u8,
    drones: [DroneVoice; 13],
    dloop: Option<Arc<crate::drone_rec::DroneLoop>>,
    dplay: crate::drone_rec::DronePlay,
    regset: Option<Arc<crate::drone_rec::RegSet>>,
    regplay: [crate::drone_rec::RegPlay; 3],
    ch: ChanterVoice,
    noise: u32,
    chanter: i16,
    /// the three regulators' voices, and rows held from the keyboard (count per row)
    regs: [ChanterVoice; 3],
    reg_rows_midi: [u8; 5],
    reg_of_key: [i8; 128],
    pipe_held: [u8; 16],
    pipe_n: usize,
    /// output limiter gain (1 = untouched)
    lim_g: f32,
    /// accordion treble buttons sounding: button id → note shown in the waterfall
    acc_vis: [i16; 320],
    auto: AutoBass,
    /// limiter look-ahead: the last few samples (delayed output) and the gain each one needs
    lim_buf: Vec<[f32; 2]>,
    lim_req: Vec<f32>,
    lim_pos: usize,
    /// samples left before the limiter may let the gain back up
    lim_hold: u32,
    /// subsonic high-pass state per channel (x1, x2, y1, y2)
    hp: [[f32; 4]; 2],
    chord_of: [[i16; 4]; 128],
    /// MPE: each expressive note's own channel (1..=8, MIDI channels 2–9; 0 = none), the next to
    /// hand out, whether the MPE zone has been announced on MIDI out, and (on the way in) the key
    /// sounding on each channel of an MPE controller
    mpe_ch: [u8; 128],
    mpe_next: u8,
    mpe_told: bool,
    /// the keyboard sound's key-by-key tuning (Hex's microtonal layouts), if any
    key_tune: Option<Box<[f32; 128]>>,
    mpe_key: [i16; 16],
    mpe_in: [(f32, f32, f32); 16],
    /// the SoundFont's bend range is widened while a Wave finger bends (it can't bend one note)
    sf_wide: bool,
    /// the RPN selected on channel 1 (to hear an MPE configuration message)
    rpn: (u8, u8),
}

/// SoundFont drum kits hit far harder than a held instrument note: the synthpop pattern peaked ~9 dB
/// over a piano chord at the same fader. This trims the drum channel so equal faders sound about equal.
const DRUM_TRIM: f32 = 0.71;

/// Recorded players in an arrangement: sample instruments are normalised to sit level with one
/// General MIDI voice played live, which left a whole band playing back about 7 dB too quiet
/// (measured: a klezmer duo at −32 dBFS RMS, peaks at −17). The limiter catches the rest.
const PART_GAIN: f32 = 2.2;

/// Output ceiling for the limiter (just under the soft clipper's knee).
const LIM_CEIL: f32 = 0.84;

/// Limiter look-ahead (1.5 ms): the gain starts coming down before a loud peak reaches the output,
/// smoothly, instead of jumping on the peak itself.
fn lim_lookahead(sr: f32) -> usize {
    ((sr * 0.0015) as usize).max(8)
}

/// How long the limiter holds its gain after the last peak that needed it (30 ms, longer than one
/// cycle of the lowest note): without the hold it rose between the peaks of a held low note and
/// came down again on the next one — gain wobbling at the note's own pitch, which is distortion.
const LIM_HOLD_S: f32 = 0.03;

#[inline]
fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a < 0.85 {
        x
    } else {
        x.signum() * (0.85 + 0.15 * ((a - 0.85) / 0.15).tanh())
    }
}

#[inline]
fn bit(m: u16, i: usize) -> bool {
    m & (1 << i) != 0
}

impl Engine {
    pub fn new(p: Arc<Params>, rx: Receiver<Cmd>, tx: Sender<UiEvt>, sr: f32, max_block: usize) -> Self {
        let dlen = (sr as usize) * 4;
        let mb = max_block.max(4096);
        Engine {
            p,
            rx,
            tx,
            midi_out: None,
            synths: None,
            sr,
            bl: vec![0.0; mb],
            xl: vec![0.0; mb],
            xr: vec![0.0; mb],
            br: vec![0.0; mb],
            sl: vec![0.0; mb],
            srr: vec![0.0; mb],
            dl: vec![0.0; dlen],
            dr: vec![0.0; dlen],
            dpos: 0,
            svf: [[0.0; 2]; 2],
            sq_env: 0.0,
            cr_hold: [0.0; 2],
            cr_n: 0.0,
            fl_buf: [vec![0.0; 4096], vec![0.0; 4096]],
            punch: crate::punch::Punch::new(sr),
            eq: crate::eq::Eq::new(sr),
            drum_q: Vec::with_capacity(64),
            dice: 0x9e37_79b9_7f4a_7c15,
            deck: crate::deck::Deck::new(sr),
            fl_pos: 0,
            fl_ph: 0.0,
            cut_s: 1.0,
            applied: [-1.0; 4],
            blend_applied: -1.0,
            trim_applied: [-1.0; 2],
            applied_kit: -1,
            main_prog: (0, 0),
            layer_prog: (0, 48),
            main_inst: None,
            layer_inst: None,
            native: std::array::from_fn(|_| None),
            parts: std::array::from_fn(|_| None),
            nl: vec![0.0; mb],
            nr: vec![0.0; mb],
            tl: vec![0.0; mb],
            tr: vec![0.0; mb],
            verb: crate::native::Reverb::new(sr),
            click: (0.0, 0.0, 0.0),
            beat: 0.0,
            sounded_for: [-1; 128],
            to_arp: [false; 128],
            raw_held: [false; 128],
            arp_keys: [(0, 0); 32],
            arp_n: 0,
            arp_phys: 0,
            arp_i: 0,
            arp_next: 0.0,
            arp_off_at: f64::MAX,
            arp_cur: [-1; 32],
            arp_cur_n: 0,
            arp_running: false,
            rng: 0x1234_5678,
            drums_were_on: false,
            drum_origin: 0.0,
            drum_k: 0,
            drum_t: 0.0,
            drum_bar: (0.0, 4.0),
            grid: None,
            scope_n: 0,
            count_in: None,
            drum_bar_k: 0,
            drum_slot: 0,
            drum_now: 0.0,
            rec_skip: [None; DRUM_ROWS],
            fill_active: false,
            crash_next: false,
            chain_i: 0,
            chain_b: 0,
            drum_inst: None,
            trk: crate::tracker::Seq::new(sr),
            prac: None,
            prac_play: false,
            tape: crate::lofi::Tape::new(sr),
            pad_arp: [false; 128],
            strum_q: Vec::new(),
            bounce: None,
            bass: crate::bass::Bass::new(sr),
            bassl: vec![0.0; mb],
            bassr: vec![0.0; mb],
            sc_duck: 0.0,
            dfilt: [[0.0; 2]; 2],
            dfilt_s: 0.5,
            lp_evs: Vec::with_capacity(LOOP_CAP),
            lp_sorted: 0,
            lp_state: lstate::EMPTY,
            lp_len: 0,
            lp_pos: 0,
            lp_elapsed: 0,
            lp_pass: 0,
            lp_cursor: 0,
            lp_active: [[false; 128]; 16],
            song: None,
            song_cursor: 0,
            song_pos: 0.0,
            song_playing: false,
            wait_keys: [false; 128],
            own_held: [false; 128],
            waiting: false,
            wait_done_t: -1.0,
            enc_last: [64; 128],
            breath_lock: 0,
            orn_pend: Vec::new(),
            clock: 0,
            wind_was: false,
            pipe_breath: 1.0,
            pipe_gate: 1.0,
            bag: 1.0,
            gate_cc_sent: 255,
            drones: [DroneVoice::default(); 13],
            dloop: None,
            dplay: Default::default(),
            regset: None,
            regplay: Default::default(),
            ch: ChanterVoice::default(),
            noise: 0x9e37_79b9,
            chanter: -1,
            pipe_held: [0; 16],
            regs: Default::default(),
            reg_rows_midi: [0; 5],
            reg_of_key: [-1; 128],
            pipe_n: 0,
            lim_g: 1.0,
            acc_vis: [-1; 320],
            auto: AutoBass::default(),
            lim_buf: vec![[0.0; 2]; lim_lookahead(sr) + 1],
            lim_req: vec![1.0; lim_lookahead(sr) + 1],
            lim_pos: 0,
            lim_hold: 0,
            hp: [[0.0; 4]; 2],
            chord_of: [[-1; 4]; 128],
            mpe_ch: [0; 128],
            mpe_next: 1,
            mpe_told: false,
            key_tune: None,
            mpe_key: [-1; 16],
            mpe_in: [(0.0, 0.5, 0.5); 16],
            sf_wide: false,
            rpn: (127, 127),
        }
    }

    /// Called before the stream starts (never on the audio thread).
    pub fn set_sample_rate(&mut self, sr: f32) {
        if (sr - self.sr).abs() < 1.0 {
            return;
        }
        self.sr = sr;
        self.trk.set_sr(sr);
        self.tape = crate::lofi::Tape::new(sr);
        let dlen = (sr as usize) * 4;
        self.dl = vec![0.0; dlen];
        self.dr = vec![0.0; dlen];
        self.dpos = 0;
        self.verb = crate::native::Reverb::new(sr);
        self.p.sample_rate.store(sr as u32, Relaxed);
        // native instruments run at the card's rate
        let (mi, li) = (self.main_inst.clone(), self.layer_inst.clone());
        self.native = std::array::from_fn(|_| None);
        if let Some(i) = mi {
            self.native[MAIN_CH as usize] = Some(crate::native::Native::new(&i, sr));
        }
        if let Some(i) = li {
            self.native[LAYER_CH as usize] = Some(crate::native::Native::new(&i, sr));
        }
        if let Some(i) = self.drum_inst.clone() {
            self.native[DRUM_CH as usize] = Some(crate::native::Native::new(&i, sr));
        }
    }

    fn vis(&self, key: u8, vel: u8, src: u8) {
        let _ = self.tx.try_send(UiEvt::Note { key, vel, src, pos: self.song_pos });
        if src == src::LIVE && self.p.midi_out.load(Relaxed) {
            if let Some(o) = &self.midi_out {
                // an expressive note goes out on its own channel (MPE)
                let ch = self.mpe_ch[key as usize & 127];
                let _ = o.try_send(if vel > 0 { [0x90 | ch, key, vel] } else { [0x80 | ch, key, 0] });
            }
        }
    }

    pub fn set_midi_out(&mut self, tx: Sender<[u8; 3]>) {
        self.midi_out = Some(tx);
    }

    /// The grid's next downbeat at or after `b` (b itself when there's no grid).
    fn next_bar(&self, b: f64) -> f64 {
        match self.grid {
            Some((o, bar)) if bar > 0.0 => o + ((b - o) / bar - 1e-9).ceil() * bar,
            _ => b,
        }
    }

    /// Start what was asked for: each joins the grid's next bar (they all start together).
    fn transport_go(&mut self, drums: bool, tracker: bool, looper: bool) {
        if drums {
            self.p.drums_on.store(true, Relaxed);
        }
        if tracker {
            self.trk.msg(crate::tracker::Msg::Play { order: 0, row: 0, one: false });
        }
        if looper && self.lp_state == lstate::STOPPED {
            self.lp_button();
        }
    }

    fn samples_per_beat(&self) -> f64 {
        self.sr as f64 * 60.0 / self.p.bpm.get().clamp(20.0, 400.0) as f64
    }

    // ---------- raw synth helpers ----------
    /// The key-by-key tuning to the SoundFont's keyboard channels (Noodle's own sounds get
    /// theirs note by note, as each starts).
    fn apply_key_tune(&mut self) {
        let t = self.key_tune.as_deref().copied().unwrap_or([0.0; 128]);
        if let Some(s) = self.synths.as_mut() {
            for ch in [MAIN_CH, LAYER_CH] {
                s.main.set_key_tuning(ch, &t);
            }
        }
    }

    fn msg(&mut self, ch: i32, st: i32, d1: i32, d2: i32) {
        if let Some(n) = self.native.get_mut(ch as usize).and_then(|n| n.as_mut()) {
            n.midi(st, d1, d2);
            // a tuned key: the note bent to its pitch as it starts
            if let (Some(t), true, true) = (self.key_tune.as_deref(), st & 0xF0 == 0x90 && d2 > 0, ch == MAIN_CH || ch == LAYER_CH) {
                let off = t[(d1 & 127) as usize];
                if off != 0.0 {
                    n.expr(d1 as u8, off, 0.5, 0.5);
                }
            }
            return;
        }
        if let Some(s) = self.synths.as_mut() {
            if ch == DRUM_CH {
                s.drums.process_midi_message(ch, st, d1, d2);
            } else {
                s.main.process_midi_message(ch, st, d1, d2);
            }
        }
    }
    fn set_program(&mut self, ch: i32, bank: i32, prog: i32) {
        if let Some(n) = self.native.get_mut(ch as usize).and_then(|n| n.take()) {
            let mut n = n;
            n.all_off(true);
        }
        self.msg(ch, 0xB0, 0, bank.clamp(0, 127));
        self.msg(ch, 0xC0, prog, 0);
    }

    /// A SoundFont program, or a native instrument (sample library / chip) on this channel.
    fn assign(&mut self, ch: i32, bank: i32, prog: i32, inst: Option<Arc<crate::native::InstDef>>) {
        self.set_program(ch, bank.min(127), prog.min(127));
        if let Some(i) = inst {
            // silence the SoundFont voice on this channel and hand it over
            if let Some(s) = self.synths.as_mut() {
                s.main.process_midi_message(ch, 0xB0, 123, 0);
            }
            self.native[ch as usize] = Some(crate::native::Native::new(&i, self.sr));
        }
    }

    fn apply_all_state(&mut self) {
        let (mb, mp) = self.main_prog;
        let (lb, lpg) = self.layer_prog;
        let (mi, li) = (self.main_inst.clone(), self.layer_inst.clone());
        self.assign(MAIN_CH, mb, mp, mi);
        self.assign(LAYER_CH, lb, lpg, li);
        self.applied = [-1.0; 4];
        self.trim_applied = [-1.0; 2];
        self.applied_kit = -1;
        self.apply_params();
    }

    fn apply_params(&mut self) {
        let rv = self.p.reverb.get();
        let ch = self.p.chorus.get();
        if (rv - self.applied[0]).abs() > 0.004 {
            self.applied[0] = rv;
            // not the drums: the effects are the instrument's
            for c in (0..16).filter(|&c| c != DRUM_CH) {
                self.msg(c, 0xB0, 91, (rv * 127.0) as i32);
            }
        }
        if (ch - self.applied[1]).abs() > 0.004 {
            self.applied[1] = ch;
            // not the drums: the effects are the instrument's
            for c in (0..16).filter(|&c| c != DRUM_CH) {
                self.msg(c, 0xB0, 93, (ch * 127.0) as i32);
            }
        }
        // a stack blended with the mod wheel: equal-power crossfade between the two sounds
        let wheel = self.p.blend.load(Relaxed) == 2 && self.p.mode.load(Relaxed) == 1;
        let bx = if wheel { self.p.blend_x.get().clamp(0.0, 1.0) } else { -1.0 };
        let lv = self.p.layer_vol.get() * if wheel { (bx * std::f32::consts::FRAC_PI_2).sin() } else { 1.0 };
        // channel volume's gain goes with its square: a trim of g is √g on the controller
        let (mt, lt) = (self.p.main_trim.get(), self.p.layer_trim.get());
        if (lv - self.applied[2]).abs() > 0.004 || (lt - self.trim_applied[1]).abs() > 0.004 {
            self.applied[2] = lv;
            self.trim_applied[1] = lt;
            self.msg(LAYER_CH, 0xB0, 7, (lv * 127.0 * lt.sqrt()).min(127.0) as i32);
        }
        if (bx - self.blend_applied).abs() > 0.004 || (mt - self.trim_applied[0]).abs() > 0.004 {
            self.blend_applied = bx;
            self.trim_applied[0] = mt;
            let mv = if wheel { (bx * std::f32::consts::FRAC_PI_2).cos() } else { 1.0 };
            self.msg(MAIN_CH, 0xB0, 7, (mv * 100.0 * mt.sqrt()).min(127.0) as i32);
        }
        let dv = self.p.drum_vol.get();
        if (dv - self.applied[3]).abs() > 0.004 {
            self.applied[3] = dv;
            self.msg(DRUM_CH, 0xB0, 7, (dv * 127.0 * DRUM_TRIM) as i32);
        }
        let kit = self.p.drum_kit.load(Relaxed) as i32;
        if kit != self.applied_kit {
            self.applied_kit = kit;
            self.msg(DRUM_CH, 0xC0, kit, 0);
        }
    }

    // ---------- looper recording ----------
    fn lp_record(&mut self, ch: u8, st: u8, d1: u8, d2: u8) {
        if self.lp_state != lstate::REC && self.lp_state != lstate::DUB {
            return;
        }
        let (a, b) = PASS_CH[self.lp_pass];
        let tch = match ch as i32 {
            MAIN_CH => a,
            LAYER_CH => b,
            DRUM_CH => 9,
            _ => return,
        };
        let t = if self.lp_state == lstate::REC { self.lp_elapsed } else { self.lp_pos };
        if self.lp_evs.len() < LOOP_CAP {
            self.lp_evs.push(LoopEv { t, ch: tch, st, d1, d2, pass: self.lp_pass as u8 });
            if tch != 9 {
                if st == 0x90 && d2 > 0 {
                    self.lp_active[tch as usize][d1 as usize] = true;
                } else if st == 0x80 || st == 0x90 {
                    self.lp_active[tch as usize][d1 as usize] = false;
                }
            }
        }
    }

    // ---------- note routing (main / layer / split) ----------
    fn route(&mut self, key: u8, vel: u8, on: bool) {
        let mode = self.p.mode.load(Relaxed);
        let split = self.p.split.load(Relaxed);
        let mut chs: [i32; 2] = [-1, -1];
        if on {
            match mode {
                1 => chs = [MAIN_CH, LAYER_CH],
                2 => chs[0] = if key < split { LAYER_CH } else { MAIN_CH },
                _ => chs[0] = MAIN_CH,
            }
        } else {
            // note-off goes everywhere it could have gone (mode may have changed while held)
            chs = [MAIN_CH, LAYER_CH];
        }
        // a stack blended by velocity: soft notes sound the first sound, hard ones the second,
        // and in between both, each played as softly as its share
        let by_vel = on && mode == 1 && self.p.blend.load(Relaxed) == 1;
        let x = ((vel as f32 - 40.0) / 65.0).clamp(0.0, 1.0);
        let x = x * x * (3.0 - 2.0 * x);
        for ch in chs {
            if ch < 0 {
                continue;
            }
            if by_vel {
                let w = if ch == MAIN_CH { (x * std::f32::consts::FRAC_PI_2).cos() } else { (x * std::f32::consts::FRAC_PI_2).sin() };
                if w < 0.12 {
                    continue;
                }
                let v = ((vel as f32 * w.sqrt()).round() as i32).clamp(1, 127);
                self.msg(ch, 0x90, key as i32, v);
                self.lp_record(ch as u8, 0x90, key, v as u8);
                continue;
            }
            if on {
                self.msg(ch, 0x90, key as i32, vel as i32);
            } else {
                self.msg(ch, 0x80, key as i32, 0);
            }
            self.lp_record(ch as u8, if on { 0x90 } else { 0x80 }, key, if on { vel } else { 0 });
        }
    }

    fn snap(&self, k: i32) -> i32 {
        let mask = self.p.scale_mask.load(Relaxed);
        if !self.p.scale_snap.load(Relaxed) || mask == 0 {
            return k;
        }
        for d in 0..12 {
            for c in [k - d, k + d] {
                if (0..128).contains(&c) && bit(mask, (c % 12) as usize) {
                    return c;
                }
            }
        }
        k
    }

    fn live_on(&mut self, k: u8, vel: u8) {
        if self.sounded_for[k as usize] >= 0 {
            self.live_off(k);
        }
        self.raw_held[k as usize] = true;
        if self.waiting && self.wait_keys[k as usize] {
            self.wait_keys[k as usize] = false;
            if !self.wait_keys.iter().any(|x| *x) {
                self.waiting = false;
            }
        }
        let t = (k as i32 + self.p.transpose.load(Relaxed)).clamp(0, 127);
        let s = self.snap(t) as u8;
        if s < self.p.range_lo.load(Relaxed) || s > self.p.range_hi.load(Relaxed) {
            self.sounded_for[k as usize] = -1;
            let _ = self.tx.try_send(UiEvt::OutOfRange(s));
            return;
        }
        self.sounded_for[k as usize] = s as i16;
        self.vis(s, vel, src::LIVE);
        if self.p.pipe_mode.load(Relaxed) {
            self.to_arp[k as usize] = false;
            if let Some(row) = self.reg_row_for(s) {
                self.reg_of_key[k as usize] = row as i8;
                self.reg_rows_midi[row] = self.reg_rows_midi[row].saturating_add(1);
                return;
            }
            self.pipe_on(s);
            return;
        }
        if let Some(pad) = self.pad_for(s) {
            // a chord pad: its chord, to the arpeggiator if it's on
            let mut slot = [-1i16; 4];
            let arp = self.p.arp_on.load(Relaxed);
            self.to_arp[k as usize] = false;
            self.pad_arp[k as usize] = arp;
            let strum = self.p.pads_strum.load(Relaxed) as u64;
            let mut order = 0u64;
            for i in 0..4 {
                let n = self.p.pad_notes[pad][i].load(Relaxed);
                if n < 128 {
                    slot[i] = n as i16;
                    if arp {
                        self.arp_add(n, vel);
                    } else if strum > 0 && order > 0 {
                        // broken chord: each next note a moment later, rolling up
                        let due = self.clock + order * strum * self.sr as u64 / 1000;
                        self.strum_q.push((due, n, vel));
                    } else {
                        self.route(n, vel, true);
                    }
                    order += 1;
                    self.vis(n, vel, src::ARP);
                }
            }
            self.chord_of[k as usize] = slot;
            let _ = self.tx.try_send(UiEvt::ChordPad(pad as u8, true));
            return;
        }
        if self.p.chord_on.load(Relaxed) && !self.p.arp_on.load(Relaxed) {
            self.to_arp[k as usize] = false;
            let notes = crate::pipes::chord_for(s, self.p.scale_mask.load(Relaxed), self.p.chord_kind.load(Relaxed));
            let oct = self.p.harm_octaves.load(Relaxed);
            let mut slot = [-1i16; 4];
            for (i, n) in notes.iter().take(4).enumerate() {
                slot[i] = *n as i16;
                // reed stops: bass (-8va), male (8'), female (+8va)
                for (bit, shift) in [(1u8, -12i32), (2, 0), (4, 12)] {
                    if oct & bit != 0 || (oct == 0 && shift == 0) {
                        let m = *n as i32 + shift;
                        if (0..128).contains(&m) {
                            self.route(m as u8, vel, true);
                        }
                    }
                }
                if *n != s {
                    self.vis(*n, vel, src::ARP);
                }
            }
            self.chord_of[k as usize] = slot;
            return;
        }
        if self.p.arp_on.load(Relaxed) {
            self.to_arp[k as usize] = true;
            self.arp_add(s, vel);
        } else {
            self.to_arp[k as usize] = false;
            self.route(s, vel, true);
        }
    }

    /// Keys below the chanter's bottom note strike regulator rows by letter:
    /// C → C/A/C, B → G chord, A → D chord, G → G/D, F♯ or F → the tenor F♯.
    fn reg_row_for(&self, s: u8) -> Option<usize> {
        if !self.p.regs_on.load(Relaxed) || !self.p.regs_keys.load(Relaxed) {
            return None;
        }
        let tonic = self.p.pipe_tonic.load(Relaxed) as i32;
        let rel = s as i32 - tonic;
        if rel >= 0 {
            return None;
        }
        match rel.rem_euclid(12) {
            10 => Some(0), // C on a D set
            9 => Some(1),
            7 => Some(2),
            5 => Some(3),
            4 | 3 => Some(4),
            _ => None,
        }
    }

    /// The chord pad a key plays, if pads are on and it's one of the zone's eight white keys.
    fn pad_for(&self, key: u8) -> Option<usize> {
        if !self.p.pads_on.load(Relaxed) {
            return None;
        }
        self.pad_of_key(key)
    }

    fn pad_of_key(&self, key: u8) -> Option<usize> {
        let lo = self.p.pads_zone.load(Relaxed);
        if key < lo || key > lo + 12 {
            return None;
        }
        [0u8, 2, 4, 5, 7, 9, 11, 12].iter().position(|w| lo + w == key)
    }

    fn live_off(&mut self, k: u8) {
        self.raw_held[k as usize] = false;
        let r = self.reg_of_key[k as usize];
        if r >= 0 {
            self.reg_of_key[k as usize] = -1;
            self.reg_rows_midi[r as usize] = self.reg_rows_midi[r as usize].saturating_sub(1);
            self.sounded_for[k as usize] = -1;
            self.vis(k, 0, src::LIVE);
            return;
        }
        let s = self.sounded_for[k as usize];
        if s < 0 {
            return;
        }
        self.sounded_for[k as usize] = -1;
        let s = s as u8;
        self.vis(s, 0, src::LIVE);
        if self.chord_of[k as usize][0] >= 0 && self.pad_of_key(s).is_some() {
            // a chord pad let go
            let slot = self.chord_of[k as usize];
            self.chord_of[k as usize] = [-1; 4];
            for n in slot.iter().filter(|n| **n >= 0) {
                // a rolled note that hadn't sounded yet: never starts
                self.strum_q.retain(|q| q.1 != *n as u8);
                if self.pad_arp[k as usize] {
                    self.arp_remove(*n as u8);
                } else {
                    self.route(*n as u8, 0, false);
                }
                self.vis(*n as u8, 0, src::ARP);
            }
            self.pad_arp[k as usize] = false;
            if let Some(pad) = self.pad_of_key(s) {
                let _ = self.tx.try_send(UiEvt::ChordPad(pad as u8, false));
            }
            return;
        }
        if self.chord_of[k as usize][0] >= 0 {
            let slot = self.chord_of[k as usize];
            self.chord_of[k as usize] = [-1; 4];
            for n in slot {
                if n >= 0 {
                    for shift in [-12i32, 0, 12] {
                        let m = n as i32 + shift;
                        if (0..128).contains(&m) {
                            self.route(m as u8, 0, false);
                        }
                    }
                    if n as u8 != s {
                        self.vis(n as u8, 0, src::ARP);
                    }
                }
            }
            return;
        }
        if self.chanter >= 0 || self.pipe_n > 0 {
            if self.p.pipe_mode.load(Relaxed) || self.pipe_held[..self.pipe_n].contains(&s) {
                self.pipe_off(s);
                return;
            }
        }
        if self.to_arp[k as usize] {
            self.arp_remove(s);
        } else {
            self.route(s, 0, false);
        }
    }

    fn acc_player(&mut self) -> Option<&mut crate::reed::Accordion> {
        match self.native[ACC_CH as usize].as_mut() {
            Some(crate::native::Native::Reed(a)) => Some(a),
            _ => None,
        }
    }

    fn acc(&mut self, m: AccMsg) {
        match m {
            AccMsg::Setup(None) => {
                for i in 0..self.acc_vis.len() {
                    if self.acc_vis[i] >= 0 {
                        self.vis(self.acc_vis[i] as u8, 0, src::LIVE);
                        self.acc_vis[i] = -1;
                    }
                }
                self.p.acc_on.store(false, Relaxed);
                self.native[ACC_CH as usize] = None;
            }
            AccMsg::Setup(Some((reg, bass, tuning, smp))) => {
                self.native[ACC_CH as usize] = Some(crate::native::Native::new(&crate::native::InstDef::Reed(reg, bass, tuning, smp), self.sr));
                self.p.acc_on.store(true, Relaxed);
            }
            AccMsg::Register(r) => {
                if let Some(a) = self.acc_player() {
                    a.set_register(r);
                }
            }
            AccMsg::Treble { id, note, on } => {
                // the waterfall ends the note that button actually started, whatever the
                // bellows did in between
                let slot = (id as usize).min(319);
                let old = self.acc_vis[slot];
                if old >= 0 {
                    self.vis(old as u8, 0, src::LIVE);
                }
                self.acc_vis[slot] = if on { note as i16 } else { -1 };
                if on {
                    self.vis(note, 100, src::LIVE);
                }
                if let Some(a) = self.acc_player() {
                    if on {
                        a.treble_on(id, note);
                    } else {
                        a.off(id);
                    }
                }
            }
            AccMsg::Auto { style, latch } => {
                self.auto_stop();
                self.auto.style = style;
                self.auto.latch = latch;
            }
            AccMsg::Bass { id, notes, n, chord, on } if self.auto.style > 0 => {
                // automatic basses: the button chooses the harmony, the pattern plays it
                let au = &mut self.auto;
                if on {
                    let fresh = au.bass.is_none() && au.chord.is_none() || au.latch && au.held.is_empty();
                    if au.latch && au.held.is_empty() {
                        // one touch: a new press replaces what was latched
                        au.bass = None;
                        au.chord = None;
                    }
                    if chord {
                        au.chord = Some((notes, n));
                    } else if n > 0 {
                        au.bass = Some(notes[0]);
                    }
                    au.held.push(id);
                    if fresh {
                        au.next = self.clock;
                        au.step = 0;
                    }
                } else {
                    au.held.retain(|h| *h != id);
                    if !au.latch && au.held.is_empty() {
                        self.auto_stop();
                    }
                }
            }
            AccMsg::Bass { id, notes, n, chord, on } => {
                if let Some(a) = self.acc_player() {
                    if on {
                        a.bass_on(id, &notes[..n as usize], chord);
                    } else {
                        a.off(id);
                    }
                }
            }
            AccMsg::Bellows(push) => {
                if let Some(a) = self.acc_player() {
                    a.bellows(push);
                }
            }
        }
    }

    /// Automatic basses: silence and forget the harmony (the style stays).
    fn auto_stop(&mut self) {
        let off: Vec<u16> = self.auto.off.drain(..).map(|o| o.1).collect();
        if let Some(a) = self.acc_player() {
            for id in off {
                a.off(id);
            }
        }
        self.auto.bass = None;
        self.auto.chord = None;
        self.auto.held.clear();
    }

    /// Automatic basses: play the steps that fall in this block (eighth notes at the tempo).
    fn auto_tick(&mut self, n: usize) {
        if self.auto.style == 0 || (self.auto.bass.is_none() && self.auto.chord.is_none()) {
            return;
        }
        let end = self.clock + n as u64;
        // notes whose time is up
        let due: Vec<u16> = self.auto.off.iter().filter(|o| o.0 < end).map(|o| o.1).collect();
        self.auto.off.retain(|o| o.0 >= end);
        if let Some(a) = self.acc_player() {
            for id in due {
                a.off(id);
            }
        }
        let bpm = self.p.bpm.get().clamp(30.0, 300.0);
        let step_len = (self.sr * 60.0 / bpm / 2.0) as u64;
        let pat = AUTO_STYLES[(self.auto.style as usize - 1).min(AUTO_STYLES.len() - 1)].1.as_bytes();
        while self.auto.next < end {
            let at = self.auto.next;
            let c = pat[self.auto.step % pat.len()];
            self.auto.step += 1;
            self.auto.next += step_len.max(1);
            // the harmony: the bass button's note (or the chord's root), and the chord's notes (or
            // a major chord on the bass)
            let root = self.auto.bass.or(self.auto.chord.map(|c| c.0[0])).unwrap_or(48);
            let bass = 36 + root % 12;
            let alt = { let a = bass + 7; if a > 47 { a - 12 } else { a } };
            let chord: Vec<u8> = match self.auto.chord {
                Some((ns, k)) => ns[..k.max(1) as usize].to_vec(),
                None => vec![48 + root % 12, 48 + (root + 4) % 12, 48 + (root + 7) % 12],
            };
            let (id, notes, is_chord, gate) = match c {
                b'B' => (900u16, vec![bass], false, 0.85),
                b'A' => (900, vec![alt], false, 0.85),
                b'C' => (901, chord, true, 0.5),
                _ => continue,
            };
            if let Some(a) = self.acc_player() {
                a.off(id);
                a.bass_on(id, &notes, is_chord);
            }
            self.auto.off.retain(|o| o.1 != id);
            self.auto.off.push((at + (step_len as f32 * gate) as u64, id));
        }
    }

    /// An expressive note on or off: sounds like a keyboard note; on MIDI out it takes a channel
    /// of its own, with its bend, timbre and pressure reset first.
    fn expr_note(&mut self, key: u8, vel: u8) {
        let k = key as usize & 127;
        if vel > 0 {
            if self.p.midi_out.load(Relaxed) {
                if let Some(o) = &self.midi_out {
                    if !self.mpe_told {
                        // MPE configuration: a lower zone on channel 1 with 8 member channels
                        for m in [[0xB0, 101, 0], [0xB0, 100, 6], [0xB0, 6, 8]] {
                            let _ = o.try_send(m);
                        }
                        self.mpe_told = true;
                    }
                    let ch = self.mpe_next;
                    self.mpe_next = self.mpe_next % 8 + 1;
                    self.mpe_ch[k] = ch;
                    for m in [[0xE0 | ch, 0, 64], [0xB0 | ch, 74, 64], [0xD0 | ch, 0, 0]] {
                        let _ = o.try_send(m);
                    }
                }
            }
            self.handle_midi([0x90, key, vel]);
        } else {
            self.handle_midi([0x80, key, 0]);
            self.mpe_ch[k] = 0;
            if self.sf_wide && self.mpe_ch.iter().all(|c| *c == 0) {
                // the last expressive note is up: the SoundFont's wheel back to normal
                self.sf_bend_range(2);
                self.msg(MAIN_CH, 0xE0, 0, 64);
                self.sf_wide = false;
            }
        }
    }

    /// A sounding note's expression, to the sound (each note its own on Noodle's synths and
    /// recorded instruments; the SoundFont can only bend everything together) and, when it came
    /// from here, out as MPE.
    fn expr(&mut self, key: u8, bend: f32, timbre: f32, press: f32, out: bool) {
        let mut native = false;
        for ch in [MAIN_CH, LAYER_CH] {
            if let Some(n) = self.native.get_mut(ch as usize).and_then(|n| n.as_mut()) {
                n.expr(key, bend, timbre, press);
                native |= ch == MAIN_CH;
            }
        }
        if !native {
            if !self.sf_wide {
                self.sf_bend_range(24);
                self.sf_wide = true;
            }
            let v = (8192.0 + bend.clamp(-24.0, 24.0) / 24.0 * 8191.0) as i32;
            self.msg(MAIN_CH, 0xE0, v & 127, v >> 7);
            self.msg(MAIN_CH, 0xB0, 11, (40.0 + press.clamp(0.0, 1.0) * 87.0) as i32);
        }
        if out && self.p.midi_out.load(Relaxed) {
            let ch = self.mpe_ch[key as usize & 127];
            if let (Some(o), true) = (&self.midi_out, ch > 0) {
                // MPE's per-note bend range is ±48 semitones
                let v = (8192.0 + bend.clamp(-48.0, 48.0) / 48.0 * 8191.0) as i32;
                let _ = o.try_send([0xE0 | ch, (v & 127) as u8, (v >> 7) as u8]);
                let _ = o.try_send([0xB0 | ch, 74, (timbre.clamp(0.0, 1.0) * 127.0) as u8]);
                let _ = o.try_send([0xD0 | ch, (press.clamp(0.0, 1.0) * 127.0) as u8, 0]);
            }
        }
    }

    /// The SoundFont main channel's pitch-wheel range, in semitones (RPN 0).
    fn sf_bend_range(&mut self, semis: i32) {
        for (c, v) in [(101, 0), (100, 0), (6, semis), (38, 0), (101, 127), (100, 127)] {
            self.msg(MAIN_CH, 0xB0, c, v);
        }
    }

    fn handle_midi(&mut self, m: [u8; 3]) {
        let st = m[0] & 0xF0;
        let ch = m[0] & 0x0F;
        // an MPE controller (a Seaboard, or Noodle on a phone): each note on a channel of its own,
        // its bend, slide (CC74) and pressure its own
        // (an MPE configuration message, RPN 6 on channel 1, switches this on by itself)
        if st == 0xB0 && ch == 0 {
            match m[1] {
                101 => self.rpn.0 = m[2],
                100 => self.rpn.1 = m[2],
                6 if self.rpn == (0, 6) => self.p.mpe_in.store(m[2] > 0, Relaxed),
                _ => {}
            }
        }
        if self.p.mpe_in.load(Relaxed) && ch != 0 {
            let c = ch as usize;
            match st {
                0x90 if m[2] > 0 => {
                    self.mpe_key[c] = m[1] as i16;
                    self.mpe_in[c] = (0.0, 0.5, 0.5);
                }
                0x80 | 0x90 => {
                    if self.mpe_key[c] == m[1] as i16 {
                        self.mpe_key[c] = -1;
                    }
                }
                0xE0 | 0xB0 | 0xD0 => {
                    let e = &mut self.mpe_in[c];
                    match st {
                        0xE0 => e.0 = ((((m[2] as i32) << 7) | m[1] as i32) - 8192) as f32 / 8192.0 * 48.0,
                        0xB0 if m[1] == 74 => e.1 = m[2] as f32 / 127.0,
                        0xD0 => e.2 = m[1] as f32 / 127.0,
                        _ => return self.handle_midi([m[0] & 0xF0, m[1], m[2]]),
                    }
                    let (b, tm, pr) = *e;
                    if self.mpe_key[c] >= 0 {
                        self.expr(self.mpe_key[c] as u8, b, tm, pr, false);
                    }
                    return;
                }
                _ => {}
            }
            // the note itself plays like any keyboard's
            return self.handle_midi([m[0] & 0xF0, m[1], m[2]]);
        }
        // pedals, wheels and bends go out with the notes (MIDI out)
        if (st == 0xE0 || (st == 0xB0 && matches!(m[1], 1 | 7 | 11 | 64 | 66 | 67))) && self.p.midi_out.load(Relaxed) {
            if let Some(o) = &self.midi_out {
                let _ = o.try_send(m);
            }
        }
        if ch == 9 && (st == 0x90 || st == 0x80) && self.p.regs_pads.load(Relaxed) && self.p.regs_on.load(Relaxed) && (36..=40).contains(&m[1]) {
            // the first five pads strike the regulator rows, as the wrist would: C, B (G chord),
            // A (D chord), G/D, F♯
            let row = (m[1] - 36) as usize;
            let on = st == 0x90 && m[2] > 0;
            let _ = self.tx.try_send(UiEvt::Pad { note: m[1], vel: if on { m[2] } else { 0 } });
            if on {
                self.reg_rows_midi[row] = self.reg_rows_midi[row].saturating_add(1);
            } else {
                self.reg_rows_midi[row] = self.reg_rows_midi[row].saturating_sub(1);
            }
            return;
        }
        if ch == 9 && (st == 0x90 || st == 0x80) {
            // drum pads on channel 10 play the drum kit
            let on = st == 0x90 && m[2] > 0;
            let _ = self.tx.try_send(UiEvt::Pad { note: m[1], vel: if on { m[2] } else { 0 } });
            if on {
                self.msg(DRUM_CH, 0x90, m[1] as i32, m[2] as i32);
                if let Some(row) = crate::tr::row_of(m[1]) {
                    self.drum_rec_hit(row, m[2]);
                }
            } else {
                self.msg(DRUM_CH, 0x80, m[1] as i32, 0);
            }
            self.lp_record(9, if on { 0x90 } else { 0x80 }, m[1], m[2]);
            return;
        }
        if self.p.wind_on.load(Relaxed) && st == 0xB0 {
            let c = m[1] & 0x7F;
            let bite = self.p.wind_bite_cc.load(Relaxed);
            if bite != 0 && c == bite {
                // bite → vibrato: the mod wheel, scaled by depth
                let v = m[2] as f32 / 127.0;
                self.p.wind_bite_val.set(v);
                let _ = self.tx.try_send(UiEvt::Cc { cc: c, val: m[2] });
                let d = (v * self.p.wind_bite_depth.get().clamp(0.0, 1.0) * 127.0) as i32;
                for ch in [MAIN_CH, LAYER_CH] {
                    self.msg(ch, 0xB0, 1, d);
                }
                return;
            }
            for (cc, o) in [(self.p.wind_cut_cc.load(Relaxed), 1u8), (self.p.wind_roll_cc.load(Relaxed), 2)] {
                if cc != 0 && c == cc {
                    let _ = self.tx.try_send(UiEvt::Cc { cc: c, val: m[2] });
                    if m[2] >= 64 {
                        self.p.wind_armed.store(o, Relaxed);
                    }
                    return;
                }
            }
        }
        if self.p.wind_on.load(Relaxed) && st == 0x90 && m[2] > 0 {
            let armed = self.p.wind_armed.swap(0, Relaxed);
            if armed != 0 {
                self.wind_ornament(m[1] & 0x7F, m[2], armed);
                return;
            }
        }
        if !self.orn_pend.is_empty() && (st == 0x80 || st == 0x90 && m[2] == 0) {
            // let go during an ornament: it stops with the note
            let k = m[1] & 0x7F;
            let mut sounding: Vec<u8> = Vec::new();
            self.orn_pend.retain(|e| {
                if e.1 == k {
                    if e.2 == 0 {
                        sounding.push(e.3);
                    }
                    false
                } else {
                    true
                }
            });
            for g in sounding {
                if g != k {
                    self.live_off(g);
                }
            }
        }
        if self.p.wind_on.load(Relaxed) {
            let id = match st {
                0xB0 if matches!(m[1], 2 | 7 | 11) => m[1],
                0xD0 | 0xA0 => 200,
                _ => 0,
            };
            if id != 0 {
                let val = if st == 0xD0 { m[1] } else { m[2] };
                let want = self.p.breath_src.load(Relaxed);
                let accept = if want == 0 {
                    // lock onto the first breath-type message we see (EWIs can send several at once)
                    if self.breath_lock == 0 {
                        self.breath_lock = id;
                        self.p.breath_locked.store(id, Relaxed);
                    }
                    self.breath_lock == id
                } else {
                    want == id
                };
                if st == 0xB0 {
                    let _ = self.tx.try_send(UiEvt::Cc { cc: m[1], val });
                }
                if accept {
                    self.breath(val);
                }
                return;
            }
        }
        if st == 0xB0 && ch != 9 && self.p.learn.load(Relaxed) && !matches!(m[1], 64 | 120..=127) {
            // MIDI learn: the first knob that moves (not the sustain pedal) is the answer
            self.p.learn.store(false, Relaxed);
            let _ = self.tx.try_send(UiEvt::Learned(m[1] & 0x7F));
            return;
        }
        if st == 0xB0 && ch != 9 {
            // mapped controller knobs work in every mode (accordion included)
            let t = self.p.cc_map[(m[1] & 0x7F) as usize].load(Relaxed);
            if t != target::NONE {
                let _ = self.tx.try_send(UiEvt::Cc { cc: m[1] & 0x7F, val: m[2] });
                self.apply_target(t, m[1] & 0x7F, m[2]);
                return;
            }
        }
        if self.p.acc_on.load(Relaxed) && matches!(st, 0x80 | 0x90 | 0xB0) {
            let k = m[1] & 0x7F;
            match st {
                0x90 if m[2] > 0 => {
                    self.vis(k, m[2], src::LIVE);
                    if let Some(a) = self.acc_player() {
                        a.treble_on(1000 + k as u16, k);
                    }
                }
                0x90 | 0x80 => {
                    self.vis(k, 0, src::LIVE);
                    if let Some(a) = self.acc_player() {
                        a.off(1000 + k as u16);
                    }
                }
                _ => {
                    let _ = self.tx.try_send(UiEvt::Cc { cc: k, val: m[2] });
                    if matches!(k, 7 | 11 | 2) {
                        if let Some(a) = self.acc_player() {
                            a.pressure(m[2]);
                        }
                    }
                }
            }
            return;
        }
        match st {
            0x90 if m[2] > 0 => self.live_on(m[1] & 0x7F, m[2]),
            0x90 | 0x80 => self.live_off(m[1] & 0x7F),
            0xB0 => {
                let cc = m[1];
                let _ = self.tx.try_send(UiEvt::Cc { cc, val: m[2] });
                let t = self.p.cc_map[(cc & 0x7F) as usize].load(Relaxed);
                if t != target::NONE {
                    self.apply_target(t, cc, m[2]);
                    return; // mapped controls don't leak into the synth
                }
                if cc == 0 || cc == 32 {
                    return; // bank select handled by the browser
                }
                if cc == 123 || cc == 120 {
                    self.panic();
                    return;
                }
                if cc == 1 && self.p.blend.load(Relaxed) == 2 && self.p.mode.load(Relaxed) == 1 {
                    // the mod wheel is blending the stack, not adding vibrato
                    self.p.blend_x.set(m[2] as f32 / 127.0);
                    return;
                }
                for c in [MAIN_CH, LAYER_CH] {
                    self.msg(c, 0xB0, cc as i32, m[2] as i32);
                    self.lp_record(c as u8, 0xB0, cc, m[2]);
                }
            }
            0xE0 | 0xD0 | 0xA0 => {
                if st == 0xE0 {
                    let v = ((m[2] as i16) << 7 | m[1] as i16) - 8192;
                    let _ = self.tx.try_send(UiEvt::Bend(v));
                }
                for c in [MAIN_CH, LAYER_CH] {
                    self.msg(c, st as i32, m[1] as i32, m[2] as i32);
                    self.lp_record(c as u8, st, m[1], m[2]);
                }
            }
            0xC0 => {
                let bank = self.main_prog.0.min(127);
                self.main_prog = (bank, m[1] as i32);
                self.main_inst = None;
                self.set_program(MAIN_CH, bank, m[1] as i32);
                let _ = self.tx.try_send(UiEvt::Program { bank, prog: m[1] as i32 });
            }
            _ => {}
        }
    }

    /// A cut (a flick above, then the note) or a roll (cut, note, tap below, note) on `k`,
    /// asked for with a button on the wind controller. Grace notes a whole tone away.
    fn wind_ornament(&mut self, k: u8, vel: u8, kind: u8) {
        let sr = self.sr as f64;
        let ms = move |t: f64| (t * sr / 1000.0) as u64;
        let now = self.clock;
        let up = (k + 2).min(127);
        let down = k.saturating_sub(2);
        self.live_on(up, vel);
        let mut seq: Vec<(u64, u8, u8)> = vec![(ms(28.0), 0, up), (ms(28.0), vel, k)];
        if kind == 2 {
            seq.extend([(ms(150.0), 0, k), (ms(150.0), vel, down), (ms(178.0), 0, down), (ms(178.0), vel, k)]);
        }
        for (t, v, key) in seq {
            self.orn_pend.push((now + t, k, v, key));
        }
    }

    fn orn_tick(&mut self) {
        if self.orn_pend.is_empty() {
            return;
        }
        let now = self.clock;
        let due: Vec<(u64, u8, u8, u8)> = self.orn_pend.iter().filter(|e| e.0 <= now).copied().collect();
        self.orn_pend.retain(|e| e.0 > now);
        for (_, _, v, key) in due {
            if v == 0 {
                self.live_off(key);
            } else {
                self.live_on(key, v);
            }
        }
    }

    // ---------- bagpipe chanter: mono, legato, just intonation, never drops out ----------
    #[allow(dead_code)]
    fn chanter_bend(&mut self, key: u8) {
        let mut cents = self.p.pipe_tune.load(Relaxed) as f32;
        if self.p.pipe_just.load(Relaxed) {
            let rel = (key as i32 - self.p.pipe_tonic.load(Relaxed) as i32).rem_euclid(12) as usize;
            cents += crate::pipes::JUST_CENTS[rel];
        }
        // GM default bend range: ±2 semitones
        let v = (8192.0 + cents / 200.0 * 8192.0).clamp(0.0, 16383.0) as i32;
        self.msg(MAIN_CH, 0xE0, v & 0x7F, v >> 7);
        self.lp_record(MAIN_CH as u8, 0xE0, (v & 0x7F) as u8, (v >> 7) as u8);
    }

    fn pipe_on(&mut self, key: u8) {
        if !self.pipe_held[..self.pipe_n].contains(&key) && self.pipe_n < self.pipe_held.len() {
            self.pipe_held[self.pipe_n] = key;
            self.pipe_n += 1;
        }
        if self.p.pipe_rec.load(Relaxed) {
            // recorded chanter: new note on, then the old one off (no gap, no two at once)
            let old = self.chanter;
            if old != key as i16 {
                self.route(key, 100, true);
                if old >= 0 {
                    // a chanter changes note at once: the old one goes in ~8 ms, not its release
                    // time, so cuts and taps (grace notes of 25–40 ms) actually sound
                    for ch in [MAIN_CH, LAYER_CH] {
                        if let Some(n) = self.native.get_mut(ch as usize).and_then(|n| n.as_mut()) {
                            n.quick_off(old as u8, 0.008);
                        }
                    }
                    self.route(old as u8, 0, false);
                }
            }
            self.ch.target = 0.0;
            self.chanter = key as i16;
            return;
        }
        // pitch: just intonation against the drones + pipe tuning; the tone never re-attacks between notes
        let mut cents = key as f64 * 100.0 + self.p.pipe_tune.load(Relaxed) as f64;
        if self.p.pipe_just.load(Relaxed) {
            let rel = (key as i32 - self.p.pipe_tonic.load(Relaxed) as i32).rem_euclid(12) as usize;
            cents += crate::pipes::JUST_CENTS[rel] as f64;
        }
        if self.ch.gain < 0.02 {
            self.ch.cents = cents; // fresh start: no glide in
        }
        if self.p.pipe_closed.load(Relaxed) && self.ch.gain > 0.05 && self.ch.key != key {
            // the chanter closes between notes: a brief silence, then the new note
            self.ch.gap = (0.022 * self.sr) as u32;
        }
        self.ch.target_cents = cents;
        self.ch.target = 1.0;
        self.ch.key = key;
        self.chanter = key as i16;
    }

    fn pipe_off(&mut self, key: u8) {
        if let Some(i) = self.pipe_held[..self.pipe_n].iter().position(|k| *k == key) {
            for j in i..self.pipe_n - 1 {
                self.pipe_held[j] = self.pipe_held[j + 1];
            }
            self.pipe_n -= 1;
        }
        if self.pipe_n > 0 {
            // fall back to the finger still down (trills, cuts)
            let back = self.pipe_held[self.pipe_n - 1];
            if self.chanter != back as i16 {
                self.pipe_on(back); // already in the held list, so it isn't added twice
            }
            return;
        }
        // all fingers up: pipes keep sounding unless you're blowing a wind controller (then breath decides)
        let keep = self.p.pipe_continuous.load(Relaxed) && self.p.pipe_mode.load(Relaxed) && !self.p.wind_on.load(Relaxed);
        if !keep {
            self.chanter_stop();
        }
    }

    fn chanter_stop(&mut self) {
        if self.chanter >= 0 && self.p.pipe_rec.load(Relaxed) {
            self.route(self.chanter as u8, 0, false);
        }
        self.ch.target = 0.0;
        self.chanter = -1;
        self.pipe_n = 0;
    }

    /// The regulators: each a stopped pipe sounding its highest open key; keys up = silent at once.
    fn render_regs(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let on = self.p.regs_on.load(Relaxed) && self.p.pipe_mode.load(Relaxed);
        let tonic = self.p.pipe_tonic.load(Relaxed) as i32;
        let tune = self.p.pipe_tune.load(Relaxed) as f64;
        let just = self.p.pipe_just.load(Relaxed);
        let level = self.p.reg_level.get().clamp(0.0, 1.0) * crate::pipes::REGULATOR.level * 0.2 * self.bag_level();
        let sr = self.sr;
        let att = 1.0 - (-1.0 / (0.006 * sr)).exp();
        let rel = 1.0 - (-1.0 / (0.012 * sr)).exp();
        let xf_step = 1.0 / (0.004 * sr);
        let noise_amt = crate::pipes::REGULATOR.noise * 6.0;
        for r in 0..3 {
            // keys held: on screen, plus rows from the keyboard
            let mut bits = self.p.reg_keys[r].load(Relaxed);
            for (row, n) in self.reg_rows_midi.iter().enumerate() {
                let k = crate::pipes::REG_ROWS[row][r];
                if *n > 0 && k >= 0 {
                    bits |= 1 << k;
                }
            }
            let keys = crate::pipes::REGS[r].1;
            // the top key is nearest the reed: of several open, the highest sounds
            let sound = if on { (0..keys.len()).find(|i| bits & (1 << i) != 0) } else { None };
            if let Some(set) = self.regset.clone() {
                // recorded regulators: the sample for that key, repitched to the same tuning as the model
                let note = sound.and_then(|i| {
                    let key = (tonic + keys[i] as i32).clamp(0, 127) as u8;
                    let mut cents = key as f64 * 100.0 + tune;
                    if just {
                        cents += crate::pipes::JUST_CENTS[(key as i32 - tonic).rem_euclid(12) as usize] as f64;
                    }
                    // the recording is a D set: take the sample for the same key position
                    let rec_key = (62 + keys[i] as i32) as u8;
                    let idx = set.rows[r].iter().position(|x| x.0 == rec_key)?;
                    self.p.reg_sounding[r].store(key, Relaxed);
                    Some((idx, cents))
                });
                if note.is_none() {
                    self.p.reg_sounding[r].store(255, Relaxed);
                }
                // their own volume: about 6 dB under the chanter at the default (0.6), a little over it at full
                let rl = self.p.reg_level.get().clamp(0.0, 1.0);
                let lv = 0.7 * rl * rl * self.bag_level();
                let pan = [0.12f32, 0.0, -0.12][r];
                self.regplay[r].render(&set.rows[r], note, lv, pan, sr, out_l, out_r);
                continue;
            }
            let v = &mut self.regs[r];
            match sound {
                Some(i) => {
                    let key = (tonic + keys[i] as i32).clamp(0, 127) as u8;
                    let mut cents = key as f64 * 100.0 + tune;
                    if just {
                        cents += crate::pipes::JUST_CENTS[(key as i32 - tonic).rem_euclid(12) as usize] as f64;
                    }
                    if v.gain < 0.02 {
                        v.cents = cents;
                    }
                    v.target_cents = cents;
                    v.target = 1.0;
                    v.key = key;
                    self.p.reg_sounding[r].store(key, Relaxed);
                }
                None => {
                    v.target = 0.0;
                    self.p.reg_sounding[r].store(255, Relaxed);
                }
            }
            if v.gain < 1e-4 && v.target == 0.0 {
                continue;
            }
            let want = Some((crate::pipes::REG_VOICE as u8, v.key, false));
            if v.tab_for[v.cur] != want {
                let t = v.table(crate::pipes::REG_VOICE as u8, v.key, false, sr);
                if v.gain > 1e-3 {
                    v.old = v.cur;
                    v.xf = 1.0;
                }
                v.cur = t;
            }
            let (cur, old) = (v.cur, v.old);
            for i in 0..out_l.len() {
                v.gain += (v.target - v.gain) * if v.target > v.gain { att } else { rel };
                v.cents += (v.target_cents - v.cents) * 0.02;
                self.noise ^= self.noise << 13;
                self.noise ^= self.noise >> 17;
                self.noise ^= self.noise << 5;
                let wn = (self.noise as f32 / u32::MAX as f32) - 0.5;
                let f = 440.0 * 2f64.powf((v.cents - 6900.0) / 1200.0);
                v.phase += f / sr as f64;
                if v.phase >= 1.0 {
                    v.phase -= 1.0;
                }
                let pos = v.phase as f32 * CH_TAB as f32;
                let j = pos as usize;
                let fr = pos - j as f32;
                let rd = |t: &Vec<f32>| t[j] + (t[j + 1] - t[j]) * fr;
                let mut w = rd(&v.tabs[cur]);
                if v.xf > 0.0 {
                    w = w * (1.0 - v.xf) + rd(&v.tabs[old]) * v.xf;
                    v.xf = (v.xf - xf_step).max(0.0);
                }
                let y = (w + wn * noise_amt * (0.4 + 0.6 * w.abs())) * v.gain * level;
                // tenor a touch right, bass a touch left, as on the stock
                let pan = [0.12f32, 0.0, -0.12][r];
                out_l[i] += y * (1.0 - pan);
                out_r[i] += y * (1.0 + pan);
            }
        }
    }

    /// Synthesised chanter: a wavetable per note from the pipe's measured harmonic levels
    /// (pipes::CHANTERS), with slight reed jitter, reed noise and the bore's loudness curve.
    fn render_chanter(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        if self.ch.gain < 1e-4 && self.ch.target == 0.0 {
            return;
        }
        let vi = (self.p.chanter_voice.load(Relaxed) as usize).min(crate::pipes::CHANTERS.len() - 1);
        let v = crate::pipes::CHANTERS[vi];
        let level = self.p.chanter_level.get().clamp(0.0, 1.0) * v.level * 0.2 * self.pipe_gate;
        let sr = self.sr;
        let tonic = self.p.pipe_tonic.load(Relaxed) as i32;
        // the note's table (new note → crossfade from the last one, a few ms)
        let key = self.ch.key;
        let upper = v.harm_hi.is_some() && key as i32 >= tonic + 12;
        let want = Some((vi as u8, key, upper));
        if self.ch.tab_for[self.ch.cur] != want {
            let t = self.ch.table(vi as u8, key, upper, sr);
            if self.ch.gain > 1e-3 {
                self.ch.old = self.ch.cur;
                self.ch.xf = 1.0;
            }
            self.ch.cur = t;
        }
        // cylindrical chanters are loudest up the hand, conical ones at the bottom: ±2.5 dB an octave
        let rel = ((key as i32 - tonic) as f32 / 12.0).clamp(-1.0, 1.5);
        let slope_db = if v.cylindrical { 2.5 * rel } else { -2.5 * rel };
        let want_lvl = 10f32.powf(slope_db / 20.0);
        let att = 1.0 - (-1.0 / (0.004 * sr)).exp();
        let rel_c = 1.0 - (-1.0 / (0.05 * sr)).exp();
        let glide = 1.0 - (-1.0 / (0.0015 * sr as f64)).exp();
        let xf_step = 1.0 / (0.004 * sr);
        let gap_a = 1.0 - (-1.0 / (0.003 * sr)).exp();
        let jit_a = 1.0 - (-std::f32::consts::TAU * 6.0 / sr).exp();
        let ch = &mut self.ch;
        let (cur, old) = (ch.cur, ch.old);
        for i in 0..out_l.len() {
            if ch.gap > 0 {
                ch.gap -= 1;
                ch.gain += (0.0 - ch.gain) * gap_a;
            } else {
                ch.gain += (ch.target - ch.gain) * if ch.target > ch.gain { att } else { rel_c };
            }
            ch.cents += (ch.target_cents - ch.cents) * glide;
            ch.level_note += (want_lvl - ch.level_note) * 0.002;
            self.noise ^= self.noise << 13;
            self.noise ^= self.noise >> 17;
            self.noise ^= self.noise << 5;
            let wn = (self.noise as f32 / u32::MAX as f32) - 0.5;
            // reed jitter: a few cents of slow wander, a touch of amplitude shimmer
            ch.jit += (wn - ch.jit) * jit_a;
            ch.jit2 += (ch.jit - ch.jit2) * jit_a;
            let f = 440.0 * 2f64.powf((ch.cents + ch.jit2 as f64 * 40.0 - 6900.0) / 1200.0);
            ch.phase += f / sr as f64;
            if ch.phase >= 1.0 {
                ch.phase -= 1.0;
            }
            let pos = ch.phase as f32 * CH_TAB as f32;
            let j = pos as usize;
            let fr = pos - j as f32;
            let rd = |t: &Vec<f32>| t[j] + (t[j + 1] - t[j]) * fr;
            let mut w = rd(&ch.tabs[cur]);
            if ch.xf > 0.0 {
                w = w * (1.0 - ch.xf) + rd(&ch.tabs[old]) * ch.xf;
                ch.xf = (ch.xf - xf_step).max(0.0);
            }
            // reed noise rides on the waveform (it's chopped by the reed closing)
            let x = w * (1.0 + ch.jit2 * 0.15) + wn * v.noise * 6.0 * (0.4 + 0.6 * w.abs());
            let y = x * ch.gain * level * ch.level_note;
            out_l[i] += y;
            out_r[i] += y;
        }
    }

    /// Synthesised drones: band-limited buzzy reed tone, per-pipe brightness, strike-in growl.
    fn render_drones(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let on = self.p.drone_on.load(Relaxed);
        let level = self.p.drone_level.get().clamp(0.0, 1.0) * 0.16 * self.bag_level();
        let tone = self.p.drone_tone.load(Relaxed);
        let sr = self.sr as f64;
        let (cut, form, buzz, beat) = match tone {
            0 => (4200.0f32, 1250.0f32, 0.45f32, 0.0f64),
            1 => (2800.0, 1000.0, 0.35, 0.0),
            2 => (1700.0, 800.0, 0.2, 0.0),
            _ => (1900.0, 900.0, 0.25, 1.2), // reed: two slightly detuned reeds beating
        };
        let g_lp = (std::f32::consts::PI * cut / self.sr).tan();
        let a_lp = g_lp / (1.0 + g_lp);
        let g_bp = (std::f32::consts::PI * form / self.sr).tan();
        let k_bp = 1.0 / 3.0;
        let a1 = 1.0 / (1.0 + g_bp * (g_bp + k_bp));
        let attack = 1.0 - (-1.0 / (0.12 * self.sr)).exp();
        let release = 1.0 - (-1.0 / (0.35 * self.sr)).exp();
        if !self.p.pipe_mode.load(Relaxed) && self.ch.target > 0.0 {
            self.chanter_stop();
        }
        self.render_chanter(out_l, out_r);
        self.render_regs(out_l, out_r);
        if let Some(d) = self.dloop.clone() {
            let rc = self.p.drone_rec_cents.load(Relaxed);
            let on_rec = on && rc != i32::MIN;
            // recorded drones are as loud as they were blown; the slider trims them like the modelled ones
            // balanced against the recorded chanter: at the default slider (0.6) about 8 dB under it
            let lv = self.p.drone_level.get().clamp(0.0, 1.0) * 0.24 * self.bag_level();
            self.dplay.strike = self.p.drone_strike.load(Relaxed);
            self.dplay.render(&d, on_rec, if rc == i32::MIN { d.cents } else { rc as f64 }, lv, self.p.drone_bass.get(), self.sr, out_l, out_r);
        }
        for v in 0..13 {
            let c = self.p.drone_cents[v].load(Relaxed);
            let active = on && c != i32::MIN;
            let dv = &mut self.drones[v];
            if active && dv.cents != c {
                if dv.gain < 0.01 {
                    dv.glide = 60.0; // fresh strike-in: starts flat and growls up to pitch
                }
                dv.cents = c;
            }
            if !active && dv.gain < 1e-4 {
                continue;
            }
            let target = if active { 1.0 } else { 0.0 };
            let pan = 0.3 + 0.4 * ((v * 7) % 13) as f32 / 12.0;
            for i in 0..out_l.len() {
                dv.gain += (target - dv.gain) * if target > dv.gain { attack } else { release };
                dv.glide *= 0.99993;
                let cents = dv.cents as f64 - dv.glide as f64 + ((v % 4) as f64 - 1.5) * 0.8; // tiny detune between drones
                let f = 440.0 * 2f64.powf((cents - 6900.0) / 1200.0);
                let dt = f / sr;
                dv.phase += dt;
                if dv.phase >= 1.0 {
                    dv.phase -= 1.0;
                }
                let saw = 2.0 * dv.phase - 1.0 - polyblep(dv.phase, dt);
                // pulse for the reedy buzz
                let mut p2 = dv.phase + 0.3;
                if p2 >= 1.0 {
                    p2 -= 1.0;
                }
                let saw2 = 2.0 * p2 - 1.0 - polyblep(p2, dt);
                let mut x = (saw * (1.0 - buzz as f64) + (saw - saw2) * buzz as f64 * 0.5) as f32;
                if beat > 0.0 {
                    let dt2 = f * 2f64.powf(beat * 2.0 / 1200.0) / sr;
                    dv.phase2 += dt2;
                    if dv.phase2 >= 1.0 {
                        dv.phase2 -= 1.0;
                    }
                    x = 0.5 * x + 0.5 * (2.0 * dv.phase2 - 1.0 - polyblep(dv.phase2, dt2)) as f32;
                }
                // breath noise
                self.noise ^= self.noise << 13;
                self.noise ^= self.noise >> 17;
                self.noise ^= self.noise << 5;
                x += ((self.noise as f32 / u32::MAX as f32) - 0.5) * 0.02;
                // lowpass (bore) + formant (reed/body resonance)
                dv.lp[0] += a_lp * (x - dv.lp[0]);
                let lpv = dv.lp[0];
                let v3 = lpv - dv.bp[1];
                let v1 = a1 * dv.bp[0] + g_bp * a1 * v3;
                let v2 = dv.bp[1] + g_bp * v1;
                dv.bp[0] = 2.0 * v1 - dv.bp[0];
                dv.bp[1] = 2.0 * v2 - dv.bp[1];
                let y = (lpv * 0.7 + v1 * 0.9) * dv.gain * level;
                out_l[i] += y * (1.0 - pan) * 1.4;
                out_r[i] += y * pan * 1.4;
            }
        }
    }

    /// Breath → expression (CC11) on the playing channels, with a response curve.
    /// Bagpipes played from a wind controller. Breath works the bag, not a volume knob:
    /// - the chanter sounds once you blow past a light threshold and stops dead when you stop
    ///   (like the chanter going quiet on the knee), barely louder for blowing harder;
    /// - the bag keeps the drones and regulators going through breaths and runs dry after ~3 s
    ///   of silence, filling again in about half a second.
    fn pipe_bag(&mut self, n: usize) {
        let dt = n as f32 / self.sr;
        let on = self.p.wind_on.load(Relaxed) && self.p.pipe_mode.load(Relaxed);
        let (gate_t, y) = if on {
            let y = self.pipe_breath;
            let x = ((y - 0.05) / 0.09).clamp(0.0, 1.0);
            (x * x * (3.0 - 2.0 * x), y)
        } else {
            (1.0, 1.0)
        };
        let k = if gate_t > self.pipe_gate { dt / 0.006 } else { dt / 0.015 };
        self.pipe_gate += (gate_t - self.pipe_gate) * k.min(1.0);
        if on {
            self.bag = (self.bag + if gate_t > 0.5 { dt / 0.45 } else { -dt / 3.0 }).clamp(0.0, 1.0);
        } else {
            self.bag = 1.0;
        }
        // the recorded chanter (a sample instrument) is opened and shut through expression
        if self.p.pipe_rec.load(Relaxed) && on {
            let v = (self.pipe_gate * (112.0 + 15.0 * y)).round().clamp(0.0, 127.0) as u8;
            if v != self.gate_cc_sent {
                self.gate_cc_sent = v;
                self.msg(MAIN_CH, 0xB0, 11, v as i32);
            }
        } else if self.gate_cc_sent != 255 {
            self.gate_cc_sent = 255;
            self.msg(MAIN_CH, 0xB0, 11, 127);
        }
    }

    /// The bag's pressure as heard by drones and regulators (they sag as it empties).
    fn bag_level(&self) -> f32 {
        let x = (self.bag / 0.25).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    }

    fn breath(&mut self, val: u8) {
        let x = val as f32 / 127.0;
        let c = self.p.breath_curve.get().clamp(0.0, 1.0);
        let e = 2f32.powf((c - 0.5) * 3.0); // soft <1 … hard >1
        let y = x.powf(e);
        self.p.breath_val.set(y);
        if self.p.pipe_mode.load(Relaxed) {
            // bagpipes: breath fills the bag and opens the chanter; it isn't a volume swell
            self.pipe_breath = y;
            return;
        }
        let v = (y * 127.0).round() as u8;
        for ch in [MAIN_CH, LAYER_CH] {
            self.msg(ch, 0xB0, 11, v as i32);
            self.lp_record(ch as u8, 0xB0, 11, v);
        }
    }

    /// Relative encoders send small offsets around 64; absolute ones jump around.
    fn enc_dir(&mut self, cc: u8, val: u8) -> i8 {
        let d = if (56..=72).contains(&val) {
            (val as i16 - 64).signum() as i8
        } else {
            (val as i16 - self.enc_last[cc as usize] as i16).signum() as i8
        };
        self.enc_last[cc as usize] = val;
        d
    }

    fn apply_target(&mut self, t: u8, cc: u8, val: u8) {
        let v = val as f32 / 127.0;
        let p = &self.p;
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
            target::LIVE => {
                // a press (pedals send 127 down, 0 up): one step per press
                if val >= 64 {
                    let _ = self.tx.try_send(UiEvt::LiveNext);
                }
            }
            target::BROWSE | target::CATEGORY => {
                let d = self.enc_dir(cc, val);
                if d != 0 {
                    let _ = self.tx.try_send(if t == target::BROWSE { UiEvt::Browse(d) } else { UiEvt::Category(d) });
                }
            }
            x if (target::PAD0..target::PAD0 + DRUM_ROWS as u8).contains(&x) => {
                let row = (x - target::PAD0) as usize;
                if val > 0 {
                    self.msg(DRUM_CH, 0x90, DRUM_NOTES[row] as i32, val as i32);
                    self.lp_record(9, 0x90, DRUM_NOTES[row], val);
                    self.drum_rec_hit(row, val);
                }
                let _ = self.tx.try_send(UiEvt::Pad { note: 36 + row as u8, vel: val });
            }
            _ => {}
        }
    }

    /// After a bug in the middle of processing: every note off, so nothing is left hanging.
    pub fn recover(&mut self) {
        self.panic();
        self.arp_n = 0;
        self.arp_cur_n = 0;
        self.arp_phys = 0;
    }

    fn panic(&mut self) {
        for n in self.native.iter_mut().flatten() {
            n.all_off(true);
        }
        if let Some(s) = self.synths.as_mut() {
            s.main.note_off_all(true);
            s.song.note_off_all(true);
            s.drums.note_off_all(true);
            for c in 0..16 {
                s.main.process_midi_message(c, 0xB0, 64, 0);
            }
        }
        self.sounded_for = [-1; 128];
        self.raw_held = [false; 128];
        self.chanter = -1;
        self.pipe_n = 0;
        self.ch.target = 0.0;
        self.chord_of = [[-1; 4]; 128];
        self.arp_n = 0;
        self.arp_phys = 0;
        self.arp_cur_n = 0;
        self.arp_running = false;
        for s in [src::LIVE, src::ARP, src::LOOP] {
            let _ = self.tx.try_send(UiEvt::AllOff { src: s });
        }
    }

    // ---------- arpeggiator ----------
    fn arp_add(&mut self, key: u8, vel: u8) {
        let latch = self.p.arp_latch.load(Relaxed);
        if latch && self.arp_phys == 0 {
            self.arp_n = 0; // fresh chord replaces the latched one
        }
        self.arp_phys += 1;
        if self.arp_keys[..self.arp_n].iter().any(|(k, _)| *k == key) {
            return;
        }
        if self.arp_n < self.arp_keys.len() {
            let mut i = self.arp_n;
            while i > 0 && self.arp_keys[i - 1].0 > key {
                self.arp_keys[i] = self.arp_keys[i - 1];
                i -= 1;
            }
            self.arp_keys[i] = (key, vel);
            self.arp_n += 1;
        }
    }

    fn arp_remove(&mut self, key: u8) {
        self.arp_phys = self.arp_phys.saturating_sub(1);
        if self.p.arp_latch.load(Relaxed) {
            return;
        }
        if let Some(pos) = self.arp_keys[..self.arp_n].iter().position(|(k, _)| *k == key) {
            for i in pos..self.arp_n - 1 {
                self.arp_keys[i] = self.arp_keys[i + 1];
            }
            self.arp_n -= 1;
        }
    }

    /// The notes the arp walks: the held keys, or (with a scale picked) the mode's chord
    /// stacked on each held key, or a one-octave run up the mode from each held key.
    /// Sorted, no repeats. Without a scale the mode options fall back to the held keys.
    fn arp_pool(&self) -> ([(u8, u8); 64], usize) {
        let mut out = [(0u8, 0u8); 64];
        let mut n = 0;
        let mask = self.p.scale_mask.load(Relaxed);
        let how = self.p.arp_notes.load(Relaxed);
        let push = |k: i32, v: u8, out: &mut [(u8, u8); 64], n: &mut usize| {
            if !(0..128).contains(&k) || *n >= out.len() || out[..*n].iter().any(|x| x.0 == k as u8) {
                return;
            }
            out[*n] = (k as u8, v);
            *n += 1;
        };
        for &(k, v) in &self.arp_keys[..self.arp_n] {
            if mask == 0 || how == 0 {
                push(k as i32, v, &mut out, &mut n);
                continue;
            }
            let in_scale = |x: i32| mask & (1 << x.rem_euclid(12)) != 0;
            // a held key outside the mode counts as its nearest mode note below
            let mut root = k as i32;
            while !in_scale(root) && root > 0 {
                root -= 1;
            }
            if how == 1 {
                for c in crate::pipes::chord_for(root as u8, mask, self.p.chord_kind.load(Relaxed).min(1)) {
                    push(c as i32, v, &mut out, &mut n);
                }
            } else {
                for x in root..root + 12 {
                    if in_scale(x) {
                        push(x, v, &mut out, &mut n);
                    }
                }
            }
        }
        out[..n].sort_by_key(|x| x.0);
        (out, n)
    }

    fn arp_release(&mut self) {
        for i in 0..self.arp_cur_n {
            let k = self.arp_cur[i];
            if k >= 0 {
                self.route(k as u8, 0, false);
                self.vis(k as u8, 0, src::ARP);
            }
        }
        self.arp_cur_n = 0;
    }

    fn rand(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    fn tick_arp(&mut self, b0: f64, b1: f64) {
        let on = self.p.arp_on.load(Relaxed);
        if !on || (!self.p.arp_latch.load(Relaxed) && self.arp_phys == 0) {
            self.arp_n = 0;
        }
        if self.arp_cur_n > 0 && self.arp_off_at < b1 {
            self.arp_release();
            self.arp_off_at = f64::MAX;
        }
        if !on || self.arp_n == 0 {
            if self.arp_cur_n > 0 {
                self.arp_release();
            }
            self.arp_running = false;
            return;
        }
        let rate = ARP_RATES[(self.p.arp_rate.load(Relaxed) as usize).min(ARP_RATES.len() - 1)].1;
        if !self.arp_running {
            self.arp_running = true;
            self.arp_i = 0;
            self.arp_next = match self.grid {
                Some((o, _)) => o + ((b0 - o) / rate).ceil() * rate,
                None => b0,
            };
        }
        while self.arp_next < b1 {
            self.arp_release();
            let (pool, n) = self.arp_pool();
            if n == 0 {
                break;
            }
            let oct = (self.p.arp_oct.load(Relaxed) as usize).clamp(1, 4);
            let len = n * oct;
            let mode = self.p.arp_mode.load(Relaxed);
            let mut picks: [(u8, u8); 32] = [(0, 0); 32];
            let mut np = 0;
            if mode == 4 {
                // chord: whole chord, octave cycling
                let o = self.arp_i % oct;
                for i in 0..n.min(picks.len()) {
                    let (k, v) = pool[i];
                    picks[np] = ((k as usize + 12 * o).min(127) as u8, v);
                    np += 1;
                }
            } else {
                let idx = match mode {
                    1 => len - 1 - (self.arp_i % len),
                    2 => {
                        let period = if len > 1 { 2 * len - 2 } else { 1 };
                        let j = self.arp_i % period;
                        if j < len {
                            j
                        } else {
                            period - j
                        }
                    }
                    3 => (self.rand() as usize) % len,
                    _ => self.arp_i % len,
                };
                let (k, v) = pool[idx % n];
                picks[0] = ((k as usize + 12 * (idx / n)).min(127) as u8, v);
                np = 1;
            }
            for i in 0..np {
                let (k, v) = picks[i];
                self.route(k, v, true);
                self.vis(k, v, src::ARP);
                self.arp_cur[i] = k as i16;
            }
            self.arp_cur_n = np;
            self.arp_off_at = self.arp_next + rate * self.p.arp_gate.get().clamp(0.05, 1.0) as f64;
            self.arp_i += 1;
            self.arp_next += rate;
        }
    }

    // ---------- drum machine ----------
    fn chain_entry(&self, i: usize) -> (usize, bool, u32) {
        let v = self.p.chain[i.min(CHAIN_MAX - 1)].load(Relaxed);
        ((v & 7) as usize, v & 8 != 0, ((v >> 4) as u32).max(1))
    }

    /// Called at the start of every bar: fills, queued switches and the arrangement.
    fn drum_bar_start(&mut self, first: bool) {
        if self.fill_active {
            self.fill_active = false;
            self.crash_next = true;
        }
        let chain_n = self.p.chain_len.load(Relaxed) as usize;
        if self.p.chain_on.load(Relaxed) && chain_n > 0 {
            if first {
                self.chain_i = 0;
                self.chain_b = 0;
            } else {
                self.chain_b += 1;
                if self.chain_b >= self.chain_entry(self.chain_i).2 {
                    self.chain_b = 0;
                    self.chain_i = (self.chain_i + 1) % chain_n;
                    if self.chain_i == 0 {
                        self.crash_next = true;
                    }
                }
            }
            let (slot, fill, bars) = self.chain_entry(self.chain_i);
            if self.drum_slot != slot && !first {
                self.crash_next = true;
            }
            self.drum_slot = slot;
            self.fill_active = fill && self.chain_b + 1 == bars;
            self.p.chain_pos.store(self.chain_i as u8, Relaxed);
            self.p.chain_bar.store(self.chain_b as u16, Relaxed);
        } else if self.p.drum_fill.swap(false, Relaxed) {
            // the fill takes this bar; a queued switch waits for the next one
            self.fill_active = true;
        } else {
            let q = self.p.drum_queue.swap(255, Relaxed);
            if (q as usize) < DRUM_SLOTS {
                self.drum_slot = q as usize;
            }
        }
        self.p.drum_cur.store(self.drum_slot as u8, Relaxed);
        self.p.drum_fill_now.store(self.fill_active, Relaxed);
    }

    /// A one-bar fill built from the current groove: snare build in the second half, toms to finish.
    fn fill_rows(rows: [u16; DRUM_ROWS], len: usize) -> [u16; DRUM_ROWS] {
        let mut r = rows;
        let h = len / 2;
        let q = len * 3 / 4;
        let mask_from = |from: usize| -> u16 { (((1u32 << len) - 1) as u16) & !((1u16 << from) - 1) };
        // kick keeps the first half and the half-bar
        r[0] = (rows[0] & !mask_from(h)) | (1 << h);
        // hats and open hats stop for the last quarter
        r[3] &= !mask_from(q);
        r[4] &= !mask_from(q);
        r[7] = 0;
        // snare: every other step from the half, every step in the last quarter until the toms
        let tom_start = q + (len - q) / 2;
        let mut sn = rows[1] & !mask_from(h);
        for s in h..q {
            if (s - h) % 2 == 0 {
                sn |= 1 << s;
            }
        }
        for s in q..tom_start {
            sn |= 1 << s;
        }
        r[1] = sn;
        r[2] = rows[2] & !mask_from(h);
        // toms: high then low to close the bar
        r[6] = 0;
        r[5] = 0;
        for s in tom_start..len {
            if s < tom_start + (len - tom_start) / 2 {
                r[6] |= 1 << s;
            } else {
                r[5] |= 1 << s;
            }
        }
        r
    }

    /// A pad hit while recording: write it into the pattern at the nearest step. A hard hit
    /// (velocity 110+) also accents that step.
    fn drum_rec_hit(&mut self, row: usize, vel: u8) {
        if !self.p.drum_rec.load(Relaxed) || !self.drums_were_on || row >= DRUM_ROWS {
            return;
        }
        let len = (self.p.drum_bank_len[self.drum_slot].load(Relaxed) as i64).clamp(1, 16);
        let dur = if self.p.drum_eighth[self.drum_slot].load(Relaxed) { 0.5 } else { 0.25 };
        let near = self.drum_k as i64 + ((self.drum_now - self.drum_t) / dur).round() as i64;
        let step = (near - self.drum_bar_k as i64).rem_euclid(len) as usize;
        let slot = self.drum_slot;
        self.p.drum_bank[slot][row].fetch_or(1 << step, Relaxed);
        if vel >= 110 {
            self.p.drum_accent[slot].fetch_or(1 << step, Relaxed);
        }
        if near >= self.drum_k as i64 {
            // rounded forward onto a step not played yet: don't play it twice
            self.rec_skip[row] = Some(near as u64);
        }
    }

    /// One drum hit, at a pitch lock (0 as set, 1 up a fourth, 2 down a fourth, 3 up an octave;
    /// the synth kits read their tuning as they strike).
    fn drum_hit(&mut self, row: usize, v: i32, pitch: u32) {
        if pitch == 0 || row >= DRUM_ROWS {
            self.msg(DRUM_CH, 0x90, DRUM_NOTES[row.min(DRUM_ROWS - 1)] as i32, v);
            return;
        }
        let a = &crate::tr::TUNE[row];
        let was = crate::tr::get(a);
        let st = [0.0f32, 5.0, -5.0, 12.0][pitch as usize & 3];
        crate::tr::set(a, (was + st / 24.0).clamp(0.0, 1.0));
        self.msg(DRUM_CH, 0x90, DRUM_NOTES[row] as i32, v);
        crate::tr::set(a, was);
    }

    fn tick_drums(&mut self, b0: f64, b1: f64) {
        self.drum_now = b0;
        let on = self.p.drums_on.load(Relaxed);
        if on && !self.drums_were_on {
            // join the grid's next bar if something's already going; else the drums make the grid
            let start = self.next_bar(b0);
            if self.grid.is_none() {
                let slot = (self.p.drum_cur.load(Relaxed) as usize).min(DRUM_SLOTS - 1);
                let len = (self.p.drum_bank_len[slot].load(Relaxed) as f64).clamp(1.0, 16.0);
                let dur = if self.p.drum_eighth[slot].load(Relaxed) { 0.5 } else { 0.25 };
                self.grid = Some((start, len * dur));
            }
            self.drum_origin = start;
            self.drum_k = 0;
            self.drum_t = start;
            self.drum_bar_k = 0;
            self.fill_active = false;
            self.crash_next = false;
            self.drum_slot = (self.p.drum_cur.load(Relaxed) as usize).min(DRUM_SLOTS - 1);
            self.drum_bar_start(true);
        }
        if !on && self.drums_were_on {
            self.bass.stop();
            self.p.bass_pos.store(255, Relaxed);
            self.p.drum_step.store(255, Relaxed);
            self.p.drum_fill_now.store(false, Relaxed);
        }
        self.drums_were_on = on;
        if !on {
            self.drum_q.clear();
            return;
        }
        // ratchet repeats whose time has come
        if !self.drum_q.is_empty() {
            let mut i = 0;
            while i < self.drum_q.len() {
                if self.drum_q[i].0 < b1 {
                    let (_, row, v, pitch) = self.drum_q.swap_remove(i);
                    self.drum_hit(row, v, pitch);
                } else {
                    i += 1;
                }
            }
        }
        let swing = self.p.swing.get().clamp(0.0, 1.0) as f64;
        loop {
            let k = self.drum_k;
            // a step is a 16th, or an 8th in the odd-meter slots; swing only shuffles 16ths
            let eighth = self.p.drum_eighth[self.drum_slot].load(Relaxed);
            let mut t = self.drum_t;
            if k % 2 == 1 && !eighth {
                t += swing / 12.0;
            }
            if t >= b1 {
                break;
            }
            let mut len = (self.p.drum_bank_len[self.drum_slot].load(Relaxed) as u64).clamp(1, 16);
            if k - self.drum_bar_k >= len {
                self.drum_bar_k = k;
                self.drum_bar_start(false);
                len = (self.p.drum_bank_len[self.drum_slot].load(Relaxed) as u64).clamp(1, 16);
            }
            let dur = if self.p.drum_eighth[self.drum_slot].load(Relaxed) { 0.5 } else { 0.25 };
            if k == self.drum_bar_k {
                self.drum_bar = (self.drum_t, dur * len as f64);
            }
            let step = (k - self.drum_bar_k) as usize;
            self.p.drum_step.store(step as u8, Relaxed);
            let mut rows: [u16; DRUM_ROWS] = std::array::from_fn(|r| self.p.drum_bank[self.drum_slot][r].load(Relaxed));
            if self.fill_active {
                rows = Self::fill_rows(rows, len as usize);
            }
            if step == 0 && self.crash_next {
                rows[7] |= 1;
                self.crash_next = false;
            }
            let mute = self.p.drum_mute.load(Relaxed);
            let accents = self.p.drum_accent[self.drum_slot].load(Relaxed);
            let acc = bit(accents, step);
            for row in 0..DRUM_ROWS {
                // a step a pad has just recorded was already heard when it was hit
                if self.rec_skip[row] == Some(k) {
                    self.rec_skip[row] = None;
                    continue;
                }
                if mute & (1 << row) == 0 && bit(rows[row], step) {
                    if row == 0 {
                        // the kick: the tape's pump and the sidechain pump duck the music
                        self.tape.duck = 1.0;
                        self.sc_duck = 1.0;
                    }
                    let v = if acc { 127 } else if accents != 0 { DRUM_VEL[row] * 85 / 100 } else { DRUM_VEL[row] };
                    let slot = self.drum_slot;
                    let two = |a: &AtomicU32| (a.load(Relaxed) >> (2 * step)) & 3;
                    let (odds, ratch, pitch) = (two(&self.p.drum_odds[slot][row]), two(&self.p.drum_ratch[slot][row]), two(&self.p.drum_pitch[slot][row]));
                    if odds > 0 {
                        // xorshift dice
                        self.dice ^= self.dice << 13;
                        self.dice ^= self.dice >> 7;
                        self.dice ^= self.dice << 17;
                        if (self.dice % 100) as u32 >= [100, 75, 50, 25][odds as usize] {
                            continue;
                        }
                    }
                    self.drum_hit(row, v, pitch);
                    // a ratchet: the step's other hits, evenly through it, a little softer
                    for j in 1..=ratch {
                        if self.drum_q.len() < self.drum_q.capacity() {
                            self.drum_q.push((t + dur * j as f64 / (ratch + 1) as f64, row, v * 85 / 100, pitch));
                        }
                    }
                }
            }
            // the bassline: its own length, counted from when the drums started
            if self.p.bass_on.load(Relaxed) {
                let blen = (self.p.bass_len.load(Relaxed) as u64).clamp(1, 16);
                let bi = (k % blen) as usize;
                let s = crate::bass::Step::unpack(self.p.bass_steps[bi].load(Relaxed));
                self.bass.step(s, self.p.bass_root.load(Relaxed), t, dur);
                self.p.bass_pos.store(bi as u8, Relaxed);
            }
            self.drum_k += 1;
            self.drum_t += dur;
        }
    }

    // ---------- practice player ----------
    fn prac_msg(&mut self, m: Prac) {
        match m {
            Prac::Load(t) => {
                self.prac = Some(crate::stretch::Stretcher::new(t));
                self.prac_play = false;
            }
            Prac::Unload => {
                self.prac = None;
                self.prac_play = false;
            }
            Prac::Play(on) => {
                if let Some(p) = self.prac.as_mut() {
                    if on && p.finished() {
                        p.seek(0.0);
                    }
                    self.prac_play = on;
                }
            }
            Prac::Seek(secs) => {
                if let Some(p) = self.prac.as_mut() {
                    let sr = p.track.sr as f64;
                    p.seek(secs * sr);
                }
            }
            Prac::Speed(v) => {
                if let Some(p) = self.prac.as_mut() {
                    p.speed = (v as f64).clamp(0.2, 2.0);
                }
            }
            Prac::Loop(ab) => {
                if let Some(p) = self.prac.as_mut() {
                    let sr = p.track.sr as f64;
                    p.looping = ab.map(|(a, b)| (a * sr, b * sr)).filter(|(a, b)| b > a);
                }
            }
        }
    }

    // ---------- looper ----------
    fn lp_set_pass_programs(&mut self) {
        let (a, b) = PASS_CH[self.lp_pass];
        let (mb, mp) = self.main_prog;
        let (lb, lpg) = self.layer_prog;
        let (mi, li) = (self.main_inst.clone(), self.layer_inst.clone());
        self.assign(a as i32, mb, mp, mi);
        self.assign(b as i32, lb, lpg, li);
        let rv = (self.p.reverb.get() * 127.0) as i32;
        let lv = (self.p.layer_vol.get() * 127.0) as i32;
        for c in [a, b] {
            self.msg(c as i32, 0xB0, 91, rv);
            self.msg(c as i32, 0xB0, 7, 100);
        }
        self.msg(b as i32, 0xB0, 7, lv);
    }

    fn lp_close_pass(&mut self, end_t: u32) {
        let (a, b) = PASS_CH[self.lp_pass];
        for ch in [a, b] {
            for k in 0..128 {
                if self.lp_active[ch as usize][k] {
                    self.lp_active[ch as usize][k] = false;
                    if self.lp_evs.len() < LOOP_CAP {
                        self.lp_evs.push(LoopEv { t: end_t, ch, st: 0x80, d1: k as u8, d2: 0, pass: self.lp_pass as u8 });
                    }
                }
            }
            if self.lp_evs.len() < LOOP_CAP {
                self.lp_evs.push(LoopEv { t: end_t, ch, st: 0xB0, d1: 64, d2: 0, pass: self.lp_pass as u8 });
            }
        }
        if self.lp_len > 0 {
            let len = self.lp_len;
            for e in self.lp_evs.iter_mut() {
                e.t %= len;
            }
        }
        self.lp_evs.sort_unstable_by_key(|e| (e.t, if e.st == 0x80 { 0 } else { 1 }));
        self.lp_sorted = self.lp_evs.len();
        self.lp_cursor = self.lp_evs.partition_point(|e| e.t < self.lp_pos);
    }

    /// Silence one looper channel, whatever is playing on it: a SoundFont voice or one of
    /// Noodle's own engines (the synth patches, chips, samplers). Releases, not hard cuts.
    fn lp_chan_off(&mut self, c: u8) {
        self.msg(c as i32, 0xB0, 64, 0);
        if let Some(n) = self.native.get_mut(c as usize).and_then(|n| n.as_mut()) {
            n.all_off(false);
        }
        if let Some(s) = self.synths.as_mut() {
            s.main.note_off_all_channel(c as i32, false);
        }
    }

    fn lp_all_off(&mut self) {
        for (a, b) in PASS_CH {
            for c in [a, b] {
                self.lp_chan_off(c);
            }
        }
        self.lp_active = [[false; 128]; 16];
        let _ = self.tx.try_send(UiEvt::AllOff { src: src::LOOP });
    }

    fn lp_button(&mut self) {
        match self.lp_state {
            lstate::EMPTY => {
                self.lp_evs.clear();
                self.lp_sorted = 0;
                self.lp_pass = 0;
                self.lp_elapsed = 0;
                self.lp_len = 0;
                self.lp_pos = 0;
                self.lp_active = [[false; 128]; 16];
                self.lp_set_pass_programs();
                self.lp_state = lstate::REC;
                if self.grid.is_none() {
                    // the loop is the first thing going: it starts the grid
                    self.grid = Some((self.beat, self.p.metro_beats.load(Relaxed).clamp(1, 16) as f64));
                }
            }
            lstate::REC => {
                let spb = self.samples_per_beat();
                let beats = self.lp_elapsed as f64 / spb;
                // whole bars of the grid (so the loop stays on the drums' and tracker's bar)
                let bar = self.grid.map(|g| g.1).unwrap_or(4.0).max(1.0);
                let q = if beats >= bar * 0.75 { ((beats / bar).round().max(1.0)) * bar } else { beats.round().max(1.0) };
                self.lp_len = (q * spb) as u32;
                self.lp_pos = self.lp_elapsed % self.lp_len;
                self.p.loop_beats.set(q as f32);
                let end = self.lp_len.saturating_sub(1).min(self.lp_elapsed);
                self.lp_close_pass(end);
                self.lp_state = lstate::PLAY;
            }
            lstate::PLAY => {
                if self.lp_pass + 1 < MAX_PASSES {
                    self.lp_pass += 1;
                    self.lp_set_pass_programs();
                    self.lp_state = lstate::DUB;
                }
            }
            lstate::DUB => {
                let end = self.lp_pos;
                self.lp_close_pass(end);
                self.lp_state = lstate::PLAY;
            }
            lstate::STOPPED => {
                self.lp_pos = 0;
                self.lp_cursor = 0;
                self.lp_state = lstate::PLAY;
            }
            _ => {}
        }
    }

    fn lp_stop(&mut self) {
        match self.lp_state {
            lstate::REC => {
                self.lp_button();
                self.lp_state = lstate::STOPPED;
            }
            lstate::DUB => {
                let end = self.lp_pos;
                self.lp_close_pass(end);
                self.lp_state = lstate::STOPPED;
            }
            lstate::PLAY => self.lp_state = lstate::STOPPED,
            _ => {}
        }
        self.lp_all_off();
    }

    fn lp_undo(&mut self) {
        match self.lp_state {
            lstate::EMPTY => {}
            lstate::REC => self.lp_clear(),
            _ => {
                if self.lp_state == lstate::DUB {
                    let end = self.lp_pos;
                    self.lp_close_pass(end);
                    self.lp_state = lstate::PLAY;
                }
                if self.lp_pass == 0 {
                    self.lp_clear();
                    return;
                }
                let last = self.lp_pass as u8;
                self.lp_evs.retain(|e| e.pass != last);
                self.lp_sorted = self.lp_evs.len();
                self.lp_cursor = self.lp_evs.partition_point(|e| e.t < self.lp_pos);
                let (a, b) = PASS_CH[self.lp_pass];
                for c in [a, b] {
                    self.lp_chan_off(c);
                }
                self.lp_pass -= 1;
                let _ = self.tx.try_send(UiEvt::AllOff { src: src::LOOP });
            }
        }
    }

    fn lp_clear(&mut self) {
        self.lp_all_off();
        self.lp_evs.clear();
        self.lp_sorted = 0;
        self.lp_state = lstate::EMPTY;
        self.lp_pass = 0;
        self.lp_len = 0;
        self.lp_pos = 0;
        self.p.loop_beats.set(0.0);
    }

    fn lp_play_range(&mut self, from: u32, to: u32) {
        while self.lp_cursor < self.lp_sorted {
            let e = self.lp_evs[self.lp_cursor];
            if e.t >= to {
                break;
            }
            if e.t >= from {
                let on = e.st == 0x90 && e.d2 > 0;
                self.msg(e.ch as i32, e.st as i32, e.d1 as i32, e.d2 as i32);
                if e.ch != 9 && (e.st == 0x90 || e.st == 0x80) {
                    self.vis(e.d1, if on { e.d2 } else { 0 }, src::LOOP);
                }
            }
            self.lp_cursor += 1;
        }
    }

    fn tick_looper(&mut self, n: u32) {
        match self.lp_state {
            lstate::REC => {
                self.lp_elapsed = self.lp_elapsed.saturating_add(n);
                let spb = self.samples_per_beat();
                self.p.loop_pos.set(((self.lp_elapsed as f64 / spb) % 4.0 / 4.0) as f32);
            }
            lstate::PLAY | lstate::DUB if self.lp_len > 0 => {
                let end = self.lp_pos + n;
                if end < self.lp_len {
                    self.lp_play_range(self.lp_pos, end);
                    self.lp_pos = end;
                } else {
                    self.lp_play_range(self.lp_pos, self.lp_len);
                    self.lp_cursor = 0;
                    let rest = end - self.lp_len;
                    self.lp_play_range(0, rest);
                    self.lp_pos = rest;
                }
                self.p.loop_pos.set(self.lp_pos as f32 / self.lp_len as f32);
            }
            _ => {}
        }
    }

    // ---------- song player ----------
    fn own_release(&mut self) {
        for p in self.parts.iter_mut().flatten() {
            p.all_off(false);
        }
        for k in 0..128 {
            if self.own_held[k] {
                self.own_held[k] = false;
                self.own_note(k as u8, 0, false);
            }
        }
    }

    /// A song note on your own sound: through the bagpipe chanter when the pipes are on
    /// (one note at a time, over the drones), straight to your sound otherwise.
    fn own_note(&mut self, k: u8, vel: u8, on: bool) {
        if self.p.pipe_mode.load(Relaxed) {
            if on { self.pipe_on(k) } else { self.pipe_off(k) }
        } else {
            self.route(k, vel, on);
        }
    }

    fn song_seek(&mut self, t: f64) {
        self.own_release();
        let Some(song) = self.song.clone() else { return };
        if let Some(s) = self.synths.as_mut() {
            s.song.note_off_all(true);
            s.song.reset_all_controllers();
        }
        let t = t.clamp(0.0, song.dur);
        let cursor = song.evs.partition_point(|e| e.t < t);
        // restore programs / controllers that happened before the seek point
        if let Some(s) = self.synths.as_mut() {
            for e in &song.evs[..cursor] {
                if e.st == 0xC0 || (e.st == 0xB0 && e.d1 != 64) {
                    s.song.process_midi_message(e.ch as i32, e.st as i32, e.d1 as i32, e.d2 as i32);
                }
            }
        }
        self.song_cursor = cursor;
        self.song_pos = t;
        self.waiting = false;
        self.wait_keys = [false; 128];
        self.wait_done_t = t - 0.001;
    }

    fn tick_song(&mut self, n: usize) {
        let Some(song) = self.song.clone() else { return };
        if !self.song_playing {
            return;
        }
        if self.waiting {
            if !self.p.song_wait.load(Relaxed) {
                self.waiting = false;
            } else {
                return;
            }
        }
        let user = self.p.song_user.load(Relaxed);
        let wait = self.p.song_wait.load(Relaxed);
        let dt = n as f64 / self.sr as f64 * self.p.song_speed.get().clamp(0.1, 2.0) as f64;
        let to = self.song_pos + dt;
        while self.song_cursor < song.evs.len() {
            let e = song.evs[self.song_cursor];
            if e.t >= to {
                break;
            }
            let is_user = bit(user, e.ch as usize);
            let is_note = e.st == 0x90 || e.st == 0x80;
            let mut e = e;
            if e.st == 0x90 && e.d2 > 0 && !is_user {
                // melody/band balance: a note's loudness goes with velocity squared
                let b = self.p.tune_bal.get().clamp(-1.0, 1.0);
                if b != 0.0 {
                    let g = if e.ch == 0 { (1.0 - b).min(1.0) } else { (1.0 + b).min(1.0) };
                    if g < 0.03 {
                        self.song_cursor += 1;
                        continue;
                    }
                    e.d2 = ((e.d2 as f32 * g.sqrt()).round() as u8).max(1);
                }
            }
            if is_user && wait && e.st == 0x90 && e.d2 > 0 && e.t > self.wait_done_t {
                // stop here until the player hits every note of this chord
                let mut j = self.song_cursor;
                while j < song.evs.len() && song.evs[j].t <= e.t + 0.04 {
                    let f = song.evs[j];
                    if f.st == 0x90 && f.d2 > 0 && bit(user, f.ch as usize) {
                        let k = (f.d1 as i32 - self.p.transpose.load(Relaxed)).clamp(0, 127) as usize;
                        self.wait_keys[k] = true;
                    }
                    j += 1;
                }
                self.wait_done_t = e.t + 0.04;
                self.song_pos = e.t;
                self.waiting = true;
                self.p.song_pos.set(self.song_pos);
                return;
            }
            if e.ch != 9 && self.parts[e.ch as usize].is_some() && !(is_user && is_note) {
                // an arrangement part on its own (recorded) sound
                if e.st != 0xC0 {
                    if let Some(p) = self.parts[e.ch as usize].as_mut() {
                        p.midi(e.st as i32, e.d1 as i32, e.d2 as i32);
                    }
                }
                self.song_cursor += 1;
                continue;
            }
            let mine = song.own_sound || bit(self.p.song_mine.load(Relaxed), e.ch as usize);
            if mine && e.ch != 9 && (is_note || e.st == 0xC0 || e.st == 0xB0 || e.st == 0xE0) {
                if e.st == 0xE0 {
                    // the tune's bends (klezmer's bends and fall-offs) on your sound
                    self.msg(MAIN_CH, 0xE0, e.d1 as i32, e.d2 as i32);
                }
                // scales and drills, and a tune's melody: play on the sound the player has picked
                if e.st == 0xB0 && e.d1 == 11 && !song.own_sound && !self.p.pipe_mode.load(Relaxed) {
                    // the tune's phrasing (a swell through a long note) on your sound
                    self.msg(MAIN_CH, 0xB0, 11, e.d2 as i32);
                }
                if is_note && !is_user {
                    let on = e.st == 0x90 && e.d2 > 0;
                    let k = e.d1 as usize & 127;
                    if on && self.own_held[k] {
                        self.own_note(e.d1, 0, false);
                    }
                    self.own_held[k] = on;
                    self.own_note(e.d1, e.d2, on);
                }
            } else if !(is_user && is_note) {
                if let Some(s) = self.synths.as_mut() {
                    s.song.process_midi_message(e.ch as i32, e.st as i32, e.d1 as i32, e.d2 as i32);
                }
            }
            self.song_cursor += 1;
        }
        self.song_pos = to;
        if self.song_pos >= song.dur {
            self.song_playing = false;
            self.song_pos = song.dur;
            self.own_release();
            if let Some(s) = self.synths.as_mut() {
                s.song.note_off_all(false);
            }
        }
        self.p.song_pos.set(self.song_pos);
    }

    // ---------- commands ----------
    fn drain(&mut self) {
        while let Ok(cmd) = self.rx.try_recv() {
            match cmd {
                Cmd::Midi(m) => self.handle_midi(m),
                Cmd::SynthEdit(pt) => {
                    if let Some(crate::native::Native::Analog(pl)) = self.native[MAIN_CH as usize].as_mut() {
                        pl.set_patch(pt);
                    }
                    self.main_inst = Some(Arc::new(crate::native::InstDef::Analog(pt)));
                }
                Cmd::FmEdit(pt, g) => {
                    if let Some(crate::native::Native::Fm(pl)) = self.native[MAIN_CH as usize].as_mut() {
                        pl.set_patch(pt);
                    }
                    self.main_inst = Some(Arc::new(crate::native::InstDef::Fm(pt, g)));
                }
                Cmd::Program { layer, bank, prog, inst } => {
                    if layer {
                        self.layer_prog = (bank, prog);
                        self.layer_inst = inst.clone();
                        self.assign(LAYER_CH, bank, prog, inst);
                        let lv = (self.p.layer_vol.get() * 127.0) as i32;
                        self.msg(LAYER_CH, 0xB0, 7, lv);
                    } else {
                        self.main_prog = (bank, prog);
                        self.main_inst = inst.clone();
                        self.assign(MAIN_CH, bank, prog, inst);
                    }
                }
                Cmd::LoopButton => self.lp_button(),
                Cmd::LoopStop => self.lp_stop(),
                Cmd::LoopClear => self.lp_clear(),
                Cmd::LoopUndo => self.lp_undo(),
                Cmd::Panic => self.panic(),
                Cmd::Deck(m) => {
                    let lend = matches!(m, crate::deck::DeckMsg::Lend);
                    let used = self.deck.used;
                    if let Some(old) = self.deck.msg(m) {
                        let _ = self.tx.try_send(UiEvt::DeckTrash(old, if lend { Some(used) } else { None }));
                    }
                }
                Cmd::Synths(s) => {
                    if let Some(old) = self.synths.replace(s) {
                        let _ = self.tx.try_send(UiEvt::Trash(old));
                    }
                    self.apply_key_tune();
                    self.apply_all_state();
                    let t = self.song_pos;
                    self.song_seek(t);
                    self.p.synth_ready.store(true, Relaxed);
                }
                Cmd::SongSwap(s) => {
                    // the same song, other events (ornaments on/off): carry on from where it is
                    let pos = self.song_pos;
                    let playing = self.song_playing;
                    if let Some(old) = std::mem::replace(&mut self.song, Some(s)) {
                        let _ = self.tx.try_send(UiEvt::TrashSong(old));
                    }
                    self.song_seek(pos);
                    self.song_playing = playing;
                }
                Cmd::LoadSong(s) => {
                    self.own_release();
                    if let Some(sy) = self.synths.as_mut() {
                        sy.song.note_off_all(true);
                        sy.song.reset();
                    }
                    if let Some(old) = std::mem::replace(&mut self.song, s) {
                        let _ = self.tx.try_send(UiEvt::TrashSong(old));
                    }
                    self.song_playing = false;
                    self.song_seek(0.0);
                    self.p.song_pos.set(0.0);
                }
                Cmd::Heard(key) => {
                    let k = (key as i32 - self.p.transpose.load(Relaxed)).clamp(0, 127) as usize;
                    if self.waiting && self.wait_keys[k] {
                        self.wait_keys[k] = false;
                        if !self.wait_keys.iter().any(|x| *x) {
                            self.waiting = false;
                        }
                    }
                }
                Cmd::SongPlay(on) => {
                    if on {
                        if let Some(s) = &self.song {
                            if self.song_pos >= s.dur - 0.01 {
                                self.song_seek(0.0);
                            }
                        }
                    } else {
                        if let Some(s) = self.synths.as_mut() {
                            s.song.note_off_all(false);
                        }
                        self.own_release();
                    }
                    self.song_playing = on && self.song.is_some();
                }
                Cmd::SongSeek(t) => self.song_seek(t),
                Cmd::Acc(m) => self.acc(m),
                Cmd::ExprNote { key, vel } => self.expr_note(key, vel),
                Cmd::KeyTune(t) => {
                    self.key_tune = t;
                    self.apply_key_tune();
                }
                Cmd::KeyTuneOne { key, semis } => {
                    self.key_tune.get_or_insert_with(|| Box::new([0.0; 128]))[key as usize & 127] = semis;
                    self.apply_key_tune();
                }
                Cmd::Expr { key, bend, timbre, press } => self.expr(key, bend, timbre, press, true),
                Cmd::RawNote { key, vel } => {
                    if vel > 0 {
                        self.msg(MAIN_CH, 0x90, key as i32, vel as i32);
                    } else {
                        self.msg(MAIN_CH, 0x80, key as i32, 0);
                    }
                }
                Cmd::Transport { count_in, drums, tracker, looper } => {
                    if count_in {
                        // a bar of clicks from the next beat (on the grid if something's already going)
                        let b = self.beat;
                        let first = match self.grid {
                            Some((o, _)) => o + (b - o).ceil(),
                            None => b.ceil(),
                        };
                        let bar = self.grid.map(|g| g.1).unwrap_or(self.p.metro_beats.load(Relaxed).max(1) as f64);
                        self.count_in = Some((first + bar, drums, tracker, looper));
                        if self.grid.is_none() {
                            self.grid = Some((first, bar));
                        }
                    } else {
                        // (nothing asked for: a stop, which also calls off a count-in)
                        self.count_in = None;
                        self.p.count_in_left.store(0, Relaxed);
                        self.transport_go(drums, tracker, looper);
                    }
                }
                Cmd::StyloVoice(i) => {
                    if let Some(mut old) = self.native[STYLO_CH as usize].take() {
                        old.all_off(true);
                    }
                    self.native[STYLO_CH as usize] = i.map(|i| crate::native::Native::new(&i, self.sr));
                }
                Cmd::StyloNote { key, vel } => {
                    if vel > 0 {
                        self.msg(STYLO_CH, 0x90, key as i32, vel as i32);
                    } else {
                        self.msg(STYLO_CH, 0x80, key as i32, 0);
                    }
                }
                Cmd::SongPart { ch, inst } => {
                    let ch = (ch & 15) as usize;
                    if let Some(mut old) = self.parts[ch].take() {
                        old.all_off(true);
                    }
                    self.parts[ch] = inst.map(|i| crate::native::Native::new(&i, self.sr));
                    if let Some(s) = self.synths.as_mut() {
                        s.song.process_midi_message(ch as i32, 0xB0, 123, 0);
                    }
                }
                Cmd::RegSet(r) => {
                    self.regset = r;
                    self.regplay = Default::default();
                }
                Cmd::DroneLoop(d) => {
                    self.dloop = d;
                    self.dplay = Default::default();
                }
                Cmd::Tracker(m) => self.trk.msg(m),
                Cmd::Practice(m) => self.prac_msg(m),
                Cmd::Bounce(Some(b)) => {
                    self.bounce = Some(b);
                    self.p.bounce_frames.store(0, Relaxed);
                }
                Cmd::Bounce(None) => {
                    if let Some(b) = self.bounce.take() {
                        let _ = self.tx.try_send(UiEvt::Bounce(b, self.sr as u32));
                    }
                    self.p.bounce_frames.store(0, Relaxed);
                }
                Cmd::DrumInst(i) => {
                    self.drum_inst = i.clone();
                    if let Some(n) = self.native[DRUM_CH as usize].as_mut() {
                        n.all_off(true);
                    }
                    self.native[DRUM_CH as usize] = i.map(|i| crate::native::Native::new(&i, self.sr));
                    // back on the SoundFont kit: resend program and level
                    self.applied_kit = -1;
                    self.applied[3] = -1.0;
                }
            }
        }
    }

    /// Render `n` stereo frames into `out_l`/`out_r`.
    pub fn process(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        // NOODLE_TEST_PANIC: one deliberate panic, to test that the audio thread recovers
        static TEST_PANIC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
        if TEST_PANIC.load(Relaxed) && self.beat > 8.0 {
            TEST_PANIC.store(false, Relaxed);
            if std::env::var_os("NOODLE_TEST_PANIC").is_some() {
                panic!("NOODLE_TEST_PANIC: a deliberate engine panic");
            }
        }
        let start = std::time::Instant::now();
        let n = out_l.len();
        self.drain();
        // broken chords: notes whose turn has come
        if !self.strum_q.is_empty() {
            let end = self.clock + n as u64;
            let due: Vec<(u64, u8, u8)> = self.strum_q.iter().copied().filter(|q| q.0 < end).collect();
            self.strum_q.retain(|q| q.0 >= end);
            for (_, k, v) in due {
                self.route(k, v, true);
            }
        }
        // the recorded chanter: its knob is a real gain (0.7 = +6 dB over a plain sample instrument,
        // 1.0 ≈ +9 dB), so it stands well clear of the drones; back to 1 when it isn't the chanter
        let boost = if self.p.pipe_rec.load(Relaxed) && self.p.pipe_mode.load(Relaxed) { 2.0 * self.p.chanter_level.get().clamp(0.0, 1.0) / 0.7 } else { 1.0 };
        if let Some(nat) = self.native.get_mut(MAIN_CH as usize).and_then(|n| n.as_mut()) {
            nat.set_boost(boost);
        }
        // the Grains device, on the recorded instruments you play (main sound and layer)
        let g = &self.p.gran;
        let gran = crate::sampler::Gran { on: self.p.gran_on.load(Relaxed), pos: g[0].get(), scan: g[1].get(), size: g[2].get(), density: g[3].get(), spray: g[4].get(), detune: g[5].get(), width: g[6].get() };
        for ch in [MAIN_CH, LAYER_CH] {
            if let Some(crate::native::Native::Sampler(pl)) = self.native.get_mut(ch as usize).and_then(|n| n.as_mut()) {
                pl.gran = gran;
            }
        }
        if self.synths.is_none() {
            out_l.fill(0.0);
            out_r.fill(0.0);
            return;
        }
        self.apply_params();
        self.orn_tick();
        self.auto_tick(n);
        self.clock += n as u64;
        self.pipe_bag(n);
        let wind = self.p.wind_on.load(Relaxed);
        if wind != self.wind_was {
            self.wind_was = wind;
            self.breath_lock = 0;
            self.p.breath_locked.store(0, Relaxed);
            self.p.breath_val.set(1.0);
            for ch in [MAIN_CH, LAYER_CH] {
                self.msg(ch, 0xB0, 11, 127);
            }
        }
        if self.p.breath_src.load(Relaxed) != 0 {
            self.breath_lock = 0;
        }
        let mut done = 0;
        let sr = self.sr;
        while done < n {
            let len = SLICE.min(n - done);
            let bps = self.p.bpm.get().clamp(20.0, 400.0) as f64 / 60.0 / sr as f64;
            let b0 = self.beat;
            let b1 = b0 + len as f64 * bps;
            // a count-in ends on its downbeat: everything asked for starts there together
            if let Some((end, d, tk, lp)) = self.count_in {
                let left = (end - b0).ceil().max(0.0);
                self.p.count_in_left.store(left.min(255.0) as u8, Relaxed);
                if b1 >= end {
                    self.count_in = None;
                    self.p.count_in_left.store(0, Relaxed);
                    self.transport_go(d, tk, lp);
                }
            }
            self.tick_drums(b0, b1);
            if self.p.bass_on.load(Relaxed) {
                let k = std::array::from_fn(|i| self.p.bass_knobs[i].get());
                self.bass.update(self.p.bass_patch.load(Relaxed), k);
                self.bass.tick(b1);
            } else if self.p.bass_pos.load(Relaxed) != 255 {
                self.bass.stop();
                self.p.bass_pos.store(255, Relaxed);
            }
            self.trk.advance(b0, b1, self.grid);
            if self.trk.playing && self.grid.is_none() {
                // the tracker started first: its first row is the grid's downbeat (16 rows = a bar)
                self.grid = Some((self.trk.start_beat, 4.0));
            }
            self.tick_arp(b0, b1);
            self.tick_looper(len as u32);
            self.tick_song(len);
            self.beat = b1;
            // nothing keeping time: no grid (the next thing to start makes a new one)
            let running = self.p.drums_on.load(Relaxed) || self.trk.playing || self.count_in.is_some() || matches!(self.lp_state, lstate::REC | lstate::PLAY | lstate::DUB);
            if !running {
                self.grid = None;
            }
            match self.grid {
                Some((o, bar)) => {
                    self.p.grid_origin.set(o);
                    self.p.grid_bar.set(bar as f32);
                }
                None => self.p.grid_origin.set(f64::NAN),
            }

            // metronome: a click on every beat, higher on the bar
            // on the grid's beats when something's keeping time (always during a count-in)
            let (go, gbar) = self.grid.unwrap_or((0.0, self.p.metro_beats.load(Relaxed).max(1) as f64));
            let (r0, r1) = (b0 - go, b1 - go);
            if (self.p.metro_on.load(Relaxed) || self.count_in.is_some()) && r1.floor() > r0.floor() && r1 >= 0.0 {
                let beats = (gbar.round() as i64).max(1);
                let accent = (r1.floor() as i64).rem_euclid(beats) == 0;
                self.click = (0.0, if accent { 2400.0 } else { 1600.0 }, self.p.metro_vol.get() * if accent { 0.55 } else { 0.38 });
            }
            let synths = self.synths.as_mut().unwrap();
            synths.main.render(&mut self.bl[..len], &mut self.br[..len]);
            // drums on the dry bus: the instrument's effects (filter, drive, delay, reverb) aren't theirs
            synths.drums.render(&mut self.xl[..len], &mut self.xr[..len]);
            let (mute, solo) = (self.p.mix_mute.load(Relaxed), self.p.mix_solo.load(Relaxed));
            let gd = if audible(MIX_DRUMS, mute, solo) { 1.0 } else { 0.0 };
            let gs = if audible(MIX_SYNTH, mute, solo) { self.p.mix_synth.get() } else { 0.0 };
            let gb = if audible(MIX_BASS, mute, solo) { self.p.bass_vol.get() } else { 0.0 };
            let gt = if audible(MIX_TRK, mute, solo) { 1.0 } else { 0.0 };
            if gd < 1.0 {
                self.xl[..len].fill(0.0);
                self.xr[..len].fill(0.0);
            }
            // the bass voice, on its own (no instrument effects; the pump takes it with the music)
            self.bassl[..len].fill(0.0);
            self.bassr[..len].fill(0.0);
            self.bass.player.render(&mut self.bassl[..len], &mut self.bassr[..len]);
            // the tracker: chip voices on the dry bus too
            {
                self.tl[..len].fill(0.0);
                self.tr[..len].fill(0.0);
                self.trk.render(&mut self.tl[..len], &mut self.tr[..len]);
                let g = 0.13 * self.p.trk_vol.get() * gt;
                for i in 0..len {
                    self.xl[i] += self.tl[i] * g;
                    self.xr[i] += self.tr[i] * g;
                }
                self.p.trk_pos.store(((self.trk.order as u32) << 16) | self.trk.row as u32, Relaxed);
                // the scopes, about 60 times a second
                self.scope_n += len as u32;
                if self.scope_n as f32 > self.sr / 60.0 {
                    self.scope_n = 0;
                    let mut pts = [0.0f32; crate::tracker::SCOPE_PTS];
                    for c in 0..crate::tracker::MAX_CHANS {
                        self.trk.scope(c, &mut pts);
                        for (a, v) in self.p.trk_scope[c].iter().zip(pts.iter()) {
                            a.set(*v);
                        }
                        self.p.trk_note[c].store(self.trk.sounding(c), Relaxed);
                    }
                }
                self.p.trk_playing.store(self.trk.playing, Relaxed);
            }
            // the practice player: a recording, slowed or not, on the dry bus
            if let Some(pr) = self.prac.as_mut() {
                if self.prac_play {
                    let g = self.p.prac_vol.get();
                    pr.render(&mut self.xl[..len], &mut self.xr[..len], g);
                    if pr.finished() {
                        self.prac_play = false;
                    }
                }
                self.p.prac_pos.set(pr.secs() as f32);
            }
            self.p.prac_playing.store(self.prac_play, Relaxed);
            let have_song = self.song.is_some();
            if have_song {
                synths.song.render(&mut self.sl[..len], &mut self.srr[..len]);
            }
            if self.native.iter().any(|n| n.is_some()) || self.parts.iter().any(|n| n.is_some()) {
                self.nl[..len].fill(0.0);
                self.nr[..len].fill(0.0);
                let (mut nl, mut nr) = (std::mem::take(&mut self.nl), std::mem::take(&mut self.nr));
                let (mut tl, mut tr) = (std::mem::take(&mut self.tl), std::mem::take(&mut self.tr));
                let acc_vol = self.p.acc_vol.get().clamp(0.0, 4.0);
                for (ch, n) in self.native.iter_mut().enumerate() {
                    let Some(n) = n else { continue };
                    tl[..len].fill(0.0);
                    tr[..len].fill(0.0);
                    n.render(&mut tl[..len], &mut tr[..len]);
                    let g = n.loudness_trim() * if ch == ACC_CH as usize { acc_vol } else if ch == DRUM_CH as usize { gd } else { 1.0 };
                    let (ol, or) = if ch == DRUM_CH as usize { (&mut self.xl, &mut self.xr) } else { (&mut nl, &mut nr) };
                    for i in 0..len {
                        ol[i] += tl[i] * g;
                        or[i] += tr[i] * g;
                    }
                }
                let song_vol = self.p.song_vol.get();
                for (ch, n) in self.parts.iter_mut().enumerate() {
                    let Some(n) = n.as_mut() else { continue };
                    tl[..len].fill(0.0);
                    tr[..len].fill(0.0);
                    n.render(&mut tl[..len], &mut tr[..len]);
                    let g = n.loudness_trim() * song_vol * self.p.part_vol[ch].get() * PART_GAIN;
                    for i in 0..len {
                        nl[i] += tl[i] * g;
                        nr[i] += tr[i] * g;
                    }
                }
                self.tl = tl;
                self.tr = tr;
                self.verb.process(&mut nl[..len], &mut nr[..len], self.p.reverb.get());
                for i in 0..len {
                    self.bl[i] += nl[i];
                    self.br[i] += nr[i];
                }
                self.nl = nl;
                self.nr = nr;
            }
            if self.click.2 > 0.0005 {
                let dec = (-1.0 / (0.012 * sr)).exp();
                for i in 0..len {
                    let (ph, f, g) = self.click;
                    let s = (ph * std::f32::consts::TAU).sin() * g;
                    self.xl[i] += s;
                    self.xr[i] += s;
                    self.click = ((ph + f / sr).fract(), f, g * dec);
                }
            }
            {
                let mut dl = std::mem::take(&mut self.bl);
                let mut dr = std::mem::take(&mut self.br);
                self.render_drones(&mut dl[..len], &mut dr[..len]);
                self.bl = dl;
                self.br = dr;
            }

            // ---- master FX chain ----
            let song_vol = self.p.song_vol.get();
            let drive = self.p.drive.get();
            let pfx = self.p.punch.load(Relaxed);
            self.eq.set(std::array::from_fn(|i| self.p.eq[i].get().clamp(-12.0, 12.0)));
            let dio = crate::deck::DeckIo {
                play: self.p.deck_play.load(Relaxed),
                rec: self.p.deck_rec.load(Relaxed),
                arm: self.p.deck_arm.load(Relaxed) as usize,
                speed: self.p.deck_speed.get(),
                levels: std::array::from_fn(|k| self.p.deck_level[k].get()),
                looping: if self.p.deck_loop.load(Relaxed) { Some((self.p.deck_loop_a.load(Relaxed) as usize, self.p.deck_loop_b.load(Relaxed) as usize)) } else { None },
            };
            let beat_len = sr * 60.0 / self.p.bpm.get().clamp(30.0, 300.0);
            let (squash, fold, crush, flanger) = (self.p.squash.get().clamp(0.0, 1.0), self.p.fold.get().clamp(0.0, 1.0), self.p.crush.get().clamp(0.0, 1.0), self.p.flanger.get().clamp(0.0, 1.0));
            // Squash: threshold down to -30 dB, 4:1, fast attack, ~120 ms release, made up again
            let sq_thr = 10f32.powf(-squash * 30.0 / 20.0);
            let (sq_att, sq_rel) = (1.0 - (-1.0 / (0.003 * sr)).exp(), 1.0 - (-1.0 / (0.12 * sr)).exp());
            let sq_make = 1.0 + squash * 1.6;
            // Crush: down to 4 bits and an 1/24 sample rate
            let cr_steps = 2f32.powf(16.0 - crush * 12.0);
            let cr_every = 1.0 + crush * crush * 23.0;
            // Flanger: 0.6–4 ms swept at 0.22 Hz, fed back
            let fl_len = self.fl_buf[0].len();
            let fl_inc = 0.22 / sr;
            let dg = 1.0 + drive * 12.0;
            let dcomp = 1.0 / (1.0 + drive * 2.5);
            let master = self.p.master.get();
            let tape_on = self.p.tape_on.load(Relaxed);
            let tape_drums = tape_on && self.p.tape_drums.load(Relaxed);
            // the drums' own filter (DJ style): one knob, low-pass to the left, high-pass to the right
            self.dfilt_s += (self.p.drum_filter.get().clamp(0.0, 1.0) - self.dfilt_s) * 0.3;
            let df = self.dfilt_s;
            let dfilt_on = (df - 0.5).abs() > 0.01;
            let (dlow, dfc) = if df < 0.5 { (true, 20000.0 * (150.0f32 / 20000.0).powf((0.5 - df) * 2.0)) } else { (false, 20.0 * (6000.0f32 / 20.0).powf((df - 0.5) * 2.0)) };
            let dfg = (std::f32::consts::PI * (dfc / sr).min(0.49)).tan();
            let dk = 1.3;
            let (da1, da2, da3) = {
                let a1 = 1.0 / (1.0 + dfg * (dfg + dk));
                (a1, dfg * a1, dfg * dfg * a1)
            };
            let tk = crate::lofi::Knobs { wow: self.p.tape[0].get(), noise: self.p.tape[1].get(), crunch: self.p.tape[2].get(), warmth: self.p.tape[3].get(), pump: self.p.tape[4].get() };
            // filter
            let mut target = self.p.cutoff.get().clamp(0.0, 1.0);
            if wind {
                let bf = self.p.breath_filter.get().clamp(0.0, 1.0);
                target *= 1.0 - bf * 0.85 * (1.0 - self.p.breath_val.get());
            }
            self.cut_s += (target - self.cut_s) * 0.2;
            let filt_on = self.cut_s < 0.995;
            let fc = 40.0 * 500f32.powf(self.cut_s);
            let g = (std::f32::consts::PI * (fc / sr).min(0.49)).tan();
            let k = 2.0 - 1.9 * self.p.resonance.get().clamp(0.0, 1.0);
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            // delay
            let dmix = self.p.delay_mix.get();
            let dfb = self.p.delay_fb.get().clamp(0.0, 0.92);
            let dbeats = DELAY_TIMES[(self.p.delay_time.load(Relaxed) as usize).min(DELAY_TIMES.len() - 1)].1;
            let dlen = self.dl.len();
            let dsamp = ((dbeats / bps) as usize).clamp(1, dlen - 1);
            // the sidechain pump: the music ducks on each kick and swells back over ~⅓ beat
            let pump = self.p.pump.get().clamp(0.0, 1.0);
            let sc_dec = (-1.0 / (0.35 / bps as f32)).exp();
            let mut blk_peak = 0f32;
            let lim_rel = 1.0 - (-1.0 / (0.15 * sr)).exp();
            let lim_att = 1.0 - (-5.0 / self.lim_buf.len() as f32).exp();
            let lim_hold = (LIM_HOLD_S * sr) as u32;
            // 2nd-order Butterworth high-pass at 22 Hz: takes out DC (pulse waves, drive) and
            // sub-bass the speakers can't play but still pump their cones over
            let (hb0, hb1, hb2, ha1, ha2) = {
                let w = std::f32::consts::TAU * 22.0 / sr;
                let (sn, cs) = (w.sin(), w.cos());
                let al = sn / std::f32::consts::SQRT_2;
                let a0 = 1.0 + al;
                ((1.0 + cs) / 2.0 / a0, -(1.0 + cs) / a0, (1.0 + cs) / 2.0 / a0, -2.0 * cs / a0, (1.0 - al) / a0)
            };

            for i in 0..len {
                let mut x = [self.bl[i], self.br[i]];
                if have_song {
                    x[0] += self.sl[i] * song_vol;
                    x[1] += self.srr[i] * song_vol;
                }
                if squash > 0.001 {
                    let lvl = x[0].abs().max(x[1].abs());
                    self.sq_env += (lvl - self.sq_env) * if lvl > self.sq_env { sq_att } else { sq_rel };
                    let gr = if self.sq_env > sq_thr { (sq_thr / self.sq_env).powf(0.75) } else { 1.0 };
                    x[0] *= gr * sq_make;
                    x[1] *= gr * sq_make;
                }
                if crush > 0.001 {
                    self.cr_n += 1.0;
                    if self.cr_n >= cr_every {
                        self.cr_n -= cr_every;
                        self.cr_hold = [(x[0] * cr_steps).round() / cr_steps, (x[1] * cr_steps).round() / cr_steps];
                    }
                    x = self.cr_hold;
                }
                for c in 0..2 {
                    let mut v = x[c];
                    if drive > 0.001 {
                        v = (v * dg).tanh() * dcomp;
                    }
                    if fold > 0.001 {
                        // a wavefolder: past the top the wave folds back down — metallic, buzzy
                        let g = 1.0 + fold * 5.0;
                        let y = (v * g * std::f32::consts::FRAC_PI_2).sin() * 0.8;
                        let m = (fold * 2.0).min(1.0);
                        v = v * (1.0 - m) + y * m;
                    }
                    if filt_on {
                        let s = &mut self.svf[c];
                        let v3 = v - s[1];
                        let v1 = a1 * s[0] + a2 * v3;
                        let v2 = s[1] + a2 * s[0] + a3 * v3;
                        s[0] = 2.0 * v1 - s[0];
                        s[1] = 2.0 * v2 - s[1];
                        v = v2;
                    }
                    if flanger > 0.001 {
                        let sw = 0.5 + 0.5 * ((self.fl_ph + c as f32 * 0.25) * std::f32::consts::TAU).sin();
                        let d = (0.0006 + sw * 0.0034) * sr;
                        let rp = self.fl_pos as f32 + fl_len as f32 - d;
                        let i0 = rp as usize;
                        let fr = rp - i0 as f32;
                        let b = &self.fl_buf[c];
                        let y = b[i0 % fl_len] * (1.0 - fr) + b[(i0 + 1) % fl_len] * fr;
                        self.fl_buf[c][self.fl_pos] = v + y * 0.6 * flanger;
                        v = v * (1.0 - flanger * 0.35) + y * flanger * 0.7;
                    }
                    x[c] = v;
                }
                if flanger > 0.001 {
                    self.fl_pos = (self.fl_pos + 1) % fl_len;
                    self.fl_ph = (self.fl_ph + fl_inc).fract();
                }
                let rp = (self.dpos + dlen - dsamp) % dlen;
                let (rl, rr) = (self.dl[rp], self.dr[rp]);
                // ping-pong: each side feeds the other
                self.dl[self.dpos] = (x[0] + x[1]) * 0.5 * (dmix > 0.0) as u8 as f32 + rr * dfb;
                self.dr[self.dpos] = rl * dfb;
                self.dpos = (self.dpos + 1) % dlen;
                // rustysynth runs at ~-6 dB, so some make-up gain; then a limiter that turns
                // loud chords down (instant attack, 150 ms release) instead of squaring them off.
                // The soft clipper stays as a last-resort safety only.
                let mut hpf = |c: usize, v: f32| {
                    let h = &mut self.hp[c];
                    let y = hb0 * v + hb1 * h[0] + hb2 * h[1] - ha1 * h[2] - ha2 * h[3];
                    *h = [v, h[0], y, h[2]];
                    y
                };
                // the music (pumped by the kick when the tape's on), then the drums, then the tape
                let pg = if tape_on { self.tape.pump_gain(&tk) } else { 1.0 };
                let mut d = [self.xl[i], self.xr[i]];
                if dfilt_on {
                    for c in 0..2 {
                        let s = &mut self.dfilt[c];
                        let v3 = d[c] - s[1];
                        let v1 = da1 * s[0] + da2 * v3;
                        let v2 = s[1] + da2 * s[0] + da3 * v3;
                        s[0] = 2.0 * v1 - s[0];
                        s[1] = 2.0 * v2 - s[1];
                        d[c] = if dlow { v2 } else { d[c] - dk * v1 - v2 };
                    }
                }
                let d = if tape_drums { self.tape.drums(d, &tk) } else { d };
                let sc = 1.0 - pump * 0.8 * self.sc_duck;
                self.sc_duck *= sc_dec;
                let (bl_, br_) = (self.bassl[i] * gb, self.bassr[i] * gb);
                let mut m = [((x[0] + rl * dmix) * gs + bl_) * pg * sc + d[0], ((x[1] + rr * dmix) * gs + br_) * pg * sc + d[1]];
                if tape_on {
                    if tape_drums {
                        m = self.tape.process(m, &tk);
                    } else {
                        // the tape on the music only: the drums join after it
                        let music = self.tape.process([m[0] - d[0], m[1] - d[1]], &tk);
                        m = [music[0] + d[0], music[1] + d[1]];
                    }
                }
                let (dk, dpk) = self.deck.process((m[0] + m[1]) * 0.5, &dio);
                if let Some((t, i, v)) = dpk {
                    let _ = self.tx.try_send(UiEvt::DeckPeak(t as u8, i as u32, v));
                }
                let m = [m[0] + dk, m[1] + dk];
                let m = self.punch.process(m, pfx, beat_len);
                let m = self.eq.process(m);
                let pre_l = hpf(0, m[0] * master * 1.6);
                let pre_r = hpf(1, m[1] * master * 1.6);
                let a = pre_l.abs().max(pre_r.abs());
                blk_peak = blk_peak.max(a);
                // look-ahead limiter: store this sample and the gain it will need, output the one
                // from 1.5 ms ago with a gain that has already eased down to the quietest need ahead
                let n = self.lim_buf.len();
                self.lim_buf[self.lim_pos] = [pre_l, pre_r];
                self.lim_req[self.lim_pos] = if a > LIM_CEIL { LIM_CEIL / a } else { 1.0 };
                self.lim_pos = (self.lim_pos + 1) % n;
                let need = self.lim_req.iter().copied().fold(1.0f32, f32::min);
                if need < self.lim_g {
                    self.lim_g += (need - self.lim_g) * lim_att;
                    self.lim_hold = lim_hold;
                } else if self.lim_hold > 0 {
                    self.lim_hold -= 1;
                } else {
                    self.lim_g += (need - self.lim_g) * lim_rel;
                }
                let [dl_, dr_] = self.lim_buf[self.lim_pos];
                let l = soft_clip(dl_ * self.lim_g);
                let r = soft_clip(dr_ * self.lim_g);
                out_l[done + i] = l;
                out_r[done + i] = r;
                if let Some(b) = self.bounce.as_mut() {
                    if b.len() + 2 <= b.capacity() {
                        b.push((l.clamp(-1.0, 1.0) * 32767.0) as i16);
                        b.push((r.clamp(-1.0, 1.0) * 32767.0) as i16);
                    }
                }
            }
            if blk_peak > self.p.out_peak.get() {
                self.p.out_peak.set(blk_peak);
            }
            done += len;
        }
        self.p.beat.set(self.beat);
        self.p.deck_head.store(self.deck.head as u32, Relaxed);
        self.p.deck_len.store(self.deck.len() as u32, Relaxed);
        if let Some(b) = self.bounce.as_ref() {
            self.p.bounce_frames.store((b.len() / 2) as u32, Relaxed);
        }
        self.p.loop_state.store(self.lp_state, Relaxed);
        self.p.loop_passes.store(if self.lp_state == lstate::EMPTY { 0 } else { self.lp_pass as u8 + 1 }, Relaxed);
        self.p.song_playing.store(self.song_playing, Relaxed);
        self.p.song_waiting.store(self.waiting, Relaxed);
        let el = start.elapsed().as_secs_f32();
        let budget = n as f32 / sr;
        let c = self.p.cpu.get();
        self.p.cpu.set(c * 0.95 + (el / budget) * 0.05);
    }
}
