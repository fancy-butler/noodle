// Noodle — a little chiptune tracker: four channels (two pulse, triangle, noise, like the NES),
// patterns of rows played top to bottom, an order list to chain them into a song, and the
// classic effect column: 0xy arpeggio, 1xx slide up, 2xx slide down, 4xy vibrato, Fxx speed.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use serde::{Deserialize, Deserializer, Serialize};

/// the NES's four (the song generator writes these)
pub const CHANS: usize = 4;
/// the most channels a song can have (the Genesis's nine, with one to spare)
pub const MAX_CHANS: usize = 10;

/// What plays a channel: a chip voice (an index into the chip patches), a General MIDI
/// instrument from the loaded SoundFont (its program), or a SoundFont drum kit (its program on
/// the drum bank). Samples go through the system's character (SNES, Amiga).
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum Kind {
    #[default]
    Chip,
    Sample,
    Kit,
}

/// An array saved shorter than it is now (songs from before ten channels): the rest at their default.
fn pad<'de, D, T, const N: usize>(d: D) -> Result<[T; N], D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default + Copy,
{
    let v: Vec<T> = Vec::deserialize(d)?;
    let mut a = [T::default(); N];
    for (i, x) in v.into_iter().take(N).enumerate() {
        a[i] = x;
    }
    Ok(a)
}

fn pad_rows<'de, D, T, const N: usize>(d: D) -> Result<Vec<[T; N]>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default + Copy,
{
    let v: Vec<Vec<T>> = Vec::deserialize(d)?;
    Ok(v.into_iter()
        .map(|r| {
            let mut a = [T::default(); N];
            for (i, x) in r.into_iter().take(N).enumerate() {
                a[i] = x;
            }
            a
        })
        .collect())
}
pub const OFF: u8 = 255;
pub const NO_VOL: u8 = 255;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub struct Cell {
    /// 0 empty, 1..=127 a note, OFF note off
    pub note: u8,
    /// 0..=15, or NO_VOL
    pub vol: u8,
    /// effect: 0 none, else its hex digit (0x0..=0xF) + 1
    pub fx: u8,
    pub param: u8,
}

impl Default for Cell {
    fn default() -> Self {
        Cell { note: 0, vol: NO_VOL, fx: 0, param: 0 }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Pattern {
    #[serde(deserialize_with = "pad_rows")]
    pub rows: Vec<[Cell; MAX_CHANS]>,
}

impl Pattern {
    pub fn new(n: usize) -> Self {
        Pattern { rows: vec![[Cell::default(); MAX_CHANS]; n] }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Song {
    pub patterns: Vec<Pattern>,
    pub order: Vec<u8>,
    /// each channel's sound: a chip patch, or (by `kind`) a General MIDI program or drum kit
    #[serde(deserialize_with = "pad")]
    pub inst: [usize; MAX_CHANS],
    /// ticks per row (rows are 16ths of the tempo)
    pub speed: u8,
    #[serde(deserialize_with = "pad")]
    pub mute: [bool; MAX_CHANS],
    /// the orders matrix: at each place in the order, which pattern each channel plays (its own
    /// column of it). Songs from before it have none: every channel plays `order`'s pattern.
    #[serde(deserialize_with = "pad_rows")]
    pub chan_order: Vec<[u8; MAX_CHANS]>,
    /// how many channels it has, and the system it's for (SYSTEMS)
    pub chans: u8,
    pub system: u8,
    #[serde(deserialize_with = "pad")]
    pub kind: [Kind; MAX_CHANS],
    /// each channel's macros (empty: none)
    pub macros: Vec<Macro>,
}

/// A channel's macros, stepped once a tick from the start of each note (as in Furnace): a volume
/// shape (0..=15 a tick) and an arpeggio (semitones a tick). Each holds its last step at the end,
/// or loops.
#[derive(Clone, Serialize, Deserialize, PartialEq, Default, Debug)]
#[serde(default)]
pub struct Macro {
    pub vol: Vec<u8>,
    pub vol_loop: bool,
    pub arp: Vec<i8>,
    pub arp_loop: bool,
}

impl Macro {
    fn at<T: Copy>(v: &[T], looped: bool, t: u32) -> Option<T> {
        if v.is_empty() {
            return None;
        }
        let i = t as usize;
        Some(if looped { v[i % v.len()] } else { v[i.min(v.len() - 1)] })
    }
    pub fn vol_at(&self, t: u32) -> Option<u8> {
        Self::at(&self.vol, self.vol_loop, t)
    }
    pub fn arp_at(&self, t: u32) -> Option<i8> {
        Self::at(&self.arp, self.arp_loop, t)
    }
}

/// A system a song can be for: (name, its channels' names, what plays each, what it's like).
/// The sample systems play General MIDI instruments through their own character.
pub struct System {
    pub name: &'static str,
    pub chans: &'static [(&'static str, Kind, usize)],
    pub about: &'static str,
}

pub const SYSTEMS: [System; 7] = [
    System { name: "NES", chans: &[("PULSE 1", Kind::Chip, 1), ("PULSE 2", Kind::Chip, 2), ("TRIANGLE", Kind::Chip, 3), ("NOISE", Kind::Chip, 4)], about: "Nintendo (1983): two pulse waves, a stepped triangle for bass, noise for drums." },
    System { name: "Game Boy", chans: &[("PULSE 1", Kind::Chip, 5), ("PULSE 2", Kind::Chip, 5), ("WAVE", Kind::Chip, 6), ("NOISE", Kind::Chip, 4)], about: "Game Boy (1989): two pulses, a little wavetable channel, noise." },
    System { name: "Master System", chans: &[("SQUARE 1", Kind::Chip, 14), ("SQUARE 2", Kind::Chip, 14), ("SQUARE 3", Kind::Chip, 14), ("NOISE", Kind::Chip, 4)], about: "Sega Master System (1985): three square waves and noise (the SN76489)." },
    System { name: "C64 SID", chans: &[("VOICE 1", Kind::Chip, 7), ("VOICE 2", Kind::Chip, 8), ("VOICE 3", Kind::Chip, 9)], about: "Commodore 64 (1982): three voices with pulse-width sweeps and a resonant filter." },
    System {
        name: "Sega Genesis",
        chans: &[("FM 1", Kind::Chip, 10), ("FM 2", Kind::Chip, 11), ("FM 3", Kind::Chip, 12), ("FM 4", Kind::Chip, 13), ("FM 5", Kind::Chip, 10), ("FM 6", Kind::Chip, 12), ("PSG 1", Kind::Chip, 14), ("PSG 2", Kind::Chip, 14), ("NOISE", Kind::Chip, 4)],
        about: "Sega Genesis / Mega Drive (1988): six FM channels (the YM2612's bass, brass and keys) and the Master System's squares and noise.",
    },
    System {
        name: "SNES",
        chans: &[("STRINGS", Kind::Sample, 48), ("FLUTE", Kind::Sample, 73), ("HARP", Kind::Sample, 46), ("BASS", Kind::Sample, 33), ("BRASS", Kind::Sample, 61), ("CHOIR", Kind::Sample, 52), ("BELLS", Kind::Sample, 11), ("DRUMS", Kind::Kit, 0)],
        about: "Super Nintendo (1990): eight sample channels, softly filtered, and its echo. Any General MIDI instrument plays in it.",
    },
    System {
        name: "Amiga",
        chans: &[("PAULA 1", Kind::Kit, 0), ("PAULA 2", Kind::Sample, 38), ("PAULA 3", Kind::Sample, 81), ("PAULA 4", Kind::Sample, 48)],
        about: "Amiga (1985): four 8-bit sample channels, two hard left and two hard right — the MOD-file sound.",
    },
];

impl System {
    /// the sample systems' character: (which, 0 none · 1 SNES · 2 Amiga)
    pub fn fx(i: usize) -> u8 {
        match SYSTEMS.get(i).map(|s| s.name) {
            Some("SNES") => 1,
            Some("Amiga") => 2,
            _ => 0,
        }
    }
}

impl Song {
    /// A four-channel NES song with these sounds.
    pub fn four(patterns: Vec<Pattern>, order: Vec<u8>, inst4: [usize; CHANS]) -> Song {
        let mut inst = [0usize; MAX_CHANS];
        inst[..CHANS].copy_from_slice(&inst4);
        Song { patterns, order, inst, speed: 6, mute: [false; MAX_CHANS], chan_order: Vec::new(), chans: CHANS as u8, system: 0, kind: [Kind::Chip; MAX_CHANS], macros: Vec::new() }
    }

    /// Make it a song for system `i`: its channels, names and sounds (the patterns stay).
    pub fn set_system(&mut self, i: usize) {
        let sys = &SYSTEMS[i.min(SYSTEMS.len() - 1)];
        self.system = i as u8;
        self.chans = sys.chans.len() as u8;
        for (c, (_, k, inst)) in sys.chans.iter().enumerate() {
            self.kind[c] = *k;
            self.inst[c] = *inst;
        }
    }

    /// A channel's name: the system's, or its number past them.
    pub fn chan_name(&self, c: usize) -> String {
        SYSTEMS.get(self.system as usize).and_then(|s| s.chans.get(c)).map(|x| x.0.to_string()).unwrap_or_else(|| format!("CH {}", c + 1))
    }

    /// The matrix the same length as the order (filled from it), and `order` kept as channel 1's
    /// pattern (it sets how long each place lasts).
    pub fn norm(&mut self) {
        let n = self.order.len();
        self.chan_order.truncate(n);
        while self.chan_order.len() < n {
            let p = self.order[self.chan_order.len()];
            self.chan_order.push([p; MAX_CHANS]);
        }
        self.chans = self.chans.clamp(1, MAX_CHANS as u8);
        let np = self.patterns.len().max(1) as u8;
        for (o, row) in self.chan_order.iter_mut().enumerate() {
            for p in row.iter_mut() {
                *p = (*p).min(np - 1);
            }
            self.order[o] = row[0];
        }
    }

    /// The pattern channel `c` plays at place `o` in the order.
    pub fn pat_of(&self, o: usize, c: usize) -> usize {
        self.chan_order.get(o).map(|r| r[c] as usize).or_else(|| self.order.get(o).map(|p| *p as usize)).unwrap_or(0)
    }
}

impl Default for Song {
    fn default() -> Self {
        demo()
    }
}


/// the samples each channel's scope keeps (the latest ones), and the points it shows
pub const SCOPE_RING: usize = 1024;
pub const SCOPE_PTS: usize = 128;

/// Messages from the UI to the sequencer in the audio thread.
pub enum Msg {
    Song(std::sync::Arc<Song>),
    /// play from this order position and row; `one` = loop just that pattern
    Play { order: usize, row: usize, one: bool },
    Stop,
    /// hear a note while typing it in
    Preview { ch: usize, note: u8 },
    /// the loaded SoundFont (the sample channels play from it)
    SoundFont(std::sync::Arc<rustysynth::SoundFont>),
}

#[derive(Clone, Copy, Default)]
struct Chan {
    note: Option<u8>,
    fx: u8,
    param: u8,
    offset: f32,
    vib: f32,
    /// the offset last sent to the voice (a sample voice's bend is only sent when it moves)
    applied: f32,
    /// the row's volume (0..=127), the volume last sent, and the ticks since the note began (macros)
    base: u8,
    sent_vol: u8,
    mt: u32,
}

/// A tracker channel's voice: a chip player, or its own little SoundFont synth with the system's
/// character on it (SNES: soft filtering; Amiga: 8-bit, a lower rate, hard left or right).
pub enum Voice {
    Chip(crate::chip::Player),
    Sample { syn: Box<rustysynth::Synthesizer>, ch: i32, fx: u8, side: f32, hold: [f32; 2], held: f32, lp: [[f32; 2]; 2], sr: f32 },
    /// a sample channel with no SoundFont loaded yet
    Quiet,
}

/// Sample voices against the chip voices (the tracker bus is turned well down for the chips)
const SAMPLE_GAIN: f32 = 4.0;
/// the sample channels' pitch-bend range, for slides and vibrato
const BEND_RANGE: f32 = 24.0;

impl Voice {
    fn new(kind: Kind, inst: usize, sr: f32, sf: Option<&std::sync::Arc<rustysynth::SoundFont>>, fx: u8, c: usize) -> Voice {
        match kind {
            Kind::Chip => Voice::Chip(crate::chip::Player::new(crate::chip::PATCHES[inst.min(crate::chip::PATCHES.len() - 1)], sr)),
            Kind::Sample | Kind::Kit => {
                let Some(sf) = sf else { return Voice::Quiet };
                let mut st = rustysynth::SynthesizerSettings::new(sr as i32);
                st.maximum_polyphony = 16;
                st.enable_reverb_and_chorus = false;
                let Ok(mut syn) = rustysynth::Synthesizer::new(sf, &st) else { return Voice::Quiet };
                let ch = if kind == Kind::Kit { 9 } else { 0 };
                syn.process_midi_message(ch, 0xC0, inst.min(127) as i32, 0);
                // a wide bend range, so the slide and vibrato effects can reach
                for (cc, v) in [(101, 0), (100, 0), (6, BEND_RANGE as i32), (38, 0), (91, 0), (93, 0)] {
                    syn.process_midi_message(ch, 0xB0, cc, v);
                }
                // the Amiga's four: left, right, right, left
                let side = if fx == 2 { if matches!(c % 4, 0 | 3) { -1.0 } else { 1.0 } } else { 0.0 };
                Voice::Sample { syn: Box::new(syn), ch, fx, side, hold: [0.0; 2], held: 0.0, lp: [[0.0; 2]; 2], sr }
            }
        }
    }

    fn note_on(&mut self, k: u8, v: u8) {
        match self {
            Voice::Chip(p) => p.note_on(k, v),
            Voice::Sample { syn, ch, .. } => syn.note_on(*ch, k as i32, v as i32),
            Voice::Quiet => {}
        }
    }

    fn note_off(&mut self, k: u8) {
        match self {
            Voice::Chip(p) => p.note_off(k),
            Voice::Sample { syn, ch, .. } => syn.note_off(*ch, k as i32),
            Voice::Quiet => {}
        }
    }

    fn cc(&mut self, n: u8, v: u8) {
        match self {
            Voice::Chip(p) => p.cc(n, v),
            Voice::Sample { syn, ch, .. } => syn.process_midi_message(*ch, 0xB0, n as i32, v as i32),
            Voice::Quiet => {}
        }
    }

    fn all_off(&mut self, hard: bool) {
        match self {
            Voice::Chip(p) => p.all_off(hard),
            Voice::Sample { syn, ch, .. } => syn.process_midi_message(*ch, 0xB0, if hard { 120 } else { 123 }, 0),
            Voice::Quiet => {}
        }
    }

    /// semitones off the note (the slide, arpeggio and vibrato effects)
    fn set_offset(&mut self, x: f32) {
        match self {
            Voice::Chip(p) => p.offset = x,
            Voice::Sample { syn, ch, .. } => {
                let v = (8192.0 + x.clamp(-BEND_RANGE, BEND_RANGE) / BEND_RANGE * 8191.0) as i32;
                syn.process_midi_message(*ch, 0xE0, v & 0x7F, (v >> 7) & 0x7F);
            }
            Voice::Quiet => {}
        }
    }

    /// Into (zeroed) buffers.
    fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        match self {
            Voice::Chip(p) => p.render(l, r),
            Voice::Sample { syn, fx, side, hold, held, lp, sr, .. } => {
                syn.render(l, r);
                // SNES: the gaussian interpolation's soft top (≈7 kHz); Amiga: ≈16.7 kHz playback,
                // 8-bit, its output filter (≈4.4 kHz is the "LED" one; this is the always-on one, ≈7 kHz)
                let fc = 7000.0f32;
                let a = 1.0 - (-std::f32::consts::TAU * fc / *sr).exp();
                let step = 16726.0 / *sr;
                for i in 0..l.len() {
                    let mut x = [l[i] * SAMPLE_GAIN, r[i] * SAMPLE_GAIN];
                    if *fx == 2 {
                        *held += step;
                        if *held >= 1.0 {
                            *held -= 1.0;
                            *hold = [(x[0] * 127.0).round() / 127.0, (x[1] * 127.0).round() / 127.0];
                        }
                        x = *hold;
                    }
                    if *fx != 0 {
                        for c in 0..2 {
                            lp[c][0] += (x[c] - lp[c][0]) * a;
                            lp[c][1] += (lp[c][0] - lp[c][1]) * a;
                            x[c] = if *fx == 1 { lp[c][1] } else { lp[c][0] };
                        }
                    }
                    if *side != 0.0 {
                        let m = 0.5 * (x[0] + x[1]);
                        x = if *side < 0.0 { [m * 1.4, 0.0] } else { [0.0, m * 1.4] };
                    }
                    l[i] = x[0];
                    r[i] = x[1];
                }
            }
            Voice::Quiet => {}
        }
    }
}

pub struct Seq {
    song: std::sync::Arc<Song>,
    players: Vec<Voice>,
    /// what each voice was made for: (kind, sound, system character)
    vkey: [(Kind, usize, u8); MAX_CHANS],
    /// the loaded SoundFont, for the sample channels
    sf: Option<std::sync::Arc<rustysynth::SoundFont>>,
    sr: f32,
    pub playing: bool,
    one: bool,
    pub order: usize,
    pub row: usize,
    tick: u32,
    next: f64,
    speed: u8,
    ch: [Chan; MAX_CHANS],
    /// a previewed note and the beat it stops on
    preview: [Option<(u8, f64)>; MAX_CHANS],
    start_pending: Option<(usize, usize, bool)>,
    /// each channel on its own (for the scopes): a scratch block, and a ring of its latest samples
    scratch: [Vec<f32>; 2],
    ring: Box<[[f32; SCOPE_RING]; MAX_CHANS]>,
    ring_at: usize,
    /// the beat its first row played on (the grid's downbeat when the tracker went first)
    pub start_beat: f64,
    /// the SNES's echo: a stereo delay line, its write position, and the low-pass in its loop
    echo: [Vec<f32>; 2],
    echo_at: usize,
    echo_lp: [f32; 2],
}

impl Seq {
    pub fn new(sr: f32) -> Self {
        let song = std::sync::Arc::new(Song::four(vec![Pattern::new(16)], vec![0], [1, 2, 3, 4]));
        let mut s = Seq {
            players: Vec::new(),
            vkey: [(Kind::Chip, usize::MAX, 0); MAX_CHANS],
            sf: None,
            song,
            sr,
            playing: false,
            one: false,
            order: 0,
            row: 0,
            tick: 0,
            next: 0.0,
            speed: 6,
            ch: [Chan::default(); MAX_CHANS],
            preview: [None; MAX_CHANS],
            start_pending: None,
            scratch: [vec![0.0; 4096], vec![0.0; 4096]],
            ring: Box::new([[0.0; SCOPE_RING]; MAX_CHANS]),
            ring_at: 0,
            start_beat: 0.0,
            echo: [vec![0.0; (sr * 0.5) as usize], vec![0.0; (sr * 0.5) as usize]],
            echo_at: 0,
            echo_lp: [0.0; 2],
        };
        s.voices(true);
        s
    }

    /// Make the voices the song asks for (only the ones that changed, unless `all`).
    fn voices(&mut self, all: bool) {
        let fx = System::fx(self.song.system as usize);
        while self.players.len() < MAX_CHANS {
            self.players.push(Voice::Quiet);
        }
        for c in 0..MAX_CHANS {
            let key = (self.song.kind[c], self.song.inst[c], fx);
            if all || key != self.vkey[c] {
                self.players[c].all_off(true);
                self.players[c] = Voice::new(key.0, key.1, self.sr, self.sf.as_ref(), fx, c);
                self.vkey[c] = key;
            }
        }
    }

    /// a new sample rate: the same song, new players
    pub fn set_sr(&mut self, sr: f32) {
        self.sr = sr;
        self.echo = [vec![0.0; (sr * 0.5) as usize], vec![0.0; (sr * 0.5) as usize]];
        self.echo_at = 0;
        self.voices(true);
    }

    pub fn msg(&mut self, m: Msg) {
        match m {
            Msg::Song(s) => {
                self.song = s;
                self.voices(false);
                for c in 0..MAX_CHANS {
                    if self.song.mute[c] || c >= self.song.chans as usize {
                        self.players[c].all_off(false);
                    }
                }
                self.order = self.order.min(self.song.order.len().saturating_sub(1));
            }
            Msg::SoundFont(sf) => {
                self.sf = Some(sf);
                // the sample channels, on the new bank
                for c in 0..MAX_CHANS {
                    if self.vkey[c].0 != Kind::Chip {
                        self.vkey[c].1 = usize::MAX;
                    }
                }
                self.voices(false);
            }
            Msg::Play { order, row, one } => self.start_pending = Some((order, row, one)),
            Msg::Stop => {
                self.playing = false;
                for p in self.players.iter_mut() {
                    p.all_off(false);
                    p.set_offset(0.0);
                }
                self.ch = [Chan::default(); MAX_CHANS];
            }
            Msg::Preview { ch, note } => {
                if ch < MAX_CHANS && !self.playing {
                    if let Some((n, _)) = self.preview[ch].take() {
                        self.players[ch].note_off(n);
                    }
                    self.players[ch].set_offset(0.0);
                    self.players[ch].cc(11, 127);
                    self.players[ch].note_on(note, 100);
                    self.preview[ch] = Some((note, f64::NAN));
                }
            }
        }
    }

    /// Run the sequencer over the beats [b0, b1). `bar` is the shared grid (when its bars began and
    /// how long they are; None when nothing else is running): a start waits for the next bar
    /// began and how long its bars are (None when it's stopped): a start waits for the next bar
    /// line so the two play together, odd meters included.
    pub fn advance(&mut self, b0: f64, b1: f64, bar: Option<(f64, f64)>) {
        for c in 0..MAX_CHANS {
            if let Some((n, until)) = self.preview[c] {
                if until.is_nan() {
                    self.preview[c] = Some((n, b0 + 0.75));
                } else if b0 >= until {
                    self.players[c].note_off(n);
                    self.preview[c] = None;
                }
            }
        }
        if let Some((order, row, one)) = self.start_pending.take() {
            for p in self.players.iter_mut() {
                p.all_off(false);
            }
            self.playing = true;
            self.one = one;
            self.order = order.min(self.song.order.len().saturating_sub(1));
            self.row = row;
            self.tick = 0;
            self.speed = self.song.speed.clamp(1, 31);
            self.ch = [Chan::default(); MAX_CHANS];
            self.next = match bar {
                Some((o, len)) if len > 0.0 => o + ((b0 - o) / len - 1e-9).ceil() * len,
                _ => b0,
            };
            self.start_beat = self.next;
        }
        if !self.playing {
            return;
        }
        while self.next < b1 {
            self.do_tick();
            self.next += 0.25 / self.speed.max(1) as f64;
        }
    }

    fn do_tick(&mut self) {
        // a second handle on the song (no copying on the audio thread)
        let song = self.song.clone();
        // place `order` lasts as long as channel 1's pattern there; each channel reads its own
        let Some(pat) = song.order.get(self.order).and_then(|_| song.patterns.get(song.pat_of(self.order, 0))) else {
            self.playing = false;
            return;
        };
        if self.row >= pat.rows.len() {
            self.row = 0;
        }
        let nch = (song.chans as usize).clamp(1, MAX_CHANS);
        if self.tick == 0 {
            for c in 0..nch {
                let cell = song.patterns.get(song.pat_of(self.order, c)).and_then(|p| p.rows.get(self.row)).map(|r| r[c]).unwrap_or_default();
                let muted = self.song.mute[c];
                let p = &mut self.players[c];
                if cell.vol != NO_VOL {
                    self.ch[c].base = (cell.vol.min(15) as u32 * 127 / 15) as u8;
                }
                if cell.fx == 0xF + 1 {
                    self.speed = cell.param.clamp(1, 31);
                }
                let ch = &mut self.ch[c];
                ch.fx = cell.fx;
                ch.param = cell.param;
                if cell.note == OFF {
                    if let Some(n) = ch.note.take() {
                        p.note_off(n);
                    }
                } else if cell.note > 0 && !muted {
                    if cell.vol == NO_VOL {
                        ch.base = 127;
                    }
                    let old = ch.note.replace(cell.note);
                    ch.offset = 0.0;
                    ch.vib = 0.0;
                    ch.mt = 0;
                    // the volume goes out before the note starts (macros shape it from here)
                    let mv = song.macros.get(c).and_then(|m| m.vol_at(0)).map(|v| v.min(15) as u32).unwrap_or(15);
                    let v = (ch.base as u32 * mv / 15) as u8;
                    p.cc(11, v);
                    ch.sent_vol = v;
                    p.set_offset(0.0);
                    p.note_on(cell.note, 100);
                    if let Some(o) = old {
                        if o != cell.note {
                            p.note_off(o);
                        }
                    }
                }
                if cell.fx == 0 && cell.note == 0 {
                    // no effect this row: back to the note's own pitch
                    ch.offset = 0.0;
                }
            }
        }
        // effects, every tick
        for c in 0..nch {
            let ch = &mut self.ch[c];
            let (x, y) = ((ch.param >> 4) as f32, (ch.param & 15) as f32);
            let off = match ch.fx {
                1 => [0.0, x, y][(self.tick % 3) as usize], // 0xy arpeggio
                2 => {
                    // 1xx slide up, xx/16 semitone a tick
                    if self.tick > 0 {
                        ch.offset += ch.param as f32 / 16.0;
                    }
                    ch.offset
                }
                3 => {
                    if self.tick > 0 {
                        ch.offset -= ch.param as f32 / 16.0;
                    }
                    ch.offset
                }
                5 => {
                    // 4xy vibrato: x speed, y depth (y/8 semitone)
                    ch.vib += x * 0.06 * std::f32::consts::TAU;
                    ch.offset + ch.vib.sin() * y / 8.0
                }
                _ => ch.offset,
            };
            // the macros: the volume shape, and the arpeggio on top of the effects
            let ch = &mut self.ch[c];
            let (mut off, mut vol) = (off, ch.base as u32);
            if let Some(m) = song.macros.get(c) {
                if let Some(a) = m.arp_at(ch.mt) {
                    off += a as f32;
                }
                if let Some(v) = m.vol_at(ch.mt) {
                    vol = vol * v.min(15) as u32 / 15;
                }
            }
            ch.mt = ch.mt.saturating_add(1);
            if vol as u8 != ch.sent_vol {
                ch.sent_vol = vol as u8;
                self.players[c].cc(11, vol as u8);
            }
            if (off - self.ch[c].applied).abs() > 1e-4 {
                self.ch[c].applied = off;
                self.players[c].set_offset(off.clamp(-48.0, 48.0));
            }
        }
        self.tick += 1;
        if self.tick >= self.speed as u32 {
            self.tick = 0;
            self.row += 1;
            if self.row >= pat.rows.len() {
                self.row = 0;
                if !self.one {
                    self.order = (self.order + 1) % self.song.order.len().max(1);
                }
            }
        }
    }

    pub fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        if self.scratch[0].len() < n {
            // (only when a bigger block than ever turns up)
            self.scratch = [vec![0.0; n], vec![0.0; n]];
        }
        let at = self.ring_at;
        let nch = (self.song.chans as usize).clamp(1, MAX_CHANS);
        for (c, p) in self.players.iter_mut().enumerate().take(nch) {
            let [sl, sr] = &mut self.scratch;
            sl[..n].fill(0.0);
            sr[..n].fill(0.0);
            p.render(&mut sl[..n], &mut sr[..n]);
            let ring = &mut self.ring[c];
            for i in 0..n {
                l[i] += sl[i];
                r[i] += sr[i];
                ring[(at + i) % SCOPE_RING] = 0.5 * (sl[i] + sr[i]);
            }
        }
        self.ring_at = (at + n) % SCOPE_RING;
        // the SNES's echo over everything (a quarter second, fed back through a soft filter)
        if System::fx(self.song.system as usize) == 1 && !self.echo[0].is_empty() {
            let len = ((self.sr * 0.24) as usize).min(self.echo[0].len());
            let a = 0.35;
            for i in 0..n {
                let rp = (self.echo_at + self.echo[0].len() - len) % self.echo[0].len();
                for (c, out) in [&mut *l, &mut *r].into_iter().enumerate() {
                    let e = self.echo[c][rp];
                    self.echo_lp[c] += (e - self.echo_lp[c]) * a;
                    let x = out[i];
                    self.echo[c][self.echo_at] = x + self.echo_lp[c] * 0.42;
                    out[i] = x + self.echo_lp[c] * 0.32;
                }
                self.echo_at = (self.echo_at + 1) % self.echo[0].len();
            }
        }
    }

    /// A channel's scope: the latest wave, started on a rising zero crossing so it stands still
    /// (`pts` points over half the ring), scaled -1..1.
    pub fn scope(&self, c: usize, pts: &mut [f32; SCOPE_PTS]) {
        let ring = &self.ring[c];
        let start = self.ring_at + SCOPE_RING / 2; // the oldest half: room to find a crossing
        let get = |i: usize| ring[(start + i) % SCOPE_RING];
        let mut s0 = 0;
        for i in 1..SCOPE_RING / 4 {
            if get(i - 1) <= 0.0 && get(i) > 0.0 {
                s0 = i;
                break;
            }
        }
        let span = SCOPE_RING / 2 - SCOPE_RING / 4;
        let peak = (0..SCOPE_RING / 2).map(|i| get(i).abs()).fold(1e-4f32, f32::max);
        for (k, v) in pts.iter_mut().enumerate() {
            *v = get(s0 + k * span / SCOPE_PTS) / peak.max(0.05);
        }
    }

    /// The note each channel is sounding now (0 = none).
    pub fn sounding(&self, c: usize) -> u8 {
        if c >= MAX_CHANS {
            return 0;
        }
        if self.playing { self.ch[c].note.unwrap_or(0) } else { 0 }
    }
}

/// note number from a name like "C-4" / "F#3"
fn n(s: &str) -> u8 {
    let b = s.as_bytes();
    let pc = match b[0] {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        _ => 11,
    } + if b[1] == b'#' { 1 } else { 0 };
    ((b[2] - b'0') as i32 * 12 + 12 + pc) as u8
}

/// A demo so the tracker doesn't open empty: Noodle's own little tune, an A-minor run over
/// Am–F–C–G with arpeggiated chords, a triangle bass and noise drums.
pub fn demo() -> Song {
    let mut a = Pattern::new(32);
    let mut b = Pattern::new(32);
    let chords = [("A-3", 0x37u8), ("F-3", 0x47), ("C-4", 0x47), ("G-3", 0x47)];
    let bass = ["A-2", "F-2", "C-3", "G-2"];
    let lead_a = ["E-5", "", "A-5", "", "G-5", "", "E-5", "D-5", "C-5", "", "", "", "D-5", "", "E-5", "", "C-5", "", "G-5", "", "F-5", "", "E-5", "", "D-5", "", "", "", "B-4", "", "D-5", ""];
    let lead_b = ["A-5", "", "", "G-5", "", "E-5", "", "", "F-5", "", "E-5", "", "C-5", "", "", "", "E-5", "", "G-5", "", "C-6", "", "B-5", "", "G-5", "", "", "", "D-5", "", "OFF", ""];
    for (p, lead) in [(&mut a, lead_a), (&mut b, lead_b)] {
        for r in 0..32 {
            let bar = r / 8;
            let row = &mut p.rows[r];
            if r % 8 == 0 {
                row[1] = Cell { note: n(chords[bar].0), vol: 9, fx: 1, param: chords[bar].1 };
            }
            if r % 4 == 0 || r % 8 == 6 {
                row[2] = Cell { note: n(bass[bar]) - if r % 8 == 6 { 0 } else { 0 }, ..Cell::default() };
            }
            if r % 4 == 3 {
                row[2] = Cell { note: OFF, ..Cell::default() };
            }
            row[3] = match r % 8 {
                0 => Cell { note: n("C-2"), vol: 15, ..Cell::default() },
                4 => Cell { note: n("A-4"), vol: 13, ..Cell::default() },
                _ if r % 2 == 0 => Cell { note: n("C-7"), vol: 6, ..Cell::default() },
                _ => Cell::default(),
            };
            let l = lead[r];
            if l == "OFF" {
                row[0] = Cell { note: OFF, ..Cell::default() };
            } else if !l.is_empty() {
                // long notes get vibrato
                let long = lead.get(r + 1).is_some_and(|x| x.is_empty()) && lead.get(r + 2).is_some_and(|x| x.is_empty());
                row[0] = Cell { note: n(l), vol: 12, fx: if long { 5 } else { 0 }, param: if long { 0x43 } else { 0 } };
            }
        }
    }
    Song::four(vec![a, b], vec![0, 0, 1, 0], [1, 2, 3, 4])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A channel's macros: the arpeggio steps a tick at a time (looping), the volume follows its shape.
    #[test]
    fn macros_step_every_tick() {
        let mut p = Pattern::new(16);
        p.rows[0][0].note = 60;
        let mut song = Song::four(vec![p], vec![0], [1, 2, 3, 4]);
        song.macros = vec![Macro { vol: vec![15, 8, 4], vol_loop: false, arp: vec![0, 4, 7], arp_loop: true }];
        let mut s = Seq::new(48000.0);
        s.msg(Msg::Song(std::sync::Arc::new(song)));
        s.msg(Msg::Play { order: 0, row: 0, one: false });
        let mut seen = Vec::new();
        let mut vols = Vec::new();
        let tick = 0.25 / 6.0;
        let mut b = 0.0;
        for _ in 0..6 {
            s.advance(b, b + tick * 0.999, None);
            b += tick;
            seen.push(s.ch[0].applied.round() as i32);
            vols.push(s.ch[0].sent_vol);
        }
        assert_eq!(seen, vec![0, 4, 7, 0, 4, 7], "the arpeggio loops");
        assert_eq!(vols[0], 127);
        assert!(vols[1] < vols[0] && vols[2] < vols[1] && vols[5] == vols[2], "the volume falls, then holds: {vols:?}");
    }

    /// A song saved with four channels (before ten) loads, padded, as the NES song it was.
    #[test]
    fn an_old_song_loads() {
        let old = r#"{"patterns":[{"rows":[[{"note":60,"vol":255,"fx":0,"param":0},{"note":0,"vol":255,"fx":0,"param":0},{"note":0,"vol":255,"fx":0,"param":0},{"note":0,"vol":255,"fx":0,"param":0}]]}],"order":[0],"inst":[1,2,3,4],"speed":6,"mute":[false,false,false,false]}"#;
        let mut s: Song = serde_json::from_str(old).unwrap();
        s.norm();
        assert_eq!((s.chans, s.system), (4, 0));
        assert_eq!(s.patterns[0].rows[0][0].note, 60);
        assert_eq!(s.inst[..4], [1, 2, 3, 4]);
        assert_eq!(s.kind[0], Kind::Chip);
        assert_eq!(s.chan_order, vec![[0; MAX_CHANS]]);
    }

    /// The sample systems play from the sound bank: the SNES's eight channels sound, and the
    /// Amiga's first channel is hard left.
    #[test]
    fn snes_and_amiga_play_samples() {
        let sf = std::path::Path::new("/usr/share/sounds/sf2/TimGM6mb.sf2");
        if !sf.exists() {
            return;
        }
        let sf = crate::sounds::load_soundfont(sf, 48000).unwrap().sf;
        for (sys, ch) in [(5usize, 0usize), (6, 1)] {
            let mut p = Pattern::new(16);
            p.rows[0][ch].note = 60;
            let mut song = Song::four(vec![p], vec![0], [1, 2, 3, 4]);
            song.set_system(sys);
            song.norm();
            let mut s = Seq::new(48000.0);
            s.msg(Msg::SoundFont(sf.clone()));
            s.msg(Msg::Song(std::sync::Arc::new(song)));
            s.msg(Msg::Play { order: 0, row: 0, one: false });
            let (mut l, mut r) = (vec![0.0f32; 480], vec![0.0f32; 480]);
            let (mut el, mut er) = (0.0f32, 0.0f32);
            let mut beat = 0.0;
            for _ in 0..40 {
                s.advance(beat, beat + 0.02, None);
                beat += 0.02;
                l.fill(0.0);
                r.fill(0.0);
                s.render(&mut l, &mut r);
                el += l.iter().map(|x| x * x).sum::<f32>();
                er += r.iter().map(|x| x * x).sum::<f32>();
            }
            assert!(el + er > 1e-3, "system {sys} sounds ({el} {er})");
            if sys == 6 {
                // channel 2 of the Amiga is right
                assert!(er > el * 50.0, "Amiga channel 2 hard right ({el} {er})");
            }
        }
    }

    /// Each channel plays its own pattern at a place in the order; a song from before the
    /// matrix plays as it always did.
    #[test]
    fn each_channel_plays_its_own_pattern() {
        let mut a = Pattern::new(16);
        let mut b = Pattern::new(16);
        a.rows[0][0].note = 60; // channel 1 in pattern 0
        a.rows[0][1].note = 62; // channel 2 in pattern 0 (not played: channel 2 plays pattern 1)
        b.rows[0][1].note = 67; // channel 2 in pattern 1
        let mut song = Song::four(vec![a, b], vec![0], [1, 2, 3, 4]);
        song.norm();
        assert_eq!(song.chan_order, vec![[0; MAX_CHANS]], "an old song: every channel on the order's pattern");
        song.chan_order[0][1] = 1;
        song.norm();
        assert_eq!((song.pat_of(0, 0), song.pat_of(0, 1)), (0, 1));
        let mut s = Seq::new(48000.0);
        s.msg(Msg::Song(std::sync::Arc::new(song)));
        s.msg(Msg::Play { order: 0, row: 0, one: false });
        s.advance(0.0, 0.01, None);
        assert_eq!((s.sounding(0), s.sounding(1)), (60, 67), "channel 2 played pattern 1's note");
    }

    #[test]
    fn the_demo_plays_and_loops() {
        let mut s = Seq::new(48000.0);
        s.msg(Msg::Song(std::sync::Arc::new(demo())));
        s.msg(Msg::Play { order: 0, row: 0, one: false });
        let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
        let mut beat = 0.0;
        let bps = 2.0 / 48000.0; // 120 bpm
        let mut peak = 0.0f32;
        // four patterns of 32 rows = 32 beats; run 34
        while beat < 34.0 {
            let b1 = beat + 512.0 * bps;
            s.advance(beat, b1, None);
            l.fill(0.0);
            r.fill(0.0);
            s.render(&mut l, &mut r);
            peak = peak.max(l.iter().fold(0.0f32, |a, &b| a.max(b.abs())));
            beat = b1;
        }
        assert!(peak > 0.01 && peak.is_finite(), "peak {peak}");
        assert_eq!(s.order, 0, "went round the order list");
        assert!(s.row < 12, "row {}", s.row);
    }
}
