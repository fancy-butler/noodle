// Noodle — the mixer's 5-band EQ on the whole mix: a low shelf, three bells and a high shelf
// (RBJ biquads), each ±12 dB. Flat, it's skipped.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

/// (name, frequency in Hz)
pub const BANDS: [(&str, f32); 5] = [("Low", 90.0), ("Low mid", 320.0), ("Mid", 1100.0), ("High mid", 3400.0), ("High", 10000.0)];

#[derive(Clone, Copy, Default)]
struct Bq {
    b: [f32; 3],
    a: [f32; 2],
    z: [[f32; 2]; 2],
}

pub struct Eq {
    bands: [Bq; 5],
    gains: [f32; 5],
    sr: f32,
    flat: bool,
}

impl Eq {
    pub fn new(sr: f32) -> Self {
        let mut e = Eq { bands: [Bq::default(); 5], gains: [f32::NAN; 5], sr, flat: true };
        e.set([0.0; 5]);
        e
    }

    /// The bands' gains in dB (recomputed only when they change).
    pub fn set(&mut self, g: [f32; 5]) {
        if g == self.gains {
            return;
        }
        self.gains = g;
        self.flat = g.iter().all(|x| x.abs() < 0.05);
        for (i, (_, f)) in BANDS.iter().enumerate() {
            let a = 10f32.powf(g[i] / 40.0);
            let w = std::f32::consts::TAU * (f.min(self.sr * 0.45)) / self.sr;
            let (cw, sw) = (w.cos(), w.sin());
            let (b, ad) = if i == 0 || i == 4 {
                // shelves (slope 1)
                let alpha = sw / 2.0 * std::f32::consts::SQRT_2;
                let sa = 2.0 * a.sqrt() * alpha;
                if i == 0 {
                    ([a * ((a + 1.0) - (a - 1.0) * cw + sa), 2.0 * a * ((a - 1.0) - (a + 1.0) * cw), a * ((a + 1.0) - (a - 1.0) * cw - sa)], [(a + 1.0) + (a - 1.0) * cw + sa, -2.0 * ((a - 1.0) + (a + 1.0) * cw), (a + 1.0) + (a - 1.0) * cw - sa])
                } else {
                    ([a * ((a + 1.0) + (a - 1.0) * cw + sa), -2.0 * a * ((a - 1.0) + (a + 1.0) * cw), a * ((a + 1.0) + (a - 1.0) * cw - sa)], [(a + 1.0) - (a - 1.0) * cw + sa, 2.0 * ((a - 1.0) - (a + 1.0) * cw), (a + 1.0) - (a - 1.0) * cw - sa])
                }
            } else {
                // bells, Q 0.9
                let alpha = sw / (2.0 * 0.9);
                ([1.0 + alpha * a, -2.0 * cw, 1.0 - alpha * a], [1.0 + alpha / a, -2.0 * cw, 1.0 - alpha / a])
            };
            let z = self.bands[i].z;
            self.bands[i] = Bq { b: [b[0] / ad[0], b[1] / ad[0], b[2] / ad[0]], a: [ad[1] / ad[0], ad[2] / ad[0]], z };
        }
    }

    #[inline]
    pub fn process(&mut self, m: [f32; 2]) -> [f32; 2] {
        if self.flat {
            return m;
        }
        let mut o = m;
        for q in self.bands.iter_mut() {
            for (c, x) in o.iter_mut().enumerate() {
                // transposed direct form II
                let z = &mut q.z[c];
                let y = q.b[0] * *x + z[0];
                z[0] = q.b[1] * *x - q.a[0] * y + z[1];
                z[1] = q.b[2] * *x - q.a[1] * y;
                *x = y;
            }
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(e: &mut Eq, f: f32) -> f32 {
        let sr = 48000.0;
        let mut pk = 0.0f32;
        for i in 0..48000 {
            let x = (std::f32::consts::TAU * f * i as f32 / sr).sin();
            let y = e.process([x, x])[0];
            if i > 24000 {
                pk = pk.max(y.abs());
            }
        }
        20.0 * pk.log10()
    }

    #[test]
    fn bands_boost_and_cut_where_they_should() {
        let mut e = Eq::new(48000.0);
        assert!(level(&mut e, 1000.0).abs() < 0.1, "flat is flat");
        e.set([12.0, 0.0, 0.0, 0.0, 0.0]);
        let lo = level(&mut e, 40.0);
        assert!((lo - 12.0).abs() < 1.5, "low shelf +12 at 40 Hz: {lo}");
        assert!(level(&mut e, 5000.0).abs() < 1.0, "and leaves the highs alone");
        e.set([0.0, 0.0, -12.0, 0.0, 0.0]);
        let mid = level(&mut e, 1100.0);
        assert!((mid + 12.0).abs() < 1.0, "mid bell −12 at 1.1 kHz: {mid}");
    }
}
