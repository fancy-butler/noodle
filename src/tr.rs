// Noodle — synthesized drum machines, after the style of the classic analog boxes:
// "808" (boomy sine kick, ringing toms, metallic square hats) and "909" (punchy clicky kick,
// brighter snare and hats). Each instrument has its own tune and decay, set live from the rack.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// The rows of the drum machine: Kick, Snare, Clap, Hat, Open hat, Low tom, Hi tom, Crash.
pub const ROWS: usize = 8;
pub const MODELS: [&str; 4] = ["808 (Noodle synth)", "909 (Noodle synth)", "Tapan & tarabuka (Noodle synth)", "Dusty (Noodle synth)"];

/// What each row plays in a kit, where it isn't the usual kick, snare …
pub fn row_names(model: usize) -> Option<[&'static str; ROWS]> {
    (model == 2).then_some(["Tapan dum", "Switch", "Tek", "Ka", "Zils", "Doum", "Def", "Tamb."])
}

/// Per-row tune and decay knobs, 0..1 with 0.5 = as designed. Shared with the UI.
pub static TUNE: [AtomicU32; ROWS] = [const { AtomicU32::new(0x3f00_0000) }; ROWS];
pub static DECAY: [AtomicU32; ROWS] = [const { AtomicU32::new(0x3f00_0000) }; ROWS];

pub fn get(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Relaxed))
}
pub fn set(a: &AtomicU32, v: f32) {
    a.store(v.clamp(0.0, 1.0).to_bits(), Relaxed);
}
/// knob → pitch ratio (±12 semitones)
pub fn tune_ratio(v: f32) -> f32 {
    2f32.powf((v - 0.5) * 2.0)
}
/// knob → decay multiplier (¼× .. 4×)
pub fn decay_mul(v: f32) -> f32 {
    4f32.powf(v * 2.0 - 1.0)
}

/// GM drum note → row (with the usual alternatives, and a pad controller's 36–43)
pub fn row_of(note: u8) -> Option<usize> {
    Some(match note {
        35 | 36 => 0,
        37 | 38 | 40 => 1,
        39 => 2,
        42 | 44 => 3,
        46 => 4,
        41 | 43 | 45 => 5,
        47 | 48 | 50 => 6,
        49 | 51 | 52 | 55 | 57 => 7,
        _ => return None,
    })
}

const HAT_HZ: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

#[derive(Clone, Copy, Default)]
struct Voice {
    on: bool,
    t: f32,
    amp: f32,
    ph: [f32; 6],
    tone_ph: f32,
    tone_ph2: f32,
    /// the dusty kit's soft low-pass
    dust: [f32; 2],
    // filter states
    hp: f32,
    hp_x: f32,
    bp: [f32; 2],
    tune: f32,
    decay: f32,
    accent: f32,
}

pub struct Player {
    model: usize,
    sr: f32,
    v: [Voice; ROWS],
    vol: f32,
    seed: u32,
}

impl Player {
    pub fn new(model: usize, sr: f32) -> Self {
        Player { model: model.min(MODELS.len() - 1), sr, v: [Voice::default(); ROWS], vol: 0.79, seed: 0x1234_5678 }
    }

    pub fn note_on(&mut self, note: u8, vel: u8) {
        if vel == 0 {
            return;
        }
        let Some(r) = row_of(note) else { return };
        if r == 3 {
            // closed hat chokes the open one
            self.v[4].on = false;
        }
        let v = &mut self.v[r];
        *v = Voice {
            on: true,
            amp: (vel as f32 / 127.0).powf(1.4),
            tune: tune_ratio(get(&TUNE[r])),
            decay: decay_mul(get(&DECAY[r])),
            // hard hits (accents) are punchier, not just louder
            accent: ((vel as f32 - 100.0) / 27.0).clamp(0.0, 1.0),
            ph: [0.0, 0.17, 0.33, 0.51, 0.68, 0.84],
            ..Voice::default()
        };
    }

    pub fn cc(&mut self, n: u8, v: u8) {
        match n {
            7 => self.vol = (v as f32 / 127.0).powi(2),
            120 | 123 => self.all_off(),
            _ => {}
        }
    }

    pub fn all_off(&mut self) {
        for v in self.v.iter_mut() {
            v.on = false;
        }
    }

    fn noise(seed: &mut u32) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        (*seed as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    pub fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        if !self.v.iter().any(|v| v.on) {
            return;
        }
        let sr = self.sr;
        let dt = 1.0 / sr;
        let nine = self.model == 1;
        let gain = self.vol * 0.5;
        // stereo spread, like a mixer's pan: hats a little right, toms either side
        const PAN: [f32; ROWS] = [0.0, 0.0, -0.1, 0.25, 0.25, -0.35, 0.35, -0.15];
        let tau = std::f32::consts::TAU;
        for i in 0..out_l.len() {
            for (r, v) in self.v.iter_mut().enumerate() {
                if !v.on {
                    continue;
                }
                let t = v.t;
                let d = v.decay;
                let s = if self.model == 2 {
                    tapan(r, v, &mut self.seed, sr)
                } else {
                    match r {
                    0 => {
                        // kick: a sine with a fast falling pitch; the 909 adds a click and some grit
                        let (f0, f1, sweep, dec) = if nine { (230.0, 52.0, 0.022, 0.28) } else { (150.0, 48.0, 0.012, 0.55) };
                        let f = (f1 + (f0 - f1) * (-t / sweep).exp()) * v.tune;
                        v.tone_ph = (v.tone_ph + f * dt).fract();
                        let mut s = (v.tone_ph * tau).sin() * (-t / (dec * d)).exp();
                        if nine {
                            s += Self::noise(&mut self.seed) * 0.5 * (-t / 0.004).exp();
                        }
                        let drive = 1.0 + v.accent * 1.5 + if nine { 0.8 } else { 0.0 };
                        (s * drive).tanh() * 1.1
                    }
                    1 => {
                        // snare: two drum-head tones and a burst of bright noise
                        let (fa, fb, dn) = if nine { (185.0, 330.0, 0.16) } else { (238.0, 476.0, 0.12) };
                        let drop = if nine { 1.0 + 0.4 * (-t / 0.01).exp() } else { 1.0 };
                        v.tone_ph = (v.tone_ph + fa * v.tune * drop * dt).fract();
                        v.tone_ph2 = (v.tone_ph2 + fb * v.tune * drop * dt).fract();
                        let tone = ((v.tone_ph * tau).sin() * 0.6 + (v.tone_ph2 * tau).sin() * 0.4) * (-t / 0.06).exp();
                        let n = Self::noise(&mut self.seed);
                        // one-pole high-pass on the noise
                        let a = 0.9;
                        let hp = a * (v.hp + n - v.hp_x);
                        v.hp_x = n;
                        v.hp = hp;
                        let snappy = if nine { 0.9 } else { 0.7 };
                        tone * 0.7 + hp * snappy * (-t / (dn * d)).exp()
                    }
                    2 => {
                        // clap: band-passed noise in three quick bursts, then a tail
                        let n = Self::noise(&mut self.seed);
                        let bp = svf_bp(&mut v.bp, n, 1100.0 * v.tune, 1.8, sr);
                        let burst = |k: f32| if t >= k { (-(t - k) / 0.007).exp() } else { 0.0 };
                        let env = burst(0.0) * 0.8 + burst(0.011) * 0.8 + burst(0.022) * 0.9 + if t >= 0.03 { (-(t - 0.03) / (0.16 * d)).exp() * 0.7 } else { 0.0 };
                        bp * env * 2.2
                    }
                    3 | 4 => {
                        // hats: six detuned squares (the 808's metal), high-passed; the 909 adds noise
                        let mut m = 0.0;
                        for (k, hz) in HAT_HZ.iter().enumerate() {
                            v.ph[k] = (v.ph[k] + hz * 1.7 * v.tune * dt).fract();
                            m += if v.ph[k] < 0.5 { 1.0 } else { -1.0 };
                        }
                        m /= 6.0;
                        if nine {
                            m = m * 0.5 + Self::noise(&mut self.seed) * 0.5;
                        }
                        let bp = svf_bp(&mut v.bp, m, 9000.0 * v.tune.sqrt(), 1.2, sr);
                        let dec = if r == 3 { 0.045 } else { 0.38 };
                        bp * (-t / (dec * d)).exp() * 1.8
                    }
                    5 | 6 => {
                        // toms: a sine that drops a little in pitch as it rings
                        let base = if r == 5 { 100.0 } else { 150.0 } * if nine { 1.1 } else { 1.0 };
                        let f = base * v.tune * (1.0 + 0.35 * (-t / 0.05).exp());
                        v.tone_ph = (v.tone_ph + f * dt).fract();
                        let mut s = (v.tone_ph * tau).sin() * (-t / (0.32 * d)).exp();
                        if nine {
                            s += Self::noise(&mut self.seed) * 0.25 * (-t / 0.01).exp();
                        }
                        s * 0.9
                    }
                    _ => {
                        // crash: metal and noise, bright and long
                        let mut m = 0.0;
                        for (k, hz) in HAT_HZ.iter().enumerate() {
                            v.ph[k] = (v.ph[k] + hz * 1.13 * v.tune * dt).fract();
                            m += if v.ph[k] < 0.5 { 1.0 } else { -1.0 };
                        }
                        let x = m / 6.0 * 0.45 + Self::noise(&mut self.seed) * 0.55;
                        let bp = svf_bp(&mut v.bp, x, 7000.0 * v.tune.sqrt(), 0.8, sr);
                        let atk = (t / 0.002).min(1.0);
                        bp * atk * (-t / (1.2 * d)).exp() * 1.5
                    }
                    }
                };
                // the dusty kit: the same drums, softened, as if sampled off an old record
                let s = if self.model == 3 {
                    let a = 1.0 - (-std::f32::consts::TAU * 3200.0 / sr).exp();
                    v.dust[0] += (s - v.dust[0]) * a;
                    v.dust[1] += (v.dust[0] - v.dust[1]) * a;
                    // a rounded front (4 ms) instead of a click: lo-fi drums thump, they don't snap
                    let front = (v.t / 0.004).min(1.0);
                    (v.dust[1] * 1.4).tanh() * front
                } else {
                    s
                };
                // each drum levelled against the other kits (measured, see the level test)
                const ROW_GAIN: [f32; ROWS] = [0.305, 0.86, 1.86, 0.67, 0.47, 0.42, 0.42, 0.48];
                // the tapan kit's own balance, measured the same way
                const TAPAN_GAIN: [f32; ROWS] = [1.12, 1.9, 0.56, 1.6, 0.6, 1.0, 1.0, 1.3];
                const DUSTY_GAIN: [f32; ROWS] = [1.0, 1.0, 1.0, 1.4, 1.3, 1.0, 1.0, 2.4];
                let s = s * v.amp * gain * ROW_GAIN[r] * match self.model {
                    2 => TAPAN_GAIN[r],
                    3 => DUSTY_GAIN[r],
                    _ => 1.0,
                };
                let p = PAN[r];
                out_l[i] += s * (1.0 - p.max(0.0));
                out_r[i] += s * (1.0 + p.min(0.0));
                v.t += dt;
                // done once it has rung out
                let longest = match r {
                    0 => 0.6,
                    7 => 1.3,
                    4 => 0.45,
                    _ => 0.35,
                } * d.max(0.25)
                    * 7.0;
                if v.t > longest {
                    v.on = false;
                }
            }
        }
    }
}

/// The tapan and tarabuka kit: the big two-headed tapan (a deep dum on one side, a thin switch
/// on the other) and the goblet drum's dum, tek and ka, with zils and a tambourine.
fn tapan(r: usize, v: &mut Voice, seed: &mut u32, sr: f32) -> f32 {
    let t = v.t;
    let d = v.decay;
    let dt = 1.0 / sr;
    let tau = std::f32::consts::TAU;
    match r {
        0 => {
            // tapan dum: a big loose skin, a low boom with a soft beater thump
            let f = 62.0 * v.tune * (1.0 + 0.25 * (-t / 0.03).exp());
            v.tone_ph = (v.tone_ph + f * dt).fract();
            v.tone_ph2 = (v.tone_ph2 + f * 1.59 * dt).fract();
            let body = ((v.tone_ph * tau).sin() + 0.3 * (v.tone_ph2 * tau).sin() * (-t / 0.08).exp()) * (-t / (0.45 * d)).exp();
            let thump = svf_bp(&mut v.bp, Player::noise(seed), 180.0, 1.5, sr) * (-t / 0.012).exp() * 2.5;
            ((body + thump) * (1.3 + v.accent)).tanh()
        }
        1 => {
            // switch: a thin stick on the tight head, a dry crack with a quick double-bounce
            let n = Player::noise(seed);
            let hp = 0.85 * (v.hp + n - v.hp_x);
            v.hp_x = n;
            v.hp = hp;
            let bounce = if t >= 0.018 { (-(t - 0.018) / 0.01).exp() * 0.4 } else { 0.0 };
            let ring = svf_bp(&mut v.bp, n, 2400.0 * v.tune, 0.4, sr);
            (hp * 0.6 + ring * 0.9) * ((-t / (0.025 * d)).exp() + bounce)
        }
        2 | 3 => {
            // tek (rim, bright ring) and ka (the other hand, softer)
            let (f, dec, lv) = if r == 2 { (820.0, 0.06, 1.0) } else { (640.0, 0.035, 0.6) };
            v.tone_ph = (v.tone_ph + f * v.tune * dt).fract();
            v.tone_ph2 = (v.tone_ph2 + f * 2.3 * v.tune * dt).fract();
            let ring = ((v.tone_ph * tau).sin() + 0.5 * (v.tone_ph2 * tau).sin()) * (-t / (dec * d)).exp();
            let click = Player::noise(seed) * (-t / 0.003).exp();
            (ring * 0.7 + click * 0.8) * lv
        }
        4 | 7 => {
            // zils / tambourine jingles: bright metal shimmer, the tambourine longer and shaken
            let mut m = 0.0;
            let ratios: [f32; 6] = if r == 4 { [2950.0, 4120.0, 5300.0, 6870.0, 7330.0, 8800.0] } else { [3600.0, 4900.0, 5700.0, 7200.0, 8400.0, 9900.0] };
            for (k, hz) in ratios.iter().enumerate() {
                v.ph[k] = (v.ph[k] + hz * v.tune * dt).fract();
                m += (v.ph[k] * tau).sin();
            }
            let n = Player::noise(seed);
            let x = m / 6.0 * 0.6 + n * 0.4;
            let bp = svf_bp(&mut v.bp, x, 7000.0, 0.7, sr);
            let env = if r == 4 { (-t / (0.35 * d)).exp() } else { (-t / (0.18 * d)).exp() * (1.0 + 0.5 * (t * 38.0 * tau).sin().max(0.0)) };
            bp * env * 1.4
        }
        _ => {
            // doum (the goblet drum's deep centre stroke) and def (a frame drum, rounder, higher)
            let base = if r == 5 { 105.0 } else { 175.0 };
            let f = base * v.tune * (1.0 + 0.5 * (-t / 0.02).exp());
            v.tone_ph = (v.tone_ph + f * dt).fract();
            let body = (v.tone_ph * tau).sin() * (-t / ((if r == 5 { 0.3 } else { 0.22 }) * d)).exp();
            let slap = Player::noise(seed) * (-t / 0.006).exp() * 0.4;
            body + slap
        }
    }
}

/// a state-variable band-pass (the trapezoidal kind, stable right up to the top of the range);
/// `k` is the damping (lower rings more)
fn svf_bp(st: &mut [f32; 2], x: f32, f: f32, k: f32, sr: f32) -> f32 {
    let g = (std::f32::consts::PI * (f / sr).min(0.45)).tan();
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    let v3 = x - st[1];
    let v1 = a1 * st[0] + a2 * v3;
    let v2 = st[1] + a2 * st[0] + a3 * v3;
    st[0] = 2.0 * v1 - st[0];
    st[1] = 2.0 * v2 - st[1];
    v1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drum_sounds_and_stops() {
        for model in 0..MODELS.len() {
            for note in [36u8, 38, 39, 42, 46, 45, 50, 49] {
                let mut p = Player::new(model, 48000.0);
                p.note_on(note, 110);
                let mut peak = 0.0f32;
                let (mut l, mut r) = (vec![0.0; 48000], vec![0.0; 48000]);
                for _ in 0..12 {
                    l.iter_mut().for_each(|x| *x = 0.0);
                    r.iter_mut().for_each(|x| *x = 0.0);
                    p.render(&mut l, &mut r);
                    peak = peak.max(l.iter().chain(r.iter()).fold(0.0f32, |a, &b| a.max(b.abs())));
                }
                assert!(peak > 0.02 && peak.is_finite() && peak < 2.0, "{} note {note}: {peak}", MODELS[model]);
                assert!(!p.v.iter().any(|v| v.on), "{} note {note} never stopped", MODELS[model]);
            }
        }
    }
}

#[cfg(test)]
mod level {
    #[test]
    #[ignore]
    fn compare_with_chip_kit() {
        let rms = |f: &mut dyn FnMut(&mut [f32], &mut [f32])| {
            let (mut l, mut r) = (vec![0.0f32; 24000], vec![0.0f32; 24000]);
            f(&mut l, &mut r);
            let e: f32 = l.iter().zip(&r).map(|(a, b)| a * a + b * b).sum::<f32>() / 48000.0;
            let pk = l.iter().chain(r.iter()).fold(0.0f32, |a, &b| a.max(b.abs()));
            (20.0 * e.sqrt().log10(), pk)
        };
        for note in [36u8, 38, 39, 42, 46, 45, 50, 49] {
            let mut c = crate::chip::DrumPlayer::new(5, 48000.0);
            c.note_on(note, 110);
            let a = rms(&mut |l, r| c.render(l, r));
            let mut out = format!("note {note}: chip80s {:.1} dB pk {:.2}", a.0, a.1);
            for m in 0..4 {
                let mut t = super::Player::new(m, 48000.0);
                t.note_on(note, 110);
                let b = rms(&mut |l, r| t.render(l, r));
                out += &format!(" | {} {:.1} dB pk {:.2}", m, b.0, b.1);
            }
            println!("{out}");
        }
    }
}

#[cfg(test)]
mod demo {
    /// `cargo test --release tr_demo -- --ignored` writes /tmp/tr_demo.wav: a house groove on each kit
    #[test]
    #[ignore]
    fn tr_demo() {
        let sr = 48000.0;
        let spb = (sr * 60.0 / 124.0 / 4.0) as usize; // a 16th at 124 bpm
        // kick, snare, clap, hat, open hat, lo tom, hi tom, crash; ACC = accents
        let pat = ["x...x...x...x...", "................", "....x.......x...", "x.xxx.xxx.xxx.xx", "..x...x...x...x.", "..............x.", ".............x..", "x..............."];
        let acc = "x...x...x...x...";
        let notes = [36u8, 38, 39, 42, 46, 45, 50, 49];
        let mut out = Vec::new();
        for m in 0..2 {
            let mut p = super::Player::new(m, sr);
            for bar in 0..4 {
                for st in 0..16 {
                    for (r, row) in pat.iter().enumerate() {
                        if row.as_bytes()[st] == b'x' && !(r == 7 && bar > 0) && !((r == 5 || r == 6) && bar < 3) {
                            let a = acc.as_bytes()[st] == b'x';
                            p.note_on(notes[r], if a { 127 } else { 96 });
                        }
                    }
                    let (mut l, mut rr) = (vec![0.0f32; spb], vec![0.0f32; spb]);
                    p.render(&mut l, &mut rr);
                    for i in 0..spb {
                        out.push(l[i] * 4.0);
                        out.push(rr[i] * 4.0);
                    }
                }
            }
            out.extend(std::iter::repeat_n(0.0, (sr as usize) * 2 / 2));
        }
        let spec = hound::WavSpec { channels: 2, sample_rate: sr as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create("/tmp/tr_demo.wav", spec).unwrap();
        for s in out {
            w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        }
        w.finalize().unwrap();
    }
}

#[cfg(test)]
mod balkan_demo {
    /// `cargo test --release balkan_demo -- --ignored` writes /tmp/balkan_demo.wav: the tapan
    /// kit through the Balkan grooves, four bars each, accents and all
    #[test]
    #[ignore]
    fn balkan_demo() {
        let sr = 48000.0;
        let eighth = (sr * 60.0 / 150.0 / 2.0) as usize; // 8ths at 150 bpm
        let notes = [36u8, 38, 39, 42, 46, 45, 50, 49];
        let mut out = Vec::new();
        let mut p = super::Player::new(2, sr);
        for (_, rows, steps, _, acc) in crate::drums::BALKAN.iter().skip(1).take(4) {
            for _bar in 0..4 {
                for st in 0..*steps as usize {
                    for (r, bits) in rows.iter().enumerate() {
                        if bits & (1 << st) != 0 {
                            let a = acc & (1 << st) != 0;
                            p.note_on(notes[r], if a { 127 } else if r == 3 { 70 } else { 96 });
                        }
                    }
                    let (mut l, mut rr) = (vec![0.0f32; eighth], vec![0.0f32; eighth]);
                    p.render(&mut l, &mut rr);
                    for i in 0..eighth {
                        out.push(l[i] * 4.0);
                        out.push(rr[i] * 4.0);
                    }
                }
            }
            out.extend(std::iter::repeat_n(0.0, eighth * 4));
        }
        let spec = hound::WavSpec { channels: 2, sample_rate: sr as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create("/tmp/balkan_demo.wav", spec).unwrap();
        for s in out {
            w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        }
        w.finalize().unwrap();
    }
}

#[cfg(test)]
mod kit_level {
    /// NOODLE_KIT=path/to/kit.sfz cargo test --release kit_level -- --ignored --nocapture:
    /// a recorded kit's level per row, against the chip 80s kit (both through their engine trim)
    #[test]
    #[ignore]
    fn kit_level() {
        let Ok(path) = std::env::var("NOODLE_KIT") else { return };
        let inst = std::sync::Arc::new(crate::sampler::load(std::path::Path::new(&path)).expect("kit"));
        let def = crate::native::InstDef::Sampler(inst);
        for note in [36u8, 38, 39, 42, 46, 45, 50, 49] {
            let mut out = String::new();
            for which in 0..2 {
                let mut n = if which == 0 { crate::native::Native::new(&crate::native::InstDef::ChipDrums(5), 48000.0) } else { crate::native::Native::new(&def, 48000.0) };
                n.midi(0x90, note as i32, 100);
                let (mut l, mut r) = (vec![0.0f32; 24000], vec![0.0f32; 24000]);
                n.render(&mut l, &mut r);
                let g = n.loudness_trim();
                let e: f32 = l.iter().zip(&r).map(|(a, b)| (a * g).powi(2) + (b * g).powi(2)).sum::<f32>() / 48000.0;
                let pk = l.iter().chain(r.iter()).fold(0.0f32, |a, &b| a.max((b * g).abs()));
                out += &format!(" | {} {:.1} dB pk {:.2}", if which == 0 { "chip80s" } else { "kit" }, 10.0 * e.log10(), pk);
            }
            println!("note {note}:{out}");
        }
    }
}
