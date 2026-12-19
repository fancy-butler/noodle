// Noodle — reading staff notation off a page: printed single-line melodies (a tune book, a
// session sheet) on treble or bass staves, in; ABC out, to check and play.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// How: the page goes to black and white and is straightened (a slight tilt from a photo is
// found from how sharply the staff lines line up). Staves are five long lines evenly spaced;
// their spacing (the "staff space", d) is the ruler for everything else. The lines are lifted
// off, leaving the symbols, which are read by their shape against d:
//   stems are tall thin strokes, and a stem's notehead sits at its low end on the left (stem up)
//   or its high end on the right (stem down), filled or hollow; beams and flags at the stem's
//   other end halve the note for each one; a dot beside the head adds half; a whole note is a
//   hollow head with no stem; sharps, flats and naturals sit just left of a head (and, before
//   the first note, make the key signature); rests and bar lines have shapes of their own.
// A notehead's height on the staff, counted in half-spaces from the bottom line, is its pitch.

use crate::jp_read::{binarize, components_of, lift_lines_thin, Comp, Page};

#[derive(Clone, Debug)]
pub struct Staff {
    /// the five lines' heights, top to bottom
    pub lines: [f32; 5],
    /// staff space (line to line)
    pub d: f32,
    pub x0: i32,
    pub x1: i32,
    /// the bottom line's note as a diatonic number (C0 = 0, D0 = 1 … ; E4 = 30 treble, G2 = 18 bass)
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Acc {
    Sharp,
    Flat,
    Natural,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Sym {
    /// a note: diatonic number, its accidental (if written), its length in 16ths, the x
    Note { dn: i32, acc: Option<Acc>, len16: u32, x: f32 },
    Rest { len16: u32, x: f32 },
    Bar { x: f32 },
}

pub struct Score {
    /// sharps (+) or flats (−) in the key signature
    pub key: i32,
    pub staves: Vec<(Staff, Vec<Sym>)>,
}

// ---------------------------------------------------------------- the page

/// How far the page leans (radians): the shear that lines the ink up into the sharpest rows.
pub(crate) fn skew(ink: &[bool], w: usize, h: usize) -> f32 {
    // look at a sample of the ink (every 2nd pixel) for speed
    // only ink in horizontal runs of 6 px or more (staff lines, beams): they're what's level
    // when the page is, while note heads and stems smear the score
    let mut pts: Vec<(f32, f32)> = Vec::new();
    for y in 0..h {
        let mut x = 0;
        while x < w {
            if !ink[y * w + x] {
                x += 1;
                continue;
            }
            let s = x;
            while x < w && ink[y * w + x] {
                x += 1;
            }
            if x - s >= 6 {
                pts.extend((s..x).step_by(2).map(|xx| (xx as f32, y as f32)));
            }
        }
    }
    if pts.len() < 100 {
        return 0.0;
    }
    let score = |a: f32| {
        let t = a.tan();
        let mut rows = vec![0u32; h + 1];
        for (x, y) in &pts {
            let yy = y - x * t;
            if yy >= 0.0 && (yy as usize) < h {
                rows[yy as usize] += 1;
            }
        }
        rows.iter().map(|c| (*c as f64) * (*c as f64)).sum::<f64>()
    };
    let mut best = (0.0f32, score(0.0));
    let mut a = -3.0f32;
    while a <= 3.0 {
        let r = a.to_radians();
        let s = score(r);
        if s > best.1 {
            best = (r, s);
        }
        a += 0.1;
    }
    // then finer, around the best
    let c = best.0.to_degrees();
    for i in -5..=5 {
        let r = (c + i as f32 * 0.02).to_radians();
        let s = score(r);
        if s > best.1 {
            best = (r, s);
        }
    }
    best.0
}

/// The ink sheared level (small angles: a vertical shear is as good as a rotation).
fn deskew(ink: &[bool], w: usize, h: usize, a: f32) -> Vec<bool> {
    if a.abs() < 0.0005 {
        return ink.to_vec();
    }
    let t = a.tan();
    let mut out = vec![false; w * h];
    for x in 0..w {
        let dy = (x as f32 * t).round() as i32;
        for y in 0..h {
            let sy = y as i32 + dy;
            if sy >= 0 && (sy as usize) < h && ink[sy as usize * w + x] {
                out[y * w + x] = true;
            }
        }
    }
    out
}

/// The staves: rows of long horizontal ink grouped into lines, five evenly spaced lines a staff.
pub fn find_staves(ink: &[bool], w: usize, h: usize) -> Vec<Staff> {
    // each row's longest run of ink, and where it is
    let mut run = vec![(0usize, 0usize, 0usize); h];
    for y in 0..h {
        let mut x = 0;
        while x < w {
            if !ink[y * w + x] {
                x += 1;
                continue;
            }
            let s = x;
            // (bridging pinholes: a photographed or tilted line breaks up here and there)
            loop {
                while x < w && ink[y * w + x] {
                    x += 1;
                }
                let gap = (x..(x + 4).min(w)).find(|&g| ink[y * w + g]);
                match gap {
                    Some(g) => x = g,
                    None => break,
                }
            }
            if x - s > run[y].0 {
                run[y] = (x - s, s, x);
            }
        }
    }
    let longest = run.iter().map(|r| r.0).max().unwrap_or(0);
    let need = (longest as f32 * 0.06).max(60.0) as usize;
    // lines: runs of qualifying rows
    let mut lines: Vec<(f32, usize, usize, usize)> = Vec::new(); // (y centre, x0, x1, longest run)
    let mut y = 0;
    while y < h {
        if run[y].0 < need {
            y += 1;
            continue;
        }
        let s = y;
        let (mut x0, mut x1) = (run[y].1, run[y].2);
        while y < h && run[y].0 >= need {
            x0 = x0.min(run[y].1);
            x1 = x1.max(run[y].2);
            y += 1;
        }
        // the line's own rows: a beam lying along it has much shorter runs (and can make the
        // stretch too thick to be a line, if it's counted)
        let top = (s..y).map(|r| run[r].0).max().unwrap_or(0);
        let rows: Vec<usize> = (s..y).filter(|&r| run[r].0 * 2 >= top).collect();
        if let (Some(&a), Some(&b)) = (rows.first(), rows.last()) {
            if b - a < 8 {
                let c = rows.iter().sum::<usize>() as f32 / rows.len() as f32;
                let (x0, x1) = if y - s <= 8 { (x0, x1) } else { (rows.iter().map(|&r| run[r].1).min().unwrap(), rows.iter().map(|&r| run[r].2).max().unwrap()) };
                // (how much ink the line's best row has, for comparing lines)
                let cover = rows.iter().map(|&r| ink[r * w..(r + 1) * w].iter().filter(|&&i| i).count()).max().unwrap_or(0);
                lines.push((c, x0, x1, cover));
            }
        }
    }
    // staves: five lines in a row, evenly spaced, over the same stretch of page
    let mut out = Vec::new();
    let mut i = 0;
    while i + 5 <= lines.len() {
        let g: Vec<f32> = (0..4).map(|k| lines[i + k + 1].0 - lines[i + k].0).collect();
        let mean = g.iter().sum::<f32>() / 4.0;
        let longest5 = (0..5).map(|k| lines[i + k].3).max().unwrap();
        // (and all five about as long: a beam above the staff is evenly spaced too, but short)
        let even = mean >= 5.0 && g.iter().all(|x| (x - mean).abs() <= mean * 0.2) && (0..5).all(|k| lines[i + k].3 * 3 >= longest5);
        let x0 = (0..5).map(|k| lines[i + k].1).max().unwrap();
        let x1 = (0..5).map(|k| lines[i + k].2).min().unwrap();
        // where the staff really runs: columns where most of its five lines have ink (the
        // longest runs alone can stop short at a break)
        let ys: [f32; 5] = std::array::from_fn(|k| lines[i + k].0);
        let on = |x: usize| {
            ys.iter().filter(|&&ly| (-1i32..=1).any(|o| {
                let yy = ly.round() as i32 + o;
                yy >= 0 && (yy as usize) < h && ink[yy as usize * w + x]
            })).count() >= 4
        };
        let (x0, x1) = if even {
            let mid = (x0 + x1.max(x0)) / 2;
            let bridge = (mean * 1.5) as usize;
            let (mut a, mut b) = (mid, mid);
            let mut miss = 0;
            while a > 0 && miss <= bridge {
                a -= 1;
                if on(a) { miss = 0 } else { miss += 1 }
            }
            a += miss;
            miss = 0;
            while b + 1 < w && miss <= bridge {
                b += 1;
                if on(b) { miss = 0 } else { miss += 1 }
            }
            b -= miss;
            if on(mid) { (a, b) } else { (x0, x1) }
        } else {
            (x0, x1)
        };
        if even && x1 > x0 + 10 * mean as usize {
            out.push(Staff { lines: ys, d: mean, x0: x0 as i32, x1: x1 as i32, bottom: 30 });
            i += 5;
        } else {
            i += 1;
        }
    }
    out
}

// ---------------------------------------------------------------- one blob's shape

fn at(c: &Comp, x: i32, y: i32) -> bool {
    x >= c.x0 && x <= c.x1 && y >= c.y0 && y <= c.y1 && c.mask[((y - c.y0) * c.w() + (x - c.x0)) as usize]
}

/// Ink share in a box (page coordinates), skipping columns in `skip`.
fn density(c: &Comp, x0: i32, x1: i32, y0: i32, y1: i32, skip: (i32, i32)) -> f32 {
    let (mut n, mut k) = (0, 0);
    for y in y0..=y1 {
        for x in x0..=x1 {
            if x >= skip.0 && x <= skip.1 {
                continue;
            }
            n += 1;
            if at(c, x, y) {
                k += 1;
            }
        }
    }
    if n == 0 { 0.0 } else { k as f32 / n as f32 }
}

/// Stems in a blob: columns of ink at least `min_h` tall, grouped (x0, x1, top, bottom).
fn stems(c: &Comp, min_h: f32, max_w: f32) -> Vec<(i32, i32, i32, i32)> {
    let mut cols: Vec<(i32, i32, i32)> = Vec::new(); // (x, top, bottom) of the longest run
    for x in c.x0..=c.x1 {
        let mut best = (0, 0, 0);
        let mut y = c.y0;
        while y <= c.y1 {
            if !at(c, x, y) {
                y += 1;
                continue;
            }
            let s = y;
            while y <= c.y1 && at(c, x, y) {
                y += 1;
            }
            if y - s > best.0 {
                best = (y - s, s, y - 1);
            }
        }
        if best.0 as f32 >= min_h {
            cols.push((x, best.1, best.2));
        }
    }
    let mut out: Vec<(i32, i32, i32, i32)> = Vec::new();
    for (x, t, b) in cols {
        if let Some(l) = out.last_mut() {
            if x == l.1 + 1 {
                l.1 = x;
                l.2 = l.2.min(t);
                l.3 = l.3.max(b);
                continue;
            }
        }
        out.push((x, x, t, b));
    }
    out.retain(|s| ((s.1 - s.0 + 1) as f32) <= max_w);
    out
}

/// Thick runs of ink down a column, between two heights (beams, flags).
fn runs_down(c: &Comp, x: i32, y0: i32, y1: i32, min_t: i32) -> usize {
    let (lo, hi) = (y0.min(y1), y0.max(y1));
    let mut n = 0;
    let mut y = lo;
    while y <= hi {
        if !at(c, x, y) {
            y += 1;
            continue;
        }
        let s = y;
        while y <= hi && at(c, x, y) {
            y += 1;
        }
        if y - s >= min_t {
            n += 1;
        }
    }
    n
}

fn has_hole(c: &Comp) -> bool {
    // paper inside the blob not reachable from its edge
    let (w, h) = (c.w() as usize, c.h() as usize);
    let mut seen = vec![false; w * h];
    let mut st: Vec<usize> = Vec::new();
    for x in 0..w {
        for y in [0, h - 1] {
            st.push(y * w + x);
        }
    }
    for y in 0..h {
        for x in [0, w - 1] {
            st.push(y * w + x);
        }
    }
    while let Some(i) = st.pop() {
        if seen[i] || c.mask[i] {
            continue;
        }
        seen[i] = true;
        let (x, y) = (i % w, i / w);
        if x > 0 {
            st.push(i - 1);
        }
        if x + 1 < w {
            st.push(i + 1);
        }
        if y > 0 {
            st.push(i - w);
        }
        if y + 1 < h {
            st.push(i + w);
        }
    }
    (0..w * h).filter(|i| !seen[*i] && !c.mask[*i]).count() >= 2
}

/// A sharp, flat or natural, from its outline: a flat is a stem with a bowl at the bottom, a
/// natural's strokes sit top-left and bottom-right, a sharp has two strokes all the way.
fn accidental(c: &Comp, d: f32) -> Option<Acc> {
    let (w, h) = (c.w() as f32, c.h() as f32);
    if h < 1.6 * d || h > 3.8 * d || w > 1.85 * d || w < 0.3 * d {
        return None;
    }
    let row = |fy: f32| {
        let y = c.y0 + (h * fy) as i32;
        let xs: Vec<i32> = (c.x0..=c.x1).filter(|x| at(c, *x, y)).collect();
        if xs.is_empty() {
            return (0, 0.0, 0.0);
        }
        // separate strokes in the row
        let parts = 1 + xs.windows(2).filter(|p| p[1] > p[0] + 1).count();
        ((parts) as i32, (xs[0] - c.x0) as f32 / w, (xs[xs.len() - 1] - c.x0) as f32 / w)
    };
    let top = row(0.08);
    let bot = row(0.92);
    let low = row(0.75);
    // (a sharp stands taller than a time signature's digit, which is two spaces)
    if (top.0 >= 2 || (top.0 == 1 && top.1 > 0.15 && top.2 < 0.85 && w > 0.75 * d)) && h >= 2.3 * d {
        return Some(Acc::Sharp);
    }
    // the rest are narrow (a note's head and stem can look like one of these when wide)
    if w > 1.4 * d {
        return None;
    }
    // the top is one thin stroke on the left
    if top.0 == 1 && top.2 < 0.45 {
        // a flat's bottom is its bowl joining the stem: ink from the left; a natural's bottom is
        // its right stroke alone
        if bot.1 > 0.45 {
            return Some(Acc::Natural);
        }
        if low.0 >= 1 && low.2 > 0.6 {
            return Some(Acc::Flat);
        }
        return Some(Acc::Natural);
    }
    if top.0 == 1 && top.1 > 0.5 {
        // a sharp leaning the other way, or a natural drawn wide: the bottom tells
        return Some(if bot.0 >= 2 { Acc::Sharp } else { Acc::Natural });
    }
    None
}

// ---------------------------------------------------------------- reading a staff

fn pitch_dn(st: &Staff, y: f32) -> i32 {
    st.bottom + ((st.lines[4] - y) / (st.d / 2.0)).round() as i32
}

/// The symbols on one staff, left to right, and any key signature at its start.
fn read_staff(st: &Staff, comps: &[Comp]) -> (Vec<Sym>, i32) {
    let d = st.d;
    let (top, bot) = (st.lines[0], st.lines[4]);
    // the blobs belonging to this staff: within 4 spaces above and below
    let mine: Vec<&Comp> = comps
        .iter()
        .filter(|c| (c.cy() >= top - 4.5 * d && c.cy() <= bot + 4.5 * d) && c.x1 >= st.x0 - 2 && c.x0 <= st.x1 + 2)
        .collect();
    // the clef: the first tall blob at the staff's start
    let clef_end = mine
        .iter()
        .filter(|c| c.x0 < st.x0 + (4.0 * d) as i32 && c.h() as f32 > 2.6 * d && c.w() as f32 > 1.2 * d)
        // (the leftmost: a key signature's sharps can come close behind it)
        .min_by_key(|c| c.x0)
        .map(|c| c.x1)
        .unwrap_or(st.x0);
    let mut bottom = 30;
    if let Some(cl) = mine.iter().filter(|c| c.x0 < st.x0 + (4.0 * d) as i32 && c.h() as f32 > 2.6 * d).max_by_key(|c| c.h()) {
        // a bass clef is short and sits high; a treble clef runs well past the staff
        if (cl.h() as f32) < 4.4 * d && cl.cy() < (top + bot) / 2.0 + 0.2 * d {
            bottom = 18;
        }
    }
    let st = &Staff { bottom, ..st.clone() };
    struct Head {
        x: f32,
        y: f32,
        x0: i32,
        x1: i32,
        len16: u32,
    }
    let mut heads: Vec<Head> = Vec::new();
    let mut used = vec![false; mine.len()];
    let mut bars: Vec<f32> = Vec::new();
    let mut rests: Vec<(f32, u32)> = Vec::new();
    let mut merged_sharps = 0;
    for (ci, c) in mine.iter().enumerate() {
        if c.x1 <= clef_end {
            used[ci] = true;
            continue;
        }
        let (w, h) = (c.w() as f32, c.h() as f32);
        // a bar line: thin, from the top line to the bottom one
        // (its width from the columns that run most of its height: bits of staff line can
        // cling to it on a photo)
        let core = || (c.x0..=c.x1).filter(|&x| (c.y0..=c.y1).filter(|&y| at(c, x, y)).count() as f32 >= 0.6 * h).count() as f32;
        if w <= 1.0 * d && (c.y0 as f32 - top).abs() < 0.5 * d && (c.y1 as f32 - bot).abs() < 0.5 * d && core() <= 0.6 * d && core() >= 1.0 {
            bars.push(c.cx());
            used[ci] = true;
            continue;
        }
        // the time signature: near the start, its digits fill the staff from the top line to
        // the bottom (one blob or two stacked), and they're solid (a note is mostly stem)
        if c.x0 < clef_end + (9.0 * d) as i32 && w >= 0.8 * d && w <= 2.2 * d && c.fill() > 0.33 {
            let top_al = (c.y0 as f32 - top).abs() < 0.4 * d;
            let bot_al = (c.y1 as f32 - bot).abs() < 0.4 * d;
            let mid = (top + bot) / 2.0;
            if (top_al && bot_al) || (top_al && (c.y1 as f32 - mid).abs() < 0.35 * d) || (bot_al && (c.y0 as f32 - mid).abs() < 0.35 * d) {
                used[ci] = true;
                continue;
            }
        }
        // a sharp, flat or natural: narrow, and shaped like one (left for after the notes)
        let acc = accidental(c, d);
        if (w <= 1.05 * d && acc.is_some()) || acc == Some(Acc::Sharp) || (w <= 1.4 * d && acc == Some(Acc::Flat)) {
            continue;
        }
        // sharps of a key signature run together: their uprights come in close pairs (a note
        // group's stems are well apart)
        if c.x0 < clef_end + (6.0 * d) as i32 && (2.5 * d..=5.0 * d).contains(&h) && w <= 4.2 * d {
            let ss = stems(c, 2.0 * d, 0.45 * d);
            let xs: Vec<f32> = ss.iter().map(|s| (s.0 + s.1) as f32 / 2.0).collect();
            if xs.len() >= 4 && xs.len() % 2 == 0 && xs.chunks(2).all(|p| p[1] - p[0] < 0.8 * d) && xs.windows(2).skip(1).step_by(2).all(|p| p[1] - p[0] < 1.4 * d) {
                merged_sharps += xs.len() as i32 / 2;
                used[ci] = true;
                continue;
            }
        }
        let ss = stems(c, 2.2 * d, 0.45 * d);
        if !ss.is_empty() && h >= 2.4 * d {
            for (k, s) in ss.iter().enumerate() {
                let sx = (s.0 + s.1) as f32 / 2.0;
                let skip = (s.0 - 1, s.1 + 1);
                // the head at the bottom, left of the stem (stem up), or at the top, right (down)
                let hw = (1.35 * d) as i32;
                let up = density(c, s.0 - hw, s.0 - 1, s.3 - (0.9 * d) as i32, s.3 + (0.15 * d) as i32, skip);
                let down = density(c, s.1 + 1, s.1 + hw, s.2 - (0.15 * d) as i32, s.2 + (0.9 * d) as i32, skip);
                let (stem_up, dens) = if up >= down { (true, up) } else { (false, down) };
                if dens < 0.22 {
                    continue;
                }
                // the head's rows: where the ink beside the stem is at least half a space wide
                let (bx0, bx1) = if stem_up { (s.0 - hw, s.0 - 1) } else { (s.1 + 1, s.1 + hw) };
                let (by0, by1) = if stem_up { (s.3 - (1.2 * d) as i32, s.3 + (0.3 * d) as i32) } else { (s.2 - (0.3 * d) as i32, s.2 + (1.2 * d) as i32) };
                let rows: Vec<i32> = (by0..=by1).filter(|y| (bx0..=bx1).filter(|x| at(c, *x, *y)).count() as f32 >= 0.45 * d).collect();
                if rows.is_empty() {
                    continue;
                }
                let hy = (rows[0] + rows[rows.len() - 1]) as f32 / 2.0;
                // filled or hollow: the middle of the head
                let mid = density(c, bx0 + (0.35 * d) as i32, bx1 - (0.35 * d) as i32, hy as i32 - (d * 0.15) as i32, hy as i32 + (d * 0.15) as i32, skip);
                let filled = mid > 0.55;
                // beams or flags: thick runs beside the stem at its other end
                // (not so far along the stem that the probe reaches its own head)
                let reach = ((2.6 * d).min((s.3 - s.2) as f32 - 1.25 * d)).max(0.6 * d) as i32;
                let (end, inward) = if stem_up { (s.2, s.2 + reach) } else { (s.3, s.3 - reach) };
                let probe = |dx: f32| {
                    let x = if dx > 0.0 { s.1 + (dx * d) as i32 } else { s.0 + (dx * d) as i32 };
                    runs_down(c, x, end, inward, (0.25 * d).max(2.0) as i32)
                };
                let beams = if ss.len() > 1 {
                    // beamed: towards the neighbouring stems
                    let l = if k > 0 { probe(-0.4) } else { 0 };
                    let r = if k + 1 < ss.len() { probe(0.4) } else { 0 };
                    l.max(r)
                } else {
                    // a flag hangs off the stem's right
                    let f = runs_down(c, s.1 + (0.45 * d) as i32, end, inward, (0.15 * d).max(2.0) as i32);
                    f.min(3)
                };
                let base = if filled { 4 } else { 8 };
                let len16 = if filled { (base >> beams.min(2)).max(1) } else { base };
                heads.push(Head { x: if stem_up { sx - 0.65 * d } else { sx + 0.65 * d }, y: hy, x0: bx0, x1: bx1, len16 });
            }
            used[ci] = true;
            continue;
        }
        // a whole note: a hollow oval, no stem
        // (lifting the staff lines can break its ring where it touches them: then an empty middle
        // will do)
        let empty_mid = density(c, c.x0 + (w * 0.3) as i32, c.x1 - (w * 0.3) as i32, c.y0 + (h * 0.3) as i32, c.y1 - (h * 0.3) as i32, (-1, -1)) < 0.25;
        if (1.1 * d..=2.3 * d).contains(&w) && (0.55 * d..=1.35 * d).contains(&h) && (has_hole(c) || (empty_mid && c.fill() < 0.6)) {
            heads.push(Head { x: c.cx(), y: c.cy(), x0: c.x0, x1: c.x1, len16: 16 });
            used[ci] = true;
            continue;
        }
        // a whole or half rest: a filled block on the 2nd line down (whole, hanging) or the
        // middle line (half, sitting)
        if (0.8 * d..=1.6 * d).contains(&w) && (0.3 * d..=0.75 * d).contains(&h) && c.fill() > 0.75 {
            let hangs = (c.y0 as f32 - st.lines[1]).abs() < 0.3 * d;
            rests.push((c.cx(), if hangs { 16 } else { 8 }));
            used[ci] = true;
            continue;
        }
        // a quarter rest: a tall zigzag in the middle of the staff
        if (2.0 * d..=3.4 * d).contains(&h) && (0.5 * d..=1.3 * d).contains(&w) && c.cy() > top + 0.8 * d && c.cy() < bot - 0.8 * d && accidental(c, d).is_none() {
            rests.push((c.cx(), 4));
            used[ci] = true;
            continue;
        }
        // an eighth rest: shorter, a blob at its top left
        if (1.2 * d..2.0 * d).contains(&h) && (0.5 * d..=1.3 * d).contains(&w) && c.cy() > top && c.cy() < bot && c.fill() < 0.6 {
            let tl = density(c, c.x0, c.x0 + (w * 0.5) as i32, c.y0, c.y0 + (h * 0.35) as i32, (-1, -1));
            if tl > 0.4 {
                rests.push((c.cx(), 2));
                used[ci] = true;
                continue;
            }
        }
    }
    heads.sort_by(|a, b| a.x.total_cmp(&b.x));
    // accidentals and dots, by where they sit against the heads
    let first_head = heads.first().map(|h| h.x0).unwrap_or(st.x1);
    let mut key = merged_sharps;
    let mut accs: Vec<(usize, Acc)> = Vec::new();
    let mut dotted = vec![false; heads.len()];
    for (ci, c) in mine.iter().enumerate() {
        if used[ci] {
            continue;
        }
        let (w, h) = (c.w() as f32, c.h() as f32);
        // a dot beside a head (not above or below it: those are staccato)
        if w <= 0.6 * d && h <= 0.6 * d && w >= 0.25 * d && h >= 0.25 * d && c.fill() > 0.45 {
            if let Some(i) = heads.iter().position(|hd| c.x0 > hd.x1 && (c.x0 - hd.x1) as f32 <= 1.3 * d && (c.cy() - hd.y).abs() <= 0.75 * d) {
                dotted[i] = true;
            }
            continue;
        }
        if let Some(a) = accidental(c, d) {
            if c.x1 < first_head - (0.2 * d) as i32 && !heads.iter().any(|hd| hd.x0 > c.x1 && (hd.x0 - c.x1) as f32 <= 1.0 * d && (hd.y - c.cy()).abs() < 1.2 * d) {
                // before the first note and not beside one: the key signature
                match a {
                    Acc::Sharp => key += 1,
                    Acc::Flat => key -= 1,
                    Acc::Natural => {}
                }
            } else if let Some(i) = heads.iter().position(|hd| hd.x0 > c.x1 && (hd.x0 - c.x1) as f32 <= 1.6 * d && (hd.y - c.cy()).abs() < 1.3 * d) {
                accs.push((i, a));
            }
        }
    }
    let mut out: Vec<Sym> = Vec::new();
    for (i, hd) in heads.iter().enumerate() {
        let len16 = if dotted[i] { hd.len16 * 3 / 2 } else { hd.len16 };
        out.push(Sym::Note { dn: pitch_dn(st, hd.y), acc: accs.iter().find(|a| a.0 == i).map(|a| a.1), len16, x: hd.x });
    }
    for (x, l) in rests {
        out.push(Sym::Rest { len16: l, x });
    }
    for x in bars {
        out.push(Sym::Bar { x });
    }
    let xof = |s: &Sym| match s {
        Sym::Note { x, .. } | Sym::Rest { x, .. } | Sym::Bar { x } => *x,
    };
    out.sort_by(|a, b| xof(a).total_cmp(&xof(b)));
    (out, key)
}

/// Read a page's staves.
pub fn read(p: &Page) -> Option<Score> {
    let (ink, w, h, staves) = prepare(p);
    if staves.is_empty() {
        return None;
    }
    let d = staves.iter().map(|s| s.d).sum::<f32>() / staves.len() as f32;
    let (mut glyph, _) = lift_lines_thin(&ink, w, h, (d * 0.9) as usize, (d * 0.28).max(2.0) as usize);
    clear_staff_lines(&ink, &mut glyph, w, h, &staves);
    let comps = components_of(&glyph, w, h, ((d * d) * 0.04).max(3.0) as u32);
    read_comps(&staves, &comps)
}

/// What's left of the staff lines (on a photo or a tilted page they wobble, and lifting long
/// runs leaves slivers): along each line, ink whose up-and-down run is no thicker than the line
/// goes. Where a note or stem crosses, its run is longer, and it stays.
const MIN_SLIVER: f32 = 0.6;

fn clear_staff_lines(page: &[bool], ink: &mut [bool], w: usize, h: usize, staves: &[Staff]) {
    for st in staves {
        let reach = (st.d * 0.25).max(2.0) as i32;
        // the lines' thickness: the commonest vertical run through them (where there's ink)
        let mut hist = vec![0usize; 16];
        let run_at = |ink: &[bool], x: usize, y: i32| -> Option<(i32, i32)> {
            let near = (-reach..=reach).map(|o| y + o).filter(|&yy| yy >= 0 && (yy as usize) < h).min_by_key(|&yy| if ink[yy as usize * w + x] { (yy - y).abs() } else { i32::MAX })?;
            if !ink[near as usize * w + x] {
                return None;
            }
            let (mut a, mut b) = (near, near);
            while a > 0 && ink[(a - 1) as usize * w + x] {
                a -= 1;
            }
            while ((b + 1) as usize) < h && ink[(b + 1) as usize * w + x] {
                b += 1;
            }
            Some((a, b))
        };
        for ly in st.lines {
            for x in (st.x0.max(0) as usize..(st.x1.max(0) as usize).min(w)).step_by(3) {
                // (measured on the page before any lifting)
                if let Some((a, b)) = run_at(page, x, ly.round() as i32) {
                    let n = (b - a + 1) as usize;
                    if n < hist.len() {
                        hist[n] += 1;
                    }
                }
            }
        }
        let thick = hist.iter().enumerate().max_by_key(|(_, c)| **c).map(|(i, _)| i as i32).unwrap_or(2).max(1);
        let limit = thick + 1 + thick / 2;
        // (only along stretches at least as long as the given run: a hollow head's ring or a
        // digit's bar thins to a line's thickness for a moment where it touches a line, and
        // has to stay)
        let min_len = (st.d * MIN_SLIVER) as usize;
        for ly in st.lines {
            let xs = st.x0.max(0) as usize..(st.x1.max(0) as usize + 1).min(w);
            let thin: Vec<Option<(i32, i32)>> = xs.clone().map(|x| run_at(ink, x, ly.round() as i32).filter(|(a, b)| b - a + 1 <= limit)).collect();
            let mut i = 0;
            while i < thin.len() {
                if thin[i].is_none() {
                    i += 1;
                    continue;
                }
                let s = i;
                while i < thin.len() && thin[i].is_some() {
                    i += 1;
                }
                if i - s >= min_len {
                    for k in s..i {
                        let (a, b) = thin[k].unwrap();
                        for y in a..=b {
                            ink[y as usize * w + xs.start + k] = false;
                        }
                    }
                }
            }
        }
    }
}

/// The page as ink, straightened, with its staves.
fn prepare(p: &Page) -> (Vec<bool>, usize, usize, Vec<Staff>) {
    let ink1 = binarize(p);
    // room above and below, so straightening a tilted page doesn't push its edges off
    let pad = (p.w as f32 * 3.2f32.to_radians().tan()).ceil() as usize;
    let (w, h) = (p.w, p.h + 2 * pad);
    let mut ink0 = vec![false; w * h];
    ink0[pad * w..(pad + p.h) * w].copy_from_slice(&ink1);
    let a = skew(&ink0, w, h);
    let ink = deskew(&ink0, w, h, a);
    let staves = find_staves(&ink, w, h);
    if let Some(f) = std::env::var_os("STAFF_INK") {
        let mut b = format!("P5 {w} {h} 255\n").into_bytes();
        b.extend(ink.iter().map(|&i| if i { 0u8 } else { 255 }));
        let _ = std::fs::write(f, b);
    }
    if std::env::var_os("STAFF_DEBUG").is_some() {
        eprintln!("skew {:.2}°, {} staves {:?}", a.to_degrees(), staves.len(), staves.iter().map(|s| (s.d, s.x0, s.x1)).collect::<Vec<_>>());
    }
    (ink, w, h, staves)
}

fn read_comps(staves: &[Staff], comps: &[Comp]) -> Option<Score> {
    // the key: what most staves say (each repeats it)
    let mut votes: std::collections::HashMap<i32, usize> = std::collections::HashMap::new();
    let mut out = Vec::new();
    for (i, st) in staves.iter().enumerate() {
        let (syms, k) = read_staff(st, comps);
        // (the first staff's say breaks a tie)
        *votes.entry(k).or_default() += if i == 0 { 3 } else { 2 };
        out.push((st.clone(), syms));
    }
    let key = votes.into_iter().max_by_key(|v| v.1).map(|v| v.0).unwrap_or(0);
    Some(Score { key, staves: out })
}

// ---------------------------------------------------------------- to ABC

const MAJOR_BY_SHARPS: [&str; 15] = ["Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#"];

fn abc_note(dn: i32) -> String {
    let letter = b"CDEFGAB"[dn.rem_euclid(7) as usize] as char;
    let oct = dn.div_euclid(7);
    if oct >= 5 {
        let mut s = letter.to_ascii_lowercase().to_string();
        for _ in 5..oct {
            s.push('\'');
        }
        s
    } else {
        let mut s = letter.to_string();
        for _ in oct..4 {
            s.push(',');
        }
        s
    }
}

fn abc_len(len16: u32) -> String {
    // L:1/8, so an eighth is 2 sixteenths
    match len16 {
        2 => String::new(),
        1 => "/".into(),
        l if l % 2 == 0 => (l / 2).to_string(),
        l => format!("{l}/2"),
    }
}

/// The score as an ABC tune: the key from its signature, the metre from how long its bars are.
pub fn to_abc(s: &Score, title: &str) -> String {
    // bar lengths (in 16ths) between bar lines, for the metre
    let mut lens: Vec<u32> = Vec::new();
    let mut cur = 0;
    for (_, syms) in &s.staves {
        for y in syms {
            match y {
                Sym::Note { len16, .. } | Sym::Rest { len16, .. } => cur += len16,
                Sym::Bar { .. } => {
                    if cur > 0 {
                        lens.push(cur);
                    }
                    cur = 0;
                }
            }
        }
    }
    let mut counts: std::collections::HashMap<u32, usize> = Default::default();
    for l in &lens {
        *counts.entry(*l).or_default() += 1;
    }
    let bar = counts.into_iter().max_by_key(|(l, n)| (*n, *l)).map(|(l, _)| l).unwrap_or(16);
    let meter = match bar {
        16 => "4/4",
        12 => "3/4",
        8 => "2/4",
        24 => "12/8",
        18 => "9/8",
        6 => "3/8",
        _ => "4/4",
    };
    // 3/4 and 6/8 bars are the same length: 6/8 if the notes come in threes of eighths
    let meter = if bar == 12 && s.staves.iter().flat_map(|(_, y)| y).filter(|y| matches!(y, Sym::Note { len16: 2, .. })).count() * 2 > s.staves.iter().flat_map(|(_, y)| y).filter(|y| matches!(y, Sym::Note { .. })).count() {
        "6/8"
    } else {
        meter
    };
    let key = MAJOR_BY_SHARPS[(s.key.clamp(-7, 7) + 7) as usize];
    // short notes within one beat are written together, so they come out beamed
    let beat = if meter.ends_with("/8") { 6 } else { 4 };
    let mut body = String::new();
    for (_, syms) in &s.staves {
        let mut line = String::new();
        let mut at = 0u32; // 16ths into the bar
        for y in syms {
            match y {
                Sym::Note { dn, acc, len16, .. } => {
                    // (joined to the note before when both are short and in the same beat)
                    if *len16 < 4 && at % beat != 0 && line.ends_with(' ') && line.trim_end().chars().last().is_some_and(|c| c != '|') && !line.ends_with("  ") {
                        let prev_short = line.trim_end().rsplit(' ').next().is_some_and(|n| n.contains('/') || !n.chars().last().is_some_and(|c| c.is_ascii_digit()));
                        if prev_short {
                            line.pop();
                        }
                    }
                    at += len16;
                    match acc {
                        Some(Acc::Sharp) => line.push('^'),
                        Some(Acc::Flat) => line.push('_'),
                        Some(Acc::Natural) => line.push('='),
                        None => {}
                    }
                    line.push_str(&abc_note(*dn));
                    line.push_str(&abc_len(*len16));
                    line.push(' ');
                }
                Sym::Rest { len16, .. } => {
                    line.push('z');
                    line.push_str(&abc_len(*len16));
                    line.push(' ');
                    at += len16;
                }
                Sym::Bar { .. } => {
                    line.push_str("| ");
                    at = 0;
                }
            }
        }
        body.push_str(line.trim_end());
        body.push('\n');
    }
    format!("X:1\nT:{title}\nM:{meter}\nL:1/8\nK:{key}\n{body}")
}

/// A whole file of staff notation read: every page's staves in turn. None if no staves.
pub fn read_file(path: &std::path::Path) -> Option<(String, usize, Vec<Page>)> {
    let pages = Page::open_all(path).ok()?;
    let mut all: Option<Score> = None;
    for p in &pages {
        if let Some(s) = read(p) {
            match all.as_mut() {
                Some(a) => a.staves.extend(s.staves),
                None => all = Some(s),
            }
        }
    }
    let s = all?;
    let notes = s.staves.iter().flat_map(|(_, y)| y).filter(|y| matches!(y, Sym::Note { .. })).count();
    let title = crate::jp_read::page_title(path, pages.first()).unwrap_or_else(|| "Scanned tune".into());
    Some((to_abc(&s, &title), notes, pages))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What each blob on a page measures against the staff space (for tuning the shapes):
    /// cargo test --release staff_read::tests::dump -- --ignored --nocapture  (STAFF_PNG=…)
    #[test]
    #[ignore]
    fn dump() {
        let f = std::env::var("STAFF_PNG").unwrap_or_else(|_| format!("{}/tools/staff/testdata/t4_waltz.png", env!("CARGO_MANIFEST_DIR")));
        if let Some((abc, _, _)) = read_file(std::path::Path::new(&f)) {
            eprintln!("{abc}");
        }
        let p = Page::open(std::path::Path::new(&f)).unwrap();
        let (ink, w, h, staves) = prepare(&p);
        let st = &staves[std::env::var("STAFF_N").ok().and_then(|n| n.parse().ok()).unwrap_or(0)];
        let d = st.d;
        let (mut glyph, _) = lift_lines_thin(&ink, w, h, (d * 0.9) as usize, (d * 0.28).max(2.0) as usize);
        clear_staff_lines(&ink, &mut glyph, w, h, &staves);
        let comps = components_of(&glyph, w, h, ((d * d) * 0.04).max(3.0) as u32);
        eprintln!("d = {d:.1}, lines {:?}, x {}..{}", st.lines, st.x0, st.x1);
        let mut cs: Vec<&Comp> = comps.iter().filter(|c| c.cy() > st.lines[0] - 4.5 * d && c.cy() < st.lines[4] + 4.5 * d).collect();
        cs.sort_by_key(|c| c.x0);
        for c in cs.iter().take(40) {
            let ss = stems(c, 2.2 * d, 0.45 * d);
            eprintln!(
                "x {:5} y {:5.1}  w {:.2} h {:.2}  fill {:.2} stems {} hole {} acc {:?}",
                c.x0,
                (c.cy() - st.lines[0]) / d,
                c.w() as f32 / d,
                c.h() as f32 / d,
                c.fill(),
                ss.len(),
                has_hole(c),
                accidental(c, d)
            );
        }
    }

    /// (MIDI key, length) of a tune's notes, from Noodle's own ABC reader.
    fn notes(abc: &str) -> Vec<(u8, i64)> {
        let (song, _) = crate::abc::to_song(abc, 0, 0).expect("reads as ABC");
        let mut n: Vec<_> = song.notes.iter().map(|n| (n.start, n.key, n.end - n.start)).collect();
        n.sort_by(|a, b| a.0.total_cmp(&b.0));
        // lengths against the tune's commonest length (the tempo can differ with the metre read)
        let mut count: std::collections::HashMap<i64, usize> = std::collections::HashMap::new();
        for x in &n {
            *count.entry((x.2 * 1000.0).round() as i64).or_default() += 1;
        }
        let unit = count.into_iter().max_by_key(|(k, c)| (*c, -*k)).map(|(k, _)| k as f64 / 1000.0).unwrap_or(1.0).max(1e-6);
        n.iter().map(|x| (x.1, (x.2 / unit * 4.0).round() as i64)).collect()
    }

    /// A tune's name comes off the page: the title printed on a PDF (not the composer's line
    /// under it), else the PDF's Title field, never a camera's file number.
    #[test]
    fn titles_from_pdfs() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/staff/testdata/pdf");
        let (abc, notes, _) = read_file(&dir.join("printed-title.pdf")).unwrap();
        assert!(notes > 40);
        assert!(abc.contains("\nT:The Silver Spear\n"), "{abc}");
        // (no words on this one's page: the name is in the PDF's own Title field)
        let (abc, _, _) = read_file(&dir.join("IMG_2041.pdf")).unwrap();
        assert!(abc.contains("\nT:Drowsy Maggie\n"), "{abc}");
        assert_eq!(crate::jp_read::file_title(std::path::Path::new("page-1734567890.png")), None);
        assert_eq!(crate::jp_read::file_title(std::path::Path::new("IMG_2041.jpg")), None);
        assert_eq!(crate::jp_read::file_title(std::path::Path::new("PXL_20261219_101500123.jpg")), None);
        assert_eq!(crate::jp_read::file_title(std::path::Path::new("Kesh_Jig.png")).as_deref(), Some("Kesh Jig"));
    }

    /// The same tunes tilted, photographed (blur, uneven light, grain, JPEG), smaller, and in
    /// other music fonts (Bravura; Petaluma, which looks handwritten).
    #[test]
    fn reads_photo_like_pages() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/staff");
        let (mut total, mut right) = (0, 0);
        let mut report = String::new();
        let mut files: Vec<_> = std::fs::read_dir(dir.join("testdata/photo")).unwrap().flatten().map(|e| e.path()).collect();
        files.sort();
        for png in files {
            let stem = png.file_stem().unwrap().to_string_lossy().to_string();
            let name = stem.split('-').next().unwrap();
            let want = notes(&std::fs::read_to_string(dir.join("tunes").join(format!("{name}.abc"))).unwrap());
            let got = read_file(&png).map(|r| notes(&r.0)).unwrap_or_default();
            let (n, m) = (want.len(), got.len());
            let mut lcs = vec![vec![0usize; m + 1]; n + 1];
            for i in 0..n {
                for j in 0..m {
                    lcs[i + 1][j + 1] = if want[i] == got[j] { lcs[i][j] + 1 } else { lcs[i][j + 1].max(lcs[i + 1][j]) };
                }
            }
            report.push_str(&format!("{stem}: {}/{n}\n", lcs[n][m]));
            total += n;
            right += lcs[n][m];
        }
        eprintln!("{report}photo-like: {right}/{total}");
        assert!(right as f32 >= total as f32 * 0.85, "read {right} of {total} notes right\n{report}");
    }

    #[test]
    fn reads_rendered_tunes() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/staff");
        let mut total = 0;
        let mut right = 0;
        let mut report = String::new();
        for e in std::fs::read_dir(dir.join("tunes")).unwrap().flatten() {
            let abc_path = e.path();
            let name = abc_path.file_stem().unwrap().to_string_lossy().to_string();
            let png = dir.join("testdata").join(format!("{name}.png"));
            let want = notes(&std::fs::read_to_string(&abc_path).unwrap());
            let (got_abc, _, _) = read_file(&png).expect("finds staves");
            let got = notes(&got_abc);
            // the longest run of notes read right in order (an extra or a missed note costs one)
            let (n, m) = (want.len(), got.len());
            let mut lcs = vec![vec![0usize; m + 1]; n + 1];
            for i in 0..n {
                for j in 0..m {
                    lcs[i + 1][j + 1] = if want[i] == got[j] { lcs[i][j] + 1 } else { lcs[i][j + 1].max(lcs[i + 1][j]) };
                }
            }
            let ok = lcs[n][m];
            report.push_str(&format!("{name}: {ok}/{} (read {})\n{got_abc}\n", want.len(), got.len()));
            total += want.len();
            right += ok;
        }
        eprintln!("{report}");
        assert!(right as f32 >= total as f32 * 0.9, "read {right} of {total} notes right\n{report}");
    }
}
