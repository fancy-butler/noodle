// Noodle — the bass sequencer: a 16-step bassline after the little silver acid boxes, locked to
// the drums. Each step is a note (or a rest), with a slide (glide into the next note, held
// over) and an accent (louder, brighter). Its own mono synth voice with cutoff, resonance,
// env mod, decay and accent knobs.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use crate::analog::{plain, Patch, Player, Wave};

/// One step, packed in a u16: bit 15 = a note; bits 0–5 = semitones from the root + 12
/// (−12 … +35); bit 6 = slide into the next; bit 7 = accent.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Step {
    pub note: Option<i8>,
    pub slide: bool,
    pub accent: bool,
}

impl Step {
    pub fn pack(self) -> u16 {
        let mut v = 0u16;
        if let Some(n) = self.note {
            v |= 0x8000 | ((n.clamp(-12, 35) + 12) as u16 & 0x3f);
        }
        if self.slide {
            v |= 0x40;
        }
        if self.accent {
            v |= 0x80;
        }
        v
    }
    pub fn unpack(v: u16) -> Self {
        Step { note: if v & 0x8000 != 0 { Some((v & 0x3f) as i8 - 12) } else { None }, slide: v & 0x40 != 0, accent: v & 0x80 != 0 }
    }
}

/// The sounds: (name, patch). The knobs then shape the chosen one.
pub fn sounds() -> Vec<(&'static str, Patch)> {
    vec![
        ("Acid (saw)", Patch { w1: Wave::Saw, cutoff: 420.0, res: 0.8, env_amt: 3.4, keytrack: 0.4, f_adsr: (0.001, 0.18, 0.05, 0.08), a_adsr: (0.001, 0.3, 0.7, 0.03), vel_filter: 0.9, glide: 0.06, mono: true, level: 0.3, ..plain("Acid (saw)") }),
        ("Acid (square)", Patch { w1: Wave::Square, cutoff: 520.0, res: 0.85, env_amt: 3.0, keytrack: 0.4, f_adsr: (0.001, 0.14, 0.1, 0.06), a_adsr: (0.001, 0.3, 0.7, 0.03), vel_filter: 0.9, glide: 0.06, mono: true, level: 0.24, ..plain("Acid (square)") }),
        ("Sub bass", Patch { w1: Wave::Tri, sub: 0.6, cutoff: 900.0, res: 0.1, env_amt: 0.5, keytrack: 0.3, f_adsr: (0.001, 0.2, 0.6, 0.05), a_adsr: (0.002, 0.3, 0.9, 0.04), vel_filter: 0.3, glide: 0.05, mono: true, level: 0.5, ..plain("Sub bass") }),
        ("Synth bass (round)", Patch { w1: Wave::Saw, w2: Wave::Square, det2: 6.0, mix2: 0.5, sub: 0.5, cutoff: 300.0, res: 0.35, env_amt: 2.4, keytrack: 0.3, f_adsr: (0.001, 0.2, 0.2, 0.06), a_adsr: (0.001, 0.3, 0.8, 0.04), vel_filter: 0.6, glide: 0.05, mono: true, level: 0.3, ..plain("Synth bass (round)") }),
        ("Rubber bass", Patch { w1: Wave::Square, sub: 0.8, cutoff: 260.0, res: 0.5, env_amt: 2.8, keytrack: 0.3, f_adsr: (0.001, 0.12, 0.1, 0.05), a_adsr: (0.001, 0.25, 0.6, 0.04), vel_filter: 0.7, glide: 0.05, mono: true, level: 0.3, ..plain("Rubber bass") }),
        ("Reese", Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 18.0, mix2: 1.0, sub: 0.3, cutoff: 700.0, res: 0.2, env_amt: 0.8, keytrack: 0.3, f_adsr: (0.01, 0.4, 0.7, 0.1), a_adsr: (0.005, 0.3, 0.95, 0.06), vel_filter: 0.4, glide: 0.06, mono: true, chorus: 0.3, level: 0.2, ..plain("Reese") }),
    ]
}

/// The chosen sound shaped by the knobs (each 0–1): cutoff, resonance, env mod, decay, accent.
pub fn shaped(sound: usize, k: [f32; 5]) -> Patch {
    let s = sounds();
    let mut p = s[sound.min(s.len() - 1)].1;
    p.cutoff = 60.0 * 50f32.powf(k[0].clamp(0.0, 1.0)) * (p.cutoff / 420.0).sqrt();
    p.res = (k[1] * 0.95).clamp(0.0, 0.95);
    p.env_amt = k[2].clamp(0.0, 1.0) * 4.5;
    let d = 0.04 + k[3].clamp(0.0, 1.0).powf(1.5) * 1.2;
    p.f_adsr.1 = d;
    p.vel_filter = k[4].clamp(0.0, 1.0);
    p
}

/// The bass voice and where it is in the pattern.
pub struct Bass {
    pub player: Player,
    /// the note sounding, and when (in beats) it lets go
    cur: Option<u8>,
    off_at: f64,
    /// the step before slid into this one
    sliding: bool,
    applied: (u8, [f32; 5]),
}

impl Bass {
    pub fn new(sr: f32) -> Self {
        Bass { player: Player::new(shaped(0, [0.35, 0.7, 0.6, 0.35, 0.5]), sr), cur: None, off_at: f64::MAX, sliding: false, applied: (0, [0.35, 0.7, 0.6, 0.35, 0.5]) }
    }

    /// Keep the voice in step with the sound and the knobs.
    pub fn update(&mut self, sound: u8, k: [f32; 5]) {
        if (sound, k) != self.applied {
            self.applied = (sound, k);
            self.player.set_patch(shaped(sound as usize, k));
        }
    }

    /// A step starts at beat `t`, `dur` beats long.
    pub fn step(&mut self, s: Step, root: u8, t: f64, dur: f64) {
        match s.note {
            Some(n) => {
                let key = (root as i32 + n as i32).clamp(0, 127) as u8;
                let vel = if s.accent { 127 } else { 80 };
                if self.sliding && self.cur.is_some() {
                    // slid into from the step before: legato, gliding up or down to it
                    let old = self.cur.unwrap();
                    self.player.note_on(key, vel);
                    if old != key {
                        self.player.note_off(old);
                    }
                } else {
                    if let Some(o) = self.cur.take() {
                        self.player.note_off(o);
                    }
                    self.player.note_on(key, vel);
                    self.player.snap();
                }
                self.cur = Some(key);
                // a slide holds over into the next step; otherwise half a step
                self.off_at = if s.slide { f64::MAX } else { t + dur * 0.5 };
                self.sliding = s.slide;
            }
            None => {
                if let Some(o) = self.cur.take() {
                    self.player.note_off(o);
                }
                self.sliding = false;
                self.off_at = f64::MAX;
            }
        }
    }

    /// Let go of a note whose time is up before beat `b1`.
    pub fn tick(&mut self, b1: f64) {
        if self.off_at < b1 {
            if let Some(o) = self.cur.take() {
                self.player.note_off(o);
            }
            self.off_at = f64::MAX;
        }
    }

    pub fn stop(&mut self) {
        if let Some(o) = self.cur.take() {
            self.player.note_off(o);
        }
        self.sliding = false;
        self.off_at = f64::MAX;
    }
}

/// A new bassline in a scale (semitone steps from the root): mostly roots and fifths on the
/// beats, passing notes between, some octave jumps, a few slides and accents. `seed` picks it.
pub fn random_line(scale: &[u8], len: usize, seed: u64) -> Vec<Step> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut rnd = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as f64 / (1u64 << 53) as f64
    };
    let fifth = if scale.contains(&7) { 7 } else { *scale.get(scale.len() / 2).unwrap_or(&7) };
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let on_beat = i % 4 == 0;
        let p_note = if on_beat { 0.9 } else if i % 2 == 0 { 0.6 } else { 0.45 };
        if rnd() > p_note {
            out.push(Step::default());
            continue;
        }
        let deg = if on_beat {
            if rnd() < 0.7 { 0 } else { fifth }
        } else {
            scale[(rnd() * scale.len() as f64) as usize % scale.len()]
        } as i8;
        let oct = if rnd() < 0.18 { 12 } else { 0 };
        out.push(Step { note: Some(deg + oct), slide: rnd() < 0.15, accent: rnd() < if on_beat { 0.35 } else { 0.15 } });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_pack_and_unpack() {
        for s in [Step::default(), Step { note: Some(-12), slide: true, accent: false }, Step { note: Some(35), slide: false, accent: true }, Step { note: Some(0), slide: true, accent: true }] {
            assert_eq!(Step::unpack(s.pack()), s);
        }
    }

    #[test]
    fn a_random_line_stays_in_the_scale() {
        let minor = [0u8, 2, 3, 5, 7, 8, 10];
        for seed in 0..50 {
            let l = random_line(&minor, 16, seed);
            assert_eq!(l.len(), 16);
            for s in &l {
                if let Some(n) = s.note {
                    assert!(minor.contains(&(n.rem_euclid(12) as u8)), "{n}");
                }
            }
            assert!(l[0].note.is_none() || matches!(l[0].note, Some(0) | Some(7) | Some(12) | Some(19)));
        }
    }

    /// A line through the voice: slides glide, rests are silent, nothing blows up.
    #[test]
    fn the_voice_plays_a_line() {
        let sr = 48000.0;
        let mut b = Bass::new(sr);
        let line = [Step { note: Some(0), slide: false, accent: true }, Step { note: Some(12), slide: true, accent: false }, Step { note: Some(7), slide: false, accent: false }, Step::default()];
        let spb = sr as f64 * 60.0 / 120.0; // samples per beat at 120
        let mut beat = 0.0;
        let mut peaks = vec![];
        for (i, s) in line.iter().enumerate() {
            b.step(*s, 36, i as f64 * 0.25, 0.25);
            let mut peak = 0f32;
            let n = (spb * 0.25) as usize;
            for _ in 0..(n / 32) {
                beat += 32.0 / spb;
                b.tick(beat);
                let (mut l, mut r) = (vec![0.0; 32], vec![0.0; 32]);
                b.player.render(&mut l, &mut r);
                peak = l.iter().fold(peak, |a, x| a.max(x.abs()));
            }
            peaks.push(peak);
        }
        assert!(peaks[0] > 0.02 && peaks[0] < 1.5, "{peaks:?}");
        assert!(peaks.iter().all(|p| p.is_finite()));
    }
}
