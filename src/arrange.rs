// Noodle — Arrange: turn a bare tune (a melody, maybe chords) into a performance for a few
// instruments, the way a band would: the tune goes round twice, the instruments take turns
// with it, each repeat varied so nobody plays a line the same way twice, a harmony voice
// that follows the tune in thirds and sixths, drones under pipes, ornaments and feel for
// each player, and an ending that slows and lands together.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use crate::ornament::{self, Style};
use crate::song::{Song, SongEv, SongNote};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ArrStyle {
    /// uilleann pipes (chanter + drones), low D whistle, high whistle
    IrishTrio,
    /// uilleann pipes alone, with drones, ornamented, varied
    UilleannSolo,
    /// Scottish smallpipes with their drones, and a whistle
    ScottishPipes,
    /// clarinet and violin, krekhtsn and dreydlekh
    KlezmerDuo,
    /// uilleann pipes (chanter + drones), fiddle, harp
    PipesFiddleHarp,
}

pub const STYLES: [(ArrStyle, &str, &str); 5] = [
    (ArrStyle::IrishTrio, "Irish trio", "Uilleann pipes with drones, a D whistle and a harp: the pipes start alone, the harp comes in with chords, the whistle joins the tune at the B part"),
    (ArrStyle::PipesFiddleHarp, "Pipes, fiddle and harp", "Uilleann pipes with drones, a fiddle (VSCO solo violin) and a harp"),
    (ArrStyle::UilleannSolo, "Uilleann pipes solo", "The pipes alone with drones: ornamented, every repeat varied"),
    (ArrStyle::ScottishPipes, "Scottish smallpipes", "Smallpipes with their drones and a whistle, Highland gracings"),
    (ArrStyle::KlezmerDuo, "Klezmer duo", "Clarinet and violin trading the tune, with krekhtsn, trills and bends"),
];

/// One part of an arrangement: the song channel it's on, what it is, and the recorded sound
/// (a pack name) it wants.
#[derive(Clone, Debug)]
pub struct Part {
    pub ch: u8,
    pub role: &'static str,
    pub pack: &'static str,
}

type N = (f64, f64, u8, u8); // start, end, key, velocity

/// An arrangement: the song to play; the same parts as written (straight, unornamented, for the
/// staves); the parts; and each part's ornaments, pinned to its written notes.
pub struct Arrangement {
    pub song: Song,
    pub written: Song,
    pub parts: Vec<Part>,
    pub marks: Vec<(u8, Vec<(f64, f64, u8, ornament::Mark)>)>,
}

pub fn arrange(song_in: &Song, style: ArrStyle, seed: u32) -> Arrangement {
    let mel_ch = if song_in.channels & 1 != 0 { 0 } else { song_in.channels.trailing_zeros() as u8 };
    let q = 60.0 / song_in.qpm.max(20.0) as f64;
    let beat = if song_in.compound.unwrap_or(false) { 1.5 * q } else { q };
    // Going round again must be seamless: the second time starts exactly where the first time's
    // last bar ends (a pickup slots into the end of the last bar), not after the file's own
    // length, which can carry a trailing rest or a ring-out — that was the pause between the two.
    let song = &{
        let m0 = ornament::melody(song_in, mel_ch);
        let t0 = m0.first().map(|n| n.0).unwrap_or(0.0);
        let end = m0.iter().map(|n| n.1).fold(0.0, f64::max);
        let mut gaps: Vec<f64> = song_in.bars.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0.05).collect();
        gaps.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let bar = gaps.get(gaps.len() / 2).copied().unwrap_or(beat * if song_in.compound.unwrap_or(false) { 2.0 } else { 4.0 });
        let span = end - t0;
        let len = if bar > 0.05 { ((span / bar) - 0.05).ceil().max(1.0) * bar } else { span };
        let mut s = song_in.clone();
        for n in s.notes.iter_mut() {
            n.start = (n.start - t0).max(0.0);
            n.end = (n.end - t0).max(0.0);
        }
        for e in s.evs.iter_mut() {
            e.t = (e.t - t0).max(0.0);
        }
        s.bars = s.bars.iter().map(|b| b - t0).filter(|b| *b > -1e-6).collect();
        s.dur = len;
        s
    };
    let m: Vec<N> = ornament::melody(song, mel_ch);
    let dur = song.dur;
    let sc = scale_of(&m);
    let lo = m.iter().map(|n| n.2).min().unwrap_or(62);
    // tonic for drones: the tune's last note's pitch class, put at the drone's register
    let last_pc = m.last().map(|n| n.2 % 12).unwrap_or(2);
    // the drones sound the tune's home note (its last note), or its fifth, as near the set's own
    // pitch as that goes; a D set's drones under a tune in E minor were a whole tone off
    let drone_key = |home: u8| -> u8 {
        let near = |pc: u8| -> Option<u8> { (home as i32 - 4..=home as i32 + 2).find(|k| (*k as u8) % 12 == pc).map(|k| k as u8) };
        near(last_pc).or_else(|| near((last_pc + 7) % 12)).unwrap_or(home)
    };

    // the tune twice through: pass 0 and pass 1, each its own variation
    let pass = |p: usize, salt: u32| -> Vec<N> {
        // everyone playing the tune at once plays the same version of it (a variation per time
        // round, shared): players each taking their own variation at once was a mess
        let _ = salt;
        let v = if p == 0 { m.clone() } else { vary(&m, &sc, beat, song.compound.unwrap_or(false), seed.wrapping_add(p as u32 * 131)) };
        v.into_iter().map(|n| (n.0 + p as f64 * dur, n.1 + p as f64 * dur, n.2, n.3)).collect()
    };
    let total = dur * 2.0;
    // the B part starts halfway through a pass (near enough for most tunes: AABB)
    let half = |p: usize| p as f64 * dur + dur / 2.0;
    let window = |v: Vec<N>, a: f64, b: f64| -> Vec<N> { v.into_iter().filter(|n| n.0 >= a - 1e-6 && n.0 < b - 1e-6).collect() };
    let oct = |v: Vec<N>, by: i32| -> Vec<N> { v.into_iter().map(|n| (n.0, n.1, (n.2 as i32 + by).clamp(0, 127) as u8, n.3)).collect() };
    let soft = |v: Vec<N>, f: f32| -> Vec<N> { v.into_iter().map(|n| (n.0, n.1, n.2, ((n.3 as f32 * f) as u8).max(1))).collect() };

    let compound = song.compound.unwrap_or(false);
    let bar = beat * if compound { 2.0 } else { 4.0 };
    let mut chans: Vec<(u8, Vec<N>, Option<Style>, u8)> = Vec::new(); // (ch, notes, ornaments, tonic)
    // parts that play a plain harmony first: ornaments only from this time on (unwarped)
    let plain_until: Vec<(u8, f64)> = Vec::new();
    let mut parts: Vec<Part> = Vec::new();
    match style {
        ArrStyle::IrishTrio | ArrStyle::PipesFiddleHarp => {
            // pipes: the whole way, varied the second time round. Harp: in after the pipes'
            // first A part, chords under everything else. The second melody instrument: a
            // harmony in the B part the first time, then the tune with the pipes.
            let pipes = [pass(0, 0), pass(1, 0)].concat();
            // the second melody instrument joins the tune at the first B part and stays with it:
            // the way a session trio plays, in unison (a whistle an octave up). The parallel
            // harmony under the tune didn't sit well.
            let fiddle = style == ArrStyle::PipesFiddleHarp;
            let join = [window(pass(0, 0), half(0), dur), window(pass(1, 0), dur, total)].concat();
            let second = if fiddle { join } else { oct(join, 12) };
            let harp_from = (dur / 4.0 / bar).round() * bar;
            // the harp's chords on the tune's own bar lines, both times round (a grid counted from
            // zero drifted off the beat the second time when the tune isn't a whole number of bars)
            let span = if compound { beat } else { bar / 2.0 };
            let mut grid: Vec<f64> = Vec::new();
            for p in 0..2 {
                let off = p as f64 * dur;
                let mut bl: Vec<f64> = song.bars.iter().copied().filter(|b| *b < dur - 1e-3).collect();
                if bl.is_empty() || bl[0] > 1e-3 {
                    bl.insert(0, 0.0);
                }
                for (i, b) in bl.iter().enumerate() {
                    let next = bl.get(i + 1).copied().unwrap_or(dur);
                    let mut t = *b;
                    while t < next - 1e-3 {
                        grid.push(off + t);
                        t += span;
                    }
                }
            }
            let hp: Vec<N> = harp(&[pass(0, 0), pass(1, 0)].concat(), &sc, beat, &grid, compound).into_iter().filter(|n| n.0 >= harp_from - 1e-6).collect();
            chans.push((0, pipes, Some(Style::Irish), 62));
            chans.push((1, soft(second, 0.9), Some(Style::Irish), if fiddle { 62 } else { 74 }));
            chans.push((2, hp, None, 0));
            chans.push((3, vec![(0.0, total + 1.0, drone_key(62), 70)], None, 0));
            parts.push(Part { ch: 0, role: "Uilleann chanter", pack: "Uilleann chanter (recorded)" });
            if fiddle {
                parts.push(Part { ch: 1, role: "Fiddle", pack: "Solo violin" });
            } else {
                parts.push(Part { ch: 1, role: "Whistle", pack: "Whistle in D (recorded)" });
            }
            parts.push(Part { ch: 2, role: "Harp", pack: "Folk harp" });
            parts.push(Part { ch: 3, role: "Drones", pack: "Uilleann drones (recorded)" });
        }
        ArrStyle::UilleannSolo => {
            chans.push((0, [pass(0, 0), pass(1, 1)].concat(), Some(Style::Irish), 62));
            chans.push((3, vec![(0.0, total + 1.0, drone_key(62), 80)], None, 0));
            parts.push(Part { ch: 0, role: "Uilleann chanter", pack: "Uilleann chanter (recorded)" });
            parts.push(Part { ch: 3, role: "Drones", pack: "Uilleann drones (recorded)" });
        }
        ArrStyle::ScottishPipes => {
            // smallpipes the whole way; whistle joins in pass 2 an octave up (melody) with a
            // harmony in the B part
            let sp = [pass(0, 0), pass(1, 1)].concat();
            let w = [oct(window(pass(1, 2), dur, half(1)), 12), soft(harmony(&oct(window(pass(1, 3), half(1), total), 12), &sc, -1, beat), 0.85)].concat();
            chans.push((0, sp, Some(Style::Highland), 69));
            chans.push((2, w, Some(Style::Irish), 74));
            // smallpipes drones loop sounds at its tenor (A3, written A4 on the chanter)
            chans.push((3, vec![(0.0, total + 1.0, drone_key(57), 80)], None, 0));
            parts.push(Part { ch: 0, role: "Smallpipes chanter", pack: "Scottish smallpipes (recorded)" });
            parts.push(Part { ch: 2, role: "Whistle", pack: "Whistle in D (recorded)" });
            parts.push(Part { ch: 3, role: "Drones", pack: "Scottish smallpipes drones (recorded)" });
        }
        ArrStyle::KlezmerDuo => {
            // clarinet leads pass 1, violin answers with a harmony in its B part; pass 2 the
            // violin leads and the clarinet harmonises, both together for the last part
            let cl = [pass(0, 0), harmony(&window(pass(1, 1), dur, half(1)), &sc, -1, beat), window(pass(1, 1), half(1), total)].concat();
            let vn = [soft(harmony(&window(pass(0, 2), half(0), dur), &sc, 1, beat), 0.85), window(pass(1, 3), dur, total)].concat();
            // the clarinet leads: its recording sits ~2 dB under the violin's, so it plays a bit firmer
            let cl: Vec<_> = cl.into_iter().map(|mut n| {
                n.3 = ((n.3 as f32 * 1.35).round() as u8).min(127);
                n
            }).collect();
            chans.push((0, cl, Some(Style::Klezmer), lo));
            let vn: Vec<_> = vn.into_iter().map(|mut n| {
                n.3 = ((n.3 as f32 * 1.15).round() as u8).min(127);
                n
            }).collect();
            chans.push((1, vn, Some(Style::Klezmer), lo));
            parts.push(Part { ch: 0, role: "Clarinet", pack: "Clarinet" });
            parts.push(Part { ch: 1, role: "Violin", pack: "Solo violin" });
        }
    }
    let _ = last_pc;
    // each player in their own register: whole octaves, so the tune's median sits in the
    // instrument's comfortable range
    for (ch, notes, _, _) in chans.iter_mut() {
        if *ch == 3 {
            continue;
        }
        let role = parts.iter().find(|p| p.ch == *ch).map(|p| p.pack).unwrap_or("");
        if role == "Folk harp" {
            continue; // voiced where it sits
        }
        let (a, b) = compass(role);
        let mut ks: Vec<u8> = notes.iter().map(|n| n.2).collect();
        ks.sort();
        if ks.is_empty() {
            continue;
        }
        let med = ks[ks.len() / 2] as i32;
        let mid = (a + b) / 2;
        let by = 12 * ((mid - med) as f64 / 12.0).round() as i32;
        if med >= a + 3 && med <= b - 3 && by.abs() <= 12 && ks[0] as i32 >= a {
            continue;
        }
        for n in notes.iter_mut() {
            n.2 = (n.2 as i32 + by).clamp(0, 127) as u8;
        }
    }

    // the ending: the last two bars slow (a ritardando), and everyone holds the last note
    let rit_from = (total - 2.0 * bar).max(0.0);
    let warp = |t: f64| -> f64 {
        if t <= rit_from {
            t
        } else {
            let x = t - rit_from;
            // up to ~40% slower by the end
            rit_from + x + x * x / (2.0 * (total - rit_from).max(0.1)) * 0.4
        }
    };
    let new_total = warp(total) + beat * 1.5;

    let mut out = song.clone();
    out.name = format!("{} — {}", song.name, STYLES.iter().find(|s| s.0 == style).map(|s| s.1).unwrap_or(""));
    out.notes.clear();
    out.evs.clear();
    out.own_sound = false;
    for (ch, notes, _, _) in &chans {
        let n_last = notes.iter().map(|n| n.1).fold(0.0, f64::max);
        for n in notes {
            let (s, mut e) = (warp(n.0), warp(n.1));
            // the last note of each part rings to the end, together
            if (n.1 - n_last).abs() < 1e-6 && n.1 > total - beat * 3.0 {
                e = new_total;
            }
            if *ch == 3 {
                e = new_total + 0.4;
            }
            out.notes.push(SongNote { start: s, end: e, key: n.2, vel: n.3, ch: *ch });
        }
    }
    out.notes.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
    for n in &out.notes {
        out.evs.push(SongEv { t: n.start, ch: n.ch, st: 0x90, d1: n.key, d2: n.vel });
        out.evs.push(SongEv { t: n.end, ch: n.ch, st: 0x80, d1: n.key, d2: 0 });
    }
    out.evs.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap().then((a.st == 0x90).cmp(&(b.st == 0x90))));
    out.dur = new_total + 0.5;
    out.channels = chans.iter().fold(0u16, |m, c| m | (1 << c.0));
    out.notes_per_ch = [0; 16];
    for n in &out.notes {
        out.notes_per_ch[n.ch as usize] += 1;
    }
    out.programs = [-1; 16];
    out.bars = song.bars.iter().map(|b| warp(*b)).chain(song.bars.iter().map(|b| warp(*b + dur))).collect();

    // feel, each player their own: `feel` moves every channel with one clock (the lilt is the
    // tune's, not the player's), so each player is felt from the same straight song and only
    // their own notes taken; the others (drones) come from the first
    let base = out.clone();
    let written = out.clone();
    // one clock for the whole band: the lilt comes from the tune (the lead part) and moves
    // every part with it. Each part felt on its own read its own rhythm — the harp's chords or
    // a harmony's held notes made a different swing, so the parts drifted apart.
    let lead = chans.first().map(|c| c.0).unwrap_or(0);
    let lead_pack = parts.iter().find(|p| p.ch == lead).map(|p| p.pack).unwrap_or("");
    let wind = lead_pack.contains("histle") || lead_pack.contains("violin") || lead_pack.contains("Clarinet");
    let mut f = ornament::feel(&base, lead, wind, seed);
    if style == ArrStyle::KlezmerDuo {
        for (ch, _, _, _) in &chans {
            f = ornament::klezmer_feel(&f, *ch);
        }
    }
    out.bars = f.bars.clone();
    out.dur = f.dur.max(out.dur);
    out.evs = f.evs;
    out.notes = f.notes;
    // then the ornaments, each in the style of the instrument
    let mut marks: Vec<(u8, Vec<(f64, f64, u8, ornament::Mark)>)> = Vec::new();
    for (ch, _, st, tonic) in &chans {
        if let Some(st) = st {
            // a harmony is played plain: set its notes aside while the tune's notes get ornamented
            let from = plain_until.iter().find(|x| x.0 == *ch).map(|x| warp(x.1)).unwrap_or(0.0);
            let is_aside = |c: u8, t: f64| c == *ch && t < from - 1e-6;
            let (aside_n, keep_n): (Vec<SongNote>, Vec<SongNote>) = out.notes.iter().copied().partition(|n| is_aside(n.ch, n.start));
            let ends: Vec<(u8, f64)> = aside_n.iter().map(|n| (n.key, n.end)).collect();
            let (aside_e, keep_e): (Vec<SongEv>, Vec<SongEv>) = out.evs.iter().copied().partition(|e| {
                is_aside(e.ch, e.t) || (e.ch == *ch && e.st & 0xF0 == 0x80 && ends.iter().any(|(k, t)| *k == e.d1 && (t - e.t).abs() < 1e-6))
            });
            out.notes = keep_n;
            out.evs = keep_e;
            let felt = ornament::melody(&out, *ch);
            let (o, mk) = ornament::apply_marked(&out, *ch, *st, *tonic);
            out = o;
            out.notes.extend(aside_n);
            out.evs.extend(aside_e);
            out.notes.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
            out.evs.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap().then((a.st & 0xF0 == 0x90).cmp(&(b.st & 0xF0 == 0x90))));
            // pinned to the written notes, for the part's staff
            let plain = ornament::melody(&written, *ch);
            let pinned: Vec<(f64, f64, u8, ornament::Mark)> = mk
                .into_iter()
                .filter_map(|(i, m)| {
                    let f = felt.get(i)?;
                    plain
                        .iter()
                        .filter(|n| n.2 == f.2)
                        .min_by(|a, b| (a.0 - f.0).abs().partial_cmp(&(b.0 - f.0).abs()).unwrap())
                        .filter(|n| (n.0 - f.0).abs() < 0.25)
                        .map(|n| (n.0, n.1, n.2, m))
                })
                .collect();
            marks.push((*ch, pinned));
        }
    }
    Arrangement { song: out, written, parts, marks }
}

/// Where a recorded instrument plays (lowest, highest key, as the sound is mapped).
fn compass(pack: &str) -> (i32, i32) {
    match pack {
        "Uilleann chanter (recorded)" => (62, 86),
        "Low D whistle (recorded)" => (62, 86),
        "Whistle in D (recorded)" => (74, 98),
        "Scottish smallpipes (recorded)" => (67, 81),
        "Clarinet" => (52, 91),
        "Solo violin" => (55, 100),
        _ => (55, 90),
    }
}

/// The triads of the tune's scale, as (root pitch class, its three pitch classes).
fn triads(sc: &[u8]) -> Vec<(u8, [u8; 3])> {
    let pcs: Vec<u8> = {
        let mut v: Vec<u8> = sc.iter().map(|k| k % 12).collect();
        v.sort();
        v.dedup();
        v
    };
    (0..pcs.len()).map(|i| (pcs[i], [pcs[i], pcs[(i + 2) % pcs.len()], pcs[(i + 4) % pcs.len()]])).filter(|(_, t)| {
        // major and minor triads only (no diminished)
        let a = (t[1] + 12 - t[0]) % 12;
        let b = (t[2] + 12 - t[0]) % 12;
        b == 7 && (a == 3 || a == 4)
    }).collect()
}

/// A harp under the tune: a chord for each half bar (each beat of a jig), the one whose notes the
/// tune leans on most there (long notes and notes on the beat count more), the home chord
/// winning ties and the chord staying put unless another fits clearly better. Played as a
/// harper would: the bass note on the beat, the chord after it.
fn harp(m: &[N], sc: &[u8], beat: f64, grid: &[f64], compound: bool) -> Vec<N> {
    let tri = triads(sc);
    if tri.is_empty() || m.is_empty() {
        return Vec::new();
    }
    let home = m.last().map(|n| n.2 % 12).unwrap_or(tri[0].0);
    let end = m.iter().map(|n| n.1).fold(0.0, f64::max);
    let mut out = Vec::new();
    let mut prev: Option<u8> = None;
    for (gi, &t) in grid.iter().enumerate() {
        if t >= end - 1e-6 {
            break;
        }
        let w_end = grid.get(gi + 1).copied().unwrap_or(end).min(end).max(t + 0.05);
        let span = w_end - t;
        let score = |c: &[u8; 3], root: u8| -> f64 {
            let mut s = 0.0;
            for n in m.iter().filter(|n| n.1 > t + 1e-6 && n.0 < w_end - 1e-6) {
                let d = n.1.min(w_end) - n.0.max(t);
                let on = ((n.0 - t) / beat).fract() < 0.05 || ((n.0 - t) / beat).fract() > 0.95;
                let w = d * if on { 2.0 } else { 1.0 };
                if c.contains(&(n.2 % 12)) {
                    s += w;
                } else {
                    s -= w * 0.6;
                }
            }
            if root == home {
                s += 0.02;
            }
            if Some(root) == prev {
                s += span * 0.25;
            }
            s
        };
        let any = m.iter().any(|n| n.1 > t + 1e-6 && n.0 < w_end - 1e-6);
        if any {
            let (root, c) = tri.iter().copied().max_by(|a, b| score(&a.1, a.0).partial_cmp(&score(&b.1, b.0)).unwrap()).unwrap();
            prev = Some(root);
            // bass in G2..F♯3, the chord above it from G3
            let bass = 43 + ((root as i32 - 43).rem_euclid(12)) as u8;
            let mut ch: Vec<u8> = c.iter().map(|pc| 55 + ((*pc as i32 - 55).rem_euclid(12)) as u8).collect();
            ch.sort();
            let (bv, cv) = (46u8, 34u8);
            if compound {
                // jig: bass on the beat, the chord on the third quaver
                let q = beat / 3.0;
                // a short window (a pickup) gets just the bass
                out.push((t, t + (q * 2.0).min(span), bass, bv));
                if span > q * 2.5 {
                    for k in &ch {
                        out.push((t + q * 2.0, t + q * 3.0, *k, cv));
                    }
                }
            } else {
                // reel/hornpipe: bass on the beat, the chord on the next beat
                out.push((t, t + beat.min(span), bass, bv));
                if span > beat * 1.5 {
                    for k in &ch {
                        out.push((t + beat, (t + 2.0 * beat).min(w_end), *k, cv));
                    }
                }
            }
        }
    }
    out
}

/// The tune's scale: the seven-note (diatonic) set its notes sit in best, weighted by how
/// long each note lasts, in every octave. A raised leading note or a passing accidental
/// doesn't join it, so "a third below" is always a real third.
fn scale_of(m: &[N]) -> Vec<u8> {
    let mut w = [0.0f64; 12];
    for n in m {
        w[(n.2 % 12) as usize] += (n.1 - n.0).max(0.01);
    }
    // the tune's own mode: start from the major-scale set it fits best, then let a note it
    // really leans on replace its semitone neighbour that it uses less (a klezmer freygish's
    // E♭ and F♯, a raised leading note that's there on every cadence); a passing accidental,
    // used less than the note it stands for, stays out
    const MAJ: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
    let r = (0..12)
        .max_by(|a, b| {
            let sa: f64 = MAJ.iter().map(|i| w[(a + i) % 12]).sum();
            let sb: f64 = MAJ.iter().map(|i| w[(b + i) % 12]).sum();
            sa.partial_cmp(&sb).unwrap()
        })
        .unwrap_or(0);
    let mut set: Vec<usize> = MAJ.iter().map(|i| (r + i) % 12).collect();
    let mut out_of: Vec<usize> = (0..12).filter(|i| w[*i] > 0.0 && !set.contains(i)).collect();
    out_of.sort_by(|a, b| w[*b].partial_cmp(&w[*a]).unwrap());
    for u in out_of {
        let nb: Vec<usize> = set.iter().copied().filter(|c| (*c + 1) % 12 == u || (u + 1) % 12 == *c).collect();
        if let Some(c) = nb.into_iter().min_by(|a, b| w[*a].partial_cmp(&w[*b]).unwrap()) {
            if w[u] > w[c] {
                set.retain(|x| *x != c);
                set.push(u);
            }
        }
    }
    let used = set;
    let mut on = [false; 12];
    for pc in used {
        on[pc] = true;
    }
    (12u8..120).filter(|k| on[(*k % 12) as usize]).collect()
}

fn step(sc: &[u8], k: u8, by: i32) -> u8 {
    let i = sc.iter().position(|x| *x >= k).unwrap_or(0) as i32;
    sc[(i + by).clamp(0, sc.len() as i32 - 1) as usize]
}

/// Consonant against the tune: unison, thirds, sixths, octaves (and a fifth).
fn consonant(a: u8, b: u8) -> bool {
    matches!((a as i32 - b as i32).rem_euclid(12), 0 | 3 | 4 | 7 | 8 | 9)
}

/// A second voice, the way a session player puts one under a tune: one note a beat, a third
/// away (below: dir −1, above: +1) from the tune's note on the beat, held through the beat
/// while the tune runs on; a sixth where the third would clash with the beat's longest note
/// or wander too far; in the tune's scale. Softer than the tune.
fn harmony(m: &[N], sc: &[u8], dir: i32, beat: f64) -> Vec<N> {
    let mut out: Vec<N> = Vec::new();
    let mut i = 0;
    while i < m.len() {
        // the notes starting in this beat
        let b0 = (m[i].0 / beat + 1e-6).floor();
        let mut j = i + 1;
        while j < m.len() && ((m[j].0 / beat + 1e-6).floor()) == b0 {
            j += 1;
        }
        let grp = &m[i..j];
        let on = grp[0];
        let long = grp.iter().copied().max_by(|a, b| (a.1 - a.0).partial_cmp(&(b.1 - b.0)).unwrap()).unwrap();
        let end = grp.iter().map(|n| n.1).fold(on.1, f64::max);
        let fits = |h: u8| grp.iter().all(|n| consonant(n.2, h) || (n.1 - n.0) < beat * 0.4) && consonant(long.2, h);
        let third = step(sc, on.2, 2 * dir);
        let sixth = step(sc, on.2, 5 * dir);
        let tenth = if dir < 0 { third } else { third };
        let mut h = [third, sixth, tenth].into_iter().find(|h| fits(*h)).unwrap_or(third);
        if dir < 0 && h + 12 < on.2 {
            h += 12;
        }
        let v = ((on.3 as f32) * 0.8) as u8;
        match out.last_mut() {
            // the same note again: hold it on
            Some(l) if l.2 == h && on.0 - l.1 < 0.03 => l.1 = end,
            _ => out.push((on.0, end, h, v.max(1))),
        }
        i = j;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_band_keeps_time_together() {
        // a reel in D: 8 bars of running quavers
        let pat = [62u8, 66, 69, 66, 67, 71, 74, 71, 69, 73, 76, 73, 62, 66, 69, 62];
        let q = 0.25;
        let mut notes = Vec::new();
        let mut evs = Vec::new();
        // 63 quavers: the tune stops a quaver short of a whole number of bars, so the second time
        // round starts off the first time's grid (the harp used to drift there)
        for i in 0..63 {
            let t = i as f64 * q;
            let k = pat[i % 16];
            notes.push(SongNote { start: t, end: t + q, key: k, vel: 90, ch: 0 });
            evs.push(SongEv { t, ch: 0, st: 0x90, d1: k, d2: 90 });
            evs.push(SongEv { t: t + q, ch: 0, st: 0x80, d1: k, d2: 0 });
        }
        let bars: Vec<f64> = (0..9).map(|b| b as f64 * 2.0).collect();
        let song = Song { name: "r".into(), notes, evs, dur: 15.75, channels: 1, programs: [-1; 16], notes_per_ch: [0; 16], own_sound: false, qpm: 120.0, bars, compound: Some(false), rhythm: "reel".into() };
        let a = arrange(&song, ArrStyle::IrishTrio, 5);
        let lead: Vec<f64> = a.song.notes.iter().filter(|n| n.ch == 0).map(|n| n.start).collect();
        // every harp bass note lands with a tune note
        let mut checked = 0;
        for h in a.song.notes.iter().filter(|n| n.ch == 2 && n.vel == 46) {
            let near = lead.iter().map(|t| (t - h.start).abs()).fold(f64::MAX, f64::min);
            assert!(near < 0.012, "harp at {:.3} is {:.3} s off the tune", h.start, near);
            checked += 1;
        }
        assert!(checked > 10);
    }

    #[test]
    fn harp_picks_the_chords_a_tune_outlines() {
        // D major: a bar outlining D (D F♯ A F♯), then G (G B D B), then A (A C♯ E C♯), then D
        let bars = [[62u8, 66, 69, 66], [67, 71, 74, 71], [69, 73, 76, 73], [62, 66, 69, 62]];
        let mut m: Vec<N> = Vec::new();
        for (b, ks) in bars.iter().enumerate() {
            for (i, k) in ks.iter().enumerate() {
                let t = b as f64 * 2.0 + i as f64 * 0.5;
                m.push((t, t + 0.5, *k, 90));
            }
        }
        let sc = scale_of(&m);
        let grid: Vec<f64> = (0..8).map(|i| i as f64 * 1.0).collect();
        let h = harp(&m, &sc, 0.5, &grid, false);
        // the bass notes, one per half bar
        let basses: Vec<u8> = h.iter().filter(|n| n.3 == 46).map(|n| n.2 % 12).collect();
        assert_eq!(basses, vec![2, 2, 7, 7, 9, 9, 2, 2], "{basses:?}");
        // chords sit under the tune and are full triads
        assert!(h.iter().all(|n| n.2 < 62 + 12));
    }

    #[test]
    fn variations_stay_on_the_beat() {
        // a jig: crotchet-quaver and dotted crotchets, quaver 0.2 s
        let q = 0.2;
        let mut m: Vec<N> = Vec::new();
        let mut t = 0.0;
        for (i, len) in [2, 1, 3, 2, 1, 3, 1, 1, 1, 3, 2, 1, 2, 1, 3, 3].iter().cycle().take(64).enumerate() {
            let d = *len as f64 * q;
            m.push((t, t + d, 62 + (i % 7) as u8 * 2, 90));
            t += d;
        }
        let sc = scale_of(&m);
        for seed in 0..20 {
            for n in vary(&m, &sc, 3.0 * q, true, seed) {
                let x = n.0 / q;
                assert!((x - x.round()).abs() < 1e-6, "seed {seed}: a note at {:.3} s is off the quaver grid", n.0);
            }
        }
    }

    #[test]
    fn a_freygish_tune_keeps_its_own_scale() {
        // D freygish: D E♭ F♯ G A B♭ C, plenty of E♭ and F♯, one passing E
        let keys = [62u8, 63, 66, 67, 69, 67, 66, 63, 62, 63, 66, 69, 70, 69, 67, 66, 63, 62, 64, 62, 72, 70, 69, 66, 63, 62];
        let m: Vec<N> = keys.iter().enumerate().map(|(i, k)| (i as f64 * 0.25, i as f64 * 0.25 + 0.25, *k, 90)).collect();
        let mut pcs: Vec<u8> = scale_of(&m).iter().map(|k| k % 12).take(7).collect();
        pcs.sort();
        assert_eq!(pcs, vec![0, 2, 3, 6, 7, 9, 10]);
    }

    #[test]
    fn harmony_stays_in_the_scale_and_consonant() {
        // E minor with a raised D♯ leading note now and then: quavers at 0.25 s, beat 0.5
        let keys = [64u8, 66, 67, 69, 71, 69, 67, 66, 64, 63, 64, 66, 67, 71, 69, 67, 66, 63, 64, 64];
        let m: Vec<N> = keys.iter().enumerate().map(|(i, k)| (i as f64 * 0.25, i as f64 * 0.25 + 0.25, *k, 90)).collect();
        let sc = scale_of(&m);
        // E minor's notes; the D♯ the tune uses (and no D) belongs, a C♯ it never plays doesn't
        let pcs: Vec<u8> = sc.iter().map(|k| k % 12).take(7).collect();
        assert!(!pcs.contains(&1) && pcs.len() == 7, "{pcs:?}");
        let h = harmony(&m, &sc, -1, 0.5);
        for x in &h {
            assert!(sc.contains(&x.2));
            // against the tune's note on that beat
            let on = m.iter().find(|n| (n.0 - x.0).abs() < 1e-6).unwrap();
            assert!(consonant(on.2, x.2), "{} vs {}", on.2, x.2);
            assert!(x.2 < on.2);
        }
        assert!(h.len() <= m.len() / 2);
    }
}

/// A variation: the tune as a player might take it the next time round — a held note broken
/// into a neighbour-note turn, a leap filled with a passing note, a repeated note changed to
/// its upper neighbour. About one place in four; the shape and the landing notes stay.
fn vary(m: &[N], sc: &[u8], beat: f64, compound: bool, seed: u32) -> Vec<N> {
    // the quaver: every changed note stays on it, so a variation never plays off the beat
    let q = if compound { beat / 3.0 } else { beat / 2.0 };
    let mut out = Vec::with_capacity(m.len() + 8);
    let mut h = seed.wrapping_mul(2654435761);
    let mut rnd = || {
        h ^= h << 13;
        h ^= h >> 17;
        h ^= h << 5;
        h % 100
    };
    for i in 0..m.len() {
        let n = m[i];
        let d = n.1 - n.0;
        let next = m.get(i + 1);
        let r = rnd();
        // never touch the last few notes (the cadence lands as written)
        if i + 4 >= m.len() {
            out.push(n);
            continue;
        }
        let units = (d / q).round() as i32;
        let whole = units >= 2 && (d - units as f64 * q).abs() < q * 0.2;
        if whole && r < 22 {
            // a held note broken into quavers: note, upper neighbour (, note) — on the beat's grid
            let up = step(sc, n.2, 1);
            let v2 = (n.3 as f32 * 0.9) as u8;
            match units {
                2 => {
                    out.push((n.0, n.0 + q, n.2, n.3));
                    out.push((n.0 + q, n.1, up, v2));
                }
                3 => {
                    out.push((n.0, n.0 + q, n.2, n.3));
                    out.push((n.0 + q, n.0 + 2.0 * q, up, v2));
                    out.push((n.0 + 2.0 * q, n.1, n.2, n.3));
                }
                _ => {
                    out.push((n.0, n.1 - 2.0 * q, n.2, n.3));
                    out.push((n.1 - 2.0 * q, n.1 - q, up, v2));
                    out.push((n.1 - q, n.1, n.2, n.3));
                }
            }
            continue;
        }
        if let Some(nx) = next {
            let leap = nx.2 as i32 - n.2 as i32;
            if leap.abs() >= 4 && whole && r < 30 {
                // fill the leap: the last quaver of this note becomes a passing note
                let mid = n.1 - q;
                out.push((n.0, mid, n.2, n.3));
                out.push((mid, n.1, step(sc, nx.2, if leap > 0 { -1 } else { 1 }), (n.3 as f32 * 0.9) as u8));
                continue;
            }
            if nx.2 == n.2 && r < 25 {
                out.push(n);
                continue;
            }
            if i > 0 && m[i - 1].2 == n.2 && r < 25 {
                // the second of a repeated pair: its upper neighbour
                out.push((n.0, n.1, step(sc, n.2, 1), n.3));
                continue;
            }
        }
        out.push(n);
    }
    out
}
