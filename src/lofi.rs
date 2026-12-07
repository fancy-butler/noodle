// Noodle — the lo-fi tape: what a worn cassette and an old turntable do to a mix. Wow and flutter
// (the pitch drifting as the tape stretches), crackle and hiss, crunch (fewer bits, a lower sample
// rate), warmth (the top end rolled off, a little saturation), and a pump that ducks the music
// on each kick. It runs on the whole mix, drums included, the way a tape would.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

/// The knobs, each 0..1.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Knobs {
    pub wow: f32,
    pub noise: f32,
    pub crunch: f32,
    pub warmth: f32,
    pub pump: f32,
}

/// The one-knob version: how much of everything for a given amount of cozy.
pub fn cozy(c: f32) -> Knobs {
    let c = c.clamp(0.0, 1.0);
    Knobs { wow: c * 0.7, noise: c * 0.55, crunch: (c - 0.3).max(0.0) * 0.8, warmth: (c * 1.3).min(1.0), pump: c * 0.6 }
}

const BUF: usize = 4096;

/// Where to read the delay line, `d` samples behind the write head at `pos`: the two samples
/// either side and how far between them. (In f64, and wrapped again after rounding: a read a
/// hair before the start of the buffer once rounded to exactly its length — one past the end —
/// and stopped the sound.)
fn read_at(pos: usize, d: f32) -> (usize, usize, f32) {
    let rp = (pos as f64 - d as f64).rem_euclid(BUF as f64);
    let i0 = (rp.floor() as usize) % BUF;
    let fr = (rp - rp.floor()) as f32;
    (i0, (i0 + 1) % BUF, fr)
}

pub struct Tape {
    sr: f32,
    buf: [Vec<f32>; 2],
    pos: usize,
    wow_ph: f32,
    flut_ph: f32,
    drift: f32,
    drift_to: f32,
    lp: [f32; 2],
    lp2: [f32; 2],
    hold: [f32; 2],
    hold_n: f32,
    seed: u32,
    hiss_lp: f32,
    crackle: f32,
    /// the pump: jumps to 1 on a kick, falls away
    pub duck: f32,
    /// the drums' own low-pass
    dlp: [[f32; 2]; 2],
}

impl Tape {
    pub fn new(sr: f32) -> Self {
        Tape { sr, buf: [vec![0.0; BUF], vec![0.0; BUF]], pos: 0, wow_ph: 0.0, flut_ph: 0.0, drift: 0.0, drift_to: 0.0, lp: [0.0; 2], lp2: [0.0; 2], hold: [0.0; 2], hold_n: 0.0, seed: 0x9e37_79b9, hiss_lp: 0.0, crackle: 0.0, duck: 0.0, dlp: [[0.0; 2]; 2] }
    }

    fn rnd(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as f32 / u32::MAX as f32
    }

    /// How much the music (not the drums) is turned down by the pump right now.
    pub fn pump_gain(&mut self, k: &Knobs) -> f32 {
        let g = 1.0 - k.pump * 0.55 * self.duck;
        self.duck *= (-1.0 / (0.16 * self.sr)).exp();
        g
    }

    /// The drums before they join the mix: lo-fi drums sit back, dull and round, not crisp in
    /// front — so with warmth up their top end comes off (to ~3.5 kHz) and their hits are rounded.
    pub fn drums(&mut self, x: [f32; 2], k: &Knobs) -> [f32; 2] {
        if k.warmth <= 0.001 {
            return x;
        }
        let fc = 12000.0 * (2200.0f32 / 12000.0).powf(k.warmth);
        let a = 1.0 - (-std::f32::consts::TAU * fc / self.sr).exp();
        let drive = 1.0 + 6.0 * k.warmth;
        let mut y = [0.0f32; 2];
        for c in 0..2 {
            let f = &mut self.dlp[c];
            f[0] += (x[c] - f[0]) * a;
            f[1] += (f[0] - f[1]) * a;
            // a soft knee on the hits: quiet stays as is, the loudest transients come down
            y[c] = (f[1] * drive).tanh() / drive;
        }
        y
    }

    /// One stereo sample through the tape.
    pub fn process(&mut self, x: [f32; 2], k: &Knobs) -> [f32; 2] {
        let sr = self.sr;
        let tau = std::f32::consts::TAU;
        // wow (slow, ~0.6 Hz) and flutter (fast, ~7 Hz), plus a slow random drift: read the
        // delay line at a wobbling distance behind the write head
        self.wow_ph = (self.wow_ph + 0.6 / sr).fract();
        self.flut_ph = (self.flut_ph + 7.1 / sr).fract();
        if self.rnd() < 2.0 / sr {
            self.drift_to = self.rnd() * 2.0 - 1.0;
        }
        self.drift += (self.drift_to - self.drift) * (1.0 / sr);
        let ms = 6.0 + k.wow * (2.6 * (self.wow_ph * tau).sin() + 0.25 * (self.flut_ph * tau).sin() + 1.2 * self.drift);
        let d = (ms * 0.001 * sr).clamp(1.0, (BUF - 2) as f32);
        for c in 0..2 {
            self.buf[c][self.pos] = x[c];
        }
        let (i0, i1, fr) = read_at(self.pos, d);
        let mut y = [0.0f32; 2];
        for c in 0..2 {
            let a = self.buf[c][i0];
            let b = self.buf[c][i1];
            // with no wow, the dry signal (no needless delay smear)
            y[c] = if k.wow > 0.001 { a + (b - a) * fr } else { x[c] };
        }
        self.pos = (self.pos + 1) % BUF;

        // crunch: hold each sample a while (a lower sample rate) and round off the bits
        if k.crunch > 0.001 {
            let every = 1.0 + k.crunch * 5.0;
            self.hold_n += 1.0;
            if self.hold_n >= every {
                self.hold_n -= every;
                let bits = 16.0 - k.crunch * 9.0;
                let q = 2f32.powf(bits - 1.0);
                for c in 0..2 {
                    self.hold[c] = (y[c] * q).round() / q;
                }
            }
            for c in 0..2 {
                y[c] = y[c] + (self.hold[c] - y[c]) * (k.crunch * 1.4).min(1.0);
            }
        }

        // warmth: roll the top off (20 kHz down to ~2.2 kHz) and lean into the tape a little
        if k.warmth > 0.001 {
            let fc = 20000.0 * (2200.0f32 / 20000.0).powf(k.warmth);
            let a = 1.0 - (-tau * fc / sr).exp();
            for c in 0..2 {
                self.lp[c] += (y[c] - self.lp[c]) * a;
                self.lp2[c] += (self.lp[c] - self.lp2[c]) * a;
                let drive = 1.0 + k.warmth * 0.8;
                y[c] = (self.lp2[c] * drive).tanh() / drive.tanh();
            }
        }

        // the record: a bed of hiss and the odd crackle
        if k.noise > 0.001 {
            let n = self.rnd() * 2.0 - 1.0;
            self.hiss_lp += (n - self.hiss_lp) * 0.35;
            let hiss = (n - self.hiss_lp) * 0.003 * k.noise;
            if self.rnd() < (2.0 + 14.0 * k.noise) / sr {
                self.crackle = (0.3 + self.rnd() * 0.7) * if self.rnd() < 0.5 { -1.0 } else { 1.0 };
            }
            let cr = self.crackle * 0.05 * k.noise;
            self.crackle *= 0.6;
            for c in 0..2 {
                y[c] += hiss + cr * if c == 0 { 1.0 } else { 0.85 };
            }
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_just_before_the_start_stays_in_the_buffer() {
        // the read that stopped the sound: a hair behind the write head at the buffer's start
        for (pos, d) in [(0usize, 1e-5f32), (287, 287.00002), (5, 5.0000005), (0, 4095.99999), (4095, 0.0)] {
            let (a, b, fr) = read_at(pos, d);
            assert!(a < BUF && b < BUF && (0.0..1.0).contains(&fr), "pos {pos} d {d}: {a} {b} {fr}");
        }
    }

    #[test]
    fn the_tape_stays_sane() {
        let mut t = Tape::new(48000.0);
        let k = cozy(1.0);
        let mut peak = 0.0f32;
        let mut energy = 0.0f32;
        for i in 0..96000 {
            let s = (i as f32 * 440.0 / 48000.0 * std::f32::consts::TAU).sin() * 0.5;
            let y = t.process([s, s], &k);
            assert!(y[0].is_finite() && y[1].is_finite());
            peak = peak.max(y[0].abs());
            if i > 48000 {
                energy += y[0] * y[0];
            }
        }
        // a 440 Hz tone comes through, not louder than it went in, not lost
        assert!(peak < 0.8, "peak {peak}");
        assert!(energy / 48000.0 > 0.05, "energy {}", energy / 48000.0);
        // all knobs at zero: the signal untouched
        let mut t = Tape::new(48000.0);
        let y = t.process([0.3, -0.2], &Knobs::default());
        assert_eq!(y, [0.3, -0.2]);
    }
}

#[cfg(test)]
mod demo {
    /// `cargo test --release lofi_demo -- --ignored` writes /tmp/lofi_demo.wav: a lazy boom-bap
    /// on the dusty kit with jazzy min-9 chords, dry for four bars, then through the tape
    #[test]
    #[ignore]
    fn lofi_demo() {
        let sr = 48000.0f32;
        let six = (sr * 60.0 / 78.0 / 4.0) as usize; // a 16th at 78
        let swing = (six as f32 * 0.5 / 3.0) as usize; // swung 16ths
        let (_, rows, _) = crate::drums::PATTERNS.iter().find(|x| x.0 == "Boom bap (lazy)").unwrap();
        let notes = [36u8, 38, 39, 42, 46, 45, 50, 49];
        let mut kit = crate::tr::Player::new(3, sr);
        let chord = crate::analog::LOFI.iter().find(|p| p.name == "Jazzy chord (min 9)").unwrap();
        let mut keys = crate::analog::Player::new(*chord, sr);
        let mut tape = super::Tape::new(sr);
        let k = super::cozy(0.7);
        let prog = [57u8, 50, 55, 48]; // Am9, Dm9, G (min9 voicing), Cm9 — lazy changes
        let mut out = Vec::new();
        for pass in 0..2 {
            for bar in 0..4 {
                for st in 0..16usize {
                    if st == 0 {
                        if bar > 0 {
                            keys.note_off(prog[bar - 1]);
                        } else if pass > 0 {
                            keys.note_off(prog[3]);
                        }
                        keys.note_on(prog[bar], 80);
                    }
                    for (r, bits) in rows.iter().enumerate() {
                        if bits & (1 << st) != 0 {
                            kit.note_on(notes[r], if r == 3 { 60 + (st % 4) as u8 * 6 } else { 100 });
                            if r == 0 {
                                tape.duck = 1.0;
                            }
                        }
                    }
                    let n = if st % 2 == 0 { six + swing } else { six - swing };
                    let (mut dl, mut dr) = (vec![0.0f32; n], vec![0.0f32; n]);
                    let (mut ml, mut mr) = (vec![0.0f32; n], vec![0.0f32; n]);
                    kit.render(&mut dl, &mut dr);
                    keys.render(&mut ml, &mut mr);
                    for i in 0..n {
                        let (d0, d1) = (dl[i] * 0.6, dr[i] * 0.6);
                        let (m0, m1) = (ml[i] * 0.6, mr[i] * 0.6);
                        let y = if pass == 1 {
                            let g = tape.pump_gain(&k);
                            tape.process([m0 * g + d0, m1 * g + d1], &k)
                        } else {
                            [m0 + d0, m1 + d1]
                        };
                        out.push(y[0] * 3.0);
                        out.push(y[1] * 3.0);
                    }
                }
            }
        }
        let spec = hound::WavSpec { channels: 2, sample_rate: sr as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create("/tmp/lofi_demo.wav", spec).unwrap();
        for s in out {
            w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        }
        w.finalize().unwrap();
    }
}

#[cfg(test)]
mod kits_demo {
    /// NOODLE_KITS="lofi.sfz;jazz.sfz;balkan.sfz" cargo test --release kits_demo -- --ignored:
    /// /tmp/kits_demo.wav — the lo-fi kit's boom-bap with chords through the tape, the jazz kit
    /// dry, then rachenitsa in 7/8 on the Balkan kit
    #[test]
    #[ignore]
    #[allow(dead_code)]
    fn kits_demo() {
        let Ok(paths) = std::env::var("NOODLE_KITS") else { return };
        let kits: Vec<crate::native::Native> = paths
            .split(';')
            .map(|p| crate::native::Native::new(&crate::native::InstDef::Sampler(std::sync::Arc::new(crate::sampler::load(std::path::Path::new(p)).expect(p))), 48000.0))
            .collect();
        let sr = 48000.0f32;
        let notes = [36u8, 38, 39, 42, 46, 45, 50, 49];
        let mut out: Vec<f32> = Vec::new();
        let chord = crate::analog::LOFI.iter().find(|p| p.name == "Jazzy chord (min 9)").unwrap();
        let mut keys = crate::analog::Player::new(*chord, sr);
        let mut tape = super::Tape::new(sr);
        let k = super::cozy(0.6);
        let find = |n: &str| crate::drums::PATTERNS.iter().find(|x| x.0 == n).map(|x| (x.1, x.2 as usize)).unwrap();
        let rach = crate::drums::BALKAN.iter().find(|x| x.0.starts_with("Rachenitsa")).map(|x| (x.1, x.2 as usize)).unwrap();
        let parts: [(usize, ([u16; 8], usize), f32, bool, bool); 3] = [(0, find("Boom bap (lazy)"), 78.0, true, true), (1, find("Lo-fi chill"), 88.0, false, false), (2, rach, 300.0, false, false)];
        let mut kits = kits;
        for (ki, (rows, steps), bpm, tape_on, chords) in parts {
            let step = (sr * 60.0 / bpm / 4.0) as usize;
            let swing = if chords { step / 6 } else { 0 };
            let prog = [57u8, 50, 55, 48];
            for bar in 0..4 {
                for st in 0..steps {
                    if chords && st == 0 {
                        if bar > 0 {
                            keys.note_off(prog[bar - 1]);
                        }
                        keys.note_on(prog[bar], 76);
                    }
                    for (r, bits) in rows.iter().enumerate() {
                        if bits & (1 << st) != 0 {
                            kits[ki].midi(0x90, notes[r] as i32, if r == 3 { 70 + (st % 4) as i32 * 8 } else if st == 0 { 118 } else { 100 });
                            if r == 0 {
                                tape.duck = 1.0;
                            }
                        }
                    }
                    let n = if st % 2 == 0 { step + swing } else { step - swing };
                    let (mut dl, mut dr, mut ml, mut mr) = (vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n]);
                    kits[ki].render(&mut dl, &mut dr);
                    if chords {
                        keys.render(&mut ml, &mut mr);
                    }
                    let g = kits[ki].loudness_trim();
                    for i in 0..n {
                        let d = [dl[i] * g, dr[i] * g];
                        let m = [ml[i] * 0.6, mr[i] * 0.6];
                        let y = if tape_on {
                            let pg = tape.pump_gain(&k);
                            let d = tape.drums([d[0] * 0.69, d[1] * 0.69], &k);
                            tape.process([m[0] * pg + d[0], m[1] * pg + d[1]], &k)
                        } else {
                            [m[0] + d[0], m[1] + d[1]]
                        };
                        out.push(y[0] * 1.4);
                        out.push(y[1] * 1.4);
                    }
                }
            }
            if chords {
                keys.note_off(prog[3]);
            }
            out.extend(std::iter::repeat_n(0.0, 48000));
        }
        let spec = hound::WavSpec { channels: 2, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create("/tmp/kits_demo.wav", spec).unwrap();
        for s in out {
            w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        }
        w.finalize().unwrap();
    }
}

#[cfg(test)]
mod cozy_probe {
    /// Cozy groove's drums against its keys: level and how much is above 3 kHz.
    pub fn measure(drum_gain: f32, drums_fn: &dyn Fn(&mut super::Tape, [f32; 2], &super::Knobs) -> [f32; 2], dfc: Option<f32>) -> (f32, f32, f32) {
        let sr = 48000.0f32;
        let kit = crate::native::Native::new(&crate::native::InstDef::Sampler(std::sync::Arc::new(crate::sampler::load(std::path::Path::new("/tmp/vd/repo/Programs/lofi.sfz")).unwrap())), sr);
        let mut kit = kit;
        let chord = crate::analog::LOFI.iter().find(|p| p.name == "Jazzy chord (min 9)").unwrap();
        let mut keys = crate::analog::Player::new(*chord, sr);
        let mut tape = super::Tape::new(sr);
        let k = super::cozy(0.6);
        let (rows, steps) = crate::drums::PATTERNS.iter().find(|x| x.0 == "Boom bap (lazy)").map(|x| (x.1, x.2 as usize)).unwrap();
        let notes = [36u8, 38, 39, 42, 46, 45, 50, 49];
        let step = (sr * 60.0 / 78.0 / 4.0) as usize;
        let (mut d_all, mut k_all) = (Vec::new(), Vec::new());
        // a simple 2-pole low-pass for the drum card's Filter knob
        let mut lp = [0.0f32; 2];
        let a = dfc.map(|f| 1.0 - (-std::f32::consts::TAU * f / sr).exp());
        for bar in 0..4 {
            for st in 0..steps {
                if st == 0 {
                    if bar > 0 {
                        keys.note_off([57u8, 50, 55, 48][bar - 1]);
                    }
                    keys.note_on([57u8, 50, 55, 48][bar], 76);
                }
                for (r, bits) in rows.iter().enumerate() {
                    if bits & (1 << st) != 0 {
                        kit.midi(0x90, notes[r] as i32, if r == 3 { 70 + (st % 4) as i32 * 8 } else if st == 0 { 118 } else { 100 });
                    }
                }
                let (mut dl, mut dr, mut ml, mut mr) = (vec![0.0f32; step], vec![0.0f32; step], vec![0.0f32; step], vec![0.0f32; step]);
                kit.render(&mut dl, &mut dr);
                keys.render(&mut ml, &mut mr);
                for i in 0..step {
                    let mut x = [dl[i] * drum_gain, dr[i] * drum_gain];
                    if let Some(a) = a {
                        lp[0] += (x[0] - lp[0]) * a;
                        lp[1] += (lp[0] - lp[1]) * a;
                        x = [lp[1], lp[1]];
                    }
                    let y = drums_fn(&mut tape, x, &k);
                    d_all.push(y[0]);
                    k_all.push(ml[i]);
                }
            }
        }
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        // energy above ~3 kHz: what a one-pole high-pass leaves
        let mut hp = 0.0f32;
        let mut prev = 0.0f32;
        let c = (-std::f32::consts::TAU * 3000.0 / sr).exp();
        let hf: Vec<f32> = d_all.iter().map(|x| { hp = c * (hp + x - prev); prev = *x; hp }).collect();
        let peak = d_all.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        (20.0 * (rms(&d_all) / rms(&k_all)).log10(), (rms(&hf) / rms(&d_all)).powi(2) * 100.0, 20.0 * (peak / rms(&k_all)).log10())
    }

    #[test]
    #[ignore]
    fn cozy_drums_vs_keys() {
        let cur = |t: &mut super::Tape, x: [f32; 2], k: &super::Knobs| t.drums(x, k);
        for (g, f) in [(0.55, None), (0.35, None), (0.35, Some(3400.0)), (0.3, Some(3400.0)), (0.25, Some(3400.0))] {
            let (l, h, p) = measure(g, &cur, f);
            println!("gain {g} filter {f:?}: drums {l:+.1} dB vs keys (peaks {p:+.1} dB), {h:.1}% above 3 kHz");
        }
    }
}
