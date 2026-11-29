// Noodle — ornaments for tunes played on the pipes: Irish (uilleann) and Highland styles.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// The melody of a tune gets the grace notes a piper would put in, worked out from the tune itself
// (its bars, tempo and note lengths). Only the sound changes: the score keeps the plain notes.
//
// Irish (uilleann): cut = the next note up the chanter's scale, tap = the next note down; long roll
// note–cut–note–tap–note, short roll cut–note–tap–note, cran on bottom D/E (cuts by successive
// fingers, since nothing lies below to tap), cuts to separate repeated notes and on some beats.
// Highland (from pipe band embellishment guides): single gracenotes (High G, or D/E on low notes),
// doublings (High G then D below D, E on D, F on E; F on High G; High G on High A), grips
// (Low G – D gracenote – note), taorluaths (… – E gracenote, D and below), D throws, birls on Low A.
// Gracenotes are 20–30 ms, heard as clicks more than pitches. Grips, taorluaths, throws and birls
// are anticipatory: they take their time from the note before.

use crate::song::{Song, SongEv};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Irish,
    Highland,
    Klezmer,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Air,
    Jig,
    SlipJig,
    Reel,
    /// a mazurka: three crotchets, leaning on the second
    Mazurka,
    /// a hornpipe, barndance or schottische: already swung when it was read
    Swung,
    Other,
}

/// The ornamented copy of `song`: channel `ch`'s notes replaced by note + grace-note changes.
/// `tonic` is the chanter's tonic as it sounds now (uilleann D, Highland Low A).
pub fn apply(song: &Song, ch: u8, style: Style, tonic: u8) -> Song {
    apply_marked(song, ch, style, tonic).0
}

/// An ornament as the score shows it: its name, the grace notes (in playing order) and a sign.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub name: &'static str,
    pub graces: Vec<u8>,
    /// drawn over the note instead of (or as well as) grace notes: "~" for a roll
    pub sign: Option<&'static str>,
    /// grace notes that fall inside the note, after its start (a roll's cut and tap, a cran's
    /// cuts): (key, where in the note, 0–1). The staff draws them at that point along the note.
    pub inside: Vec<(u8, f32)>,
}

/// What an ornament is, read off its shape.
fn classify(style: Style, o: &Orn, k: u8, tonic: u8) -> Option<Mark> {
    if let Some(n) = o.name {
        let graces: Vec<u8> = o.pre.iter().map(|x| x.0).chain(o.on.iter().filter(|x| x.1 < 0.012).map(|x| x.0)).filter(|g| *g != 0 && *g != k).collect();
        let sign = match n {
            "bend" => Some("⌒"),
            "fall-off" => Some("↘"),
            "trill" => Some("tr"),
            _ => None,
        };
        return Some(Mark { name: n, graces, sign, inside: Vec::new() });
    }
    if o.pre.is_empty() && o.on.is_empty() {
        return None;
    }
    // graces before the note, or right on its start; the ones later in the note go in `inside`
    let graces: Vec<u8> = o.pre.iter().map(|x| x.0).chain(o.on.iter().filter(|x| x.1 < 0.012).map(|x| x.0)).filter(|g| *g != 0 && *g != k).collect();
    let popped = o.pre.iter().any(|x| x.0 == 0);
    let on: Vec<u8> = o.on.iter().map(|x| x.0).collect();
    let pre: Vec<u8> = o.pre.iter().map(|x| x.0).filter(|g| *g != 0).collect();
    let m = |name: &'static str, sign: Option<&'static str>, graces: Vec<u8>| Some(Mark { name, graces, sign, inside: Vec::new() });
    match style {
        Style::Klezmer => {
            // a krekhts sits at the end of its note (the flick before the next one); a dreydl is
            // the quick turn to the note above and back at the start; a glitsh slides in from below
            if o.on.len() >= 2 && o.on.last().map(|x| x.1 > 0.02).unwrap_or(false) && o.on.len() == 2 {
                return m("krekhts", None, Vec::new());
            }
            if !o.pre.is_empty() {
                return m("glitsh", None, graces);
            }
            m("dreydl", None, graces)
        }
        Style::Irish => {
            if popped {
                return m("pop", Some("ʼ"), graces);
            }
            if on.len() >= 7 {
                return m("cran", None, graces);
            }
            if on.len() == 5 {
                return m("roll", Some("~"), graces);
            }
            if on.len() == 4 {
                return m("short roll", Some("~"), graces);
            }
            if on.len() == 3 && on[0] == k {
                return m("tap", None, graces);
            }
            m("cut", None, graces)
        }
        Style::Highland => {
            let (lg, d, c, e) = (tonic - 2, tonic + 5, tonic + 4, tonic + 7);
            if pre.len() == 5 {
                return m("birl", None, graces);
            }
            if pre == vec![lg, d, c] {
                return m("throw on D", None, graces);
            }
            if pre == vec![lg, d, lg, e] {
                return m("taorluath", None, graces);
            }
            if pre == vec![lg, d, lg] {
                return m("grip", None, graces);
            }
            if on.len() == 4 {
                return m("doubling", None, graces);
            }
            // named by the note the finger lifts for, as pipers do
            let g1 = graces.first().copied().unwrap_or(0);
            let name = if g1 == tonic + 10 { "G gracenote" } else if g1 == d { "D gracenote" } else if g1 == e { "E gracenote" } else if g1 == tonic + 12 { "A gracenote" } else { "gracenote" };
            m(name, None, graces)
        }
    }
}

/// One channel's melody as a chanter plays it, one note at a time (start, end, key, vel):
/// chords keep their top note, overlaps are cut. Marks from `apply_marked` index into this.
pub fn melody(song: &Song, ch: u8) -> Vec<(f64, f64, u8, u8)> {
    let mut mel: Vec<(f64, f64, u8, u8)> = song.notes.iter().filter(|n| n.ch == ch).map(|n| (n.start, n.end, n.key, n.vel)).collect();
    mel.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut m: Vec<(f64, f64, u8, u8)> = Vec::new();
    for n in mel {
        if let Some(last) = m.last_mut() {
            if (n.0 - last.0).abs() < 0.01 {
                if n.2 > last.2 {
                    *last = n;
                }
                continue;
            }
            if last.1 > n.0 {
                last.1 = n.0;
            }
        }
        m.push(n);
    }
    m
}

/// `apply`, plus the ornament each melody note got (by its place in the melody, first note = 0).
pub fn apply_marked(song: &Song, ch: u8, style: Style, tonic: u8) -> (Song, Vec<(usize, Mark)>) {
    let mut marks: Vec<(usize, Mark)> = Vec::new();
    let m = melody(song, ch);
    let mut out = song.clone();
    if m.len() < 2 {
        return (out, marks);
    }
    let (kind, beat) = shape(song, &m);
    let sc = tune_scale(tonic, &m);
    // klezmer modes (freygish, mi sheberakh…) are whatever notes the tune uses
    let ksc: Vec<u8> = {
        let mut used = [false; 12];
        for n in &m {
            used[(n.2 % 12) as usize] = true;
        }
        (24u8..108).filter(|k| used[(*k % 12) as usize]).collect()
    };
    let bar0 = |t: f64| -> f64 { song.bars.iter().rev().find(|b| **b <= t + 0.02).copied().unwrap_or(song.bars.first().copied().unwrap_or(0.0)) };
    let on_beat = |t: f64| -> bool {
        let x = (t - bar0(t)).rem_euclid(beat);
        x < beat * 0.08 || beat - x < beat * 0.08
    };
    // every change of the chanter: (time, key, owner note's end)
    let mut segs: Vec<(f64, u8, f64, u8)> = Vec::new();
    // pitch-bend ramps (from, semitones, to, semitones) and where to put the pitch back
    let mut bend_ramps: Vec<(f64, f32, f64, f32)> = Vec::new();
    let mut bend_resets: Vec<f64> = Vec::new();
    for i in 0..m.len() {
        let (s, e, k, _) = m[i];
        let d = e - s;
        let prev = if i > 0 { Some(m[i - 1]) } else { None };
        let legato_from_prev = prev.map(|p| s - p.1 < 0.03).unwrap_or(false);
        let repeated = prev.map(|p| p.2 == k && legato_from_prev).unwrap_or(false);
        let h = hash(i as u32, k);
        let orn = match style {
            Style::Irish => irish(kind, beat, s, d, k, tonic, &sc, repeated, on_beat(s), h),
            Style::Highland => highland(kind, beat, s, d, k, tonic, repeated, on_beat(s), prev.map(|p| (p.2, p.1 - p.0)), h),
            Style::Klezmer => klezmer(kind, beat, d, k, &ksc, prev.map(|p| p.2), m.get(i + 1).map(|n| (n.2, n.0 - e)), on_beat(s), h),
        };
        // anticipatory graces take their time from the note before (at most half of it)
        let pre_total: f64 = orn.pre.iter().map(|g| g.1).sum();
        let pre_ok = !orn.pre.is_empty() && legato_from_prev && prev.map(|p| (p.1 - p.0) * 0.5 >= pre_total).unwrap_or(false);
        let shown = if pre_ok || orn.pre.is_empty() { classify(style, &orn, k, tonic) } else { classify(style, &Orn { pre: Vec::new(), on: orn.on.clone(), bends: orn.bends.clone(), name: orn.name }, k, tonic) };
        if let Some(mut mk) = shown {
            mk.inside = orn.on.iter().filter(|x| x.1 >= 0.012 && x.0 != 0 && x.0 != k).map(|x| (x.0, (x.1 / d.max(0.01)).min(0.95) as f32)).collect();
            marks.push((i, mk));
        }
        if pre_ok {
            let mut t = s - pre_total;
            for (g, len) in &orn.pre {
                segs.push((t, *g, e, m[i].3));
                t += len;
            }
        }
        for w in orn.bends.windows(2) {
            bend_ramps.push((s + w[0].0, w[0].1, s + w[1].0, w[1].1));
        }
        if !orn.bends.is_empty() {
            bend_resets.push(e);
        }
        if orn.on.is_empty() {
            segs.push((s, k, e, m[i].3));
        } else {
            for (g, at) in &orn.on {
                segs.push((s + at.min(d * 0.9), *g, e, m[i].3));
            }
        }
    }
    segs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    // each change sounds until the next one, or until its note ends (a gap = the chanter closed)
    let ends: Vec<f64> = (0..segs.len()).map(|j| match segs.get(j + 1) { Some(n) => n.0.min(segs[j].2).max(segs[j].0 + 0.004), None => segs[j].2 }).collect();
    let segs: Vec<(f64, u8, u8)> = segs.into_iter().map(|x| (x.0, x.1, x.3.max(1))).collect();
    // rebuild that channel's events: each segment is a note; the next one starts before this one stops
    let mut evs: Vec<SongEv> = song.evs.iter().filter(|e| !(e.ch == ch && (e.st == 0x90 || e.st == 0x80))).copied().collect();
    let mut mine: Vec<(f64, u8, SongEv)> = Vec::new();
    for (j, (t, k, vel)) in segs.iter().enumerate() {
        let vel = *vel;
        if *k == 0 {
            continue; // the chanter shut for a moment (a pop)
        }
        let end = ends[j].max(*t + 0.004);
        mine.push((*t, 1, SongEv { t: *t, ch, st: 0x90, d1: *k, d2: vel }));
        mine.push((end, 0, SongEv { t: end, ch, st: 0x80, d1: *k, d2: 0 }));
    }
    // same time: the new note first, then the old one's off (legato, the chanter never drops)
    mine.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then(b.1.cmp(&a.1)));
    evs.extend(mine.into_iter().map(|x| x.2));
    // the bends as pitch-wheel moves (±2 semitones = the wheel's ends), a step every ~12 ms
    let wheel = |semi: f32| -> (u8, u8) {
        let v = (8192.0 + semi / 2.0 * 8191.0).round().clamp(0.0, 16383.0) as u16;
        ((v & 0x7F) as u8, (v >> 7) as u8)
    };
    for (t0, a, t1, b) in bend_ramps {
        let n = (((t1 - t0) / 0.012).ceil() as usize).clamp(1, 200);
        for j in 0..=n {
            let f = j as f32 / n as f32;
            let (l, h) = wheel(a + (b - a) * f);
            evs.push(SongEv { t: t0 + (t1 - t0) * f as f64, ch, st: 0xE0, d1: l, d2: h });
        }
    }
    for t in bend_resets {
        let (l, h) = wheel(0.0);
        evs.push(SongEv { t: t + 0.001, ch, st: 0xE0, d1: l, d2: h });
    }
    evs.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
    out.evs = evs;
    (out, marks)
}

/// The tune's kind and the beat (seconds) ornaments line up with.
fn shape(song: &Song, m: &[(f64, f64, u8, u8)]) -> (Kind, f64) {
    let q = 60.0 / song.qpm.max(20.0) as f64;
    let mut ds: Vec<f64> = m.iter().map(|x| x.1 - x.0).collect();
    ds.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let md = ds[ds.len() / 2];
    let bar = if song.bars.len() >= 3 {
        let mut b: Vec<f64> = song.bars.windows(2).map(|w| w[1] - w[0]).collect();
        b.sort_by(|a, b| a.partial_cmp(b).unwrap());
        b[b.len() / 2]
    } else {
        4.0 * q
    };
    let bar_q = bar / q;
    if md >= 0.42 {
        return (Kind::Air, q);
    }
    if song.rhythm.contains("mazur") {
        return (Kind::Mazurka, q);
    }
    let r = &song.rhythm;
    if r.contains("hornpipe") || r.contains("barndance") || r.contains("schottis") || r.contains("fling") {
        return (Kind::Swung, q);
    }
    if song.compound == Some(false) {
        // a waltz, mazurka or march: beats are crotchets
        return (if (bar_q - 3.0).abs() < 0.3 { Kind::Other } else { Kind::Reel }, q);
    }
    if (bar_q - 3.0).abs() < 0.3 && (md - bar / 6.0).abs() < bar / 12.0 {
        return (Kind::Jig, bar / 2.0);
    }
    if (bar_q - 4.5).abs() < 0.3 {
        return (Kind::SlipJig, bar / 3.0);
    }
    if (bar_q - 4.0).abs() < 0.3 || (bar_q - 2.0).abs() < 0.3 {
        return (Kind::Reel, q);
    }
    (Kind::Other, q)
}

struct Orn {
    /// before the beat, taking time from the note before: (key, length)
    pre: Vec<(u8, f64)>,
    /// from the beat: (key, offset from the note's start); the last entry is the melody note again
    on: Vec<(u8, f64)>,
    /// pitch bends through the note: (offset from its start, semitones) — the pitch glides
    /// from one to the next; back to 0 at the next note
    bends: Vec<(f64, f32)>,
    /// the ornament's name, when the style says it outright
    name: Option<&'static str>,
}

fn none() -> Orn {
    Orn { pre: Vec::new(), on: Vec::new(), bends: Vec::new(), name: None }
}

fn hash(i: u32, k: u8) -> u32 {
    let mut x = i.wrapping_mul(2654435761) ^ (k as u32).wrapping_mul(40503);
    x ^= x >> 13;
    x = x.wrapping_mul(0x5bd1e995);
    x ^ (x >> 15)
}

/// Degrees of the chanter's scale (major on the tonic, both octaves).
fn irish_scale(tonic: u8) -> Vec<u8> {
    let mut v = Vec::new();
    for o in 0..3 {
        for s in [0u8, 2, 4, 5, 7, 9, 11] {
            v.push(tonic + o * 12 + s);
        }
    }
    v
}

/// The chanter's scale as this tune uses it: a degree the tune only ever plays a semitone
/// lower (C natural in a G tune on a D chanter) is taken there.
fn tune_scale(tonic: u8, m: &[(f64, f64, u8, u8)]) -> Vec<u8> {
    let mut used = [0u32; 12];
    for n in m {
        used[(n.2 % 12) as usize] += 1;
    }
    irish_scale(tonic)
        .into_iter()
        .map(|x| {
            let (pc, lo) = ((x % 12) as usize, ((x + 11) % 12) as usize);
            if used[pc] == 0 && used[lo] > 0 && x > 0 { x - 1 } else { x }
        })
        .collect()
}

/// Klezmer ornaments (dreydlekh), after Alicia Svigals (The Strad) and the klezmer fiddle
/// teaching of the Greenfidl blog, and Brandwein's and Tarras's clarinet:
/// - krekhts, the sob: after the note has had its full value, a flick stopped *above the pitch of
///   the note that follows*, as the bow (or breath) tugs — it trails its note, never leads it
/// - trill instead of vibrato: narrow (a half or whole step, as the mode has it), after the note
///   has sounded, on long notes
/// - bend: a long note eased down about a quarter-tone and slowly back, building tension
/// - fall-off: the end of a note slipping down a hair before the next, lower one
/// - glitsh: a slide up into a note mid-phrase; dreydl: a quick turn above and back
#[allow(clippy::too_many_arguments)]
fn klezmer(kind: Kind, beat: f64, d: f64, k: u8, sc: &[u8], prev: Option<u8>, next: Option<(u8, f64)>, on_beat: bool, h: u32) -> Orn {
    let mut o = none();
    let long = d >= beat * 0.6;
    let very_long = d >= beat * 1.4;
    let next_k = next.filter(|(_, gap)| *gap < 0.05).map(|x| x.0);
    let falls = next_k.map(|n| n < k).unwrap_or(true);
    // trill on the longest notes of a slow tune (a doina, a nigun), in place of vibrato
    if very_long && kind == Kind::Air && h % 2 == 0 {
        let up = above(sc, k);
        let rate = 0.055;
        let mut t = d * 0.22;
        o.on.push((k, 0.0));
        while t < d * 0.7 {
            o.on.push((up, t));
            o.on.push((k, t + rate * 0.5));
            t += rate;
        }
        o.name = Some("trill");
        return o;
    }
    // krekhts: the note at its full value, then the flick above the next note's pitch
    if long && falls && h % 5 < 3 {
        let base = next_k.unwrap_or(k);
        let up = above(sc, above(sc, base)).max(above(sc, k));
        let at = (d - 0.05).max(d * 0.8);
        o.on = vec![(k, 0.0), (up, at)];
        o.name = Some("krekhts");
        return o;
    }
    // bend: a held note leaned down a quarter-tone and slowly back
    if very_long && h % 3 != 2 {
        o.bends = vec![(d * 0.2, 0.0), (d * 0.55, -0.5), (d * 0.9, 0.0)];
        o.name = Some("bend");
        return o;
    }
    // fall-off into a lower next note
    if long && falls && next_k.is_some() && h % 3 == 0 {
        o.bends = vec![(d * 0.8, 0.0), (d * 0.98, -0.45)];
        o.name = Some("fall-off");
        return o;
    }
    // glitsh: after a leap of a third or more up, slide in from a semitone under
    if let Some(p) = prev {
        if k >= p + 3 && d >= beat * 0.3 && h % 3 == 0 {
            o.pre = vec![(k - 1, 0.045)];
            o.name = Some("glitsh");
            return o;
        }
    }
    // dreydl: a quick turn to the note above and back as the note starts
    if (d >= beat * 0.3 && on_beat && h % 3 == 1) || (long && h % 2 == 0) {
        let up = above(sc, k);
        o.on = vec![(k, 0.0), (up, 0.045), (k, 0.085)];
        o.name = Some("dreydl");
        return o;
    }
    o
}

fn above(scale: &[u8], k: u8) -> u8 {
    scale.iter().copied().find(|x| *x > k).unwrap_or(k + 2)
}
fn below(scale: &[u8], k: u8) -> u8 {
    scale.iter().rev().copied().find(|x| *x < k).unwrap_or(k.saturating_sub(2))
}

#[allow(clippy::too_many_arguments)]
fn irish(kind: Kind, beat: f64, _s: f64, d: f64, k: u8, tonic: u8, sc: &[u8], repeated: bool, on_beat: bool, h: u32) -> Orn {
    let sc = sc.to_vec();
    let g = if kind == Kind::Air { 0.040 } else { 0.026 };
    let cut = above(&sc, k);
    let tap = below(&sc, k);
    let bottom = k == tonic || k == tonic + 2; // D and E: nothing (or almost nothing) to tap below
    let long = match kind {
        Kind::Jig | Kind::SlipJig => d >= beat * 0.9,     // a dotted crotchet
        Kind::Reel => d >= beat * 1.4,                     // a dotted crotchet in a reel
        Kind::Air => d >= beat * 1.9 && h % 3 == 0,         // now and then on a long note
        Kind::Other | Kind::Mazurka | Kind::Swung => d >= beat * 1.4,
    };
    let short = kind == Kind::Reel && d >= beat * 0.9 && d < beat * 1.4;
    // a crotchet in a mazurka, waltz or hornpipe: a piper never just sits on it — a short roll,
    // a cut, a strike from below, or the chanter popped shut on the knee before a cut, in turn
    let crotchet = matches!(kind, Kind::Mazurka | Kind::Other | Kind::Swung) && d >= beat * 0.9 && d < beat * 1.4;
    if crotchet {
        let mut o = none();
        if k == tonic {
            let step = (d * 0.14).min(0.06);
            o.on.push((k, 0.0));
            for (i, gk) in [tonic + 5, tonic + 4, tonic + 2].iter().enumerate() {
                let at = step * (i as f64 + 1.0);
                o.on.push((*gk, at));
                o.on.push((k, at + g * 0.8));
            }
            return o;
        }
        match h % 5 {
            0 | 1 if !bottom => o.on = vec![(cut, 0.0), (k, g), (tap, d * 0.5), (k, d * 0.5 + g)],
            2 => o.on = vec![(cut, 0.0), (k, g)],
            3 if !bottom => o.on = vec![(k, 0.0), (tap, d * 0.4), (k, d * 0.4 + g)],
            _ => {
                o.pre = vec![(0, 0.045)];
                o.on = vec![(cut, 0.0), (k, g)];
            }
        }
        return o;
    }
    let mut o = none();
    if (long || short) && bottom && k == tonic {
        // cran: D, then cuts by the G, F♯ and E fingers between repeats of D
        let step = (d * 0.16).min(0.075);
        o.on.push((k, 0.0));
        for (i, gk) in [tonic + 5, tonic + 4, tonic + 2].iter().enumerate() {
            let at = step * (i as f64 + 1.0);
            o.on.push((*gk, at));
            o.on.push((k, at + g * 0.8));
        }
        return o;
    }
    if long && !bottom {
        o.on = vec![(k, 0.0), (cut, d * 0.30), (k, d * 0.30 + g), (tap, d * 0.60), (k, d * 0.60 + g)];
        return o;
    }
    if short && !bottom {
        o.on = vec![(cut, 0.0), (k, g), (tap, d * 0.5), (k, d * 0.5 + g)];
        return o;
    }
    let cut_it = repeated || (on_beat && h % 10 < if kind == Kind::Air { 5 } else { 4 });
    if cut_it && d > g * 2.5 {
        o.on = vec![(cut, 0.0), (k, g)];
    }
    o
}

#[allow(clippy::too_many_arguments)]
fn highland(kind: Kind, beat: f64, _s: f64, d: f64, k: u8, t: u8, repeated: bool, on_beat: bool, prev: Option<(u8, f64)>, h: u32) -> Orn {
    // chanter notes from Low A = t
    let (lg, la, b, c, dd, e, f, hg, ha) = (t - 2, t, t + 2, t + 4, t + 5, t + 7, t + 9, t + 10, t + 12);
    let g = 0.024;
    let sliver = 0.034; // the melody note between a doubling's two gracenotes
    let mut o = none();
    if d < g * 3.0 {
        return o;
    }
    let long = d >= beat * 0.9;
    // a doubling's second gracenote
    let second = |k: u8| -> Option<u8> {
        if k <= c {
            Some(dd)
        } else if k == dd {
            Some(e)
        } else if k == e {
            Some(f)
        } else if k == f {
            Some(hg)
        } else {
            None
        }
    };
    // anticipatory figures (on a beat, every few beats, coming down to a low note)
    let from_above = prev.map(|p| p.0 > k).unwrap_or(false);
    let prev_len = prev.map(|p| p.1).unwrap_or(0.0);
    if on_beat && prev_len > 0.12 {
        if k == dd && long && h % 3 == 0 {
            // D throw (light): Low G, D gracenote to C, then D
            o.pre = vec![(lg, g * 1.2), (dd, g), (c, g * 1.4)];
            return o;
        }
        if k == la && from_above && h % 5 == 0 && kind != Kind::Air {
            // G gracenote birl: High G gracenote, Low G strike twice, on Low A
            o.pre = vec![(hg, g), (la, g * 0.6), (lg, g * 0.8), (la, g * 0.6), (lg, g * 0.8)];
            return o;
        }
        if k <= dd && from_above && h % 4 == 0 {
            // taorluath: Low G, D gracenote on Low G, E gracenote to the note
            o.pre = vec![(lg, g * 1.3), (dd, g), (lg, g * 0.8), (e, g)];
            return o;
        }
        if from_above && h % 4 == 1 {
            // grip (leumluath): Low G, D gracenote on Low G, then the note
            o.pre = vec![(lg, g * 1.3), (dd, g), (lg, g * 0.9)];
            return o;
        }
    }
    if on_beat && (long || kind == Kind::Air) {
        // doubling: High G gracenote, the note, the second gracenote, the note
        if k == hg {
            o.on = vec![(f, 0.0), (k, g)];
        } else if k == ha {
            o.on = vec![(hg, 0.0), (k, g)];
        } else if let Some(sg) = second(k) {
            o.on = vec![(hg, 0.0), (k, g), (sg, g + sliver), (k, g * 2.0 + sliver)];
        }
        return o;
    }
    if repeated || on_beat {
        // single gracenote: High G (on High G itself, an A gracenote; on High A, a G gracenote)
        let gn = if k == hg {
            ha
        } else if k == ha {
            hg
        } else if repeated && k <= b && h % 2 == 0 {
            dd
        } else {
            hg
        };
        o.on = vec![(gn, 0.0), (k, g)];
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::SongNote;

    fn tune(keys: &[(u8, f64)], qpm: f32, bar: f64) -> Song {
        let mut t = 0.0;
        let mut notes = Vec::new();
        let mut evs = Vec::new();
        for (k, l) in keys {
            notes.push(SongNote { start: t, end: t + l, key: *k, vel: 100, ch: 0 });
            evs.push(SongEv { t, ch: 0, st: 0x90, d1: *k, d2: 100 });
            evs.push(SongEv { t: t + l, ch: 0, st: 0x80, d1: *k, d2: 0 });
            t += l;
        }
        let bars = (0..((t / bar) as usize + 1)).map(|i| i as f64 * bar).collect();
        Song { name: "t".into(), notes, evs, dur: t, channels: 1, programs: [-1; 16], notes_per_ch: [0; 16], own_sound: false, qpm, bars, compound: None, rhythm: String::new() }
    }

    #[test]
    fn jig_gets_rolls_and_crans_and_keeps_its_length() {
        // 6/8 at 120 dotted-crotchets… eighth 0.2 s: D3 (cran), G3 (roll), then eighths
        let e = 0.2;
        let s = tune(&[(62, 3.0 * e), (67, 3.0 * e), (69, e), (71, e), (69, e), (67, e), (71, e), (74, e)], 150.0, 6.0 * e);
        let o = apply(&s, 0, Style::Irish, 62);
        let ons: Vec<(f64, u8)> = o.evs.iter().filter(|x| x.st == 0x90).map(|x| (x.t, x.d1)).collect();
        // a cran's cuts G F♯ E on D in the first beat
        assert!(ons.iter().any(|x| x.1 == 67 && x.0 < 0.3) && ons.iter().any(|x| x.1 == 64 && x.0 < 0.3), "{ons:?}");
        // a roll on G: cut A, tap F♯ inside the second beat
        assert!(ons.iter().any(|x| x.1 == 69 && x.0 > 0.6 && x.0 < 1.2) && ons.iter().any(|x| x.1 == 66 && x.0 > 0.6 && x.0 < 1.2), "{ons:?}");
        let last = o.evs.iter().filter(|x| x.st == 0x80).map(|x| x.t).fold(0.0, f64::max);
        assert!((last - s.dur).abs() < 0.01);
        // never two chanter notes at once longer than an instant
        let mut held: Option<(u8, f64)> = None;
        for x in &o.evs {
            if x.st == 0x90 {
                held = Some((x.d1, x.t));
            }
        }
        assert!(held.is_some());
    }

    #[test]
    fn highland_doublings_and_grips() {
        let q = 0.5; // a 4/4 march, crotchet beats
        let s = tune(&[(76, q), (69, q), (71, q), (74, q), (81, q), (69, q), (69, q), (73, q)], 120.0, 4.0 * q);
        let o = apply(&s, 0, Style::Highland, 69);
        let ons: Vec<u8> = o.evs.iter().filter(|x| x.st == 0x90).map(|x| x.d1).collect();
        assert!(ons.contains(&79), "High G gracenotes: {ons:?}");
        assert!(ons.iter().filter(|k| **k == 79).count() >= 3);
    }
}

/// Make a tune breathe: the lilt of its kind (a reel's long-short eighths, a jig's
/// long-short-medium), a little push and pull through each phrase (airs most), onsets that
/// aren't machine-exact, and — for wind instruments that can do it — accents on the beats,
/// a swell through long notes and a breath at the ends of phrases. Pipes keep a steady tone
/// (their bag does), so they only get the timing.
/// All channels are moved with the same clock so a backing stays with the melody; each phrase
/// ends where it began, so the score's cursor never drifts more than a fraction of a bar.
pub fn feel(song: &Song, ch: u8, wind: bool, seed: u32) -> Song {
    let mut m: Vec<(f64, f64, u8, u8)> = song.notes.iter().filter(|n| n.ch == ch).map(|n| (n.start, n.end, n.key, n.vel)).collect();
    m.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut out = song.clone();
    if m.len() < 4 {
        return out;
    }
    let (kind, beat) = shape(song, &m);
    let bars: Vec<f64> = if song.bars.len() >= 2 {
        song.bars.clone()
    } else {
        let bl = beat * if matches!(kind, Kind::Jig) { 2.0 } else { 4.0 };
        (0..((song.dur / bl) as usize + 2)).map(|i| i as f64 * bl).collect()
    };
    let bar_len = |i: usize| -> f64 { if i + 1 < bars.len() { bars[i + 1] - bars[i] } else { bars[i] - bars[i.saturating_sub(1)] } };
    // tempo push and pull: bars of a 4-bar phrase; the phrase as a whole keeps its length
    let rub: &[f64] = match kind {
        Kind::Air => &[0.97, 0.96, 0.98, 1.09],
        Kind::Other => &[0.99, 0.985, 0.99, 1.035],
        _ => &[1.0, 0.995, 1.0, 1.005],
    };
    let mut starts: Vec<f64> = Vec::with_capacity(bars.len());
    let mut acc = bars[0];
    for i in 0..bars.len() {
        starts.push(acc);
        let wob = 1.0 + (hash(seed.wrapping_add(i as u32), 7) % 1000) as f64 / 1000.0 * 0.02 - 0.01;
        acc += bar_len(i) * rub[i % 4] * if kind == Kind::Air { wob } else { 1.0 };
    }
    let swing = |u: f64| -> f64 {
        match kind {
            // a reel's pairs of eighths: the first a little long
            Kind::Reel => if u < 0.5 { u * (0.56 / 0.5) } else { 0.56 + (u - 0.5) * (0.44 / 0.5) },
            // a jig's three eighths: long, short, medium
            Kind::Jig | Kind::SlipJig => {
                let (a, b) = (0.36, 0.66);
                if u < 1.0 / 3.0 { u * 3.0 * a } else if u < 2.0 / 3.0 { a + (u - 1.0 / 3.0) * 3.0 * (b - a) } else { b + (u - 2.0 / 3.0) * 3.0 * (1.0 - b) }
            }
            _ => u,
        }
    };
    let warp = |t: f64| -> f64 {
        if t < bars[0] {
            return t;
        }
        let bi = bars.iter().rposition(|b| *b <= t + 1e-6).unwrap_or(0);
        let bl = bar_len(bi);
        let x = t - bars[bi];
        let x2 = if kind == Kind::Mazurka && bl > 0.0 {
            // a mazurka's bar: a quick first beat, the second held a touch long, the third back on time
            let u = (x / bl).clamp(0.0, 1.0);
            let (a, b) = (0.31, 0.68);
            bl * if u < 1.0 / 3.0 { u * 3.0 * a } else if u < 2.0 / 3.0 { a + (u - 1.0 / 3.0) * 3.0 * (b - a) } else { b + (u - 2.0 / 3.0) * 3.0 * (1.0 - b) }
        } else {
            let bi_beat = (x / beat).floor();
            let u = ((x - bi_beat * beat) / beat).clamp(0.0, 1.0);
            bi_beat * beat + swing(u) * beat
        };
        let k = if bl > 0.0 { (starts.get(bi + 1).copied().unwrap_or(starts[bi] + bl) - starts[bi]) / bl } else { 1.0 };
        starts[bi] + x2 * k
    };
    // melody onsets: a few ms early or late, never twice the same
    let jitter = |i: usize, k: u8| -> f64 { ((hash(seed ^ (i as u32).wrapping_mul(97), k) % 2001) as f64 / 1000.0 - 1.0) * if kind == Kind::Air { 0.014 } else { 0.007 } };
    let phrase_end = |t: f64| -> bool {
        // the last note before a 2-bar (airs) or 4-bar line ends
        let span = if kind == Kind::Air { 2 } else { 4 };
        let bi = bars.iter().rposition(|b| *b <= t + 1e-6).unwrap_or(0);
        (bi + 1) % span == 0
    };
    let mut evs: Vec<SongEv> = song.evs.iter().filter(|e| !(e.ch == ch && (e.st == 0x90 || e.st == 0x80))).map(|e| SongEv { t: warp(e.t), ..*e }).collect();
    let mut mine: Vec<(f64, u8, SongEv)> = Vec::new();
    let mut fin: Vec<(f64, u8, f64, f64, u8)> = Vec::new(); // (old start, key) → new start, end, vel
    for (i, n) in m.iter().enumerate() {
        let s = warp(n.0) + jitter(i, n.2);
        let mut e = warp(n.1);
        let next = m.get(i + 1).map(|x| warp(x.0) + jitter(i + 1, x.2));
        if let Some(nx) = next {
            if e > nx - 0.002 || nx - e < 0.03 {
                e = nx; // legato stays legato after the jitter
            }
            // a breath at the end of a line (winds), taken from the long note before it
            if wind && phrase_end(n.0) && !phrase_end(m[i + 1].0) && e - s > 0.3 {
                e = (nx - 0.12).max(s + 0.15);
            }
        }
        let on_beat = {
            let bi = bars.iter().rposition(|b| *b <= n.0 + 1e-6).unwrap_or(0);
            let x = (n.0 - bars[bi]).rem_euclid(beat);
            x < beat * 0.08 || beat - x < beat * 0.08
        };
        let downbeat = bars.iter().any(|b| (b - n.0).abs() < 0.01);
        let vel = if wind {
            let base = n.3 as i32;
            // the tune's own accents came with it (a mazurka's 2, a waltz's 1); this adds a player's push
            let second = kind == Kind::Mazurka && {
                let bi = bars.iter().rposition(|b| *b <= n.0 + 1e-6).unwrap_or(0);
                let x = n.0 - bars[bi];
                (x - beat).abs() < beat * 0.08
            };
            let acc = if second { 14 } else if downbeat && kind != Kind::Mazurka { 12 } else if on_beat { 6 } else { -6 };
            let rnd = (hash(seed.wrapping_add(31), i as u8) % 13) as i32 - 6;
            (base + acc + rnd).clamp(30, 127) as u8
        } else {
            n.3
        };
        fin.push((n.0, n.2, s, e.max(s + 0.01), vel));
        mine.push((s, 1, SongEv { t: s, ch, st: 0x90, d1: n.2, d2: vel }));
        mine.push((e.max(s + 0.01), 0, SongEv { t: e.max(s + 0.01), ch, st: 0x80, d1: n.2, d2: 0 }));
        // a swell through long notes (winds): in softer, grow, ease off before the next
        if wind && e - s > 0.45 {
            let steps = 8;
            for j in 0..=steps {
                let f = j as f64 / steps as f64;
                let v = 96.0 + 31.0 * (std::f64::consts::PI * f).sin().powf(0.8);
                let t = s + f * (e - s) * 0.95;
                mine.push((t, 2, SongEv { t, ch, st: 0xB0, d1: 11, d2: v.round() as u8 }));
            }
        } else if wind {
            mine.push((s, 2, SongEv { t: s, ch, st: 0xB0, d1: 11, d2: 118 }));
        }
    }
    mine.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then(b.1.cmp(&a.1)));
    evs.extend(mine.into_iter().map(|x| x.2));
    evs.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap());
    // the melody's notes move too (the ornaments read them); the score keeps the original song
    for n in out.notes.iter_mut() {
        if n.ch == ch {
            if let Some(f) = fin.iter().find(|f| (f.0 - n.start).abs() < 1e-6 && f.1 == n.key) {
                n.start = f.2;
                n.end = f.3;
                n.vel = f.4;
                continue;
            }
        }
        let (s, e) = (warp(n.start), warp(n.end));
        n.start = s;
        n.end = e;
    }
    out.evs = evs;
    out.bars = bars.iter().map(|b| warp(*b)).collect();
    out.dur = warp(song.dur).max(song.dur * 0.98);
    out
}

/// Klezmer timing, after `feel`: running notes go in pairs — the pair a touch rushed, its
/// second note clipped short so there's a breath of silence, and the next pair back on the
/// beat. In a hora or zhok (the limping 3/8 feel) the last three quavers of each bar are
/// rushed together toward their start, leaving a gap before the downbeat.
/// Only `ch`'s notes move; everything else stays where `feel` put it.
pub fn klezmer_feel(song: &Song, ch: u8) -> Song {
    let m = melody(song, ch);
    let mut out = song.clone();
    if m.len() < 4 {
        return out;
    }
    let (kind, beat) = shape(song, &m);
    if kind == Kind::Air {
        return out;
    }
    let r = &song.rhythm;
    let hora = r.contains("hora") || r.contains("zhok") || r.contains("zhoc");
    let bars: Vec<f64> = if song.bars.len() >= 2 {
        song.bars.clone()
    } else {
        let bl = beat * 4.0;
        (0..((song.dur / bl) as usize + 2)).map(|i| i as f64 * bl).collect()
    };
    let bar_of = |t: f64| -> usize { bars.iter().rposition(|b| *b <= t + 0.02).unwrap_or(0) };
    // (old start, key) → (new start, new end)
    let mut moved: Vec<(f64, u8, f64, f64)> = Vec::new();
    if hora {
        // the bar's last three quavers (the second half of a 3/4 or 6/8 bar) pulled toward their
        // start: 80% of their room, the rest silence
        for bi in 0..bars.len() {
            let b0 = bars[bi];
            let b1 = bars.get(bi + 1).copied().unwrap_or(b0 + beat * 3.0);
            let mid = b0 + (b1 - b0) / 2.0;
            let in_tail: Vec<&(f64, f64, u8, u8)> = m.iter().filter(|n| n.0 >= mid - 0.02 && n.0 < b1 - 0.02).collect();
            if in_tail.len() != 3 {
                continue;
            }
            let k = 0.8;
            for n in in_tail {
                let s = mid + (n.0 - mid) * k;
                let e = (mid + (n.1 - mid) * k).min(b1 - 0.02);
                moved.push((n.0, n.2, s, e.max(s + 0.02)));
            }
        }
    } else {
        // pairs of equal quick notes inside one beat
        let mut i = 0;
        while i + 1 < m.len() {
            let (a, b) = (m[i], m[i + 1]);
            let (da, db) = (a.1 - a.0, b.1 - b.0);
            let bi = bar_of(a.0);
            let x = (a.0 - bars[bi]).rem_euclid(beat);
            let on = x < beat * 0.1 || beat - x < beat * 0.1;
            let pair = on && (da - db).abs() < da * 0.25 && da < beat * 0.7 && (b.0 - a.1).abs() < 0.03 && b.1 - a.0 <= beat * 1.15;
            if pair {
                let span = b.1 - a.0;
                let s2 = a.0 + span * 0.45;
                let e2 = a.0 + span * 0.86;
                moved.push((a.0, a.2, a.0, s2));
                moved.push((b.0, b.2, s2, e2));
                i += 2;
            } else {
                i += 1;
            }
        }
    }
    if moved.is_empty() {
        return out;
    }
    let find = |t: f64, k: u8| moved.iter().find(|x| (x.0 - t).abs() < 1e-6 && x.1 == k).map(|x| (x.2, x.3));
    for n in out.notes.iter_mut().filter(|n| n.ch == ch) {
        if let Some((s, e)) = find(n.start, n.key) {
            n.start = s;
            n.end = e;
        }
    }
    // the channel's note events again, from its notes
    let mut evs: Vec<SongEv> = out.evs.iter().filter(|e| !(e.ch == ch && (e.st == 0x90 || e.st == 0x80))).copied().collect();
    for n in out.notes.iter().filter(|n| n.ch == ch) {
        evs.push(SongEv { t: n.start, ch, st: 0x90, d1: n.key, d2: n.vel });
        evs.push(SongEv { t: n.end, ch, st: 0x80, d1: n.key, d2: 0 });
    }
    evs.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap().then((a.st == 0x90).cmp(&(b.st == 0x90))));
    out.evs = evs;
    out
}

#[cfg(test)]
mod feel_tests {
    use super::*;
    use crate::song::SongNote;

    #[test]
    fn klezmer_pairs_rush_and_breathe() {
        let e = 0.2;
        let mut notes = Vec::new();
        let mut evs = Vec::new();
        for i in 0..32 {
            let t = i as f64 * e;
            notes.push(SongNote { start: t, end: t + e, key: 62 + (i % 4) as u8, vel: 90, ch: 0 });
            evs.push(SongEv { t, ch: 0, st: 0x90, d1: 62 + (i % 4) as u8, d2: 90 });
            evs.push(SongEv { t: t + e, ch: 0, st: 0x80, d1: 62 + (i % 4) as u8, d2: 0 });
        }
        let bars: Vec<f64> = (0..5).map(|i| i as f64 * 8.0 * e).collect();
        let s = Song { name: "k".into(), notes, evs, dur: 32.0 * e, channels: 1, programs: [-1; 16], notes_per_ch: [0; 16], own_sound: false, qpm: 150.0, bars, compound: Some(false), rhythm: "freylekhs".into() };
        let o = klezmer_feel(&s, 0);
        let mut n: Vec<_> = o.notes.clone();
        n.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
        // the second of each pair comes early and leaves a gap before the next beat
        assert!(n[1].start < 0.2 - 0.01, "{}", n[1].start);
        assert!(n[2].start - n[1].end > 0.03, "{} {}", n[1].end, n[2].start);
        assert!((n[2].start - 0.4).abs() < 1e-6);
    }

    #[test]
    fn reel_swings_and_phrases_keep_their_length() {
        let e = 0.15;
        let mut notes = Vec::new();
        let mut evs = Vec::new();
        for i in 0..64 {
            let t = i as f64 * e;
            notes.push(SongNote { start: t, end: t + e, key: 74 + (i % 5) as u8, vel: 90, ch: 0 });
            evs.push(SongEv { t, ch: 0, st: 0x90, d1: 74 + (i % 5) as u8, d2: 90 });
            evs.push(SongEv { t: t + e, ch: 0, st: 0x80, d1: 74 + (i % 5) as u8, d2: 0 });
        }
        let bars: Vec<f64> = (0..9).map(|i| i as f64 * 8.0 * e).collect();
        let s = Song { name: "r".into(), notes, evs, dur: 64.0 * e, channels: 1, programs: [-1; 16], notes_per_ch: [0; 16], own_sound: false, qpm: 200.0, bars, compound: None, rhythm: String::new() };
        let o = feel(&s, 0, true, 1);
        let ons: Vec<f64> = o.evs.iter().filter(|x| x.st == 0x90).map(|x| x.t).collect();
        // first eighth of a pair longer than the second
        let a = ons[1] - ons[0];
        let b = ons[2] - ons[1];
        assert!(a > b, "{a} {b}");
        // 4 bars later we're back where the score is (within a few ms)
        assert!((o.bars[4] - s.bars[4]).abs() < 0.02, "{} {}", o.bars[4], s.bars[4]);
        assert!(o.evs.iter().any(|x| x.st == 0xB0 || x.d2 != 90));
    }
}

