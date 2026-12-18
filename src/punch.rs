// Noodle — punch-in effects (the Pocket Operators' idea): hold one and the whole mix stutters,
// reverses, slows to a stop, drops an octave, sweeps a filter or chops; let go and it snaps back.
// They work on the last few seconds of the mix, kept in a ring.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

/// (name, what it does) — the effect number is its place here + 1 (0 = none)
pub const PUNCHES: [(&str, &str); 10] = [
    ("Repeat ¼", "Loops the last beat"),
    ("Repeat ⅛", "Loops the last half beat"),
    ("Repeat 1/16", "Stutters a quarter beat"),
    ("Repeat 1/32", "A buzzing stutter"),
    ("Reverse", "Plays what just happened backwards"),
    ("Tape stop", "Slows down to a halt"),
    ("Half speed", "An octave down and slow"),
    ("Filter down", "Closes a low-pass over two beats"),
    ("Filter up", "Opens a high-pass over two beats"),
    ("Gate", "Chops in sixteenths"),
];

pub struct Punch {
    buf: [Vec<f32>; 2],
    pos: usize,
    /// what's running (it carries on while the mix fades back), where it started, how long ago
    run: u8,
    cap: usize,
    t: f64,
    rpos: f64,
    rate: f64,
    /// 0 = all live, 1 = all effect
    mix: f32,
    svf: [[f32; 2]; 2],
    gate: f32,
    sr: f32,
}

impl Punch {
    pub fn new(sr: f32) -> Self {
        let n = (sr * 6.0) as usize;
        Punch { buf: [vec![0.0; n], vec![0.0; n]], pos: 0, run: 0, cap: 0, t: 0.0, rpos: 0.0, rate: 1.0, mix: 0.0, svf: [[0.0; 2]; 2], gate: 1.0, sr }
    }

    fn read(&self, c: usize, at: f64) -> f32 {
        let n = self.buf[c].len();
        let a = at.rem_euclid(n as f64);
        let i = a.floor() as usize % n;
        let f = (a - a.floor()) as f32;
        self.buf[c][i] * (1.0 - f) + self.buf[c][(i + 1) % n] * f
    }

    /// One stereo sample of the mix through the held effect (`fx` 0 = none); `beat` = samples
    /// per beat.
    pub fn process(&mut self, m: [f32; 2], fx: u8, beat: f32) -> [f32; 2] {
        // the ring always records the live mix; the effects read behind where they started
        let n = self.buf[0].len();
        self.buf[0][self.pos] = m[0];
        self.buf[1][self.pos] = m[1];
        self.pos = (self.pos + 1) % n;
        if fx == 0 && self.mix <= 0.0 && self.run == 0 {
            return m;
        }
        if fx != 0 && fx != self.run {
            // a new effect: start it from here
            self.run = fx;
            self.cap = (self.pos + n - 1) % n;
            self.t = 0.0;
            self.rpos = self.pos as f64 - 2.0;
            self.rate = 1.0;
            self.svf = [[0.0; 2]; 2];
        }
        // 4 ms crossfades in and out
        let step = 1.0 / (0.004 * self.sr);
        self.mix = if fx != 0 { (self.mix + step).min(1.0) } else { (self.mix - step).max(0.0) };
        let run = self.run;
        let beat = beat.max(64.0) as f64;
        let mut o = [0.0f32; 2];
        match run {
            1..=4 => {
                let len = (beat / [1.0, 2.0, 4.0, 8.0][run as usize - 1]).max(32.0);
                let k = self.t % len;
                // short fades at the loop's ends, no clicks
                let edge = (k.min(len - k) / 48.0).min(1.0) as f32;
                for (c, oc) in o.iter_mut().enumerate() {
                    *oc = self.read(c, self.cap as f64 - len + k) * edge;
                }
            }
            5 => {
                // the ring fills forward from where it started while this reads backward: they'd
                // meet after half the ring (3 s), so it holds there
                let back = self.t.min(n as f64 * 0.5 - 2.0);
                for (c, oc) in o.iter_mut().enumerate() {
                    *oc = self.read(c, self.cap as f64 - 1.0 - back);
                }
            }
            6 | 7 => {
                // tape stop: from full speed to nothing in 0.8 s; half speed: half from the start
                self.rate = if run == 6 { (1.0 - self.t / (0.8 * self.sr as f64)).max(0.0) } else { 0.5 };
                self.rpos += self.rate;
                // never read past what's been written, nor further back than the ring
                let ahead = (self.pos as f64 - self.rpos).rem_euclid(n as f64);
                if ahead > n as f64 - 4.0 {
                    self.rpos = self.pos as f64 - 2.0;
                }
                for (c, oc) in o.iter_mut().enumerate() {
                    *oc = self.read(c, self.rpos);
                }
            }
            8 | 9 => {
                // a state-variable filter whose cutoff sweeps over two beats
                let x = (self.t / (2.0 * beat)).min(1.0) as f32;
                let fc = if run == 8 { 16000.0 * (250.0f32 / 16000.0).powf(x) } else { 20.0 * (5000.0f32 / 20.0).powf(x) };
                let g = (std::f32::consts::PI * fc / self.sr).tan().min(10.0);
                let k = 1.2; // a little resonance
                let a1 = 1.0 / (1.0 + g * (g + k));
                let a2 = g * a1;
                let a3 = g * a2;
                for (c, oc) in o.iter_mut().enumerate() {
                    let s = &mut self.svf[c];
                    let v3 = m[c] - s[1];
                    let v1 = a1 * s[0] + a2 * v3;
                    let v2 = s[1] + a2 * s[0] + a3 * v3;
                    s[0] = 2.0 * v1 - s[0];
                    s[1] = 2.0 * v2 - s[1];
                    *oc = if run == 8 { v2 } else { m[c] - k * v1 - v2 };
                }
            }
            10 => {
                let sixteenth = beat / 4.0;
                let want = if self.t % sixteenth < sixteenth * 0.5 { 1.0 } else { 0.0 };
                self.gate += (want - self.gate) * (1.0 / (0.002 * self.sr)).min(1.0);
                o = [m[0] * self.gate, m[1] * self.gate];
            }
            _ => o = m,
        }
        self.t += 1.0;
        if fx == 0 && self.mix <= 0.0 {
            // faded back out: done
            self.run = 0;
        }
        [m[0] + (o[0] - m[0]) * self.mix, m[1] + (o[1] - m[1]) * self.mix]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeat_loops_what_was_playing() {
        let sr = 48000.0;
        let mut p = Punch::new(sr);
        // a ramp, so where we are in it is plain
        for i in 0..48000 {
            p.process([i as f32 / 48000.0; 2], 0, 24000.0);
        }
        // hold Repeat ¼ (a beat = 0.5 s here) for a second and a half: the output keeps coming
        // back to the same stretch, so it never gets past the value at the moment it was held
        let mut top = 0.0f32;
        for i in 0..72000 {
            let o = p.process([(48000 + i) as f32 / 48000.0; 2], 1, 24000.0);
            if i > 400 {
                top = top.max(o[0]);
            }
        }
        assert!(top <= 1.0 + 1e-3, "repeat read past the moment it was held: {top}");
        // let go: the live input comes back
        let mut last = 0.0;
        for i in 0..2000 {
            last = p.process([5.0; 2], 0, 24000.0)[0];
            let _ = i;
        }
        assert!((last - 5.0).abs() < 1e-3, "after letting go: {last}");
    }

    #[test]
    fn tape_stop_runs_down_to_silence() {
        let sr = 48000.0;
        let mut p = Punch::new(sr);
        let sine = |i: usize| ((i as f32) * 0.05).sin();
        for i in 0..48000 {
            p.process([sine(i); 2], 0, 24000.0);
        }
        // a second in, well past the 0.8 s stop: it holds one sample, so it's flat
        let mut out = Vec::new();
        for i in 0..48000 {
            out.push(p.process([sine(48000 + i); 2], 6, 24000.0)[0]);
        }
        let tail = &out[44000..];
        let spread = tail.iter().cloned().fold(f32::MIN, f32::max) - tail.iter().cloned().fold(f32::MAX, f32::min);
        assert!(spread < 1e-3, "still moving after the stop: {spread}");
    }
}
