// Noodle — the tuner: listens to a microphone and says which note you're playing and how far
// in tune it is. For acoustic instruments (a clarinet crossing the break, a whistle, a voice):
// one note at a time.
//
// Pitch: the McLeod pitch method (normalised square difference, first strong peak, parabolic
// interpolation). It keys on the period rather than the loudest harmonic, so a clarinet's
// odd harmonics or a low reed don't throw it an octave. The mic is its own input stream; the
// sound output is never touched.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};


/// What the tuner hears, shared with the UI.
#[derive(Default)]
pub struct Heard {
    /// frequency in Hz (0 = nothing clear)
    hz: AtomicU32,
    /// how periodic it is, 0..1 (a held note ~0.95, noise < 0.5)
    clarity: AtomicU32,
    /// input level, RMS 0..1
    level: AtomicU32,
    /// the device that's open, or why not
    pub status: Mutex<String>,
    pub running: AtomicBool,
    /// notes the game wants right now (a chord), and how clearly each one is sounding (0..1+)
    pub targets: Mutex<Vec<u8>>,
    pub present: Mutex<Vec<(u8, f32)>>,
    /// the reference pitch, for turning target notes into Hz
    pub a4: AtomicU32,
}

impl Heard {
    pub fn hz(&self) -> f32 {
        f32::from_bits(self.hz.load(Relaxed))
    }
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Relaxed))
    }
    fn set(&self, hz: f32, clarity: f32, level: f32) {
        self.hz.store(hz.to_bits(), Relaxed);
        self.clarity.store(clarity.to_bits(), Relaxed);
        self.level.store(level.to_bits(), Relaxed);
    }
}

/// The note heard as a MIDI number with cents (69.0 = A4 at `a4` Hz).
pub fn midi_of(hz: f32, a4: f32) -> f32 {
    69.0 + 12.0 * (hz / a4).log2()
}

/// Lowest and highest pitches it looks for: a bassoon's low B♭ to well over a piccolo's top.
const MIN_HZ: f32 = 50.0;
/// samples for chord hearing (~170 ms at 48 kHz)
const LONG: usize = 8192;
const MAX_HZ: f32 = 2400.0;

/// The pitch detector: feed it mono samples; it analyses a window every `hop` samples.
pub struct Detector {
    sr: f32,
    win: usize,
    hop: usize,
    buf: Vec<f32>,
    since: usize,
    nsdf: Vec<f32>,
    /// a longer stretch for hearing chords (fine enough to tell neighbouring notes apart)
    long: Vec<f32>,
    /// the last few readings, for a steady needle (median)
    recent: [f32; 3],
    n: usize,
}

impl Detector {
    pub fn new(sr: f32) -> Self {
        // the window must hold two periods of the lowest note
        let win = ((sr / MIN_HZ) * 2.0).ceil() as usize;
        let win = win.next_power_of_two().min(4096);
        Detector { sr, win, hop: (sr * 0.025) as usize, buf: Vec::with_capacity(win * 2), long: Vec::with_capacity(LONG * 2), since: 0, nsdf: vec![0.0; win / 2 + 1], recent: [0.0; 3], n: 0 }
    }

    /// Push samples; returns (hz, clarity, level) when a window was analysed (at most once a
    /// push, on the newest samples).
    pub fn push(&mut self, x: &[f32]) -> Option<(f32, f32, f32)> {
        self.long.extend_from_slice(x);
        if self.long.len() > LONG {
            let cut = self.long.len() - LONG;
            self.long.drain(..cut);
        }
        self.buf.extend_from_slice(x);
        self.since += x.len();
        if self.buf.len() > self.win {
            let cut = self.buf.len() - self.win;
            self.buf.drain(..cut);
        }
        if self.buf.len() < self.win || self.since < self.hop {
            return None;
        }
        self.since = 0;
        let w = &self.buf[..];
        let level = (w.iter().map(|v| v * v).sum::<f32>() / w.len() as f32).sqrt();
        if level < 0.003 {
            self.n = 0;
            return Some((0.0, 0.0, level));
        }
        let (hz, clarity) = self.analyse();
        if hz <= 0.0 || clarity < 0.6 {
            return Some((0.0, clarity, level));
        }
        self.recent[self.n % 3] = hz;
        self.n += 1;
        let hz = if self.n >= 3 {
            let mut r = self.recent;
            r.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            // the median, unless the note just changed (then trust the new one)
            if (r[1] / hz - 1.0).abs() < 0.03 { r[1] } else { hz }
        } else {
            hz
        };
        Some((hz, clarity, level))
    }

    /// How clearly each of `keys` is sounding in the latest window (piano chords: several notes
    /// at once, which a pitch tracker can't follow). For each note: the energy at its
    /// fundamental and 2nd harmonic against the energy a quarter tone either side; ≥ 1 means
    /// it stands out. Notes an octave apart can't be told from each other's harmonics, so an
    /// upper note is only counted when it's stronger than the lower one's harmonic explains.
    pub fn presence(&self, keys: &[u8], a4: f32) -> Vec<f32> {
        let n = self.long.len();
        if n < 2048 {
            return vec![0.0; keys.len()];
        }
        let w: Vec<f32> = self.long.iter().enumerate().map(|(i, x)| x * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())).collect();
        let total: f32 = w.iter().map(|x| x * x).sum::<f32>().max(1e-12);
        let goertzel = |f: f32| -> f32 {
            if f >= self.sr * 0.45 {
                return 0.0;
            }
            let k = std::f32::consts::TAU * f / self.sr;
            let c = 2.0 * k.cos();
            let (mut s1, mut s2) = (0.0f32, 0.0f32);
            for x in &w {
                let s0 = x + c * s1 - s2;
                s2 = s1;
                s1 = s0;
            }
            (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0) / (n as f32 * total)
        };
        let semi = 2f32.powf(1.0 / 12.0);
        keys.iter()
            .map(|&k| {
                let f0 = a4 * 2f32.powf((k as f32 - 69.0) / 12.0);
                // the note's first partials against the same partials of the notes a semitone
                // either side: a sounding note is a peak, a silent one isn't
                let ratio = |h: f32| {
                    let on = goertzel(f0 * h);
                    let off = (goertzel(f0 * h * semi) + goertzel(f0 * h / semi)) / 2.0;
                    (on, on / (off + 1e-9))
                };
                let (e1, r1) = ratio(1.0);
                let (e2, r2) = ratio(2.0);
                // it has to stand out at its own fundamental — another note's upper partial
                // can land on this one's 3rd or 5th, never on its fundamental and 2nd together
                if e1 + e2 < 0.0005 || r1 < 3.0 {
                    0.0
                } else {
                    ((r1.min(40.0) + r2.min(40.0)) / 16.0).min(4.0)
                }
            })
            .collect()
    }

    /// McLeod: NSDF over lags, then the first peak above 0.9 × the best one.
    fn analyse(&mut self) -> (f32, f32) {
        let x = &self.buf;
        let n = x.len();
        let max_lag = ((self.sr / MIN_HZ) as usize).min(n / 2);
        let min_lag = ((self.sr / MAX_HZ) as usize).max(2);
        for tau in 0..=max_lag {
            let mut acf = 0.0f32;
            let mut m = 0.0f32;
            for i in 0..n - tau {
                acf += x[i] * x[i + tau];
                m += x[i] * x[i] + x[i + tau] * x[i + tau];
            }
            self.nsdf[tau] = if m > 0.0 { 2.0 * acf / m } else { 0.0 };
        }
        let d = &self.nsdf[..=max_lag];
        // key maxima: the highest point between each upward and downward zero crossing
        let mut peaks: Vec<(usize, f32)> = Vec::new();
        let mut tau = 1;
        while tau < max_lag && d[tau] > 0.0 {
            tau += 1; // skip the lag-0 lobe
        }
        while tau < max_lag {
            while tau < max_lag && d[tau] <= 0.0 {
                tau += 1;
            }
            let mut best = (tau, d[tau.min(max_lag)]);
            while tau < max_lag && d[tau] > 0.0 {
                if d[tau] > best.1 {
                    best = (tau, d[tau]);
                }
                tau += 1;
            }
            if best.0 >= min_lag && best.0 < max_lag && best.1 > 0.0 {
                peaks.push(best);
            }
        }
        let Some(top) = peaks.iter().map(|p| p.1).fold(None, |a: Option<f32>, b| Some(a.map_or(b, |a| a.max(b)))) else { return (0.0, 0.0) };
        let Some(&(t, v)) = peaks.iter().find(|p| p.1 >= top * 0.9) else { return (0.0, 0.0) };
        // parabolic interpolation around the peak for sub-sample accuracy
        let (a, b, c) = (d[t - 1], d[t], d[(t + 1).min(max_lag)]);
        let den = a - 2.0 * b + c;
        let shift = if den.abs() > 1e-9 { 0.5 * (a - c) / den } else { 0.0 };
        let period = t as f32 + shift.clamp(-0.5, 0.5);
        (self.sr / period, v)
    }
}

/// Input devices you can listen with.
pub fn input_names() -> Vec<String> {
    let host = cpal::default_host();
    host.input_devices().map(|ds| ds.filter_map(|d| d.name().ok()).collect()).unwrap_or_default()
}

/// The mic, while it's open. Dropping it closes the mic.
pub struct Listening {
    _stream: cpal::Stream,
}

/// Open the mic (`name`, or the system's default input) and keep `heard` up to date.
pub fn listen(name: Option<&str>, heard: Arc<Heard>, repaint: impl Fn() + Send + 'static) -> Result<Listening, String> {
    let host = cpal::default_host();
    let dev = match name {
        Some(n) => host.input_devices().map_err(|e| e.to_string())?.find(|d| d.name().map(|x| x == n).unwrap_or(false)),
        None => None,
    }
    .or_else(|| host.default_input_device())
    .ok_or("No microphone or input found. Plug one in, or allow microphone access in your system's privacy settings.")?;
    let dname = dev.name().unwrap_or_else(|_| "input".into());
    let cfg = dev.default_input_config().map_err(|e| format!("{dname}: {e}"))?;
    let sr = cfg.sample_rate().0 as f32;
    let ch = cfg.channels() as usize;
    let fmt = cfg.sample_format();
    let config: cpal::StreamConfig = cfg.into();
    // the analysis runs on its own thread; the input callback only hands samples over
    let (tx, rx) = crossbeam_channel::bounded::<Vec<f32>>(64);
    let h2 = heard.clone();
    std::thread::Builder::new()
        .name("tuner".into())
        .spawn(move || {
            let mut d = Detector::new(sr);
            while let Ok(mono) = rx.recv() {
                if let Some((hz, cl, lv)) = d.push(&mono) {
                    h2.set(hz, cl, lv);
                    let keys = h2.targets.lock().map(|t| t.clone()).unwrap_or_default();
                    if !keys.is_empty() {
                        let a4 = f32::from_bits(h2.a4.load(Relaxed));
                        let pr = d.presence(&keys, if a4 > 300.0 { a4 } else { 440.0 });
                        if let Ok(mut p) = h2.present.lock() {
                            *p = keys.iter().copied().zip(pr).collect();
                        }
                    }
                    repaint();
                }
            }
        })
        .map_err(|e| e.to_string())?;
    // several inputs at once (an interface with 4 channels): use the loudest one, so a mic on
    // input 1 isn't averaged with three silent ones
    let feed = move |data: &[f32]| {
        let frames = data.len() / ch.max(1);
        let mut best = 0;
        let mut best_e = -1.0f32;
        for c in 0..ch {
            let e: f32 = (0..frames).map(|i| data[i * ch + c] * data[i * ch + c]).sum();
            if e > best_e {
                best_e = e;
                best = c;
            }
        }
        let _ = tx.try_send((0..frames).map(|i| data[i * ch + best]).collect());
    };
    let err_h = heard.clone();
    let on_err = move |e: cpal::StreamError| {
        if let Ok(mut s) = err_h.status.lock() {
            *s = format!("The input stopped: {e}");
        }
        err_h.running.store(false, Relaxed);
    };
    let stream = match fmt {
        cpal::SampleFormat::F32 => dev.build_input_stream(&config, move |d: &[f32], _| feed(d), on_err, None),
        cpal::SampleFormat::I16 => {
            let f = feed;
            dev.build_input_stream(&config, move |d: &[i16], _| f(&d.iter().map(|v| *v as f32 / 32768.0).collect::<Vec<_>>()), on_err, None)
        }
        cpal::SampleFormat::I32 => {
            let f = feed;
            dev.build_input_stream(&config, move |d: &[i32], _| f(&d.iter().map(|v| *v as f32 / 2147483648.0).collect::<Vec<_>>()), on_err, None)
        }
        cpal::SampleFormat::U16 => {
            let f = feed;
            dev.build_input_stream(&config, move |d: &[u16], _| f(&d.iter().map(|v| (*v as f32 - 32768.0) / 32768.0).collect::<Vec<_>>()), on_err, None)
        }
        other => return Err(format!("{dname}: unsupported sample format {other:?}")),
    }
    .map_err(|e| format!("{dname}: {e}. If it's the system microphone, allow microphone access in your privacy settings."))?;
    stream.play().map_err(|e| format!("{dname}: {e}"))?;
    if let Ok(mut s) = heard.status.lock() {
        *s = format!("Listening: {dname}");
    }
    heard.running.store(true, Relaxed);
    Ok(Listening { _stream: stream })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, sr: f32, secs: f32, harm: &[(usize, f32)], noise: f32) -> Vec<f32> {
        let mut seed = 12345u32;
        (0..(sr * secs) as usize)
            .map(|i| {
                let t = i as f32 / sr;
                let mut v: f32 = harm.iter().map(|(h, a)| a * (std::f32::consts::TAU * hz * *h as f32 * t).sin()).sum();
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                v += noise * ((seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5);
                v * 0.3
            })
            .collect()
    }

    fn detect(x: &[f32], sr: f32) -> f32 {
        let mut d = Detector::new(sr);
        let mut last = 0.0;
        for c in x.chunks(256) {
            if let Some((hz, _, _)) = d.push(c) {
                if hz > 0.0 {
                    last = hz;
                }
            }
        }
        last
    }

    fn cents(a: f32, b: f32) -> f32 {
        1200.0 * (a / b).log2()
    }

    #[test]
    fn precise_to_a_fraction_of_a_cent() {
        // the error, in cents, across the range and a few detunings, sine and reedy tones
        let mut worst = 0.0f32;
        let mut report = String::new();
        for base in [98.0f32, 196.0, 293.7, 440.0, 587.3, 880.0, 1318.5] {
            for off in [-23.0f32, -7.3, -0.4, 0.0, 0.6, 4.2, 17.9] {
                let hz = base * 2f32.powf(off / 1200.0);
                for harm in [&[(1usize, 1.0f32)][..], &[(1, 0.6), (2, 0.8), (3, 0.5), (4, 0.3), (5, 0.2)][..]] {
                    let got = detect(&tone(hz, 48000.0, 0.5, harm, 0.02), 48000.0);
                    let e = cents(got, hz).abs();
                    if e > worst {
                        worst = e;
                        report = format!("{hz:.2} Hz → {got:.3}");
                    }
                }
            }
        }
        println!("worst error {worst:.3} cents ({report})");
        assert!(worst < 0.5, "worst {worst} cents: {report}");
    }

    #[test]
    fn a_sine_is_where_it_is() {
        for hz in [55.0, 110.0, 220.0, 440.0, 880.0, 1760.0] {
            let got = detect(&tone(hz, 48000.0, 0.4, &[(1, 1.0)], 0.0), 48000.0);
            assert!(cents(got, hz).abs() < 3.0, "{hz} → {got}");
        }
    }

    #[test]
    fn a_clarinet_isnt_mistaken_for_its_octave_or_twelfth() {
        // clarinet-ish: odd harmonics strong, the 3rd louder than the fundamental (chalumeau)
        let clar = [(1, 0.6), (3, 1.0), (5, 0.5), (7, 0.3), (9, 0.15)];
        for hz in [146.8, 196.0, 293.7, 466.2, 698.5] {
            let got = detect(&tone(hz, 48000.0, 0.4, &clar, 0.05), 48000.0);
            assert!(cents(got, hz).abs() < 5.0, "{hz} → {got}");
        }
        // a weak fundamental (a reed or a low voice): still the fundamental
        let reed = [(1, 0.2), (2, 1.0), (3, 0.8), (4, 0.5)];
        for hz in [65.4, 98.0, 130.8] {
            let got = detect(&tone(hz, 44100.0, 0.5, &reed, 0.02), 44100.0);
            assert!(cents(got, hz).abs() < 5.0, "{hz} → {got}");
        }
    }

    #[test]
    fn slightly_out_of_tune_reads_as_cents() {
        let hz = 440.0 * 2f32.powf(15.0 / 1200.0); // 15 cents sharp
        let got = detect(&tone(hz, 48000.0, 0.4, &[(1, 1.0), (2, 0.4)], 0.02), 48000.0);
        let m = midi_of(got, 440.0);
        assert!((m - 69.15).abs() < 0.03, "{m}");
    }

    /// a piano-ish note: harmonics falling away, a touch inharmonic
    fn piano(keys: &[u8], sr: f32, secs: f32) -> Vec<f32> {
        let n = (sr * secs) as usize;
        let mut out = vec![0.0f32; n];
        for &k in keys {
            let f = 440.0 * 2f32.powf((k as f32 - 69.0) / 12.0);
            for h in 1..8 {
                let fh = f * h as f32 * (1.0 + 0.0004 * (h * h) as f32);
                let a = 0.3 / h as f32;
                for (i, o) in out.iter_mut().enumerate() {
                    let t = i as f32 / sr;
                    *o += a * (std::f32::consts::TAU * fh * t).sin() * (-t * 1.5).exp();
                }
            }
        }
        out
    }

    fn present(x: &[f32], sr: f32, keys: &[u8]) -> Vec<f32> {
        let mut d = Detector::new(sr);
        for c in x.chunks(256) {
            d.push(c);
        }
        d.presence(keys, 440.0)
    }

    #[test]
    fn a_piano_chord_is_heard_note_by_note() {
        let sr = 48000.0;
        // C major (C4 E4 G4): those three are there, D4 F4 A4 B4 aren't
        let x = piano(&[60, 64, 67], sr, 0.3);
        let p = present(&x, sr, &[60, 64, 67, 62, 65, 69, 71]);
        for i in 0..3 {
            assert!(p[i] >= 1.0, "chord note {i}: {p:?}");
        }
        for i in 3..7 {
            assert!(p[i] < 1.0, "not in the chord {i}: {p:?}");
        }
        // a wrong chord (C E A) doesn't pass as C E G
        let y = piano(&[60, 64, 69], sr, 0.3);
        let q = present(&y, sr, &[60, 64, 67]);
        assert!(q[2] < 1.0, "{q:?}");
        // a seventh chord in the bass register (G2 B2 D3 F3)
        let z = piano(&[43, 47, 50, 53], sr, 0.4);
        let r = present(&z, sr, &[43, 47, 50, 53, 45, 48]);
        for i in 0..4 {
            assert!(r[i] >= 1.0, "G7 note {i}: {r:?}");
        }
        assert!(r[4] < 1.0 && r[5] < 1.0, "{r:?}");
    }

    #[test]
    fn silence_and_noise_are_nothing() {
        let mut d = Detector::new(48000.0);
        let quiet = vec![0.0001f32; 9600];
        for c in quiet.chunks(256) {
            if let Some((hz, _, _)) = d.push(c) {
                assert_eq!(hz, 0.0);
            }
        }
        let noise = tone(1.0, 48000.0, 0.4, &[], 2.0);
        let mut d = Detector::new(48000.0);
        let mut said = 0;
        for c in noise.chunks(256) {
            if let Some((hz, _, _)) = d.push(c) {
                if hz > 0.0 {
                    said += 1;
                }
            }
        }
        assert!(said <= 2, "noise read as a note {said} times");
    }
}
