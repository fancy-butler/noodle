// Noodle — "Write it down": a recording of a tune (a YouTube video, a file, your own playing)
// turned into notation. The melody's pitch is tracked every 10 ms (the same McLeod method as
// the tuner, on a band that leaves out the bass), cut into notes where the pitch moves or a new
// note is struck, the beat found from how far apart the notes start, the notes fitted to that
// grid, the key worked out from which notes it spends its time on, and the lot written out as
// an ABC tune — which Noodle can then show, play, slow down, jam with and put chords under.
// Also: which tune it might be, by matching its run of notes against The Session.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

/// The analysis rate: plenty for melodies (they live under ~2.5 kHz) and quick.
const SR: f32 = 16000.0;
const HOP: usize = 160; // 10 ms
const WIN: usize = 640; // 40 ms
const MIN_HZ: f32 = 110.0;
const MAX_HZ: f32 = 2200.0;

/// A note heard: start and end in seconds, and its pitch (MIDI, fractional).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub start: f64,
    pub end: f64,
    pub pitch: f32,
}

/// What came out: the notes, the beat, the metre guess, the key, and the ABC.
#[derive(Clone, Debug)]
pub struct Result {
    pub notes: Vec<Heard>,
    /// seconds per eighth note
    pub unit: f64,
    pub compound: bool,
    pub tonic: u8,
    pub mode: &'static str,
    pub abc: String,
    /// how far the recording's tuning is from A = 440, in cents (it's taken out of the notes)
    pub cents: f32,
}

/// Downmix, filter to the melody's band, and bring to 16 kHz.
fn prepare(l: &[f32], r: &[f32], sr: f32) -> Vec<f32> {
    let n = l.len().min(r.len());
    let step = sr / SR;
    let m = (n as f32 / step) as usize;
    // a first-order high-pass at ~150 Hz and low-pass at ~3 kHz, run at the source rate
    let hp = (-2.0 * std::f32::consts::PI * 150.0 / sr).exp();
    let lp = 1.0 - (-2.0 * std::f32::consts::PI * 3000.0 / sr).exp();
    let mut out = Vec::with_capacity(m + 1);
    let (mut px, mut py, mut low) = (0.0f32, 0.0f32, 0.0f32);
    let mut next = 0.0f32;
    for i in 0..n {
        let x = 0.5 * (l[i] + r[i]);
        let y = hp * (py + x - px);
        px = x;
        py = y;
        low += lp * (y - low);
        if i as f32 >= next {
            out.push(low);
            next += step;
        }
    }
    out
}

/// McLeod's normalised square difference: (hz, clarity) for one window.
fn pitch(x: &[f32], nsdf: &mut [f32]) -> (f32, f32) {
    let n = x.len();
    let max_lag = ((SR / MIN_HZ) as usize).min(n / 2);
    let min_lag = ((SR / MAX_HZ) as usize).max(2);
    for tau in 0..=max_lag {
        let mut acf = 0.0f32;
        let mut m = 0.0f32;
        for i in 0..n - tau {
            acf += x[i] * x[i + tau];
            m += x[i] * x[i] + x[i + tau] * x[i + tau];
        }
        nsdf[tau] = if m > 0.0 { 2.0 * acf / m } else { 0.0 };
    }
    let d = &nsdf[..=max_lag];
    let mut peaks: Vec<(usize, f32)> = Vec::new();
    let mut tau = 1;
    while tau < max_lag && d[tau] > 0.0 {
        tau += 1;
    }
    while tau < max_lag {
        while tau < max_lag && d[tau] <= 0.0 {
            tau += 1;
        }
        let mut best = (tau, d[tau.min(max_lag)]);
        while tau < max_lag && d[tau] > 0.0 {
            if d[tau] > best.1 {
                best = (tau, d[tau]);
            }
            tau += 1;
        }
        if best.0 >= min_lag && best.0 < max_lag && best.1 > 0.0 {
            peaks.push(best);
        }
    }
    let Some(top) = peaks.iter().map(|p| p.1).reduce(f32::max) else { return (0.0, 0.0) };
    let Some(&(t, v)) = peaks.iter().find(|p| p.1 >= top * 0.88) else { return (0.0, 0.0) };
    let (a, b, c) = (d[t - 1], d[t], d[(t + 1).min(max_lag)]);
    let den = a - 2.0 * b + c;
    let shift = if den.abs() > 1e-9 { 0.5 * (a - c) / den } else { 0.0 };
    (SR / (t as f32 + shift), v)
}

/// The pitch track: (midi or NaN when there's no clear note, loudness) every 10 ms.
fn track(x: &[f32]) -> Vec<(f32, f32)> {
    let mut nsdf = vec![0.0; WIN / 2 + 1];
    let mut out = Vec::new();
    let mut i = 0;
    while i + WIN <= x.len() {
        let w = &x[i..i + WIN];
        let level = (w.iter().map(|v| v * v).sum::<f32>() / WIN as f32).sqrt();
        let p = if level < 0.004 {
            f32::NAN
        } else {
            let (hz, cl) = pitch(w, &mut nsdf);
            if hz > 0.0 && cl > 0.72 { 69.0 + 12.0 * (hz / 440.0).log2() } else { f32::NAN }
        };
        out.push((p, level));
        i += HOP;
    }
    out
}

/// Cut the track into notes: a note goes on while the pitch stays within half a semitone of
/// where it settled; a new one starts when it moves, when there's a gap, or when the same
/// pitch is struck again (the loudness jumps).
fn segment(tr: &[(f32, f32)]) -> Vec<Heard> {
    let dt = HOP as f64 / SR as f64;
    // smooth the pitch with a 5-frame median (octave slips and cut/tap blips)
    let med: Vec<f32> = (0..tr.len())
        .map(|i| {
            let mut v: Vec<f32> = tr[i.saturating_sub(2)..(i + 3).min(tr.len())].iter().map(|x| x.0).filter(|x| !x.is_nan()).collect();
            if v.len() < 3 || tr[i].0.is_nan() {
                return f32::NAN;
            }
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v[v.len() / 2]
        })
        .collect();
    let mut out = Vec::new();
    // ps holds the raw pitches; the tracker can slip an octave on a held note, so the note is
    // named in whichever octave it spent most of its time in
    let close = |out: &mut Vec<Heard>, s: usize, e: usize, ps: &[f32]| {
        if e - s >= 4 && !ps.is_empty() {
            let base = ps[0];
            let mut v: Vec<f32> = ps.iter().map(|q| base + ((q - base) - 12.0 * ((q - base) / 12.0).round())).collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let mid = v[v.len() / 2];
            let mut count = std::collections::HashMap::new();
            for q in ps {
                *count.entry(((q - mid) / 12.0).round() as i32).or_insert(0) += 1;
            }
            let oct = count.into_iter().max_by_key(|x| (x.1, x.0)).map(|x| x.0).unwrap_or(0);
            out.push(Heard { start: s as f64 * dt, end: e as f64 * dt, pitch: mid + 12.0 * oct as f32 });
        }
    };
    // re-struck notes: the sound sags to a low point well under the swell before it and
    // swells again after (a tongued, bowed or cut repeat of the same note)
    let lv: Vec<f32> = (0..tr.len()).map(|i| tr[i.saturating_sub(1)..(i + 2).min(tr.len())].iter().map(|x| x.1).sum::<f32>() / 3.0).collect();
    let onset: Vec<bool> = (0..lv.len())
        .map(|i| {
            if i < 3 || i + 6 >= lv.len() || tr[i].0.is_nan() {
                return false;
            }
            let m = lv[i];
            let is_min = lv[i - 2..=i + 2].iter().all(|x| *x >= m);
            let before = lv[i.saturating_sub(12)..i].iter().cloned().fold(0.0, f32::max);
            let after = lv[i + 1..i + 7].iter().cloned().fold(0.0, f32::max);
            is_min && m < before * 0.62 && after > m * 1.35
        })
        .collect();
    // how loud the note in hand usually is (the median over its frames)
    let typical = |s: usize, e: usize| {
        let mut lv: Vec<f32> = tr[s..e].iter().map(|x| x.1).collect();
        lv.sort_by(|a, b| a.partial_cmp(b).unwrap());
        lv[lv.len() / 2]
    };
    // (start, pitches, unvoiced frames since the last voiced one)
    let mut cur: Option<(usize, Vec<f32>, usize)> = None;
    for i in 0..med.len() {
        let raw = med[i];
        match cur.take() {
            Some((s, mut ps, gap)) => {
                // the tracker slipping an octave on a held note is the same note
                let base = ps[0];
                let fold1 = |q: f32| base + ((q - base) - 12.0 * ((q - base) / 12.0).round());
                let mut sorted: Vec<f32> = ps.iter().map(|q| fold1(*q)).collect();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let settled = sorted[sorted.len() / 2];
                let fold = |q: f32| if (q - 12.0 - settled).abs() < 0.6 { q - 12.0 } else if (q + 12.0 - settled).abs() < 0.6 { q + 12.0 } else { q };
                let ty = typical(s, i);
                // the note really stopped if its sound fell to a fifth of how loud it was;
                // a drum hit or a pumping mix only takes a bite out of it
                let low = tr[i.saturating_sub(gap + 3).max(s)..=i].iter().map(|x| x.1).fold(f32::MAX, f32::min);
                let cut = low < ty * 0.2 && i >= s + 6;
                if raw.is_nan() {
                    if gap >= 10 || (cut && tr[i].1 < ty * 0.2) {
                        close(&mut out, s, i - gap, &ps);
                    } else {
                        cur = Some((s, ps, gap + 1));
                    }
                    continue;
                }
                let p = fold(raw);
                let attack = (cut && tr[i].1 > low * 2.5) || (onset[i] && i >= s + 5);
                // a new pitch only counts once it has lasted 3 frames (30 ms): a blip of the
                // band under a held note doesn't cut it in two
                let moved = (p - settled).abs() > 0.6
                    && (i + 2 < med.len())
                    && med[i + 1..i + 3].iter().all(|q| !q.is_nan() && (fold(*q) - settled).abs() > 0.6);
                if moved || attack {
                    close(&mut out, s, i - gap, &ps);
                    cur = Some((i, vec![raw], 0));
                } else {
                    if (p - settled).abs() <= 0.6 {
                        ps.push(raw);
                    }
                    cur = Some((s, ps, 0));
                }
            }
            None if !raw.is_nan() => cur = Some((i, vec![raw], 0)),
            None => {}
        }
    }
    if let Some((s, ps, gap)) = cur {
        close(&mut out, s, med.len() - gap, &ps);
    }
    out
}

/// The eighth-note length: the most common gap between note starts (allowing for quarters
/// and dotted ones), refined to the mean of the gaps near it.
fn find_unit(notes: &[Heard]) -> f64 {
    let gaps: Vec<f64> = notes.windows(2).map(|w| w[1].start - w[0].start).filter(|g| *g > 0.05 && *g < 1.2).collect();
    if gaps.is_empty() {
        return 0.25;
    }
    // score each candidate unit by how well all gaps sit on whole multiples of it
    let mut best = (f64::MIN, 0.15);
    let mut u = 0.07;
    while u < 0.45 {
        let mut s = 0.0;
        for g in &gaps {
            let k = (g / u).round().max(1.0);
            let err = (g / u - k).abs();
            if k <= 4.0 {
                s += (1.0 - err * 2.5).max(-0.5) / k.sqrt();
            }
        }
        if s > best.0 {
            best = (s, u);
        }
        u += 0.002;
    }
    let u = best.1;
    let near: Vec<f64> = gaps.iter().filter(|g| (*g / u - 1.0).abs() < 0.25).cloned().collect();
    if near.len() >= 3 { near.iter().sum::<f64>() / near.len() as f64 } else { u }
}

/// Jigs or reels: do the strong notes come every three eighths or every four?
fn find_compound(notes: &[Heard], unit: f64) -> bool {
    // a pulse train weighted by note length, and its self-similarity at 3 and 4 units' lag
    // (and their doubles)
    let n = ((notes.last().map(|x| x.end).unwrap_or(0.0)) / unit).ceil() as usize + 1;
    let mut pulse = vec![0.0f64; n];
    for h in notes {
        let i = (h.start / unit).round() as usize;
        if i < n {
            pulse[i] += (h.end - h.start) / unit;
        }
    }
    let ac = |lag: usize| (0..n.saturating_sub(lag)).map(|i| pulse[i] * pulse[i + lag]).sum::<f64>();
    let three = ac(3) + ac(6) * 0.5;
    let four = ac(4) + ac(8) * 0.5;
    // and how long the notes are: jigs are full of dotted quarters (3), reels of quarters (2)
    let (mut n2, mut n3) = (0.0f64, 0.0f64);
    for w in notes.windows(2) {
        let k = ((w[1].start - w[0].start) / unit).round();
        if k == 2.0 {
            n2 += 1.0;
        } else if k == 3.0 {
            n3 += 1.0;
        }
    }
    let lengths = ((n3 + 1.0) / (n2 + 1.0)).ln().clamp(-1.0, 1.0) * 0.25;
    (three / four.max(1e-9)).ln() + lengths > 0.06
}

/// Key and mode from the notes' time-weighted pitch classes, leaning on the last note.
fn find_key(notes: &[Heard]) -> (u8, &'static str) {
    let mut w = [0.0f64; 12];
    for h in notes {
        w[(h.pitch.round() as i32).rem_euclid(12) as usize] += h.end - h.start;
    }
    let last = notes.last().map(|h| (h.pitch.round() as i32).rem_euclid(12) as u8);
    let modes: [(&str, [u8; 7]); 4] = [("Major (Ionian)", [0, 2, 4, 5, 7, 9, 11]), ("Mixolydian", [0, 2, 4, 5, 7, 9, 10]), ("Dorian", [0, 2, 3, 5, 7, 9, 10]), ("Natural minor (Aeolian)", [0, 2, 3, 5, 7, 8, 10])];
    let total: f64 = w.iter().sum::<f64>().max(1e-9);
    let mut best = (f64::MIN, 0u8, modes[0].0);
    for tonic in 0..12u8 {
        for (mi, (name, steps)) in modes.iter().enumerate() {
            let inside: f64 = steps.iter().map(|s| w[((tonic + s) % 12) as usize]).sum();
            let mut s = inside / total * 3.0 - (total - inside) / total * 4.0;
            s += w[tonic as usize] / total * 1.5 + w[((tonic + 7) % 12) as usize] / total * 0.6;
            if last == Some(tonic) {
                s += 0.35;
            }
            s -= mi as f64 * 0.02; // a tie goes to the commoner mode
            if s > best.0 {
                best = (s, tonic, name);
            }
        }
    }
    (best.1, best.2)
}

/// ABC for a key: the K: field.
fn abc_key(tonic: u8, mode: &str) -> String {
    const SHARP: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
    let m = match mode {
        "Mixolydian" => "Mix",
        "Dorian" => "Dor",
        "Natural minor (Aeolian)" => "m",
        _ => "",
    };
    format!("{}{}", SHARP[tonic as usize], m)
}

/// A note name in ABC, spelled for the key (sharps or flats as the key signature has them),
/// with an accidental when it's outside the key.
fn abc_note(key: i32, tonic: u8, mode: &str) -> String {
    // the key's major-scale signature: how many sharps (+) or flats (−)
    let major_tonic = match mode {
        "Mixolydian" => (tonic + 5) % 12,
        "Dorian" => (tonic + 10) % 12,
        "Natural minor (Aeolian)" => (tonic + 3) % 12,
        _ => tonic,
    };
    let fifths = [0, -5, 2, -3, 4, -1, 6, 1, -4, 3, -2, 5][major_tonic as usize];
    let flats = fifths < 0;
    let pc = key.rem_euclid(12);
    let oct = key.div_euclid(12) - 1;
    // the letter and its accidental relative to the key signature
    let (letter, acc): (usize, i32) = if flats {
        [(0, 0), (1, -1), (1, 0), (2, -1), (2, 0), (3, 0), (4, -1), (4, 0), (5, -1), (5, 0), (6, -1), (6, 0)][pc as usize]
    } else {
        [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (3, 0), (3, 1), (4, 0), (4, 1), (5, 0), (5, 1), (6, 0)][pc as usize]
    };
    // the signature's accidental on this letter
    let order_sharp = [3, 0, 4, 1, 5, 2, 6]; // F C G D A E B
    let order_flat = [6, 2, 5, 1, 4, 0, 3]; // B E A D G C F
    let sig = if fifths > 0 {
        if order_sharp[..fifths as usize].contains(&letter) { 1 } else { 0 }
    } else if fifths < 0 {
        if order_flat[..(-fifths) as usize].contains(&letter) { -1 } else { 0 }
    } else {
        0
    };
    let mark = if acc == sig {
        ""
    } else {
        match acc {
            1 => "^",
            -1 => "_",
            _ => "=",
        }
    };
    let l = ['C', 'D', 'E', 'F', 'G', 'A', 'B'][letter];
    // B♯/C♭ edges don't come up with this spelling; octave from MIDI: C4 = "C", C5 = "c"
    let name = match oct {
        o if o <= 4 => format!("{}{}", l, ",".repeat((4 - o).max(0) as usize)),
        o => format!("{}{}", l.to_ascii_lowercase(), "'".repeat((o - 5).max(0) as usize)),
    };
    format!("{mark}{name}")
}

/// Fit the notes to the grid and write the ABC (L:1/8; bars of 6 or 8 eighths).
fn write_abc(notes: &[Heard], unit: f64, compound: bool, tonic: u8, mode: &str, title: &str) -> String {
    let bar = if compound { 6 } else { 8 };
    let t0 = notes.first().map(|h| h.start).unwrap_or(0.0);
    let qpm = if compound { 60.0 / (unit * 3.0) } else { 60.0 / (unit * 2.0) };
    let mut body = String::new();
    let mut pos = 0i64; // in eighths from the first note
    let mut in_bar = 0i64;
    let mut bars_on_line = 0;
    for (i, h) in notes.iter().enumerate() {
        let start = ((h.start - t0) / unit).round() as i64;
        // a rest when there's a gap
        if start > pos {
            let mut gap = start - pos;
            while gap > 0 {
                let take = gap.min(bar - in_bar);
                body.push_str(&format!("z{}", if take == 1 { String::new() } else { take.to_string() }));
                gap -= take;
                in_bar += take;
                if in_bar >= bar {
                    body.push_str(if bars_on_line == 3 { "|\n" } else { "|" });
                    bars_on_line = (bars_on_line + 1) % 4;
                    in_bar = 0;
                }
            }
            pos = start;
        }
        let next = notes.get(i + 1).map(|n| ((n.start - t0) / unit).round() as i64);
        let held = ((h.end - h.start) / unit).round().max(1.0) as i64;
        let mut len = next.map(|n| (n - pos).max(1)).unwrap_or(held).min(held.max(1) + 1).max(1);
        let name = abc_note(h.pitch.round() as i32, tonic, mode);
        // split at bar lines with a tie
        while len > 0 {
            let take = len.min(bar - in_bar);
            body.push_str(&name);
            if take > 1 {
                body.push_str(&take.to_string());
            }
            len -= take;
            in_bar += take;
            pos += take;
            if len > 0 {
                body.push('-');
            }
            if in_bar >= bar {
                body.push_str(if bars_on_line == 3 { "|\n" } else { "|" });
                bars_on_line = (bars_on_line + 1) % 4;
                in_bar = 0;
            } else if compound && in_bar % 3 == 0 || !compound && in_bar % 2 == 0 {
                body.push(' ');
            }
        }
    }
    if in_bar > 0 {
        body.push_str("|]");
    }
    format!(
        "X:1\nT:{title}\nR:{}\nM:{}\nL:1/8\nQ:{}={:.0}\nK:{}\n{}\n",
        if compound { "jig" } else { "reel" },
        if compound { "6/8" } else { "4/4" },
        if compound { "3/8" } else { "1/4" },
        qpm,
        abc_key(tonic, mode),
        body.trim_end()
    )
}

/// Write down the melody of a recording (`from`..`to` seconds of it).
pub fn transcribe(l: &[f32], r: &[f32], sr: f32, from: f64, to: f64, title: &str) -> std::result::Result<Result, String> {
    let a = ((from.max(0.0)) * sr as f64) as usize;
    let b = ((to * sr as f64) as usize).min(l.len()).min(r.len());
    if b <= a + (sr as usize) {
        return Err("That's too short to write down — give it a few seconds at least.".into());
    }
    let x = prepare(&l[a..b], &r[a..b], sr);
    let tr = track(&x);
    if std::env::var_os("TRANSCRIBE_DEBUG").is_some() {
        for (i, f) in tr.iter().enumerate().take(80).skip(5) {
            eprintln!("{:.2} {:.2} {:.4}", i as f64 * 0.01, f.0, f.1);
        }
    }
    let mut notes = segment(&tr);
    if std::env::var_os("TRANSCRIBE_DEBUG").is_some() {
        for h in notes.iter().take(8) {
            eprintln!("seg {:.2}-{:.2} {:.2}", h.start, h.end, h.pitch);
        }
    }
    if notes.len() < 6 {
        return Err("Noodle couldn't hear a clear melody there. It works best on one instrument playing the tune (whistle, fiddle, flute, voice…) without much else over it.".into());
    }
    // the recording's own tuning (pipes, old recordings, a whistle pushed sharp): the average
    // offset of every note from the nearest semitone, by time, taken out before naming notes
    let cents = {
        let (mut sx, mut sy) = (0.0f64, 0.0f64);
        for h in &notes {
            let a = (h.pitch as f64).fract() * std::f64::consts::TAU;
            let w = h.end - h.start;
            sx += a.cos() * w;
            sy += a.sin() * w;
        }
        let ang = sy.atan2(sx) / std::f64::consts::TAU; // −0.5 … 0.5 of a semitone
        (ang * 100.0) as f32
    };
    for h in &mut notes {
        h.start += from;
        h.end += from;
        h.pitch -= cents / 100.0;
    }
    // notes that split in two by a wobble (same pitch, no gap) join back up
    let mut joined: Vec<Heard> = Vec::with_capacity(notes.len());
    for h in notes {
        if let Some(l) = joined.last_mut() {
            if l.pitch.round() == h.pitch.round() && h.start - l.end < 0.012 && (l.end - l.start) < 0.06 {
                l.end = h.end;
                continue;
            }
        }
        joined.push(h);
    }
    // a short note well below the notes either side of it is the band (a guitar chord, the
    // bass) leaking through, not the tune: the note before it carries on instead
    let mut notes = joined;
    let mut i = 1;
    while i + 1 < notes.len() {
        let (p, c, n) = (notes[i - 1].pitch, notes[i].pitch, notes[i + 1].pitch);
        if c < p - 7.5 && c < n - 7.5 && notes[i].end - notes[i].start < 0.3 {
            notes[i - 1].end = notes[i].end;
            notes.remove(i);
        } else {
            i += 1;
        }
    }
    // a very short note on the way between two others is the slide from one to the next
    let mut i = 1;
    while i + 1 < notes.len() {
        let (p, c, n) = (notes[i - 1].pitch.round(), notes[i].pitch.round(), notes[i + 1].pitch.round());
        if notes[i].end - notes[i].start < 0.065 && ((p < c && c < n) || (p > c && c > n)) {
            notes[i + 1].start = notes[i].start;
            notes.remove(i);
        } else {
            i += 1;
        }
    }
    // and the first or last note, if it's far below its one neighbour
    if notes.len() > 2 && notes[0].pitch < notes[1].pitch - 7.5 {
        notes.remove(0);
    }
    if notes.len() > 2 {
        let k = notes.len();
        if notes[k - 1].pitch < notes[k - 2].pitch - 7.5 {
            notes.pop();
        }
    }
    let unit = find_unit(&notes);
    let compound = find_compound(&notes, unit);
    let (tonic, mode) = find_key(&notes);
    let abc = write_abc(&notes, unit, compound, tonic, mode, title);
    Ok(Result { notes, unit, compound, tonic, mode, abc, cents })
}

/// A tune's run of notes, ready to match: the steps between notes (in semitones, folded into
/// an octave either way so a note played an octave off still matches), repeated notes merged.
pub fn steps_of(keys: &[i32]) -> Vec<i8> {
    let mut v: Vec<i32> = Vec::new();
    for &k in keys {
        if v.last() != Some(&k) {
            v.push(k);
        }
    }
    v.windows(2)
        .map(|w| {
            let d = (w[1] - w[0]).rem_euclid(12);
            (if d > 6 { d - 12 } else { d }) as i8
        })
        .collect()
}

/// Runs of four steps, packed.
fn grams(s: &[i8]) -> Vec<u32> {
    s.windows(4).map(|w| w.iter().fold(0u32, |a, x| a * 13 + (*x as i32 + 6) as u32)).collect()
}

/// How alike two tunes' runs of notes are: the share of the recording's four-step runs that
/// the tune has too.
pub fn likeness(heard: &[i8], tune: &[i8]) -> f32 {
    let h = grams(heard);
    if h.is_empty() {
        return 0.0;
    }
    let mut t = grams(tune);
    t.sort_unstable();
    t.dedup();
    let hits = h.iter().filter(|g| t.binary_search(g).is_ok()).count();
    hits as f32 / h.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A melody played on a bright, reedy tone at `bpm` (quarters), eighth-note units.
    fn play(tune: &[(i32, u32)], bpm: f64, sr: f32) -> Vec<f32> {
        let unit = 60.0 / bpm / 2.0;
        let mut out = Vec::new();
        for &(k, n) in tune {
            let len = (unit * n as f64 * sr as f64) as usize;
            let hz = 440.0 * 2f64.powf((k as f64 - 69.0) / 12.0);
            for i in 0..len {
                let t = i as f64 / sr as f64;
                // a short attack and a little gap at the end, like a tongued note
                let env = (t / 0.01).min(1.0) * if i + (0.02 * sr as f64) as usize > len { 0.1 } else { 1.0 };
                let s = (2.0 * std::f64::consts::PI * hz * t).sin() + 0.4 * (4.0 * std::f64::consts::PI * hz * t).sin() + 0.2 * (6.0 * std::f64::consts::PI * hz * t).sin();
                out.push((s * env * 0.25) as f32);
            }
        }
        out
    }

    #[test]
    fn a_reel_is_written_down() {
        // D major, eighths with a quarter at the end of each bar
        let tune = [(62, 1), (66, 1), (69, 1), (66, 1), (74, 1), (66, 1), (69, 2), (67, 1), (71, 1), (74, 1), (71, 1), (67, 1), (71, 1), (74, 2), (69, 1), (73, 1), (76, 1), (73, 1), (69, 1), (73, 1), (76, 2), (74, 1), (78, 1), (74, 1), (69, 1), (66, 1), (69, 1), (62, 2)];
        let sr = 48000.0;
        let x = play(&tune, 110.0, sr);
        let r = transcribe(&x, &x, sr, 0.0, x.len() as f64 / sr as f64, "Test reel").unwrap();
        let got: Vec<i32> = r.notes.iter().map(|h| h.pitch.round() as i32).collect();
        let want: Vec<i32> = tune.iter().map(|t| t.0).collect();
        assert_eq!(got, want, "the pitches");
        assert!((r.unit - 60.0 / 110.0 / 2.0).abs() < 0.02, "the eighth: {}", r.unit);
        assert!(!r.compound);
        assert_eq!((r.tonic, r.mode), (2, "Major (Ionian)"));
        assert!(r.abc.contains("K:D\n"), "{}", r.abc);
        // the ABC reads back as the same notes
        let (song, _) = crate::abc::to_song(&r.abc, 0, 0).unwrap();
        let back: Vec<i32> = song.notes.iter().filter(|n| n.ch == 0).map(|n| n.key as i32).collect();
        assert_eq!(back, want, "{}", r.abc);
    }

    #[test]
    fn a_jig_is_heard_in_threes() {
        let bar = [(67, 2), (67, 1), (67, 1), (69, 1), (71, 1), (69, 2), (69, 1), (69, 1), (71, 1), (74, 1)];
        let tune: Vec<(i32, u32)> = bar.iter().chain(bar.iter()).chain(bar.iter()).cloned().collect();
        let sr = 48000.0;
        let x = play(&tune, 180.0, sr);
        let r = transcribe(&x, &x, sr, 0.0, x.len() as f64 / sr as f64, "Test jig").unwrap();
        assert!(r.compound, "{}", r.abc);
        assert!(r.abc.contains("M:6/8"));
    }

    #[test]
    fn matching_tolerates_octave_slips() {
        let a = steps_of(&[62, 66, 69, 66, 74, 66, 69, 67, 71, 74, 71]);
        let b = steps_of(&[62, 66, 69, 66, 62, 66, 69, 67, 71, 74, 71]); // one note an octave down
        assert!(likeness(&a, &b) > 0.3);
        assert!(likeness(&a, &a) > 0.99);
        let other = steps_of(&[60, 62, 64, 65, 67, 69, 71, 72, 74]);
        assert!(likeness(&a, &other) < 0.2);
    }
}

#[cfg(test)]
mod probe {
    /// TRANSCRIBE_WAV=file: print what Noodle writes down.
    #[test]
    #[ignore]
    fn write_down_a_file() {
        let f = std::env::var("TRANSCRIBE_WAV").unwrap();
        let (l, r, sr) = crate::rec_build::decode(std::path::Path::new(&f)).unwrap();
        let secs = l.len() as f64 / sr as f64;
        let res = super::transcribe(&l, &r, sr as f32, 0.0, secs, "Probe").unwrap();
        let names: Vec<String> = res.notes.iter().map(|h| format!("{}{:+.0}", crate::theory::note_name_oct(h.pitch.round() as u8), (h.pitch - h.pitch.round()) * 100.0)).collect();
        eprintln!("{} notes (tuning {:+.0} cents): {}", res.notes.len(), res.cents, names.join(" "));
        for h in res.notes.iter().take(16) {
            eprintln!("{:.3}-{:.3} {}", h.start, h.end, crate::theory::note_name_oct(h.pitch.round() as u8));
        }
        eprintln!("unit {:.3}", res.unit);
        eprintln!("{}", res.abc);
    }
}
