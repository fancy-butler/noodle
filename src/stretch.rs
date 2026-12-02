// Noodle — the practice player's engine: a recording slowed down (or sped up) without changing
// its pitch, looped between two points, mixed in with what you play.
//
// Time-stretching is WSOLA: overlapping Hann-windowed slices of the recording, laid half a
// slice apart in the output, each taken from where the slower (or faster) playhead says — but
// nudged up to a few milliseconds so its waveform lines up with how the last slice carries on,
// which is what keeps it from warbling. At 100% it simply plays the samples.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use std::sync::Arc;

/// A recording, at the engine's sample rate.
pub struct Track {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
    pub name: String,
    pub sr: f32,
}

impl Track {
    /// Resample (linear) to `sr`.
    pub fn new(l: Vec<f32>, r: Vec<f32>, from_sr: f32, sr: f32, name: String) -> Self {
        if (from_sr - sr).abs() < 1.0 {
            return Track { l, r, name, sr };
        }
        let ratio = from_sr as f64 / sr as f64;
        let n = (l.len() as f64 / ratio) as usize;
        let at = |v: &[f32], x: f64| {
            let i = x as usize;
            let f = (x - i as f64) as f32;
            let a = v.get(i).copied().unwrap_or(0.0);
            let b = v.get(i + 1).copied().unwrap_or(a);
            a + (b - a) * f
        };
        let l2 = (0..n).map(|i| at(&l, i as f64 * ratio)).collect();
        let r2 = (0..n).map(|i| at(&r, i as f64 * ratio)).collect();
        Track { l: l2, r: r2, name, sr }
    }
    pub fn secs(&self) -> f64 {
        self.l.len() as f64 / self.sr as f64
    }
}

const N: usize = 2048;
const HS: usize = N / 2;
/// how far a slice may move to line up (±10 ms at 48 kHz)
const SEEK: i64 = 480;

pub struct Stretcher {
    pub track: Arc<Track>,
    /// where the playhead is in the recording (frames)
    pub pos: f64,
    pub speed: f64,
    pub looping: Option<(f64, f64)>,
    win: Vec<f32>,
    ola: [Vec<f32>; 2],
    out: [Vec<f32>; 2],
    out_at: usize,
    /// the last slice's start (for lining up the next), None after a jump
    prev: Option<i64>,
}

impl Stretcher {
    pub fn new(track: Arc<Track>) -> Self {
        let win = (0..N).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos()).collect();
        Stretcher { track, pos: 0.0, speed: 1.0, looping: None, win, ola: [vec![0.0; N], vec![0.0; N]], out: [Vec::new(), Vec::new()], out_at: 0, prev: None }
    }

    pub fn seek(&mut self, frame: f64) {
        self.pos = frame.clamp(0.0, self.track.l.len() as f64);
        self.prev = None;
        self.out[0].clear();
        self.out[1].clear();
        self.out_at = 0;
        for o in self.ola.iter_mut() {
            o.fill(0.0);
        }
    }

    pub fn finished(&self) -> bool {
        self.looping.is_none() && self.pos >= self.track.l.len() as f64 && self.out_at >= self.out[0].len()
    }

    fn mono(&self, i: i64) -> f32 {
        if i < 0 {
            return 0.0;
        }
        let i = i as usize;
        self.track.l.get(i).copied().unwrap_or(0.0) + self.track.r.get(i).copied().unwrap_or(0.0)
    }

    /// One more slice into the output.
    fn next_slice(&mut self) {
        let len = self.track.l.len() as i64;
        let want = self.pos as i64;
        let start = match self.prev {
            None => want,
            Some(prev) => {
                // where the last slice would naturally carry on; find the start near `want`
                // whose waveform matches it best (a coarse search, every 4th sample)
                let natural = prev + HS as i64;
                let mut best = (f32::MIN, want);
                let mut d = -SEEK;
                while d <= SEEK {
                    let s = want + d;
                    if s >= 0 && s + (N as i64) < len {
                        let mut c = 0.0f32;
                        let mut k = 0;
                        while k < N / 2 {
                            c += self.mono(natural + k as i64) * self.mono(s + k as i64);
                            k += 4;
                        }
                        if c > best.0 {
                            best = (c, s);
                        }
                    }
                    d += 8;
                }
                best.1
            }
        };
        let tr = self.track.clone();
        for (ch, src) in [&tr.l, &tr.r].into_iter().enumerate() {
            for i in 0..N {
                let j = start + i as i64;
                let x = if j >= 0 && j < len { src[j as usize] } else { 0.0 };
                self.ola[ch][i] += x * self.win[i];
            }
            // the first half is finished: out it goes, and the rest moves up
            self.out[ch].extend_from_slice(&self.ola[ch][..HS]);
            self.ola[ch].copy_within(HS.., 0);
            for v in self.ola[ch][N - HS..].iter_mut() {
                *v = 0.0;
            }
        }
        self.prev = Some(start);
        self.pos += HS as f64 * self.speed;
    }

    /// Add the next `l.len()` frames into l/r at `gain`.
    pub fn render(&mut self, l: &mut [f32], r: &mut [f32], gain: f32) {
        let len = self.track.l.len() as f64;
        for i in 0..l.len() {
            if let Some((a, b)) = self.looping {
                if self.pos >= b {
                    self.seek(a);
                }
            }
            if self.pos >= len && self.out_at >= self.out[0].len() {
                return;
            }
            if (self.speed - 1.0).abs() < 1e-6 && self.out_at >= self.out[0].len() {
                // at full speed: the samples themselves
                let k = self.pos as usize;
                if k < self.track.l.len() {
                    l[i] += self.track.l[k] * gain;
                    r[i] += self.track.r[k] * gain;
                }
                self.pos += 1.0;
                self.prev = None;
                continue;
            }
            if self.out_at >= self.out[0].len() {
                self.out[0].clear();
                self.out[1].clear();
                self.out_at = 0;
                self.next_slice();
            }
            l[i] += self.out[0][self.out_at] * gain;
            r[i] += self.out[1][self.out_at] * gain;
            self.out_at += 1;
        }
    }

    /// Where you are, in seconds of the recording (what you hear, near enough).
    pub fn secs(&self) -> f64 {
        self.pos / self.track.sr as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, secs: f32, sr: f32) -> Arc<Track> {
        let n = (secs * sr) as usize;
        let l: Vec<f32> = (0..n).map(|i| 0.5 * (std::f32::consts::TAU * hz * i as f32 / sr).sin()).collect();
        Arc::new(Track { r: l.clone(), l, name: "t".into(), sr })
    }

    fn run(s: &mut Stretcher, frames: usize) -> Vec<f32> {
        let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
        for c in 0..frames / 512 {
            s.render(&mut l[c * 512..(c + 1) * 512], &mut r[c * 512..(c + 1) * 512], 1.0);
        }
        l
    }

    /// zero crossings per second / 2 ≈ the pitch
    fn pitch(x: &[f32], sr: f32) -> f32 {
        let z = x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        z as f32 / (x.len() as f32 / sr)
    }

    #[test]
    fn half_speed_keeps_the_pitch_and_takes_twice_as_long() {
        let sr = 48000.0;
        let t = tone(440.0, 2.0, sr);
        let mut s = Stretcher::new(t);
        s.speed = 0.5;
        let out = run(&mut s, 96000);
        // after 2 s of output, halfway through the recording
        assert!((s.secs() - 1.0).abs() < 0.05, "{}", s.secs());
        let p = pitch(&out[4800..90000], sr);
        assert!((p - 440.0).abs() < 4.0, "pitch {p}");
        // and no holes: the level stays up
        let rms = (out[4800..90000].iter().map(|v| v * v).sum::<f32>() / 85200.0).sqrt();
        assert!(rms > 0.3, "rms {rms}");
    }

    #[test]
    fn full_speed_is_the_recording_itself() {
        let sr = 48000.0;
        let t = tone(330.0, 0.5, sr);
        let mut s = Stretcher::new(t.clone());
        let out = run(&mut s, 12288);
        for i in 0..12288 {
            assert!((out[i] - t.l[i]).abs() < 1e-6);
        }
    }

    #[test]
    fn a_loop_comes_round() {
        let sr = 48000.0;
        let t = tone(220.0, 3.0, sr);
        let mut s = Stretcher::new(t);
        s.looping = Some((24000.0, 48000.0));
        s.seek(24000.0);
        s.speed = 0.75;
        run(&mut s, 200_000);
        assert!(s.pos >= 24000.0 && s.pos < 48000.0 + 2048.0, "{}", s.pos);
    }

    #[test]
    fn resampling_keeps_the_length_in_seconds() {
        let l = vec![0.1f32; 44100];
        let t = Track::new(l.clone(), l, 44100.0, 48000.0, "x".into());
        assert!((t.secs() - 1.0).abs() < 0.001);
    }
}
#[cfg(test)]
#[test]
#[ignore]
fn practice_demo() {
    let (l, r, sr) = crate::rec_build::decode(std::path::Path::new("/tmp/chipgen_overworld.wav")).unwrap();
    let t = Arc::new(Track::new(l, r, sr as f32, 48000.0, "x".into()));
    let mut out = Vec::new();
    for speed in [1.0, 0.7] {
        let mut s = Stretcher::new(t.clone());
        s.speed = speed;
        let frames = (12.0 / speed * 48000.0) as usize;
        let (mut a, mut b) = (vec![0.0f32; frames], vec![0.0f32; frames]);
        for c in a.chunks_mut(512).zip(b.chunks_mut(512)) {
            s.render(c.0, c.1, 1.0);
        }
        for i in 0..frames {
            out.push(a[i]);
            out.push(b[i]);
        }
        out.extend(std::iter::repeat(0.0).take(48000));
    }
    let spec = hound::WavSpec { channels: 2, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create("/tmp/practice_demo.wav", spec).unwrap();
    for v in out {
        w.write_sample((v.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}
