// Noodle — FM: a six-operator, 32-algorithm FM synth in the DX7's image (the `dx7` crate, a Rust
// port of Mutable Instruments Plaits' DX7 engine, MIT). It plays DX7 patch banks (.syx files of
// 32 voices, dropped into Noodle's dx7 folder) and a handful of Noodle's own patches.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use dx7::fm::lfo::Lfo;
use dx7::fm::patch::{KeyboardScaling, OpEnvelope, Operator};
use dx7::fm::voice::{Parameters, Voice};
use dx7::Patch;
use std::path::PathBuf;
use std::sync::OnceLock;

const BLOCK: usize = 24;
const POLY: usize = 16;

/// A named patch and where it came from (Noodle's own, or a bank file).
#[derive(Clone)]
pub struct FmPatch {
    pub name: String,
    pub patch: Patch,
    /// output level, evening out Noodle's own patches (measured with --level-survey)
    pub gain: f32,
}

fn op(coarse: u8, fine: u8, detune: u8, level: u8, rate: [u8; 4], lv: [u8; 4], vel: u8) -> Operator {
    Operator {
        envelope: OpEnvelope { rate, level: lv },
        keyboard_scaling: KeyboardScaling { break_point: 39, left_depth: 0, right_depth: 0, left_curve: 0, right_curve: 0 },
        rate_scaling: 3,
        amp_mod_sensitivity: 0,
        velocity_sensitivity: vel,
        level,
        mode: 0,
        coarse,
        fine,
        detune,
    }
}

fn off() -> Operator {
    op(1, 0, 7, 0, [99, 99, 99, 99], [0, 0, 0, 0], 0)
}

fn named(name: &str, algorithm: u8, feedback: u8, ops: [Operator; 6], vib: (u8, u8, u8)) -> FmPatch {
    let mut p = Patch::default();
    for (i, o) in ops.into_iter().enumerate() {
        p.set_op(i + 1, o);
    }
    p.algorithm = algorithm - 1;
    p.feedback = feedback;
    p.transpose = 24;
    p.modulations.rate = vib.0;
    p.modulations.delay = vib.1;
    p.modulations.pitch_mod_depth = vib.2;
    p.modulations.pitch_mod_sensitivity = if vib.2 > 0 { 3 } else { 0 };
    p.modulations.waveform = 4; // sine
    let mut n = [' '; 10];
    for (i, c) in name.chars().take(10).enumerate() {
        n[i] = c;
    }
    p.name = n;
    FmPatch { name: format!("FM {name}"), patch: p, gain: 1.0 }
}

/// Noodle's own FM patches (designed here, not copies of anyone's): ops are numbered as on a
/// DX7, 1–6; the algorithm numbers are the DX7's.
pub fn own_patches() -> Vec<FmPatch> {
    let gains = [("FM BASS", 1.5), ("SOLID BASS", 2.4), ("HOUSE PIANO", 1.5), ("MARIMBA", 1.9), ("CLAV", 3.2), ("BELLS", 0.8)];
    let mut v = own_patches_raw();
    for p in v.iter_mut() {
        if let Some(g) = gains.iter().find(|g| p.name.ends_with(g.0) && !(g.0 == "FM BASS" && p.name != "FM BASS")) {
            p.gain = g.1;
        }
    }
    v
}

fn own_patches_raw() -> Vec<FmPatch> {
    vec![
        // algorithm 5: three modulator→carrier pairs. A tine (×14, quick decay) over a body pair.
        named(
            "E.PIANO",
            5,
            0,
            [
                op(1, 0, 7, 91, [96, 25, 25, 67], [99, 75, 0, 0], 2),
                op(14, 0, 7, 58, [95, 50, 35, 78], [99, 30, 0, 0], 7),
                op(1, 0, 10, 91, [95, 20, 20, 50], [99, 95, 0, 0], 2),
                op(1, 0, 4, 76, [95, 29, 20, 50], [99, 95, 0, 0], 6),
                off(),
                off(),
            ],
            (0, 0, 0),
        ),
        named(
            "BASS",
            5,
            6,
            [
                op(0, 0, 7, 99, [99, 40, 30, 70], [99, 85, 0, 0], 2),
                op(0, 0, 7, 82, [99, 55, 30, 70], [99, 60, 0, 0], 5),
                op(0, 0, 8, 90, [99, 40, 30, 70], [99, 80, 0, 0], 2),
                op(1, 0, 6, 70, [99, 70, 30, 70], [99, 40, 0, 0], 5),
                off(),
                off(),
            ],
            (0, 0, 0),
        ),
        named(
            "BELLS",
            5,
            0,
            [
                op(1, 0, 7, 99, [99, 22, 15, 48], [99, 60, 0, 0], 2),
                op(3, 50, 7, 74, [99, 24, 15, 48], [99, 50, 0, 0], 5),
                op(2, 0, 9, 90, [99, 30, 20, 48], [99, 50, 0, 0], 2),
                op(7, 0, 5, 64, [99, 35, 20, 48], [99, 40, 0, 0], 5),
                off(),
                off(),
            ],
            (0, 0, 0),
        ),
        named(
            "BRASS",
            5,
            5,
            [
                op(1, 0, 7, 99, [70, 40, 30, 60], [99, 95, 90, 0], 1),
                op(1, 0, 7, 80, [62, 40, 30, 60], [99, 90, 82, 0], 4),
                op(1, 0, 11, 96, [70, 40, 30, 60], [99, 95, 90, 0], 1),
                op(1, 0, 3, 76, [60, 40, 30, 60], [99, 88, 80, 0], 4),
                off(),
                off(),
            ],
            (35, 30, 8),
        ),
        named(
            "MARIMBA",
            5,
            0,
            [
                op(1, 0, 7, 99, [99, 40, 25, 50], [99, 50, 0, 0], 3),
                op(4, 0, 7, 62, [99, 75, 40, 60], [99, 0, 0, 0], 6),
                op(4, 0, 7, 70, [99, 55, 30, 50], [99, 0, 0, 0], 3),
                op(10, 0, 7, 50, [99, 80, 40, 60], [99, 0, 0, 0], 6),
                off(),
                off(),
            ],
            (0, 0, 0),
        ),
        // algorithm 32: six sines, an organ's drawbars
        named(
            "ORGAN",
            32,
            0,
            [
                op(0, 0, 7, 81, [99, 99, 99, 80], [99, 99, 99, 0], 0),
                op(1, 0, 8, 88, [99, 99, 99, 80], [99, 99, 99, 0], 0),
                op(2, 0, 6, 77, [99, 99, 99, 80], [99, 99, 99, 0], 0),
                op(3, 0, 7, 67, [99, 99, 99, 80], [99, 99, 99, 0], 0),
                op(4, 0, 8, 63, [99, 99, 99, 80], [99, 99, 99, 0], 0),
                op(6, 0, 7, 55, [99, 99, 99, 80], [99, 99, 99, 0], 0),
            ],
            (60, 0, 4),
        ),
        named(
            "CLAV",
            5,
            6,
            [
                op(1, 0, 7, 99, [99, 50, 35, 75], [99, 40, 0, 0], 3),
                op(3, 0, 7, 78, [99, 60, 35, 75], [99, 30, 0, 0], 6),
                op(1, 0, 9, 90, [99, 55, 35, 75], [99, 35, 0, 0], 3),
                op(5, 0, 5, 66, [99, 70, 35, 75], [99, 20, 0, 0], 6),
                off(),
                off(),
            ],
            (0, 0, 0),
        ),
        // a bright, bell-edged house piano, after the early-90s workstation one
        named(
            "HOUSE PIANO",
            5,
            0,
            [
                op(1, 0, 7, 92, [99, 40, 25, 60], [99, 70, 0, 0], 2),
                op(1, 0, 7, 78, [99, 60, 30, 70], [99, 40, 0, 0], 6),
                op(1, 0, 10, 90, [99, 35, 25, 60], [99, 75, 0, 0], 2),
                op(4, 0, 5, 62, [99, 70, 30, 70], [99, 20, 0, 0], 7),
                op(1, 0, 4, 80, [99, 30, 25, 60], [99, 80, 0, 0], 1),
                op(14, 0, 7, 50, [99, 85, 40, 70], [99, 0, 0, 0], 7),
            ],
            (0, 0, 0),
        ),
        // a punchy, woody FM bass with lots of feedback, the kind on every 90s dance record
        named(
            "SOLID BASS",
            5,
            7,
            [
                op(0, 0, 7, 99, [99, 50, 30, 75], [99, 80, 0, 0], 2),
                op(0, 0, 7, 84, [99, 70, 35, 75], [99, 50, 0, 0], 5),
                op(0, 0, 8, 90, [99, 45, 30, 75], [99, 80, 0, 0], 2),
                op(1, 0, 6, 72, [99, 75, 35, 75], [99, 30, 0, 0], 5),
                off(),
                off(),
            ],
            (0, 0, 0),
        ),
        named(
            "GLASS PAD",
            5,
            0,
            [
                op(1, 0, 7, 99, [35, 30, 20, 50], [99, 90, 85, 0], 1),
                op(2, 1, 7, 72, [30, 25, 20, 50], [99, 85, 80, 0], 3),
                op(1, 0, 12, 97, [33, 30, 20, 50], [99, 90, 85, 0], 1),
                op(5, 2, 2, 60, [28, 25, 20, 50], [99, 80, 75, 0], 3),
                off(),
                off(),
            ],
            (30, 40, 6),
        ),
    ]
}

/// The DX7 bank files: Noodle's dx7 folder (and next to the program).
pub fn bank_dirs() -> Vec<PathBuf> {
    vec![crate::sounds::user_dir().join("dx7")]
}

/// A DX7 32-voice bank, checked before it's read (a wrong file is skipped, not a crash).
fn read_bank(path: &std::path::Path) -> Option<Vec<FmPatch>> {
    let b = std::fs::read(path).ok()?;
    if b.len() != 4104 || b[..6] != [0xF0, 0x43, 0x00, 0x09, 0x20, 0x00] {
        return None;
    }
    let bank = dx7::PatchBank::new(&b);
    let file = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    Some(bank.patches.iter().map(|p| FmPatch { name: format!("{} · {}", p.name(), file), patch: *p, gain: 1.0 }).collect())
}

/// Every FM patch: Noodle's own, then each bank file's 32 in turn. Read once.
pub fn patches() -> &'static Vec<FmPatch> {
    static ALL: OnceLock<Vec<FmPatch>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut v = own_patches();
        for d in bank_dirs() {
            let _ = std::fs::create_dir_all(&d);
            let mut files: Vec<PathBuf> = std::fs::read_dir(&d).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e.eq_ignore_ascii_case("syx")).unwrap_or(false)).collect()).unwrap_or_default();
            files.sort();
            for f in files {
                if let Some(b) = read_bank(&f) {
                    v.extend(b);
                }
            }
        }
        v
    })
}

struct FmVoice {
    v: Voice,
    key: u8,
    gate: bool,
    vel: f32,
    age: u64,
    quiet: usize,
    /// per-note expression: bend (semitones), brightness (0..1), gain
    xb: f32,
    xt: f32,
    xg: f32,
}

/// A polyphonic FM player (16 voices).
pub struct Player {
    patch: Patch,
    sr: f32,
    voices: Vec<FmVoice>,
    lfo: Lfo,
    bend: f32,
    mod_wheel: f32,
    sustain: bool,
    held: Vec<u8>,
    clock: u64,
    buf: Vec<f32>,
    pending: Vec<f32>,
    gain: f32,
}

impl Player {
    pub fn new(patch: Patch, sr: f32) -> Self {
        let mut lfo = Lfo::new();
        lfo.init(sr);
        lfo.set(&patch.modulations);
        lfo.reset();
        Player { patch, sr, voices: Vec::with_capacity(POLY), lfo, bend: 0.0, mod_wheel: 0.0, sustain: false, held: Vec::new(), clock: 0, buf: vec![0.0; BLOCK * 3], pending: Vec::new(), gain: 1.0 }
    }

    /// A new patch while playing (the FM device's knobs): the next notes play it.
    pub fn set_patch(&mut self, p: Patch) {
        self.patch = p;
        self.lfo.set(&p.modulations);
    }

    pub fn with_gain(mut self, g: f32) -> Self {
        self.gain = g;
        self
    }

    pub fn note_on(&mut self, k: u8, vel: u8) {
        self.clock += 1;
        // the same key again: that voice starts over; otherwise a free voice, or the oldest
        let idx = self.voices.iter().position(|v| v.key == k).or_else(|| if self.voices.len() < POLY { None } else { self.voices.iter().enumerate().min_by_key(|(_, v)| (v.gate, v.age)).map(|(i, _)| i) });
        let fresh = FmVoice { v: Voice::new(self.patch, self.sr), key: k, gate: true, vel: vel as f32 / 127.0, age: self.clock, quiet: 0, xb: 0.0, xt: 0.5, xg: 1.0 };
        match idx {
            Some(i) => self.voices[i] = fresh,
            None => self.voices.push(fresh),
        }
        self.held.retain(|h| *h != k);
        self.held.push(k);
    }

    /// Per-note expression for `k`: bend (semitones), timbre (the FM brightness), pressure.
    pub fn expr(&mut self, k: u8, bend: f32, timbre: f32, press: f32) {
        for v in self.voices.iter_mut().filter(|v| v.key == k && v.gate) {
            v.xb = bend;
            v.xt = timbre.clamp(0.0, 1.0);
            v.xg = 0.35 + press.clamp(0.0, 1.0) * 1.3;
        }
    }

    pub fn note_off(&mut self, k: u8) {
        self.held.retain(|h| *h != k);
        if self.sustain {
            return;
        }
        for v in self.voices.iter_mut().filter(|v| v.key == k) {
            v.gate = false;
        }
    }

    pub fn cc(&mut self, c: u8, v: u8) {
        match c {
            1 => self.mod_wheel = v as f32 / 127.0,
            64 => {
                self.sustain = v >= 64;
                if !self.sustain {
                    let held = self.held.clone();
                    for vo in self.voices.iter_mut().filter(|vo| !held.contains(&vo.key)) {
                        vo.gate = false;
                    }
                }
            }
            120 | 123 => self.all_off(c == 120),
            _ => {}
        }
    }

    pub fn bend(&mut self, v14: i32) {
        self.bend = (v14 - 8192) as f32 / 8192.0 * 2.0;
    }

    pub fn all_off(&mut self, hard: bool) {
        if hard {
            self.voices.clear();
        } else {
            for v in self.voices.iter_mut() {
                v.gate = false;
            }
        }
        self.held.clear();
    }

    pub fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        let mut i = 0;
        // samples left over from the last 24-sample block
        while i < n && !self.pending.is_empty() {
            let s = self.pending.remove(0);
            l[i] += s;
            r[i] += s;
            i += 1;
        }
        while i < n {
            self.lfo.step(BLOCK as f32);
            let pm = self.lfo.pitch_mod() * (1.0 + 2.0 * self.mod_wheel);
            let am = self.lfo.amp_mod();
            let mut mix = [0.0f32; BLOCK];
            for vo in self.voices.iter_mut() {
                let params = Parameters { gate: vo.gate, sustain: false, note: vo.key as f32 + self.bend + vo.xb, velocity: vo.vel, brightness: vo.xt, envelope_control: 0.5, pitch_mod: pm, amp_mod: am };
                self.buf.iter_mut().for_each(|x| *x = 0.0);
                vo.v.render_temp(&params, &mut self.buf);
                let mut peak = 0.0f32;
                for (j, m) in mix.iter_mut().enumerate() {
                    let s = self.buf[j] * vo.xg;
                    *m += s;
                    peak = peak.max(s.abs());
                }
                if !vo.gate && peak < 4e-4 {
                    vo.quiet += BLOCK;
                } else {
                    vo.quiet = 0;
                }
            }
            let sr = self.sr as usize;
            self.voices.retain(|v| v.gate || v.quiet < sr / 10);
            for s in mix {
                let s = s * 0.25 * self.gain;
                if i < n {
                    l[i] += s;
                    r[i] += s;
                    i += 1;
                } else {
                    self.pending.push(s);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pitch(x: &[f32], sr: f32) -> f32 {
        // autocorrelation peak between 50 Hz and 2 kHz
        let lo = (sr / 2000.0) as usize;
        let hi = (sr / 50.0) as usize;
        let mut best = (0usize, f32::MIN);
        for lag in lo..hi {
            let c: f32 = x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum();
            if c > best.1 {
                best = (lag, c);
            }
        }
        sr / best.0 as f32
    }

    #[test]
    fn a_bank_file_reads_and_a_bad_one_is_skipped() {
        // a real 32-voice bank, if one's at hand (NOODLE_TEST_SYX), and junk
        if let Ok(p) = std::env::var("NOODLE_TEST_SYX") {
            let b = read_bank(std::path::Path::new(&p)).expect("bank");
            assert_eq!(b.len(), 32);
            let mut pl = Player::new(b[0].patch, 48000.0);
            pl.note_on(60, 100);
            let (mut l, mut r) = (vec![0.0; 4800], vec![0.0; 4800]);
            pl.render(&mut l, &mut r);
            assert!(l.iter().any(|x| x.abs() > 1e-3), "{} is silent", b[0].name);
        }
        let junk = std::env::temp_dir().join("noodle_junk.syx");
        std::fs::write(&junk, [0xF0u8, 0x43, 1, 2, 3]).unwrap();
        assert!(read_bank(&junk).is_none());
    }

    #[test]
    fn own_patches_sound_in_tune_and_stop() {
        let sr = 48000.0;
        for p in own_patches() {
            let mut pl = Player::new(p.patch, sr);
            pl.note_on(69, 100);
            let mut l = vec![0.0; 9600];
            let mut r = vec![0.0; 9600];
            pl.render(&mut l, &mut r);
            let peak = l.iter().fold(0.0f32, |a, b| a.max(b.abs()));
            assert!(peak > 0.01 && peak < 1.5, "{}: peak {peak}", p.name);
            let f = pitch(&l[2400..6400], sr);
            let cents = 1200.0 * (f / 440.0).log2();
            // the fundamental, or an octave of it (some patches are mostly upper partials)
            let off = (cents / 1200.0).round() * 1200.0;
            assert!((cents - off).abs() < 40.0, "{}: {f:.1} Hz", p.name);
            pl.note_off(69);
            let mut l2 = vec![0.0; 48000 * 8];
            let mut r2 = vec![0.0; 48000 * 8];
            pl.render(&mut l2, &mut r2);
            let tail: Vec<String> = (0..8).map(|k| format!("{:.5}", l2[k * 48000..(k + 1) * 48000].iter().fold(0.0f32, |a, b| a.max(b.abs())))).collect();
            assert!(pl.voices.is_empty(), "{}: still sounding 8 s after release: {:?} voices {}", p.name, tail, pl.voices.len());
        }
    }
}
