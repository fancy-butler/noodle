// Noodle — the 4-track tape (after the OP-1's): four mono tracks of up to 90 seconds on one
// tape. Record what you play onto one track while the others play back; varispeed it, run it
// backwards, loop a stretch, lift a piece out and drop it somewhere else.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

pub const TRACKS: usize = 4;
pub const MAX_SECS: f32 = 90.0;
/// samples per overview point the UI draws (sent as they're recorded)
pub const PEAK_EVERY: usize = 2048;

pub enum DeckMsg {
    /// the tape itself (made on the UI thread, so the audio thread never allocates)
    Load(Box<[Vec<i16>; TRACKS]>, Vec<i16>, [usize; TRACKS]),
    /// hand the tape to the UI for a moment (to save it): it comes back with Load
    Lend,
    Clear(usize),
    /// take the stretch out of a track (into the clipboard), leaving silence
    Lift { track: usize, from: usize, to: usize },
    /// put the clipboard back in, at a place
    Drop { track: usize, at: usize },
    Seek(usize),
}

pub struct Deck {
    pub tr: Option<Box<[Vec<i16>; TRACKS]>>,
    /// how far each track has been recorded (samples)
    pub used: [usize; TRACKS],
    pub head: f64,
    clip: Vec<i16>,
    /// an overview point being gathered while recording
    peak: f32,
    peak_n: usize,
    sr: f32,
}

pub struct DeckIo {
    pub play: bool,
    pub rec: bool,
    pub arm: usize,
    /// −2..2: 1 normal, negative backwards
    pub speed: f32,
    pub levels: [f32; TRACKS],
    pub looping: Option<(usize, usize)>,
}

impl Deck {
    pub fn new(sr: f32) -> Self {
        Deck { tr: None, used: [0; TRACKS], head: 0.0, clip: Vec::new(), peak: 0.0, peak_n: 0, sr }
    }

    pub fn cap(&self) -> usize {
        self.tr.as_ref().map(|t| t[0].len()).unwrap_or(0)
    }

    pub fn len(&self) -> usize {
        self.used.iter().copied().max().unwrap_or(0)
    }

    pub fn msg(&mut self, m: DeckMsg) -> Option<Box<[Vec<i16>; TRACKS]>> {
        match m {
            DeckMsg::Load(t, clip, used) => {
                // (sent when the tape is first opened, and when it comes back from being saved)
                if clip.capacity() > 0 {
                    self.clip = clip;
                }
                let old = self.tr.replace(t);
                self.used = used.map(|u| u.min(self.cap()));
                if old.is_none() {
                    self.head = 0.0;
                }
                return old;
            }
            DeckMsg::Lend => return self.tr.take(),
            DeckMsg::Clear(k) => {
                if let Some(t) = self.tr.as_mut() {
                    let u = self.used[k.min(TRACKS - 1)];
                    t[k.min(TRACKS - 1)][..u].fill(0);
                }
                self.used[k.min(TRACKS - 1)] = 0;
            }
            DeckMsg::Lift { track, from, to } => {
                if let Some(t) = self.tr.as_mut() {
                    let tk = &mut t[track.min(TRACKS - 1)];
                    let (a, b) = (from.min(tk.len()), to.min(tk.len()));
                    if b > a {
                        // the clipboard was sized when the tape was made: no allocating here
                        self.clip.clear();
                        let room = self.clip.capacity().min(b - a);
                        self.clip.extend_from_slice(&tk[a..a + room]);
                        tk[a..b].fill(0);
                    }
                }
            }
            DeckMsg::Drop { track, at } => {
                if let Some(t) = self.tr.as_mut() {
                    let k = track.min(TRACKS - 1);
                    let tk = &mut t[k];
                    let at = at.min(tk.len());
                    let n = self.clip.len().min(tk.len() - at);
                    tk[at..at + n].copy_from_slice(&self.clip[..n]);
                    self.used[k] = self.used[k].max(at + n);
                }
            }
            DeckMsg::Seek(s) => self.head = s.min(self.cap()) as f64,
        }
        None
    }

    fn read(t: &[i16], at: f64) -> f32 {
        if at < 0.0 {
            return 0.0;
        }
        let i = at.floor() as usize;
        if i + 1 >= t.len() {
            return 0.0;
        }
        let f = (at - at.floor()) as f32;
        (t[i] as f32 * (1.0 - f) + t[i + 1] as f32 * f) / 32767.0
    }

    /// One sample: `input` (the live mix, mono) goes onto the armed track while recording; the
    /// tracks play back. Returns what the tape adds to the mix, and an overview point when one is
    /// complete (track, index, peak).
    pub fn process(&mut self, input: f32, io: &DeckIo) -> (f32, Option<(usize, usize, f32)>) {
        let Some(t) = self.tr.as_mut() else { return (0.0, None) };
        if !io.play && !io.rec {
            return (0.0, None);
        }
        let cap = t[0].len();
        let mut out = 0.0;
        let pos = self.head;
        for k in 0..TRACKS {
            if io.rec && k == io.arm {
                continue; // the track being recorded: you hear yourself live instead
            }
            if io.levels[k] > 0.0 && (pos as usize) < self.used[k] + 2 {
                out += Self::read(&t[k], pos) * io.levels[k];
            }
        }
        let mut peak = None;
        if io.rec {
            // recording runs the tape forward at normal speed
            let i = pos.floor() as usize;
            if i < cap {
                let a = io.arm.min(TRACKS - 1);
                t[a][i] = (input.clamp(-1.0, 1.0) * 32767.0) as i16;
                self.used[a] = self.used[a].max(i + 1);
                self.peak = self.peak.max(input.abs());
                self.peak_n += 1;
                if i % PEAK_EVERY == PEAK_EVERY - 1 {
                    peak = Some((a, i / PEAK_EVERY, self.peak.min(1.0)));
                    self.peak = 0.0;
                    self.peak_n = 0;
                }
            }
            self.head += 1.0;
        } else {
            self.head += io.speed as f64;
        }
        // the loop (or the ends of the tape)
        if let Some((a, b)) = io.looping.filter(|l| l.1 > l.0 + 64) {
            let (a, b) = (a as f64, b as f64);
            if self.head >= b {
                self.head = a + (self.head - b);
            } else if self.head < a && io.speed < 0.0 {
                self.head = b - (a - self.head);
            }
        }
        let end = if io.rec { cap as f64 - 1.0 } else { (self.len().max(1)) as f64 };
        self.head = self.head.clamp(0.0, end);
        let _ = self.sr;
        (out, peak)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn io(play: bool, rec: bool, arm: usize, speed: f32) -> DeckIo {
        DeckIo { play, rec, arm, speed, levels: [1.0; TRACKS], looping: None }
    }

    #[test]
    fn records_then_plays_back_and_backwards() {
        let mut d = Deck::new(48000.0);
        d.msg(DeckMsg::Load(Box::new(std::array::from_fn(|_| vec![0; 48000])), Vec::with_capacity(48000), [0; TRACKS]));
        // record a ramp onto track 2
        for i in 0..1000 {
            d.process(i as f32 / 2000.0, &io(true, true, 2, 1.0));
        }
        assert_eq!(d.used[2], 1000);
        d.msg(DeckMsg::Seek(0));
        let a: Vec<f32> = (0..1000).map(|_| d.process(0.0, &io(true, false, 0, 1.0)).0).collect();
        assert!((a[500] - 0.25).abs() < 0.001, "plays back what was recorded: {}", a[500]);
        // backwards from the end: coming down the ramp
        d.msg(DeckMsg::Seek(999));
        let b: Vec<f32> = (0..500).map(|_| d.process(0.0, &io(true, false, 0, -1.0)).0).collect();
        assert!(b[10] > b[400], "backwards: {} then {}", b[10], b[400]);
        // half speed: the ramp rises half as fast
        d.msg(DeckMsg::Seek(0));
        let h: Vec<f32> = (0..1000).map(|_| d.process(0.0, &io(true, false, 0, 0.5)).0).collect();
        assert!((h[800] - 0.2).abs() < 0.002, "half speed: {}", h[800]);
    }

    #[test]
    fn lift_and_drop_move_a_piece() {
        let mut d = Deck::new(48000.0);
        d.msg(DeckMsg::Load(Box::new(std::array::from_fn(|_| vec![0; 4000])), Vec::with_capacity(4000), [0; TRACKS]));
        for _ in 0..1000 {
            d.process(0.5, &io(true, true, 0, 1.0));
        }
        d.msg(DeckMsg::Lift { track: 0, from: 0, to: 500 });
        d.msg(DeckMsg::Drop { track: 0, at: 2000 });
        let t = d.tr.as_ref().unwrap();
        assert_eq!(t[0][100], 0, "lifted out");
        assert!(t[0][2100] > 16000, "dropped in");
        assert_eq!(d.used[0], 2500);
    }
}
