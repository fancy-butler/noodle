// Noodle — the tracker's dice: writes a little chiptune song the way a person would, not by
// throwing notes. Chords first (a progression the style likes), then an arpeggio channel over
// them (0xy), a triangle bass that follows the roots, a lead built from a short motif that
// comes back changed, and noise drums with fills at the ends of phrases. A seed per channel
// means any one part can be re-rolled while the rest stays put.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use crate::tracker::{Cell, Pattern, Song, CHANS, OFF};

/// A small, repeatable random source (the same seed always writes the same song).
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    pub fn next(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// 0..1
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Bass {
    /// root on the beat, octave pops, a pickup into the next chord
    Bouncy,
    /// slow and heavy, half notes and chromatic creeps
    Creep,
    /// straight eighths, root and octave
    Drive,
    /// on the groups of an odd meter
    Groups,
    /// gentle: whole and half notes
    Soft,
}

#[derive(Clone, Copy, PartialEq)]
enum Drums {
    Rock,
    Sparse,
    Blast,
    Dance,
    /// 2+2+3 (7/8)
    Seven,
    Brush,
}

#[derive(Clone, Copy, PartialEq)]
enum Harm {
    /// one chord a bar, played as a 0xy arpeggio
    Arp,
    /// broken chords, note by note (harp)
    Broken,
}

pub struct Style {
    pub name: &'static str,
    pub help: &'static str,
    pub bpm: f32,
    /// the style's own scale (from the root)
    scale: &'static [u8],
    /// progressions as scale degrees, one chord a bar
    progs: &'static [&'static [usize]],
    /// sounds for pulse 1, pulse 2, triangle, noise (indexes into the chip patches)
    pub inst: [usize; CHANS],
    /// rows in a bar (a row is a 16th)
    bar: usize,
    /// beats where the bar's strong notes fall (in rows)
    strong: &'static [usize],
    bass: Bass,
    drums: Drums,
    harm: Harm,
    /// where the lead sits: a C, the key goes up from it (or down past F#)
    lead_root: i32,
    /// how fast the lead moves at "busy" = 0.5: the rhythm grid in rows
    lead_grid: usize,
}

const MAJOR: &[u8] = &[0, 2, 4, 5, 7, 9, 11];
const MINOR: &[u8] = &[0, 2, 3, 5, 7, 8, 10];
const HARM_MINOR: &[u8] = &[0, 2, 3, 5, 7, 8, 11];
const FREYGISH: &[u8] = &[0, 1, 4, 5, 7, 8, 10];

pub const STYLES: [Style; 6] = [
    Style {
        name: "Overworld",
        help: "Bright and bouncy: the first level, sun out",
        bpm: 140.0,
        scale: MAJOR,
        progs: &[&[0, 4, 5, 3], &[0, 3, 4, 4], &[0, 5, 3, 4], &[3, 4, 2, 5]],
        inst: [2, 1, 3, 4],
        bar: 16,
        strong: &[0, 4, 8, 12],
        bass: Bass::Bouncy,
        drums: Drums::Rock,
        harm: Harm::Arp,
        lead_root: 72,
        lead_grid: 2,
    },
    Style {
        name: "Dungeon",
        help: "Minor, slow, a bit creepy",
        bpm: 108.0,
        scale: MINOR,
        progs: &[&[0, 5, 6, 0], &[0, 3, 4, 0], &[0, 5, 3, 4], &[0, 1, 0, 4]],
        inst: [0, 1, 3, 4],
        bar: 16,
        strong: &[0, 8],
        bass: Bass::Creep,
        drums: Drums::Sparse,
        harm: Harm::Arp,
        lead_root: 72,
        lead_grid: 4,
    },
    Style {
        name: "Boss fight",
        help: "Fast harmonic minor, driving bass, everything on fire",
        bpm: 172.0,
        scale: HARM_MINOR,
        progs: &[&[0, 0, 5, 4], &[0, 6, 5, 4], &[0, 3, 0, 4], &[5, 3, 1, 4]],
        inst: [2, 0, 3, 4],
        bar: 16,
        strong: &[0, 4, 8, 12],
        bass: Bass::Drive,
        drums: Drums::Blast,
        harm: Harm::Arp,
        lead_root: 72,
        lead_grid: 2,
    },
    Style {
        name: "Chip pop",
        help: "C64 sounds, four-on-the-floor, the chorus you can't shake",
        bpm: 126.0,
        scale: MAJOR,
        progs: &[&[0, 4, 5, 3], &[5, 3, 0, 4], &[3, 4, 0, 5], &[0, 2, 3, 4]],
        inst: [7, 9, 8, 4],
        bar: 16,
        strong: &[0, 4, 8, 12],
        bass: Bass::Bouncy,
        drums: Drums::Dance,
        harm: Harm::Arp,
        lead_root: 72,
        lead_grid: 2,
    },
    Style {
        name: "Balkan 8-bit",
        help: "Freygish in 7/8 (2+2+3), for the kolo on the Game Boy",
        bpm: 150.0,
        scale: FREYGISH,
        progs: &[&[0, 0, 6, 0], &[0, 3, 6, 0], &[0, 1, 0, 0], &[3, 0, 6, 0]],
        inst: [2, 1, 3, 4],
        bar: 14,
        strong: &[0, 4, 8],
        bass: Bass::Groups,
        drums: Drums::Seven,
        harm: Harm::Arp,
        lead_root: 72,
        lead_grid: 2,
    },
    Style {
        name: "Title screen",
        help: "SNES flute and harp, slow and wistful, press start",
        bpm: 92.0,
        scale: MAJOR,
        progs: &[&[0, 3, 4, 0], &[0, 5, 3, 4], &[5, 3, 0, 4], &[0, 2, 3, 4]],
        inst: [18, 19, 3, 4],
        bar: 16,
        strong: &[0, 8],
        bass: Bass::Soft,
        drums: Drums::Brush,
        harm: Harm::Broken,
        lead_root: 72,
        lead_grid: 4,
    },
];

pub const FORMS: [(&str, &str); 4] = [
    ("Intro A A B A", "Four bars to get going, then the tune twice, somewhere new, and home"),
    ("A A B A", "The tune twice, somewhere new, and home"),
    ("A B", "Verse and chorus, round and round"),
    ("Loop A", "One pattern on a loop, to jam over"),
];

#[derive(Clone)]
pub struct Opts {
    pub style: usize,
    /// 0..12, the root (C = 0)
    pub key: u8,
    /// a scale to use instead of the style's own (pitch classes from the root)
    pub scale: Option<Vec<u8>>,
    pub form: usize,
    /// 0 plays it safe, 1 wanders
    pub chaos: f32,
    /// 0 sparse, 1 busy
    pub busy: f32,
    /// the song's seed (chords and form) and one per channel
    pub seed: u64,
    pub ch_seed: [u64; CHANS],
}

impl Default for Opts {
    fn default() -> Self {
        Opts { style: 0, key: 9, scale: None, form: 0, chaos: 0.3, busy: 0.5, seed: 1, ch_seed: [11, 22, 33, 44] }
    }
}

/// The scale the chords are built from: the chosen scale if it has seven notes, else major or
/// minor depending on its third.
fn chord_scale(sc: &[u8]) -> Vec<u8> {
    if sc.len() == 7 {
        sc.to_vec()
    } else if sc.contains(&3) && !sc.contains(&4) {
        MINOR.to_vec()
    } else {
        MAJOR.to_vec()
    }
}

/// A chord on scale degree `d`: its root as a pitch class offset, and the 3rd and 5th above it.
fn triad(sc: &[u8], d: usize) -> (i32, i32, i32) {
    let at = |i: usize| sc[i % 7] as i32 + 12 * (i / 7) as i32;
    let r = at(d);
    (r, at(d + 2) - r, at(d + 4) - r)
}

/// Lead notes as steps through the scale: index `i` is degree i % len, i / len octaves up.
struct Ladder {
    sc: Vec<u8>,
    base: i32,
}

impl Ladder {
    fn note(&self, i: i32) -> i32 {
        let n = self.sc.len() as i32;
        self.base + self.sc[i.rem_euclid(n) as usize] as i32 + 12 * i.div_euclid(n)
    }
    /// the rung nearest `i` whose note is in the chord (pitch classes relative to C)
    fn snap(&self, i: i32, chord: &[i32], dir: i32) -> i32 {
        let dir = if dir < 0 { -1 } else { 1 };
        for d in [0, dir, -dir, 2 * dir, -2 * dir, 3 * dir, -3 * dir] {
            if chord.contains(&self.note(i + d).rem_euclid(12)) {
                return i + d;
            }
        }
        i
    }
}

/// One generated part: four bars over one progression.
struct Part {
    rows: usize,
    bar: usize,
    chords: Vec<(i32, i32, i32)>, // root note (bass octave 2), third, fifth
}

impl Part {
    fn chord_pcs(&self, b: usize) -> Vec<i32> {
        let (r, t, f) = self.chords[b % self.chords.len()];
        vec![r.rem_euclid(12), (r + t).rem_euclid(12), (r + f).rem_euclid(12)]
    }
}

/// The lead's rhythm for one bar: onset rows.
fn rhythm(st: &Style, busy: f32, r: &mut Rng) -> Vec<usize> {
    let grid = if busy > 0.75 && st.lead_grid > 1 { st.lead_grid / 2 } else if busy < 0.25 { st.lead_grid * 2 } else { st.lead_grid };
    let grid = grid.max(1);
    let mut v = Vec::new();
    let mut i = 0;
    while i < st.bar {
        let strong = st.strong.contains(&i);
        let p = if strong { 0.85 } else { 0.25 + busy * 0.55 };
        if i == 0 || r.chance(p) {
            v.push(i);
        }
        // the odd long note, or a dotted push
        i += if r.chance(0.15) { grid * 2 } else if grid >= 2 && r.chance(0.12) { grid + grid / 2 } else { grid };
    }
    v
}

/// A two-bar motif: (row, ladder step relative to where it starts).
fn motif(st: &Style, o: &Opts, r: &mut Rng) -> Vec<(usize, i32)> {
    let r1 = rhythm(st, o.busy, r);
    let r2 = if r.chance(0.6) { r1.clone() } else { rhythm(st, o.busy, r) };
    let mut out = Vec::new();
    let mut at = 0i32;
    // a shape: up, down, arch or valley
    let shape = r.below(4);
    let n = r1.len() + r2.len();
    for (k, row) in r1.iter().map(|&x| x).chain(r2.iter().map(|&x| x + st.bar)).enumerate() {
        let pull = match shape {
            0 => 1,
            1 => -1,
            2 => if k < n / 2 { 1 } else { -1 },
            _ => if k < n / 2 { -1 } else { 1 },
        };
        if k > 0 {
            let leap = r.chance(0.12 + o.chaos * 0.25);
            let step = if leap { 2 + r.below(2) as i32 } else { 1 };
            let dir = if r.chance(0.7 - o.chaos * 0.2) { pull } else { -pull };
            at += if r.chance(0.08) { 0 } else { step * dir };
            at = at.clamp(-4, 6);
        }
        out.push((row, at));
    }
    out
}

fn put(p: &mut Pattern, row: usize, c: usize, cell: Cell) {
    if row < p.rows.len() {
        p.rows[row][c] = cell;
    }
}

/// The lead over a part. `answer` changes the second half; `lift` raises it (a B section).
fn lead(part: &Part, st: &Style, o: &Opts, lad: &Ladder, m: &[(usize, i32)], answer: u64, lift: i32, p: &mut Pattern) {
    let mut r = Rng::new(answer);
    let mut start = lift + *r.pick(&[0, 2, 4]);
    let mut notes: Vec<(usize, i32)> = Vec::new();
    for half in 0..2 {
        let off = half * 2 * part.bar;
        let last_half = half == 1;
        for (k, &(row, step)) in m.iter().enumerate() {
            let bar = (row + off) / part.bar;
            let chord = part.chord_pcs(bar);
            let mut i = start + step;
            // the second time round: change the last few notes
            if last_half && k + 3 >= m.len() && r.chance(0.5 + o.chaos * 0.4) {
                i += *r.pick(&[-2, -1, 1, 2]);
            }
            let strong = st.strong.contains(&(row % part.bar));
            let prev = notes.last().map(|x| x.1).unwrap_or(i);
            if strong || r.chance(0.3) {
                // snap the way the line is moving, so it doesn't sit on one note
                i = lad.snap(i, &chord, i - prev);
                if i == prev && r.chance(0.6) {
                    i = lad.snap(i + if r.chance(0.5) { 2 } else { -2 }, &chord, 0);
                }
            }
            notes.push((row + off, i));
        }
        // the answer starts somewhere else
        start += *r.pick(&[-2, -1, 1, 2, 3]);
    }
    // land home: the last note is the chord's root, held
    let end = part.rows - part.bar;
    notes.retain(|&(row, _)| row < end);
    let last_chord = part.chord_pcs(part.chords.len() - 1);
    let tail = notes.last().map(|x| x.1).unwrap_or(start);
    let mut home = tail;
    for d in 0..7 {
        if [d, -d].iter().any(|&dd| last_chord.first() == Some(&lad.note(tail + dd).rem_euclid(12))) {
            home = if last_chord.first() == Some(&lad.note(tail + d).rem_euclid(12)) { tail + d } else { tail - d };
            break;
        }
    }
    notes.push((end, home));
    // keep it in a singable range
    let lo = lad.note(-3);
    let hi = lad.note(11);
    for (k, &(row, i)) in notes.iter().enumerate() {
        let mut nn = lad.note(i);
        while nn > hi {
            nn -= 12;
        }
        while nn < lo {
            nn += 12;
        }
        let next = notes.get(k + 1).map(|x| x.0).unwrap_or(part.rows);
        let len = next - row;
        let long = len >= 6;
        let vol = if st.strong.first() == Some(&(row % part.bar)) { 13 } else { 11 };
        put(p, row, 0, Cell { note: nn.clamp(1, 127) as u8, vol, fx: if long { 5 } else { 0 }, param: if long { 0x43 } else { 0 } });
        // a gap before the next note now and then: phrasing
        if len >= 3 && r.chance(0.25 + (1.0 - o.busy) * 0.2) {
            put(p, next - 1, 0, Cell { note: OFF, ..Cell::default() });
        }
    }
}

fn harmony(part: &Part, st: &Style, o: &Opts, seed: u64, p: &mut Pattern) {
    let mut r = Rng::new(seed);
    for (b, &(root, t, f)) in part.chords.iter().enumerate() {
        let at = b * part.bar;
        let base = root + 24; // octave 4
        match st.harm {
            Harm::Arp => {
                let param = ((t.clamp(0, 15) as u8) << 4) | (f.clamp(0, 15) as u8);
                // retrigger on the strong beats when it's busy, else once a bar
                let hits: Vec<usize> = if o.busy > 0.6 { st.strong.to_vec() } else if o.busy > 0.3 && st.strong.len() > 2 { vec![0, st.strong[2]] } else { vec![0] };
                for (k, &h) in hits.iter().enumerate() {
                    let up = if r.chance(o.chaos * 0.3) { 12 } else { 0 };
                    put(p, at + h, 1, Cell { note: (base + up) as u8, vol: if k == 0 { 9 } else { 7 }, fx: 1, param });
                }
            }
            Harm::Broken => {
                let tones = [0, t, f, 12, f, t];
                let step = if o.busy > 0.6 { 2 } else { 4 };
                let mut k = 0;
                let mut i = 0;
                while i < part.bar {
                    put(p, at + i, 1, Cell { note: (base + tones[k % tones.len()]) as u8, vol: if i == 0 { 10 } else { 7 }, ..Cell::default() });
                    k += 1;
                    i += step;
                }
            }
        }
    }
}

fn bassline(part: &Part, st: &Style, o: &Opts, seed: u64, p: &mut Pattern) {
    let mut r = Rng::new(seed);
    let n = part.chords.len();
    for (b, &(root, _t, f)) in part.chords.iter().enumerate() {
        let at = b * part.bar;
        let next_root = part.chords[(b + 1) % n].0;
        let mut hit = |row: usize, note: i32| put(p, at + row, 2, Cell { note: note.clamp(24, 72) as u8, ..Cell::default() });
        match st.bass {
            Bass::Bouncy => {
                for &s in st.strong {
                    let note = if s == 0 || !r.chance(0.35) { root } else if r.chance(0.5) { root + 12 } else { root + f };
                    hit(s, note);
                }
                if o.busy > 0.4 {
                    hit(6, root + 12);
                    hit(14, if next_root > root { next_root - 1 } else { next_root + 2 });
                }
            }
            Bass::Creep => {
                hit(0, root);
                hit(8, if r.chance(0.5) { root } else { root + f });
                if r.chance(0.4 + o.chaos * 0.4) {
                    // creep chromatically into the next chord
                    let d = if next_root >= root { -1 } else { 1 };
                    hit(12, next_root + d * 2);
                    hit(14, next_root + d);
                }
            }
            Bass::Drive => {
                for i in (0..part.bar).step_by(2) {
                    hit(i, if (i / 2) % 2 == 1 && r.chance(0.6) { root + 12 } else { root });
                }
            }
            Bass::Groups => {
                // 2+2+3: root, fifth, root and a pickup
                hit(0, root);
                hit(4, root + f);
                hit(8, root);
                if o.busy > 0.4 {
                    hit(12, if r.chance(0.5) { root + 12 } else { root + f });
                }
            }
            Bass::Soft => {
                hit(0, root);
                if o.busy > 0.35 {
                    hit(8, if r.chance(0.5) { root + f } else { root + 12 });
                }
            }
        }
        // the triangle has no envelope: stop it short now and then so it bounces
        if st.bass == Bass::Bouncy || st.bass == Bass::Groups {
            for s in (0..part.bar).filter(|s| s % 4 == 3) {
                if p.rows[at + s][2].note == 0 && r.chance(0.5) {
                    put(p, at + s, 2, Cell { note: OFF, ..Cell::default() });
                }
            }
        }
    }
}

const KICK: u8 = 36; // C-2
const SNARE: u8 = 69; // A-4
const HAT: u8 = 96; // C-7
const OPEN: u8 = 91; // G-6

fn drums(part: &Part, st: &Style, o: &Opts, seed: u64, fill: bool, p: &mut Pattern) {
    let mut r = Rng::new(seed);
    let d = |n: u8, v: u8| Cell { note: n, vol: v, ..Cell::default() };
    for b in 0..part.chords.len() {
        let at = b * part.bar;
        for i in 0..part.bar {
            let c = match st.drums {
                Drums::Rock => match i {
                    0 | 10 => Some(d(KICK, 15)),
                    4 | 12 => Some(d(SNARE, 13)),
                    _ if i % 2 == 0 => Some(d(HAT, 6)),
                    _ if o.busy > 0.7 && r.chance(0.3) => Some(d(HAT, 4)),
                    _ => None,
                },
                Drums::Sparse => match i {
                    0 => Some(d(KICK, 14)),
                    8 => Some(d(SNARE, 11)),
                    6 if r.chance(0.3) => Some(d(KICK, 10)),
                    _ if i % 4 == 2 && o.busy > 0.4 => Some(d(HAT, 4)),
                    _ => None,
                },
                Drums::Blast => match i {
                    _ if i % 4 == 0 && i % 8 != 4 => Some(d(KICK, 15)),
                    4 | 12 => Some(d(SNARE, 14)),
                    _ if i % 4 == 2 && r.chance(0.35) => Some(d(KICK, 11)),
                    _ => Some(d(HAT, if i % 2 == 0 { 6 } else { 4 })),
                },
                Drums::Dance => match i {
                    _ if i % 4 == 0 => Some(d(if i == 4 || i == 12 { SNARE } else { KICK }, 15)),
                    _ if i % 4 == 2 => Some(d(OPEN, 7)),
                    _ if o.busy > 0.5 => Some(d(HAT, 4)),
                    _ => None,
                },
                Drums::Seven => match i {
                    0 => Some(d(KICK, 15)),
                    4 => Some(d(SNARE, 12)),
                    8 => Some(d(SNARE, 14)),
                    10 if r.chance(0.5) => Some(d(KICK, 11)),
                    _ if i % 2 == 0 => Some(d(HAT, 6)),
                    _ => None,
                },
                Drums::Brush => match i {
                    0 => Some(d(KICK, 11)),
                    8 => Some(d(SNARE, 8)),
                    _ if i % 4 == 0 => Some(d(HAT, 5)),
                    _ if i % 4 == 2 && o.busy > 0.5 => Some(d(HAT, 3)),
                    _ => None,
                },
            };
            if let Some(c) = c {
                put(p, at + i, 3, c);
            }
        }
    }
    // a fill into the next part: a snare run up the last beat (or two)
    if fill && r.chance(0.5 + o.busy * 0.4) {
        let len = if o.busy > 0.6 || r.chance(o.chaos) { 8 } else { 4 };
        let end = part.rows;
        for (k, row) in (end - len..end).enumerate() {
            if st.drums == Drums::Brush && row % 2 == 1 {
                continue;
            }
            put(p, row, 3, d(SNARE, (8 + k * 7 / len) as u8));
        }
    }
}

/// Write a song.
pub fn generate(o: &Opts) -> Song {
    let st = &STYLES[o.style.min(STYLES.len() - 1)];
    let mut r = Rng::new(o.seed);
    let lead_scale: Vec<u8> = o.scale.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| st.scale.to_vec());
    let csc = if o.scale.is_some() { chord_scale(&lead_scale) } else { st.scale.to_vec() };
    let key = o.key as i32 % 12;
    let bass_root = 36 + key; // C-2 + key
    let bars = 4;
    let make = |prog: &[usize]| Part {
        rows: bars * st.bar,
        bar: st.bar,
        chords: (0..bars).map(|b| {
            let (rt, t, f) = triad(&csc, prog[b % prog.len()]);
            let mut root = bass_root + rt;
            if root > bass_root + 7 {
                root -= 12;
            }
            (root, t, f)
        }).collect(),
    };
    // A and B use different progressions
    let ia = r.below(st.progs.len());
    let mut ib = r.below(st.progs.len());
    if ib == ia {
        ib = (ib + 1) % st.progs.len();
    }
    let part_a = make(st.progs[ia]);
    let part_b = make(st.progs[ib]);
    let lad = Ladder { sc: lead_scale.clone(), base: st.lead_root + key - if key > 6 { 12 } else { 0 } };

    let [s_lead, s_harm, s_bass, s_drum] = o.ch_seed;
    let mut rl = Rng::new(s_lead);
    let m_a = motif(st, o, &mut rl);
    let m_b = motif(st, o, &mut rl);
    let ans = [rl.next(), rl.next(), rl.next()];

    // A, A' (a different answer), B (higher, its own motif), and the intro
    let build = |part: &Part, m: Option<&[(usize, i32)]>, answer: u64, lift: i32, salt: u64, fill: bool| {
        let mut p = Pattern::new(part.rows);
        if let Some(m) = m {
            lead(part, st, o, &lad, m, answer, lift, &mut p);
        }
        harmony(part, st, o, s_harm ^ salt, &mut p);
        bassline(part, st, o, s_bass ^ salt, &mut p);
        drums(part, st, o, s_drum ^ salt, fill, &mut p);
        p
    };
    let a = build(&part_a, Some(&m_a), ans[0], 0, 1, false);
    let a2 = build(&part_a, Some(&m_a), ans[1], 0, 2, true);
    let b = build(&part_b, Some(&m_b), ans[2], 2, 3, true);
    let (patterns, order): (Vec<Pattern>, Vec<u8>) = match o.form {
        0 => {
            let mut intro = build(&part_a, None, 0, 0, 4, true);
            // the intro: no lead, and the harmony comes in on bar 3
            for row in intro.rows.iter_mut().take(2 * st.bar) {
                row[1] = Cell::default();
            }
            (vec![intro, a, a2, b], vec![0, 1, 2, 3, 2])
        }
        1 => (vec![a, a2, b], vec![0, 1, 2, 1]),
        2 => (vec![a2, b], vec![0, 1]),
        _ => (vec![a2], vec![0]),
    };
    // a speed that keeps the 0xy arpeggios chippy at any tempo
    Song { patterns, order, inst: st.inst, speed: 6, mute: [false; CHANS], chan_order: Vec::new() }
}

/// The tempo the style wants, nudged a little by the seed.
pub fn tempo(o: &Opts) -> f32 {
    let st = &STYLES[o.style.min(STYLES.len() - 1)];
    let mut r = Rng::new(o.seed ^ 0x7E3);
    (st.bpm + (r.f() - 0.5) * 12.0).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(style: usize, seed: u64) -> Opts {
        Opts { style, seed, ch_seed: [seed * 3 + 1, seed * 5 + 2, seed * 7 + 3, seed * 11 + 4], ..Opts::default() }
    }

    #[test]
    fn every_style_writes_a_playable_song() {
        for style in 0..STYLES.len() {
            for form in 0..FORMS.len() {
                for seed in 0..20 {
                    let mut o = opts(style, seed);
                    o.form = form;
                    o.busy = (seed % 5) as f32 / 4.0;
                    o.chaos = (seed % 3) as f32 / 2.0;
                    let s = generate(&o);
                    assert!(!s.order.is_empty());
                    for &i in &s.order {
                        assert!((i as usize) < s.patterns.len());
                    }
                    let mut leads = 0;
                    for p in &s.patterns {
                        assert_eq!(p.rows.len() % STYLES[style].bar, 0);
                        for row in &p.rows {
                            for c in row {
                                assert!(c.note == 0 || c.note == OFF || (1..=127).contains(&c.note));
                                assert!(c.vol == crate::tracker::NO_VOL || c.vol <= 15);
                            }
                            if row[0].note > 0 && row[0].note != OFF {
                                leads += 1;
                                assert!((48..=100).contains(&row[0].note), "lead {} in {}", row[0].note, STYLES[style].name);
                            }
                        }
                    }
                    assert!(leads >= 4, "{} has a tune", STYLES[style].name);
                }
            }
        }
    }

    #[test]
    fn the_same_seed_writes_the_same_song() {
        let o = opts(2, 7);
        assert!(generate(&o) == generate(&o));
        let mut o2 = o.clone();
        o2.ch_seed[0] ^= 99;
        let (x, y) = (generate(&o), generate(&o2));
        // a new lead seed changes the lead and nothing else
        let col = |s: &Song, c: usize| s.patterns.iter().flat_map(|p| p.rows.iter().map(move |r| r[c])).collect::<Vec<_>>();
        assert!(col(&x, 0) != col(&y, 0));
        for c in 1..CHANS {
            assert!(col(&x, c) == col(&y, c));
        }
    }

    #[test]
    fn lead_notes_stay_in_the_scale() {
        for seed in 0..30 {
            let mut o = opts(4, seed);
            o.key = 2; // D freygish
            let s = generate(&o);
            for p in &s.patterns {
                for row in &p.rows {
                    let n = row[0].note;
                    if n > 0 && n != OFF {
                        let pc = (n as i32 - 2).rem_euclid(12) as u8;
                        assert!(FREYGISH.contains(&pc), "note {n}");
                    }
                }
            }
        }
    }

    /// Writes /tmp/chipgen_<style>.wav: a few rolls of each style, for the ears.
    #[test]
    #[ignore]
    fn chipgen_demo() {
        let sr = 48000.0f32;
        for (si, st) in STYLES.iter().enumerate() {
            let mut out = Vec::new();
            for roll in 0..2u64 {
                let o = opts(si, 100 + roll * 17 + si as u64);
                let song = generate(&o);
                let bpm = tempo(&o) as f64;
                let rows: usize = song.order.iter().map(|&i| song.patterns[i as usize].rows.len()).sum();
                let beats = rows as f64 / 4.0;
                let mut s = crate::tracker::Seq::new(sr);
                s.msg(crate::tracker::Msg::Song(std::sync::Arc::new(song)));
                s.msg(crate::tracker::Msg::Play { order: 0, row: 0, one: false });
                let n = 512usize;
                let bps = bpm / 60.0 / sr as f64;
                let mut beat = 0.0;
                let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
                while beat < beats + 1.0 {
                    let b1 = beat + n as f64 * bps;
                    s.advance(beat, b1, None);
                    l.fill(0.0);
                    r.fill(0.0);
                    s.render(&mut l, &mut r);
                    for i in 0..n {
                        out.push(l[i] * 0.5);
                        out.push(r[i] * 0.5);
                    }
                    beat = b1;
                }
                s.msg(crate::tracker::Msg::Stop);
                out.extend(std::iter::repeat(0.0).take((sr as usize) * 2 / 2 * 2));
            }
            let peak = out.iter().fold(0.0f32, |a, &b| a.max(b.abs()));
            println!("{}: {:.1}s peak {peak:.2}", st.name, out.len() as f32 / 2.0 / sr);
            let spec = hound::WavSpec { channels: 2, sample_rate: sr as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
            let name = st.name.to_lowercase().replace([' ', '-'], "_");
            let mut w = hound::WavWriter::create(format!("/tmp/chipgen_{name}.wav"), spec).unwrap();
            for v in out {
                w.write_sample((v.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
            }
            w.finalize().unwrap();
        }
    }
}
#[cfg(test)]
#[test]
#[ignore]
fn chipgen_dump() {
    let nm = |n: u8| -> String { const N: [&str; 12] = ["C-","C#","D-","D#","E-","F-","F#","G-","G#","A-","A#","B-"]; match n { 0 => "...".into(), 255 => "===".into(), n => format!("{}{}", N[n as usize % 12], n as i32 / 12 - 1) } };
    for st in [0usize, 4] {
        let o = Opts { style: st, seed: 5, ch_seed: [3, 4, 5, 6], ..Opts::default() };
        let s = generate(&o);
        println!("== {} order {:?}", STYLES[st].name, s.order);
        let p = &s.patterns[1];
        for (i, r) in p.rows.iter().enumerate() {
            println!("{i:02} {} {} {:X}{:02X}  {}  {}", nm(r[0].note), nm(r[1].note), r[1].fx.saturating_sub(1), r[1].param, nm(r[2].note), nm(r[3].note));
        }
    }
}
