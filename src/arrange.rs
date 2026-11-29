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
}

pub const STYLES: [(ArrStyle, &str, &str); 4] = [
    (ArrStyle::IrishTrio, "Irish trio", "Uilleann pipes with drones, low D whistle and high whistle: turns at the tune, a harmony, an ending"),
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

/// The arrangement: (the song to play, the same parts as written — straight, unornamented, for
/// the staves — and the parts).
pub fn arrange(song: &Song, style: ArrStyle, seed: u32) -> (Song, Song, Vec<Part>) {
    let mel_ch = if song.channels & 1 != 0 { 0 } else { song.channels.trailing_zeros() as u8 };
    let m: Vec<N> = ornament::melody(song, mel_ch);
    let q = 60.0 / song.qpm.max(20.0) as f64;
    let beat = if song.compound.unwrap_or(false) { 1.5 * q } else { q };
    let dur = song.dur.max(m.last().map(|n| n.1).unwrap_or(0.0));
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
        let v = if p == 0 && salt == 0 { m.clone() } else { vary(&m, &sc, beat, seed.wrapping_add(salt * 977 + p as u32 * 131)) };
        v.into_iter().map(|n| (n.0 + p as f64 * dur, n.1 + p as f64 * dur, n.2, n.3)).collect()
    };
    let total = dur * 2.0;
    // the B part starts halfway through a pass (near enough for most tunes: AABB)
    let half = |p: usize| p as f64 * dur + dur / 2.0;
    let window = |v: Vec<N>, a: f64, b: f64| -> Vec<N> { v.into_iter().filter(|n| n.0 >= a - 1e-6 && n.0 < b - 1e-6).collect() };
    let oct = |v: Vec<N>, by: i32| -> Vec<N> { v.into_iter().map(|n| (n.0, n.1, (n.2 as i32 + by).clamp(0, 127) as u8, n.3)).collect() };
    let soft = |v: Vec<N>, f: f32| -> Vec<N> { v.into_iter().map(|n| (n.0, n.1, n.2, ((n.3 as f32 * f) as u8).max(1))).collect() };

    let mut chans: Vec<(u8, Vec<N>, Option<Style>, u8)> = Vec::new(); // (ch, notes, ornaments, tonic)
    let mut parts: Vec<Part> = Vec::new();
    match style {
        ArrStyle::IrishTrio => {
            // pipes: the whole way, varied the second time; low whistle: B part of pass 1 in
            // harmony, all of pass 2 in unison (its own variation); high whistle: pass 2, an
            // octave up, melody from the B part, harmony above at the end
            let pipes = [pass(0, 0), pass(1, 1)].concat();
            let lw = [harmony(&window(pass(0, 2), half(0), dur), &sc, -1, beat), window(pass(1, 2), dur, total)].concat();
            let hw = oct(window(pass(1, 3), half(1), total), 12);
            let hw_harm = soft(harmony(&oct(window(pass(1, 4), dur, half(1)), 12), &sc, 1, beat), 0.8);
            chans.push((0, pipes, Some(Style::Irish), 62));
            chans.push((1, soft(lw, 0.9), Some(Style::Irish), 62));
            chans.push((2, [hw_harm, hw].concat(), Some(Style::Irish), 74));
            chans.push((3, vec![(0.0, total + 1.0, drone_key(62), 80)], None, 0));
            parts.push(Part { ch: 0, role: "Uilleann chanter", pack: "Uilleann chanter (recorded)" });
            parts.push(Part { ch: 1, role: "Low D whistle", pack: "Low D whistle (recorded)" });
            parts.push(Part { ch: 2, role: "High whistle", pack: "Whistle in D (recorded)" });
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
            chans.push((0, cl, Some(Style::Klezmer), lo));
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
    let bar = beat * if song.compound.unwrap_or(false) { 2.0 } else { 4.0 };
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
    let mut first: Option<Song> = None;
    let mut evs: Vec<SongEv> = Vec::new();
    let mut notes: Vec<SongNote> = Vec::new();
    for (ch, _, _, _) in &chans {
        if *ch == 3 {
            continue;
        }
        let pack = parts.iter().find(|p| p.ch == *ch).map(|p| p.pack).unwrap_or("");
        let wind = !pack.contains("chanter") && !pack.contains("smallpipes");
        let mut f = ornament::feel(&base, *ch, wind, seed.wrapping_add(*ch as u32 * 7919));
        if style == ArrStyle::KlezmerDuo {
            f = ornament::klezmer_feel(&f, *ch);
        }
        evs.extend(f.evs.iter().filter(|e| e.ch == *ch).copied());
        notes.extend(f.notes.iter().filter(|n| n.ch == *ch).copied());
        if first.is_none() {
            first = Some(f);
        }
    }
    if let Some(f) = first {
        evs.extend(f.evs.iter().filter(|e| !chans.iter().any(|c| c.0 != 3 && c.0 == e.ch)).copied());
        notes.extend(f.notes.iter().filter(|n| !chans.iter().any(|c| c.0 != 3 && c.0 == n.ch)).copied());
        out.bars = f.bars;
        out.dur = f.dur.max(out.dur);
    }
    evs.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
    notes.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
    out.evs = evs;
    out.notes = notes;
    // then the ornaments, each in the style of the instrument
    for (ch, _, st, tonic) in &chans {
        if let Some(st) = st {
            let (o, _) = ornament::apply_marked(&out, *ch, *st, *tonic);
            out = o;
        }
    }
    (out, written, parts)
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

/// The tune's scale: the seven-note (diatonic) set its notes sit in best, weighted by how
/// long each note lasts, in every octave. A raised leading note or a passing accidental
/// doesn't join it, so "a third below" is always a real third.
fn scale_of(m: &[N]) -> Vec<u8> {
    let mut w = [0.0f64; 12];
    for n in m {
        w[(n.2 % 12) as usize] += (n.1 - n.0).max(0.01);
    }
    const MAJ: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
    let best = (0..12).max_by(|a, b| {
        let sa: f64 = MAJ.iter().map(|i| w[(a + i) % 12]).sum();
        let sb: f64 = MAJ.iter().map(|i| w[(b + i) % 12]).sum();
        sa.partial_cmp(&sb).unwrap()
    });
    let r = best.unwrap_or(0);
    let mut used = [false; 12];
    for i in MAJ {
        used[(r + i) % 12] = true;
    }
    (12u8..120).filter(|k| used[(*k % 12) as usize]).collect()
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
    fn harmony_stays_in_the_scale_and_consonant() {
        // E minor with a raised D♯ leading note now and then: quavers at 0.25 s, beat 0.5
        let keys = [64u8, 66, 67, 69, 71, 69, 67, 66, 64, 63, 64, 66, 67, 71, 69, 67, 66, 63, 64, 64];
        let m: Vec<N> = keys.iter().enumerate().map(|(i, k)| (i as f64 * 0.25, i as f64 * 0.25 + 0.25, *k, 90)).collect();
        let sc = scale_of(&m);
        // G major / E minor collection: no D♯, no C♯
        assert!(!sc.iter().any(|k| k % 12 == 3 || k % 12 == 1), "{:?}", sc.iter().map(|k| k % 12).collect::<Vec<_>>());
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
fn vary(m: &[N], sc: &[u8], beat: f64, seed: u32) -> Vec<N> {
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
        if d >= beat * 0.6 && r < 22 {
            // a held note: note, upper neighbour, note
            let a = d / 3.0;
            out.push((n.0, n.0 + a, n.2, n.3));
            out.push((n.0 + a, n.0 + 2.0 * a, step(sc, n.2, 1), (n.3 as f32 * 0.9) as u8));
            out.push((n.0 + 2.0 * a, n.1, n.2, n.3));
            continue;
        }
        if let Some(nx) = next {
            let leap = nx.2 as i32 - n.2 as i32;
            if leap.abs() >= 4 && d >= beat * 0.3 && r < 30 {
                // fill the leap: the second half of this note becomes a passing note
                let mid = n.0 + d * 0.5;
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
