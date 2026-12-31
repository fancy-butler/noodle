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
    /// the time signature as printed, as far as it could be read: (beats, beat note)
    pub metre: Option<(Option<u32>, Option<u32>)>,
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
    // each row's longest run of ink, and where it is: counting the row below too (a line on a
    // photo wanders up and down a pixel), and bridging small breaks (a hairline line breaks up)
    let at = |y: usize, x: usize| ink[y * w + x];
    let mut run = vec![(0usize, 0usize, 0usize); h];
    for y in 0..h {
        let mut x = 0;
        while x < w {
            if !at(y, x) {
                x += 1;
                continue;
            }
            let s = x;
            loop {
                while x < w && at(y, x) {
                    x += 1;
                }
                let gap = (x..(x + 4).min(w)).find(|&g| at(y, g));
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
    if std::env::var_os("STAFF_DEBUG").is_some() {
        eprintln!("rows: longest run {longest}, need {need}; rows over: {}", run.iter().filter(|r| r.0 >= need).count());
    }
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
    if std::env::var_os("STAFF_DEBUG").is_some() {
        eprintln!("line candidates: {:?}", lines.iter().map(|l| (l.0 as i32, l.2 - l.1, l.3)).collect::<Vec<_>>());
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
    let h = c.h() as f32;
    // its width from the columns with some height in them (a sliver of staff line left stuck to
    // its side on a photo would make it look wider, and its stem off-centre)
    let tall = |x: i32| (c.y0..=c.y1).filter(|&y| at(c, x, y)).count() as f32 >= 0.15 * h;
    let cx0 = (c.x0..=c.x1).find(|&x| tall(x)).unwrap_or(c.x0);
    let cx1 = (c.x0..=c.x1).rev().find(|&x| tall(x)).unwrap_or(c.x1);
    let w = (cx1 - cx0 + 1) as f32;
    if h < 1.6 * d || h > 3.8 * d || w > 1.85 * d || w < 0.3 * d {
        return None;
    }
    let row = |fy: f32| {
        let y = c.y0 + (h * fy) as i32;
        let xs: Vec<i32> = (cx0..=cx1).filter(|x| at(c, *x, y)).collect();
        if xs.is_empty() {
            return (0, 0.0, 0.0);
        }
        // separate strokes in the row
        let parts = 1 + xs.windows(2).filter(|p| p[1] > p[0] + 1).count();
        ((parts) as i32, (xs[0] - cx0) as f32 / w, (xs[xs.len() - 1] - cx0) as f32 / w)
    };
    // (each taken over a few rows: on a photo one row can be broken or have a speck in it; the
    // commonest stroke count wins, its rows' extents averaged)
    let rows = |fys: &[f32]| {
        let r: Vec<(i32, f32, f32)> = fys.iter().map(|&f| row(f)).filter(|r| r.0 > 0).collect();
        if r.is_empty() {
            return (0, 0.0, 0.0);
        }
        let n = (1..=3).max_by_key(|n| (r.iter().filter(|x| x.0 == *n).count(), -n)).unwrap();
        let m: Vec<&(i32, f32, f32)> = r.iter().filter(|x| x.0 == n).collect();
        if m.is_empty() {
            return r[0];
        }
        (n, m.iter().map(|x| x.1).sum::<f32>() / m.len() as f32, m.iter().map(|x| x.2).sum::<f32>() / m.len() as f32)
    };
    let top = rows(&[0.04, 0.08, 0.12, 0.16]);
    let bot = rows(&[0.86, 0.9, 0.94]);
    let low = rows(&[0.7, 0.75, 0.8]);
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

/// Sharps whose thin uprights a photo lost: what's left of each is its two thick slanted bars, a
/// small blob stacked a space above another, packed in a row just after the clef. Their indices
/// in `mine` (both bars of each), and how many, and the first one's middle.
fn bare_sharps(mine: &[&Comp], clef_end: i32, top: f32, bot: f32, d: f32) -> (Vec<usize>, i32, Option<f32>) {
    let bar = |c: &Comp| {
        let (w, h) = (c.w() as f32, c.h() as f32);
        c.x0 >= clef_end - (0.4 * d) as i32 && c.x1 <= clef_end + (7.0 * d) as i32 && (0.6 * d..=1.8 * d).contains(&w) && (0.35 * d..=1.15 * d).contains(&h) && c.fill() > 0.25 && c.cy() > top - 1.2 * d && c.cy() < bot + 0.6 * d
    };
    let mut cand: Vec<usize> = (0..mine.len()).filter(|i| bar(mine[*i])).collect();
    if std::env::var_os("KEY_DEBUG").is_some() {
        for c in mine.iter().filter(|c| c.x0 > clef_end - (1.0 * d) as i32 && c.x0 < clef_end + (6.0 * d) as i32 && c.h() as f32 <= 1.2 * d) {
            eprintln!("   small x{} y{} {:.1}x{:.1} fill {:.2} bar {}", c.x0, c.y0, c.w() as f32 / d, c.h() as f32 / d, c.fill(), bar(c));
        }
    }
    cand.sort_by_key(|i| mine[*i].x0);
    let mut used = vec![false; mine.len()];
    let (mut out, mut n, mut first, mut last_x) = (Vec::new(), 0, None, clef_end as f32);
    for &i in &cand {
        if used[i] {
            continue;
        }
        let a = mine[i];
        // its partner: about the same place across, a space or so above or below
        let Some(&j) = cand.iter().find(|&&j| j != i && !used[j] && (mine[j].cx() - a.cx()).abs() <= 0.7 * d && (0.6 * d..=1.6 * d).contains(&(mine[j].cy() - a.cy()).abs())) else { continue };
        let x = a.cx().min(mine[j].cx());
        // (packed in a row from the clef: a gap means the key signature has ended)
        if x - last_x > 2.6 * d {
            break;
        }
        used[i] = true;
        used[j] = true;
        out.extend([i, j]);
        n += 1;
        last_x = x;
        if first.is_none() {
            first = Some((a.cy() + mine[j].cy()) / 2.0);
        }
    }
    (out, n, first)
}

/// The symbols on one staff, left to right, and any key signature at its start.
/// The key signature: what's between the clef and the first note (stopping at a time
/// signature, the shape that fills the staff top to bottom), each accidental-sized shape counted
/// (run-together ones split by their uprights), sharps told from flats by their uprights: two to
/// a sharp, one to a flat. Sharps count up, flats down; None when the zone is empty.
fn key_signature(st: &Staff, mine: &[&Comp], clef_end: i32, first_head: i32, bare: (i32, Option<f32>)) -> Option<i32> {
    let d = st.d;
    let (top, bot) = (st.lines[0], st.lines[4]);
    let mut end = first_head.min(clef_end + (9.0 * d) as i32);
    // (a time signature ends the zone)
    for c in mine {
        let (w, h) = (c.w() as f32, c.h() as f32);
        if c.x0 > clef_end && c.x0 < end && (c.y0 as f32 - top).abs() < 0.6 * d && (c.y1 as f32 - bot).abs() < 0.6 * d && (0.7 * d..=2.4 * d).contains(&w) && h > 3.4 * d {
            end = end.min(c.x0);
        }
        // (two digits apart: one on the top half, one on the bottom, at the same place)
        if c.x0 > clef_end && c.x0 < end && (1.4 * d..=2.4 * d).contains(&h) && (c.y0 as f32 - top).abs() < 0.5 * d && c.fill() > 0.3 {
            if mine.iter().any(|o| (o.x0 - c.x0).abs() < (0.5 * d) as i32 && (o.y1 as f32 - bot).abs() < 0.5 * d && o.y0 as f32 > top + 1.5 * d) {
                end = end.min(c.x0);
            }
        }
    }
    let (mut sharps, mut flats) = (0i32, 0i32);
    let mut first: Option<(i32, f32)> = None; // (x, the shape's middle) of the leftmost counted
    let mut zone: Vec<&&Comp> = mine.iter().collect();
    zone.sort_by_key(|c| c.x0);
    for c in zone {
        let (w, h) = (c.w() as f32, c.h() as f32);
        if c.x0 <= clef_end - (0.2 * d) as i32 || c.x1 >= end || !(1.5 * d..=4.6 * d).contains(&h) || !(0.35 * d..=4.8 * d).contains(&w) {
            continue;
        }
        if (c.cy() as f32) < top - 1.5 * d || (c.cy() as f32) > bot + 0.8 * d {
            continue;
        }
        let ups = stems(c, 1.4 * d, 0.45 * d).len() as i32;
        // (a sharp that's lost its uprights still reads as one next to bare sharps)
        if ups == 0 && !(bare.0 > 0 && matches!(accidental(c, d), Some(Acc::Natural | Acc::Sharp))) {
            continue;
        }
        if first.is_none() {
            first = Some((c.x0, (c.y0 + c.y1) as f32 / 2.0));
        }
        // one accidental, or several run together (about a space apiece)
        let n = ((w / (1.05 * d)).round() as i32).max(1);
        let per = ups as f32 / n as f32;
        match accidental(c, d) {
            Some(Acc::Sharp) if n == 1 || ups == 0 => sharps += 1,
            Some(Acc::Flat) if n == 1 => flats += 1,
            // (a key signature has no naturals: beside bare sharps, a sharp missing a stroke)
            Some(Acc::Natural) if n == 1 || ups == 0 => {
                if bare.0 > 0 {
                    sharps += 1;
                }
            }
            _ => {
                if per >= 1.5 {
                    sharps += (ups + 1) / 2;
                } else {
                    flats += ups;
                }
            }
        }
    }
    if std::env::var_os("STAFF_NOTES").is_some() {
        eprintln!("key zone {clef_end}..{end} (first head {first_head}) at staff {:.0} d {d:.1}: {sharps} sharps, {flats} flats", top);
        if std::env::var_os("KEY_DEBUG").is_some() {
            for c in mine.iter().filter(|c| c.x1 > clef_end - (5.0 * d) as i32 && c.x0 < clef_end + (10.0 * d) as i32) {
                eprintln!("   comp x {}..{} y {}..{} ({:.1}d x {:.1}d) ups {} acc {:?}", c.x0, c.x1, c.y0, c.y1, c.w() as f32 / d, c.h() as f32 / d, stems(c, 1.4 * d, 0.45 * d).len(), accidental(c, d));
            }
        }
    }
    // the bare sharps (see bare_sharps); and, when they start at C♯ (the 2nd sharp) with nothing
    // counted before them, the F♯ is welded onto the clef, which is then too wide for a clef alone
    if bare.0 > 0 {
        let clef_w = mine.iter().filter(|c| c.x1 == clef_end).map(|c| c.w() as f32 / d).fold(0.0, f32::max);
        let c_sharp = bare.1.is_some_and(|m| (1.1..=2.3).contains(&((m - top) / d)));
        let welded = c_sharp && sharps == 0 && clef_w >= 2.9;
        if std::env::var_os("STAFF_NOTES").is_some() {
            eprintln!("  bare sharps {} (first at {:.1} spaces), clef {clef_w:.1} wide{}", bare.0, bare.1.map_or(0.0, |m| (m - top) / d), if welded { ": F♯ welded on" } else { "" });
        }
        if c_sharp && sharps == 0 && !welded {
            // (C♯ can't come first: not a key signature after all)
        } else {
            sharps += bare.0 + welded as i32;
            if first.is_none() || welded {
                first = Some((clef_end, top));
            }
        }
    }
    // (a key signature starts in its place: the first sharp is F♯, on the top line; the first
    // flat is B♭, its middle a little above the middle line. Anything else isn't one: a time
    // signature's digits, a note)
    if let Some((_, m)) = first {
        let at = (m - top) / d; // spaces down from the top line
        let ok = if sharps >= flats { (-0.8..=0.9).contains(&at) } else { (1.0..=2.6).contains(&at) };
        if !ok {
            return None;
        }
    }
    match (sharps, flats) {
        (0, 0) => None,
        (s, f) if s >= f => Some(s.min(7)),
        (_, f) => Some(-f.min(7)),
    }
}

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
    let (bare_idx, bare_n, bare_first) = bare_sharps(&mine, clef_end, top, bot, d);
    for i in bare_idx {
        used[i] = true;
    }
    for (ci, c) in mine.iter().enumerate() {
        if used[ci] {
            continue;
        }
        if c.x1 <= clef_end {
            used[ci] = true;
            continue;
        }
        let (w, h) = (c.w() as f32, c.h() as f32);
        // a bar line: thin, from the top line to the bottom one
        // (its width from the columns that run most of its height: bits of staff line can
        // cling to it on a photo)
        let core = || (c.x0..=c.x1).filter(|&x| (c.y0..=c.y1).filter(|&y| at(c, x, y)).count() as f32 >= 0.6 * h).count() as f32;
        // (on a skewed photo it leans: then no one column runs its height, but every row of it
        // is a thin stroke)
        let leaning = || {
            let mut thin = 0;
            let mut xs = Vec::new();
            for y in c.y0..=c.y1 {
                let row: Vec<i32> = (c.x0..=c.x1).filter(|x| at(c, *x, y)).collect();
                if let (Some(a), Some(b)) = (row.first(), row.last()) {
                    if ((b - a + 1) as f32) <= 0.5 * d {
                        thin += 1;
                        xs.push((a + b) as f32 / 2.0);
                    }
                }
            }
            // (thin nearly all the way, and running in one direction: not a stem with its head)
            let steady = xs.windows(2).all(|p| (p[1] - p[0]).abs() <= (0.15 * d).max(2.0));
            thin as f32 >= 0.9 * h && steady
        };
        let straight = w <= 1.0 * d && core() <= 0.6 * d && core() >= 1.0;
        let aligned = (c.y0 as f32 - top).abs() < 0.5 * d && (c.y1 as f32 - bot).abs() < 0.5 * d;
        if std::env::var_os("BAR_DEBUG").is_some() && aligned && !straight && w <= 1.7 * d && leaning() {
            eprintln!("  LEANING bar at x {} y {} ({:.1}x{:.1}d)", c.x0, c.y0, w / d, h / d);
        }
        if aligned && (straight || (w <= 1.7 * d && leaning())) {
            bars.push(c.cx());
            used[ci] = true;
            continue;
        }
        if std::env::var_os("BAR_DEBUG").is_some() && w <= 1.6 * d && h >= 2.8 * d {
            eprintln!("  tall thin x{} y {:.1}..{:.1} spaces from top, {:.1}x{:.1}, core {:.1}", c.x0, (c.y0 as f32 - top) / d, (c.y1 as f32 - top) / d, w / d, h / d, core() / d);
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
                // (a beam runs out both sides of its end of the stem, a head only one: what's
                // across the stem from where a head would be is taken off, so a thick beam
                // doesn't pass for a head)
                let up_x = density(c, s.1 + 1, s.1 + hw, s.3 - (0.9 * d) as i32, s.3 + (0.15 * d) as i32, skip);
                let down_x = density(c, s.0 - hw, s.0 - 1, s.2 - (0.15 * d) as i32, s.2 + (0.9 * d) as i32, skip);
                // (and a head is about a space tall where a beam is half that: the tallest upright
                // run of ink through the middle of where the head would be)
                let tall = |x: i32, y0: i32, y1: i32| -> f32 {
                    let (mut best, mut run) = (0, 0);
                    for y in y0..=y1 {
                        run = if (x - 1..=x + 1).any(|xx| at(c, xx, y)) { run + 1 } else { 0 };
                        best = best.max(run);
                    }
                    best as f32 / d
                };
                let up_t = tall(s.0 - (0.65 * d) as i32, s.3 - (1.1 * d) as i32, s.3 + (0.3 * d) as i32);
                let down_t = tall(s.1 + (0.65 * d) as i32, s.2 - (0.3 * d) as i32, s.2 + (1.1 * d) as i32);
                let score = |dens: f32, across: f32, t: f32| dens - across - if t < 0.72 { 0.5 } else { 0.0 };
                let (stem_up, dens) = if score(up, up_x, up_t) >= score(down, down_x, down_t) { (true, up) } else { (false, down) };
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
                if std::env::var_os("STAFF_NOTES").is_some() {
                    eprintln!("stem x {:.0} {} y{}..{} dens {:.2} head y {:.1} ({:.1} spaces) mid {:.2} beams {beams} → {len16}", sx, if stem_up { "up" } else { "down" }, s.2, s.3, dens, hy, (hy - st.lines[0]) / d, mid);
                }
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
    let zone_key = key_signature(st, &mine, clef_end, first_head, (bare_n, bare_first));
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
            if std::env::var_os("STAFF_NOTES").is_some() && c.x0 < st.x0 + (8.0 * d) as i32 {
                eprintln!("staff at {:.0}: accidental {:?} at x {} (first head {first_head}, clef ends {clef_end})", st.lines[0], a, c.x0);
            }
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
    // (the key signature as read in its own zone, where it found one)
    let key = zone_key.unwrap_or(key);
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
    if let Some(f) = std::env::var_os("STAFF_GLYPH") {
        let mut b = format!("P5 {w} {h} 255\n").into_bytes();
        b.extend(glyph.iter().map(|&i| if i { 0u8 } else { 255 }));
        let _ = std::fs::write(f, b);
    }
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

/// A bowed page made flat: staff lines found in narrow upright strips (where even a curving line
/// is nearly level), each staff followed across the page, and every column moved up or down so
/// the staves run straight. Between staves the shift is blended. None when nothing bows.
/// The slants a strip's rows are read along (rise per column).
const SLOPES: [f32; 13] = [-0.36, -0.3, -0.24, -0.18, -0.12, -0.06, 0.0, 0.06, 0.12, 0.18, 0.24, 0.3, 0.36];

fn dewarp(ink: &[bool], w: usize, h: usize) -> Option<(Vec<bool>, Vec<(f32, f32, usize, usize)>)> {
    let sw = (w / 24).max(40);
    if w < sw * 4 {
        return None;
    }
    // per strip: its five-line groups, as (centre y, line spacing)
    let mut found: Vec<(usize, f32, f32)> = Vec::new(); // (strip, centre, spacing)
    let mut sums: Vec<Vec<Vec<usize>>> = Vec::new(); // each strip's rows, with their neighbours, at each slope
    for si in 0..w / sw {
        let (x0, x1) = (si * sw, (si + 1) * sw);
        let one: Vec<usize> = (0..h).map(|y| ink[y * w + x0..y * w + x1].iter().filter(|&&i| i).count()).collect();
        // (with the rows either side: a thin line slanting across the strip spreads over two or
        // three of them)
        let count: Vec<usize> = (0..h).map(|y| one[y] + if y > 0 { one[y - 1] } else { 0 } + if y + 1 < h { one[y + 1] } else { 0 }).collect();
        // (and the same along slanting rows: near a book's spine a staff curls up steeply, more
        // than a strip's width can take level)
        let xc = (x0 + x1) as f32 / 2.0;
        let slanted: Vec<Vec<usize>> = SLOPES
            .iter()
            .map(|&sl| {
                if sl == 0.0 {
                    return count.clone();
                }
                // (row by row through the ink, each pixel counted to the slanting row it's on)
                let off: Vec<i64> = (x0..x1).map(|x| (sl * (x as f32 - xc)).round() as i64).collect();
                let mut one = vec![0usize; h];
                for r in 0..h {
                    let row = &ink[r * w + x0..r * w + x1];
                    for (i, &p) in row.iter().enumerate() {
                        if p {
                            let y = r as i64 - off[i];
                            if y >= 0 && (y as usize) < h {
                                one[y as usize] += 1;
                            }
                        }
                    }
                }
                (0..h).map(|y| one[y] + if y > 0 { one[y - 1] } else { 0 } + if y + 1 < h { one[y + 1] } else { 0 }).collect()
            })
            .collect();
        // lines: the strongest rows (with their neighbours) at least four rows apart, each
        // nearly covering the strip
        let mut cand: Vec<usize> = (1..h.saturating_sub(1)).filter(|&y| count[y] * 4 >= sw * 3 && count[y] >= count[y - 1] && count[y] > count[y + 1]).collect();
        cand.sort_by(|a, b| count[*b].cmp(&count[*a]));
        let mut kept: Vec<usize> = Vec::new();
        for y in cand {
            if kept.iter().all(|k| k.abs_diff(y) >= 4) {
                kept.push(y);
            }
        }
        kept.sort();
        for k in kept.windows(5) {
            let g: Vec<f32> = k.windows(2).map(|p| (p[1] - p[0]) as f32).collect();
            let mean = g.iter().sum::<f32>() / 4.0;
            if (4.0..=60.0).contains(&mean) && g.iter().all(|x| (x - mean).abs() <= mean * 0.22) {
                found.push((si, k[2] as f32, mean));
            }
        }
        sums.push(slanted);
    }
    // the line spacing, from the clear groups; then every strip searched again with a comb of
    // five teeth that far apart: a row scores the ink at all five, so notes, beams or one faint
    // line hardly matter, and a group one line off (only four teeth on lines) scores low
    if found.len() < 3 {
        return None;
    }
    let d = {
        let mut s: Vec<f32> = found.iter().map(|f| f.2).collect();
        s.sort_by(f32::total_cmp);
        s[s.len() / 2]
    };
    found.clear();
    let mut scores: Vec<Vec<usize>> = Vec::new(); // each strip's comb score by row (0 = not a staff)
    let mut slope_at: Vec<Vec<f32>> = Vec::new(); // and the slope it found there
    for (si, counts) in sums.iter().enumerate() {
        // (a photo taken at a slant: the spacing grows down the page, so the comb tries a range
        // of spacings around the page's and each row keeps its best)
        let spans: Vec<f32> = (0..=25).map(|i| d * (0.6 + 0.04 * i as f32)).filter(|e| *e >= 4.0).collect();
        let reach = (2.0 * spans[spans.len() - 1]).ceil() as usize + 1;
        let mut dd = vec![d; h];
        let mut ss = vec![0f32; h];
        let score: Vec<(usize, usize)> = (reach..h.saturating_sub(reach))
            .map(|y| {
                let mut best = (0usize, d, 0f32);
                for (k, count) in counts.iter().enumerate() {
                    let at = |y: f32| -> usize {
                        let y = y.round();
                        if y < 0.0 || y as usize >= h {
                            0
                        } else {
                            count[y as usize]
                        }
                    };
                    // (no middle line here at this slant: nothing to try)
                    if count[y] * 3 < sw {
                        continue;
                    }
                    for &e in &spans {
                        let teeth = [at(y as f32 - 2.0 * e), at(y as f32 - e), at(y as f32), at(y as f32 + e), at(y as f32 + 2.0 * e)];
                        // (every tooth on a line: each at least a third covered; and paper between
                        // them, most of the way, or it's a blot or a dark edge)
                        let tmin = *teeth.iter().min().unwrap();
                        if tmin * 3 < sw {
                            continue;
                        }
                        let gaps = [at(y as f32 - 1.5 * e), at(y as f32 - 0.5 * e), at(y as f32 + 0.5 * e), at(y as f32 + 1.5 * e)];
                        let ok = gaps.iter().filter(|&&g| g * 2 < tmin).count() >= 3;
                        let s: usize = teeth.iter().sum();
                        // (level wins a tie: a slant only where it reads better)
                        let s = if SLOPES[k] == 0.0 { s + s / 50 } else { s };
                        if ok && s > best.0 {
                            best = (s, e, SLOPES[k]);
                        }
                    }
                }
                dd[y] = best.1;
                ss[y] = best.2;
                (y, best.0)
            })
            .collect();
        let mut full = vec![0usize; h];
        for &(y, s) in &score {
            full[y] = s;
        }
        scores.push(full);
        slope_at.push(ss);
        let mut best: Vec<(usize, usize)> = score.iter().copied().filter(|s| s.1 * 2 >= sw * 5).collect();
        best.sort_by(|a, b| b.1.cmp(&a.1));
        let mut taken: Vec<usize> = Vec::new();
        for (y, _) in best {
            if taken.iter().all(|t| t.abs_diff(y) as f32 > 2.5 * d) {
                taken.push(y);
                found.push((si, y as f32, dd[y]));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let all_found = found.clone();
    if std::env::var_os("STAFF_WARP").is_some() {
        for si in 0..w / sw {
            let f: Vec<String> = found.iter().filter(|f| f.0 == si).map(|f| format!("{:.0}/{:.1}", f.1, f.2)).collect();
            eprintln!("strip {si}: {}", f.join(" "));
        }
    }
    // followed across: each strip's staff joins the chain it carries on from
    let mut chains: Vec<Vec<(usize, f32, f32)>> = Vec::new();
    for f in found {
        let near = chains.iter_mut().filter(|c| {
            let l = c.last().unwrap();
            f.0 > l.0 && f.0 - l.0 <= 4 && (f.1 - l.1).abs() < 1.5 * l.2
        }).min_by(|a, b| (a.last().unwrap().1 - f.1).abs().total_cmp(&(b.last().unwrap().1 - f.1).abs()));
        match near {
            Some(c) => c.push(f),
            None => chains.push(vec![f]),
        }
    }
    // a strip that doesn't agree with its neighbours (five evenly spaced lines that were really
    // beams, ledger lines, a chord over the staff) is dropped: a page bows gently
    for c in chains.iter_mut() {
        let keep: Vec<bool> = (0..c.len())
            .map(|i| {
                let mut near: Vec<f32> = (i.saturating_sub(3)..(i + 4).min(c.len())).filter(|&j| j != i).map(|j| c[j].1).collect();
                if near.len() < 2 {
                    return true;
                }
                near.sort_by(f32::total_cmp);
                (c[i].1 - near[near.len() / 2]).abs() <= c[i].2 * 0.5
            })
            .collect();
        let mut k = keep.iter();
        c.retain(|_| *k.next().unwrap());
    }
    // a sudden jump along a chain is a strip that picked the wrong five lines: the chain is cut
    // there, and only its longest smooth stretch kept
    for c in chains.iter_mut() {
        let mut best = (0usize, 0usize);
        let mut s = 0;
        for i in 1..=c.len() {
            if i == c.len() || (c[i].1 - c[i - 1].1).abs() > 0.4 * c[i].2 {
                if i - s > best.1 - best.0 {
                    best = (s, i);
                }
                s = i;
            }
        }
        *c = c[best.0..best.1].to_vec();
    }
    chains.retain(|c| c.len() >= 3);
    if chains.is_empty() {
        return None;
    }
    // each staff tracked right across the page from its surest strip: in the next strip, the best
    // comb score within half a space of where it just was (a faint strip carries the last place
    // on, a few at most)
    let nstrips = scores.len();
    let mut tracked: Vec<Vec<(usize, f32, f32)>> = Vec::new();
    // (every clear strip match can start one, surest first; one already on a tracked staff
    // doesn't)
    let mut seeds: Vec<(usize, f32, f32)> = all_found.clone();
    seeds.sort_by_key(|s| std::cmp::Reverse(scores[s.0][s.1 as usize]));
    for seed in seeds {
        if tracked.iter().any(|t| t.iter().any(|p| p.0 == seed.0 && (p.1 - seed.1).abs() < 2.0 * d)) {
            continue;
        }
        let mut pts = vec![seed];
        for dir in [-1i32, 1] {
            let (mut si, mut y, mut miss) = (seed.0 as i32, seed.1, 0);
            let mut sl = slope_at[seed.0][(seed.1 as usize).min(h - 1)];
            loop {
                si += dir;
                if si < 0 || si as usize >= nstrips || miss > 3 {
                    break;
                }
                // (on along its slope; wider after a faint strip or two: the staff may have bent
                // on meanwhile)
                y += sl * sw as f32 * dir as f32;
                let r = (0.45 * d * (1.0 + miss as f32 * 0.5)) as i32;
                let (by, bs) = (-r..=r).map(|o| (y as i32 + o).clamp(0, h as i32 - 1) as usize).map(|yy| (yy, scores[si as usize][yy])).max_by_key(|x| x.1).unwrap();
                if bs * 2 >= sw * 5 {
                    y = by as f32;
                    sl = slope_at[si as usize][by];
                    miss = 0;
                    pts.push((si as usize, y, d));
                } else {
                    miss += 1;
                }
            }
        }
        pts.sort_by_key(|p| p.0);
        // (two chains that track onto the same staff are one)
        if !tracked.iter().any(|t| {
            let common: Vec<f32> = t.iter().filter_map(|a| pts.iter().find(|b| b.0 == a.0).map(|b| (a.1 - b.1).abs())).collect();
            !common.is_empty() && common.iter().filter(|x| **x < d).count() * 2 > common.len()
        }) {
            tracked.push(pts);
        }
    }
    tracked.retain(|t| t.len() >= 4);
    // (two tracks at one level are one staff: the longer kept, the other's strips added)
    tracked.sort_by_key(|t| std::cmp::Reverse(t.len()));
    let mut merged: Vec<Vec<(usize, f32, f32)>> = Vec::new();
    for t in tracked {
        let lvl = |c: &Vec<(usize, f32, f32)>| {
            let mut ys: Vec<f32> = c.iter().map(|p| p.1).collect();
            ys.sort_by(f32::total_cmp);
            ys[ys.len() / 2]
        };
        let l = lvl(&t);
        match merged.iter_mut().find(|m| (lvl(m) - l).abs() < 2.0 * d) {
            Some(m) => {
                for p in t {
                    if !m.iter().any(|q| q.0 == p.0) {
                        m.push(p);
                    }
                }
                m.sort_by_key(|p| p.0);
            }
            None => merged.push(t),
        }
    }
    let tracked = merged;
    let chains = tracked;
    if chains.is_empty() {
        return None;
    }
    if std::env::var_os("STAFF_WARP").is_some() {
        for c in &chains {
            eprintln!("tracked: {}", c.iter().map(|p| format!("{}:{:.0}", p.0, p.1)).collect::<Vec<_>>().join(" "));
        }
    }
    // each staff's own level (its middle), and how far each column sits off it
    let mut staves: Vec<(f32, Vec<f32>)> = chains
        .iter()
        .map(|c| {
            let mut ys: Vec<f32> = c.iter().map(|s| s.1).collect();
            ys.sort_by(f32::total_cmp);
            let level = ys[ys.len() / 2];
            let pts: Vec<(f32, f32)> = c.iter().map(|s| ((s.0 * sw + sw / 2) as f32, s.1 - level)).collect();
            let off: Vec<f32> = (0..w)
                .map(|x| {
                    let x = x as f32;
                    // (past the ends: on along the end's slope, as a page curls on into the
                    // spine; a slope of at most 0.4)
                    let n = pts.len();
                    let end_slope = |a: (f32, f32), b: (f32, f32)| ((b.1 - a.1) / (b.0 - a.0)).clamp(-0.4, 0.4);
                    match pts.iter().position(|p| p.0 >= x) {
                        Some(0) => pts[0].1 + if n >= 2 { end_slope(pts[0], pts[(n - 1).min(2)]) * (x - pts[0].0) } else { 0.0 },
                        Some(j) => {
                            let (a, b) = (pts[j - 1], pts[j]);
                            a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
                        }
                        None => pts[n - 1].1 + if n >= 2 { end_slope(pts[n.saturating_sub(3)], pts[n - 1]) * (x - pts[n - 1].0) } else { 0.0 },
                    }
                })
                .collect();
            (level, off)
        })
        .collect();
    staves.sort_by(|a, b| a.0.total_cmp(&b.0));
    let bend = staves.iter().flat_map(|s| s.1.iter()).fold(0.0f32, |m, o| m.max(o.abs()));
    // (only a real bow: a flat page's lines come out a pixel either way from the strips anyway)
    let spacing = {
        let mut s: Vec<f32> = chains.iter().flat_map(|c| c.iter().map(|x| x.2)).collect();
        s.sort_by(f32::total_cmp);
        s[s.len() / 2]
    };
    if bend < (spacing * 0.25).max(2.5) {
        return None;
    }
    let mut out = vec![false; w * h];
    for x in 0..w {
        for y in 0..h {
            let yf = y as f32;
            let k = staves.iter().position(|s| s.0 > yf);
            let off = match k {
                Some(0) => staves[0].1[x],
                None => staves[staves.len() - 1].1[x],
                Some(k) => {
                    let (a, b) = (&staves[k - 1], &staves[k]);
                    let t = (yf - a.0) / (b.0 - a.0);
                    a.1[x] * (1.0 - t) + b.1[x] * t
                }
            };
            let sy = (yf + off).round() as i32;
            if sy >= 0 && (sy as usize) < h {
                out[y * w + x] = ink[sy as usize * w + x];
            }
        }
    }
    if std::env::var_os("STAFF_DEBUG").is_some() {
        eprintln!("dewarp: {} staves followed, bowing up to {bend:.1} px", staves.len());
    }
    // (level, spacing, from, to): one per staff (two chains at one level are the same staff,
    // broken where a strip went astray)
    let mut levels: Vec<(f32, f32, usize, usize)> = Vec::new();
    for (s, (sp, a, b)) in staves.iter().zip(chains_sorted_spacing(&chains, sw)) {
        match levels.iter_mut().find(|l| (l.0 - s.0).abs() < 2.0 * sp) {
            Some(l) => {
                l.2 = l.2.min(a);
                l.3 = l.3.max(b);
            }
            None => levels.push((s.0, sp, a, b)),
        }
    }
    Some((out, levels))
}

/// Each followed staff's line spacing (the middle of what its strips measured), in the order of
/// the staves' levels (top to bottom).
fn chains_sorted_spacing(chains: &[Vec<(usize, f32, f32)>], sw: usize) -> Vec<(f32, usize, usize)> {
    let mut v: Vec<(f32, (f32, usize, usize))> = chains
        .iter()
        .map(|c| {
            let mut ys: Vec<f32> = c.iter().map(|s| s.1).collect();
            ys.sort_by(f32::total_cmp);
            let mut sp: Vec<f32> = c.iter().map(|s| s.2).collect();
            sp.sort_by(f32::total_cmp);
            (ys[ys.len() / 2], (sp[sp.len() / 2], c[0].0 * sw, (c[c.len() - 1].0 + 1) * sw))
        })
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().map(|x| x.1).collect()
}

/// Staves where the flattening found them (each line put on the row that has most ink near
/// where it should be, the staff's ends found by walking along it), for pages whose lines are
/// too faint or broken to show up as long runs.
fn staves_at(ink: &[bool], w: usize, h: usize, levels: &[(f32, f32, usize, usize)]) -> Vec<Staff> {
    let mut out = Vec::new();
    for &(level, sp, from, to) in levels {
        let row_ink = |y: i32| -> usize {
            if y < 0 || y as usize >= h {
                return 0;
            }
            ink[y as usize * w..(y as usize + 1) * w].iter().filter(|&&i| i).count()
        };
        let lines: [f32; 5] = std::array::from_fn(|k| {
            let want = level + (k as f32 - 2.0) * sp;
            let r = (sp * 0.3).max(2.0) as i32;
            let best = (-r..=r).map(|o| want.round() as i32 + o).max_by_key(|&y| row_ink(y)).unwrap_or(want.round() as i32);
            best as f32
        });
        let d = (lines[4] - lines[0]) / 4.0;
        if !(d > 3.0 && (d - sp).abs() < sp * 0.25) {
            continue;
        }
        let on = |x: usize| {
            lines.iter().filter(|&&ly| (-2i32..=2).any(|o| {
                let yy = ly as i32 + o;
                yy >= 0 && (yy as usize) < h && ink[yy as usize * w + x]
            })).count() >= 3
        };
        // from where the strips followed it, out both ways while the lines carry on: a window
        // of two spaces with lines in at least a third of it (hairline lines break up a lot)
        let win = (d * 2.0) as usize;
        let carries = |x: usize| (x.saturating_sub(win / 2)..(x + win / 2).min(w)).filter(|&xx| on(xx)).count() * 4 >= win;
        let (mut a, mut b) = (from.min(w - 1), to.min(w - 1));
        while a > 0 && carries(a - 1) {
            a -= 1;
        }
        while b + 1 < w && carries(b + 1) {
            b += 1;
        }
        // (and in, past strips that only touched it)
        while a < b && !carries(a) {
            a += 1;
        }
        while b > a && !carries(b) {
            b -= 1;
        }
        if b > a + (10.0 * d) as usize {
            out.push(Staff { lines, d, x0: a as i32, x1: b as i32, bottom: 30 });
        }
    }
    out
}

/// The page as ink, straightened, with its staves.
pub(crate) fn prepare(p: &Page) -> (Vec<bool>, usize, usize, Vec<Staff>) {
    let ink1 = binarize(p);
    // room above and below, so straightening a tilted page doesn't push its edges off
    let pad = (p.w as f32 * 3.2f32.to_radians().tan()).ceil() as usize;
    let (w, h) = (p.w, p.h + 2 * pad);
    let mut ink0 = vec![false; w * h];
    ink0[pad * w..(pad + p.h) * w].copy_from_slice(&ink1);
    let a = skew(&ink0, w, h);
    let ink = deskew(&ink0, w, h, a);
    // a page that bows (a book held open, a curled sheet): each staff pulled straight
    let straight = ink.clone();
    let straight_staves = find_staves(&straight, w, h);
    let (ink, levels) = match dewarp(&ink, w, h) {
        Some((flat, levels)) => (flat, levels),
        None => (ink, Vec::new()),
    };
    let mut staves = find_staves(&ink, w, h);
    // (on a bowed page, where the flattening found more staves than long runs show, its own)
    if !levels.is_empty() {
        let at = staves_at(&ink, w, h, &levels);
        if at.len() > staves.len() {
            staves = at;
        }
    }
    // (and where it didn't, the page as it was: a flat page is better read unflattened)
    let (ink, staves) = if !levels.is_empty() && staves.len() <= straight_staves.len() { (straight, straight_staves) } else { (ink, staves) };
    // (a "staff" overlapping another, made of ledger lines and some of its lines: the longer stays)
    let staves = {
        let mut v = staves;
        let mut drop = vec![false; v.len()];
        for i in 0..v.len() {
            for j in 0..v.len() {
                let (a, b) = (&v[i], &v[j]);
                let overlap = a.lines[4].min(b.lines[4]) - a.lines[0].max(b.lines[0]);
                let shared_x = a.x1.min(b.x1) - a.x0.max(b.x0);
                if i != j && overlap as f32 > 0.5 * a.d.min(b.d) && shared_x > 0 && ((a.x1 - a.x0) < (b.x1 - b.x0) || ((a.x1 - a.x0) == (b.x1 - b.x0) && i > j)) {
                    drop[i] = true;
                }
            }
        }
        let mut k = 0;
        v.retain(|_| {
            k += 1;
            !drop[k - 1]
        });
        v
    };
    if let Some(f) = std::env::var_os("STAFF_INK") {
        let mut b = format!("P5 {w} {h} 255\n").into_bytes();
        b.extend(ink.iter().map(|&i| if i { 0u8 } else { 255 }));
        let _ = std::fs::write(f, b);
    }
    if std::env::var_os("STAFF_DEBUG").is_some() {
        eprintln!("skew {:.2}°, {} staves {:?}", a.to_degrees(), staves.len(), staves.iter().map(|s| (s.d, s.x0, s.x1)).collect::<Vec<_>>());
    }
    if let Some(f) = std::env::var_os("STAFF_STAVES") {
        // the staves as found, for drawing over the ink: y0 y1 y2 y3 y4 x0 x1 per line
        let s: String = staves.iter().map(|s| format!("{} {} {} {} {} {} {}\n", s.lines[0], s.lines[1], s.lines[2], s.lines[3], s.lines[4], s.x0, s.x1)).collect();
        let _ = std::fs::write(f, s);
    }
    (ink, w, h, staves)
}

/// A staff's time signature: two digits (or numbers) stacked in its top and bottom halves, or a
/// C, after the clef and key and before the music, read by the text reader.
fn time_signature(st: &Staff, comps: &[Comp]) -> Option<(Option<u32>, Option<u32>)> {
    let d = st.d;
    let (top, mid, bot) = (st.lines[0], st.lines[2], st.lines[4]);
    // (near the staff's start: within a dozen spaces of it, as clef + a long key signature allows)
    let near: Vec<&Comp> = comps.iter().filter(|c| c.x0 >= st.x0 && (c.x1 as f32) < st.x0 as f32 + 14.0 * d && c.cy() > top - d && c.cy() < bot + d).collect();
    let digit = |c: &&&Comp, upper: bool| {
        let (w, h) = (c.w() as f32, c.h() as f32);
        let fits = if upper { (c.y0 as f32 - top).abs() < 0.6 * d && (c.y1 as f32) < mid + 0.6 * d } else { (c.y1 as f32 - bot).abs() < 0.6 * d && (c.y0 as f32) > mid - 0.6 * d };
        fits && (1.3 * d..=2.6 * d).contains(&h) && (0.4 * d..=2.6 * d).contains(&w)
    };
    // (two digits touching where they meet at the middle line come as one tall shape: cut there)
    let mut cut: Vec<Comp> = Vec::new();
    for c in &near {
        let (w, h) = (c.w() as f32, c.h() as f32);
        if (c.y0 as f32 - top).abs() < 0.6 * d && (c.y1 as f32 - bot).abs() < 0.6 * d && (3.4 * d..=4.8 * d).contains(&h) && (0.6 * d..=2.6 * d).contains(&w) {
            let m = (mid.round() as i32).clamp(c.y0 + 1, c.y1 - 1);
            let cw = c.w() as usize;
            for (a, b) in [(c.y0, m - 1), (m, c.y1)] {
                let rows = (a - c.y0) as usize..=(b - c.y0) as usize;
                let mask: Vec<bool> = rows.clone().flat_map(|r| c.mask[r * cw..(r + 1) * cw].iter().copied()).collect();
                let px = mask.iter().filter(|&&p| p).count() as u32;
                cut.push(Comp { x0: c.x0, y0: a, x1: c.x1, y1: b, px, mask });
            }
        }
    }
    let near: Vec<&Comp> = near.into_iter().chain(cut.iter()).collect();
    let near = &near;
    let ups: Vec<&&Comp> = near.iter().filter(|c| digit(c, true)).collect();
    // the first top digit with a bottom one under it
    for u in ups {
        let downs: Vec<&&Comp> = near.iter().filter(|c| digit(c, false) && c.x1 >= u.x0 - (0.8 * d) as i32 && c.x0 <= u.x1 + (0.8 * d) as i32).collect();
        if downs.is_empty() {
            continue;
        }
        // (both numbers' every digit: a 12 is two shapes)
        let (x0, x1) = (downs.iter().map(|c| c.x0).min().unwrap().min(u.x0), downs.iter().map(|c| c.x1).max().unwrap().max(u.x1));
        let row = |upper: bool| -> Vec<(i32, i32, i32, i32, &[bool])> {
            near.iter().filter(|c| digit(c, upper) && c.x1 >= x0 - (0.3 * d) as i32 && c.x0 <= x1 + (0.3 * d) as i32).map(|c| (c.x0, c.y0, c.x1, c.y1, &c.mask[..])).collect()
        };
        let num = |s: Option<String>| -> Option<u32> {
            // (letters a reader often sees for digits)
            let s: String = s?.chars().map(|ch| match ch { 'l' | 'I' | '|' | ']' => '1', 'O' | 'o' => '0', 'S' | 's' => '5', 'Z' | 'z' => '2', 'B' => '8', 'g' | 'q' => '9', 'G' | 'b' => '6', 'A' => '4', _ => ch }).filter(|c| c.is_ascii_digit()).collect();
            s.parse().ok()
        };
        let (ru, rd) = (row(true), row(false));
        let (oa, ob) = (num(crate::title_ocr::read_shapes(&ru)), num(crate::title_ocr::read_shapes(&rd)));
        // (the text reader often takes a blurry top number for another, rarely the beat note
        // under it: that, with the bars' length, settles the metre)
        let (a, b) = (oa, ob);
        if std::env::var_os("STAFF_NOTES").is_some() {
            eprintln!("  read {oa:?}/{ob:?}");
        }
        if std::env::var_os("STAFF_NOTES").is_some() {
            eprintln!("time signature at x {x0}..{x1}: {a:?}/{b:?}");
        }
        // (the beat note is all that's needed: the bars' length gives the rest)
        if let Some(b) = b.filter(|b| [2, 4, 8, 16].contains(b)) {
            return Some((a.filter(|a| (1..=16).contains(a)), Some(b)));
        }
    }
    // common time, C (and cut time, ¢): one round shape on the middle line
    for c in near {
        let (w, h) = (c.w() as f32, c.h() as f32);
        if (c.cy() - mid).abs() < 0.5 * d && (1.6 * d..=3.4 * d).contains(&h) && (0.9 * d..=2.6 * d).contains(&w) && c.fill() < 0.6 {
            let s = crate::title_ocr::read_shapes(&[(c.x0, c.y0, c.x1, c.y1, &c.mask[..])]).unwrap_or_default();
            if std::env::var_os("STAFF_NOTES").is_some() {
                eprintln!("common time? at x {}: {s:?}", c.x0);
            }
            match s.chars().next() {
                Some('C' | 'c' | '(' | 'E' | 'G') => return Some((Some(4), Some(4))),
                Some('€' | '¢') => return Some((Some(2), Some(2))),
                _ => {}
            }
        }
    }
    None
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
    // (a key signature missed on a staff, where a photo blurs it, is far likelier than one
    // that isn't there: one shown on at least a third of the staves wins)
    let n = staves.len().max(1);
    let shown: Vec<(i32, usize)> = votes.iter().filter(|v| *v.0 != 0).map(|(k, c)| (*k, *c)).collect();
    let shown_staves = shown.iter().map(|s| s.1).sum::<usize>() as f32 / 2.0; // (votes count 2 a staff)
    // (ties go the same way every time: to the fewer sharps or flats)
    let key = if !shown.is_empty() && shown_staves * 3.0 >= n as f32 {
        shown.into_iter().max_by_key(|v| (v.1, std::cmp::Reverse(v.0.abs()), v.0)).map(|v| v.0).unwrap_or(0)
    } else {
        votes.into_iter().max_by_key(|v| (v.1, std::cmp::Reverse(v.0.abs()), v.0)).map(|v| v.0).unwrap_or(0)
    };
    // the time signature: read off the first staves that show one
    let metre = out.iter().zip(staves).take(3).find_map(|((_, _), st)| time_signature(st, comps));
    Some(Score { key, metre, staves: out })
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
    let mode = counts.iter().max_by_key(|(l, n)| (**n, **l)).map(|(l, _)| *l).unwrap_or(16);
    // (a photo's misread note or two puts many bars a little out: the bar is the length of a
    // real metre's bar that most of them are, or are within a 16th of)
    let near = |c: u32| -> usize { lens.iter().map(|l| if *l == c { 2 } else if l.abs_diff(c) == 1 { 1 } else { 0 }).sum() };
    let bar = [6u32, 8, 12, 16, 18, 24].into_iter().map(|c| (near(c), c)).filter(|x| x.0 > 0).max_by_key(|x| (x.0, x.1 == mode, x.1)).map(|x| x.1).unwrap_or(mode);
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
    // the time signature as printed, where it was read and the bars agree; its beat note with
    // the bars' length where the top number didn't read (a text reader takes a blurry 2 for an
    // 8 far more often than it misses which note the beat is)
    let printed = match &s.metre {
        Some((Some(a), Some(b))) if a * 16 == bar * b => Some(format!("{a}/{b}")),
        Some((_, Some(b))) if bar <= 32 && (bar * b) % 16 == 0 && (1..=16).contains(&(bar * b / 16)) && bar > 0 => Some(format!("{}/{b}", bar * b / 16)),
        // (bars too long to be bars, their lines missed: the number as read, if it's one)
        Some((Some(a), Some(b))) if bar > 32 && [2, 3, 4, 6, 9, 12].contains(a) => Some(format!("{a}/{b}")),
        _ => None,
    };
    if std::env::var_os("STAFF_NOTES").is_some() {
        let mut h: Vec<(u32, usize)> = lens.iter().fold(std::collections::BTreeMap::new(), |mut m, l| { *m.entry(*l).or_insert(0) += 1; m }).into_iter().collect();
        h.sort_by_key(|x| std::cmp::Reverse(x.1));
        eprintln!("bar lengths (16ths, count): {:?}", &h[..h.len().min(8)]);
        eprintln!("metre: printed {:?}, bars {bar} (16ths) -> {printed:?}", s.metre);
    }
    let meter = printed.as_deref().unwrap_or(meter);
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
        assert_eq!(crate::jp_read::file_title(std::path::Path::new("Adobe Scan Dec 19, 2026.pdf")), None);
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

#[cfg(test)]
mod photo_probe {
    /// What the app does with a photo: find the page, straighten it, then read it.
    /// STAFF_PHOTO=photo.jpg cargo test --release photo_probe -- --ignored --nocapture
    #[test]
    #[ignore]
    fn photo() {
        let f = std::env::var("STAFF_PHOTO").unwrap();
        let img = crate::scan::load(std::path::Path::new(&f), 2000).unwrap();
        let corners = crate::scan::find_page(&img);
        eprintln!("page corners {corners:?} in {}x{}", img.width(), img.height());
        let flat = crate::scan::straighten(&img, &corners, 0.4);
        let out = std::path::Path::new("/tmp/kl/flat.png");
        flat.save(out).unwrap();
        match super::read_file(out) {
            Some((abc, notes, _)) => eprintln!("{notes} notes\n{abc}"),
            None => eprintln!("no staff music found"),
        }
    }
}

#[cfg(test)]
mod real_pages {
    /// Photos of real pages (kept out of the repo: tools/staff/real/pNN.jpg, with
    /// expected.txt): each read the way the camera reads one, and checked for its staves, key,
    /// metre and title. REAL=1 cargo test --release real_pages -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_photos() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/staff/real");
        let Ok(exp) = std::fs::read_to_string(dir.join("expected.txt")) else { return };
        let only = std::env::var("PAGE").ok();
        let (mut staves_ok, mut key_ok, mut m_ok, mut t_ok, mut n) = (0, 0, 0, 0, 0);
        for l in exp.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            let f: Vec<&str> = l.splitn(5, ' ').collect();
            if only.as_deref().is_some_and(|o| o != f[0]) {
                continue;
            }
            // ("?" where it can't be told from the photo: read, not scored)
            let (want_staves, want_key, want_m, want_t) = (f[1].parse::<usize>().ok(), f[2].parse::<i32>().ok(), f[3], f[4].trim());
            let file = ["jpg", "png"].iter().map(|e| dir.join(format!("{}.{e}", f[0]))).find(|p| p.exists()).unwrap();
            let img = crate::scan::load(&file, 2000).unwrap();
            let corners = crate::scan::find_page(&img);
            let flat = crate::scan::straighten(&img, &corners, 0.4);
            let tmp = std::env::temp_dir().join(format!("page-{}.png", f[0].replace('/', "-")));
            flat.save(&tmp).unwrap();
            let page = crate::jp_read::Page::open(&tmp).unwrap();
            let (_, _, _, staves) = super::prepare(&page);
            let r = super::read_file(&tmp);
            let (abc, notes) = r.map(|r| (r.0, r.1)).unwrap_or_default();
            let field = |k: &str| abc.lines().find_map(|x| x.strip_prefix(k)).unwrap_or("").to_string();
            let key = super::MAJOR_BY_SHARPS.iter().position(|k| *k == field("K:")).map(|i| i as i32 - 7).unwrap_or(99);
            let title = field("T:");
            let tok = if want_t == "-" { true } else { title.to_lowercase().replace(['’', '\''], "") == want_t.to_lowercase().replace(['’', '\''], "") };
            n += 1;
            staves_ok += want_staves.is_none_or(|w| staves.len() == w) as usize;
            key_ok += want_key.is_none_or(|w| key == w) as usize;
            let m_norm = |m: &str| match m {
                "C" => "4/4".to_string(),
                "C|" => "2/2".to_string(),
                _ => m.to_string(),
            };
            m_ok += (want_m == "?" || m_norm(&field("M:")) == m_norm(want_m)) as usize;
            t_ok += tok as usize;
            let (want_staves, want_key) = (want_staves.map_or("?".into(), |x| x.to_string()), want_key.map_or("?".into(), |x| x.to_string()));
            eprintln!("{}: staves {}/{want_staves}  key {key}/{want_key}  M {}/{want_m}  T {title:?}{}  notes {notes}", f[0], staves.len(), field("M:"), if tok { "" } else { " ✗" });
            if std::env::var_os("ABC").is_some() {
                eprintln!("{abc}");
            }
        }
        eprintln!("\nstaves {staves_ok}/{n}, key {key_ok}/{n}, metre {m_ok}/{n}, title {t_ok}/{n}");
    }
}
