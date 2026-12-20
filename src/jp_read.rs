// Noodle — reading jianpu (numbered notation) off a page: a scan, a photo or a PDF page in,
// typed jianpu out (the same text you'd type by hand), ready to play and to fix.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// How: the page is turned to black and white, cut into connected blobs of ink, and the blobs
// that look like jianpu digits (a small classifier trained on thousands of made-up pages — see
// tools/jianpu/) are lined up into rows. Everything else is read from where it sits around a
// digit: dots above or below are octaves, lines under it halve it, a dot beside it adds half,
// a dash on the middle line holds the note, a tall thin line is a bar line. Rows of Chinese
// lyrics and the title don't line up like digits do, so they drop out.

use std::collections::HashMap;

/// A blob of connected ink.
#[derive(Clone, Debug)]
pub struct Comp {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub px: u32,
    /// its pixels, row-major in its own box
    pub mask: Vec<bool>,
}

impl Comp {
    pub fn w(&self) -> i32 {
        self.x1 - self.x0 + 1
    }
    pub fn h(&self) -> i32 {
        self.y1 - self.y0 + 1
    }
    pub fn cx(&self) -> f32 {
        (self.x0 + self.x1) as f32 / 2.0
    }
    pub fn cy(&self) -> f32 {
        (self.y0 + self.y1) as f32 / 2.0
    }
    pub fn fill(&self) -> f32 {
        self.px as f32 / (self.w() * self.h()) as f32
    }
}

/// A greyscale page.
pub struct Page {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

/// The title printed on a PDF's first page: its biggest line of real text in the top part of
/// the page (titles are set big), else the PDF's own Title field, if that looks like a name
/// rather than a file name or "Untitled". A picture or a scanned PDF has no text to find.
pub fn pdf_title(path: &std::path::Path) -> Option<String> {
    use hayro::hayro_interpret::{self as hi, Device};
    use hayro::kurbo::{Affine, BezPath, Rect};
    if !path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    let pdf = hayro::hayro_syntax::Pdf::new(data).ok()?;

    // every glyph with its size and place on the page (y down from the top)
    struct Glyphs(Vec<(char, f64, f64, f64, f64)>); // (char, x, y, size, x where it ends)
    impl<'a> Device<'a> for Glyphs {
        fn draw_path(&mut self, _: &BezPath, _: hi::DrawProps<'a>, _: &hi::DrawMode) {}
        fn push_clip_path(&mut self, _: &hi::ClipPath) {}
        fn push_transparency_group(&mut self, _: f32, _: Option<hi::SoftMask<'a>>, _: hi::BlendMode, _: bool, _: bool) {}
        fn draw_glyph_run(&mut self, run: &hi::font::GlyphRun<'_, 'a>, props: hi::DrawProps<'a>, _: &hi::DrawMode) {
            for g in run.glyphs() {
                let t: Affine = props.transform * g.transform();
                // (glyphs are drawn in 1/1000ths of an em)
                let size = t.determinant().abs().sqrt() * 1000.0;
                let o = t * hayro::kurbo::Point::ZERO;
                let adv = match &**g {
                    hi::font::Glyph::Outline(o) => o.advance_width(),
                    hi::font::Glyph::Type3(t3) => t3.advance_width(),
                }
                .unwrap_or(500.0) as f64;
                let end = (t * hayro::kurbo::Point::new(adv, 0.0)).x;
                let text: String = match g.as_unicode() {
                    Some(hi::hayro_cmap::BfString::Char(c)) => c.to_string(),
                    Some(hi::hayro_cmap::BfString::String(s)) => s,
                    None => continue,
                };
                for c in text.chars() {
                    self.0.push((c, o.x, o.y, size, end));
                }
            }
        }
        fn draw_image(&mut self, _: hi::Image<'a, '_>, _: hi::ImageDrawProps<'a>) {}
        fn pop_clip(&mut self) {}
        fn pop_transparency_group(&mut self) {}
    }

    let drawn = (|| {
        let page = pdf.pages().iter().next()?;
        let (pw, ph) = page.render_dimensions();
        let cache = hi::InterpreterCache::new();
        // the same view as drawing it: y runs down from the top
        let flip = hi::TransformExt::to_kurbo(&page.initial_transform(true));
        let mut ctx = hi::Context::new(flip, Rect::new(0.0, 0.0, pw as f64, ph as f64), &cache, page.xref(), hi::InterpreterSettings::default());
        let mut dev = Glyphs(Vec::new());
        hi::interpret_page(page, &mut ctx, &mut dev);
        // music fonts draw notes as private-use characters: only letters and the like count
        if std::env::var_os("NOODLE_PDF_DEBUG").is_some() {
            for g in dev.0.iter().take(60) {
                eprintln!("{:?} x {:.1}..{:.1} y {:.1} size {:.1}  (page {pw}x{ph})", g.0, g.1, g.4, g.2, g.3);
            }
        }
        let gl: Vec<_> = dev.0.into_iter().filter(|g| !('\u{E000}'..='\u{F8FF}').contains(&g.0) && !g.0.is_control()).collect();
        // lines: glyphs of one size on one baseline
        let mut lines: Vec<(f64, f64, Vec<(char, f64, f64)>)> = Vec::new(); // (y, size, glyphs by x)
        for (c, x, y, s, e) in gl {
            if y > ph as f64 * 0.45 || s < 1.0 {
                continue;
            }
            match lines.iter_mut().find(|l| (l.0 - y).abs() < s * 0.3 && (l.1 - s).abs() < s * 0.15) {
                Some(l) => l.2.push((c, x, e)),
                None => lines.push((y, s, vec![(c, x, e)])),
            }
        }
        let mut best: Option<(f64, String)> = None;
        for (_, size, mut g) in lines {
            g.sort_by(|a, b| a.1.total_cmp(&b.1));
            let mut s = String::new();
            for (i, (c, x, _)) in g.iter().enumerate() {
                // a gap after the letter before is a space the PDF didn't draw
                if i > 0 && x - g[i - 1].2 > size * 0.15 && !s.ends_with(' ') && *c != ' ' {
                    s.push(' ');
                }
                s.push(*c);
            }
            let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
            if s.chars().filter(|c| c.is_alphabetic()).count() >= 2 && best.as_ref().is_none_or(|b| size > b.0 * 1.05) {
                best = Some((size, s));
            }
        }
        best.map(|b| b.1)
    })();
    drawn.or_else(|| {
        let raw = pdf.metadata().title.as_ref()?;
        let s = if raw.starts_with(&[0xFE, 0xFF]) {
            let u: Vec<u16> = raw[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&u)
        } else {
            raw.iter().map(|&b| b as char).collect()
        };
        let s = s.trim().to_string();
        let low = s.to_lowercase();
        let junk = s.is_empty() || low.starts_with("untitled") || low.contains(".mscz") || low.contains(".doc") || low.contains(".pdf") || low.starts_with("microsoft") || low == "score";
        (!junk).then_some(s)
    })
}

impl Page {
    /// Every page of a file: a PDF's pages drawn at about 200 dpi, or the one picture.
    pub fn open_all(path: &std::path::Path) -> Result<Vec<Page>, String> {
        let is_pdf = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
        if !is_pdf {
            return Ok(vec![Page::open(path)?]);
        }
        let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let pdf = hayro::hayro_syntax::Pdf::new(data).map_err(|e| format!("{}: not a PDF Noodle can open ({e:?})", path.display()))?;
        let cache = hayro::RenderCache::new();
        let settings = hayro::hayro_interpret::InterpreterSettings::default();
        let mut out = Vec::new();
        for page in pdf.pages().iter() {
            let (w, _) = page.render_dimensions();
            // ~1700 px across, whatever the paper size
            let scale = (1700.0 / w.max(1.0)).clamp(1.0, 6.0);
            let px = hayro::render(
                page,
                &cache,
                &settings,
                &hayro::RenderSettings::default(),
                &hayro::PixmapSettings { x_scale: scale, y_scale: scale, bg_color: hayro::vello_cpu::color::palette::css::WHITE },
            );
            let (pw, ph) = (px.width() as usize, px.height() as usize);
            let rgba = px.data_as_u8_slice();
            let grey: Vec<u8> = rgba.chunks_exact(4).map(|c| ((c[0] as u32 * 30 + c[1] as u32 * 59 + c[2] as u32 * 11) / 100) as u8).collect();
            out.push(Page { w: pw, h: ph, px: grey });
        }
        if out.is_empty() {
            return Err(format!("{}: the PDF has no pages", path.display()));
        }
        Ok(out)
    }

    pub fn open(path: &std::path::Path) -> Result<Page, String> {
        let img = image::open(path).map_err(|e| format!("{}: {e}", path.display()))?.to_luma8();
        let (w, h) = img.dimensions();
        Ok(Page { w: w as usize, h: h as usize, px: img.into_raw() })
    }
}

/// Otsu's threshold: the grey level that best splits ink from paper.
fn otsu(px: &[u8]) -> u8 {
    let mut hist = [0u64; 256];
    for &p in px {
        hist[p as usize] += 1;
    }
    let total = px.len() as f64;
    let sum: f64 = hist.iter().enumerate().map(|(i, &c)| i as f64 * c as f64).sum();
    let (mut sb, mut wb, mut best, mut th) = (0.0, 0.0, 0.0, 128u8);
    for t in 0..256 {
        wb += hist[t] as f64;
        if wb == 0.0 {
            continue;
        }
        let wf = total - wb;
        if wf == 0.0 {
            break;
        }
        sb += t as f64 * hist[t] as f64;
        let mb = sb / wb;
        let mf = (sum - sb) / wf;
        let between = wb * wf * (mb - mf) * (mb - mf);
        if between > best {
            best = between;
            th = t as u8;
        }
    }
    th
}

/// Black and white: true = ink.
/// Ink is what's clearly darker than the paper around it (a photo's light falls off across
/// the page, so one threshold for the whole page loses the dim corner): each pixel is compared
/// with the mean of a window about 1/25 of the page wide around it, and must also be darker
/// than the page's overall split between paper and ink would allow on paper.
pub fn binarize(p: &Page) -> Vec<bool> {
    let (w, h) = (p.w, p.h);
    let th = otsu(&p.px) as f32;
    // integral image
    let mut ii = vec![0u64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0u64;
        for x in 0..w {
            row += p.px[y * w + x] as u64;
            ii[(y + 1) * (w + 1) + x + 1] = ii[y * (w + 1) + x + 1] + row;
        }
    }
    let r = (w.max(h) / 50).max(8);
    let mut out = vec![false; w * h];
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(r), (y + r + 1).min(h));
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(r), (x + r + 1).min(w));
            let s = ii[y1 * (w + 1) + x1] + ii[y0 * (w + 1) + x0] - ii[y0 * (w + 1) + x1] - ii[y1 * (w + 1) + x0];
            let mean = s as f32 / ((x1 - x0) * (y1 - y0)) as f32;
            let v = p.px[y * w + x] as f32;
            // darker than its surroundings by a margin, and not paper-light on the page's scale
            out[y * w + x] = v < mean * 0.82 && v < th + (255.0 - th) * 0.5;
        }
    }
    out
}

/// Lines under the notes (and any long thin horizontal rule) lifted off the page, so a digit
/// that touches its underline still reads as a digit. A horizontal run of ink counts as line
/// when it's at least 8 times longer than it is thick; where a digit's stroke crosses it, the
/// ink stays with the digit. Returns (the page without lines, the line pixels).
pub fn lift_lines(ink: &[bool], w: usize, h: usize, min_len: usize) -> (Vec<bool>, Vec<bool>) {
    lift_lines_thin(ink, w, h, min_len, usize::MAX)
}

/// The same, lifting only lines no thicker than `max_t` (staff lines, not the beams that join
/// notes, which are long too but thick).
pub fn lift_lines_thin(ink: &[bool], w: usize, h: usize, min_len: usize, max_t: usize) -> (Vec<bool>, Vec<bool>) {
    // thickness: the vertical run of ink through each pixel
    let mut v = vec![0u16; w * h];
    for x in 0..w {
        let mut y = 0;
        while y < h {
            if !ink[y * w + x] {
                y += 1;
                continue;
            }
            let s = y;
            while y < h && ink[y * w + x] {
                y += 1;
            }
            for yy in s..y {
                v[yy * w + x] = (y - s) as u16;
            }
        }
    }
    let mut glyph = ink.to_vec();
    let mut line = vec![false; w * h];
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
            let len = x - s;
            if len < min_len {
                continue;
            }
            let mut th: Vec<u16> = v[y * w + s..y * w + x].to_vec();
            th.sort();
            let t = th[th.len() / 2].max(1) as usize;
            if len >= 8 * t && t <= max_t {
                for xx in s..x {
                    // thin here = part of the line; thick = a stroke crossing it (keep for the glyph)
                    if (v[y * w + xx] as usize) <= t * 3 / 2 + 1 {
                        glyph[y * w + xx] = false;
                        line[y * w + xx] = true;
                    }
                }
            }
        }
    }
    (glyph, line)
}

/// Ink blobs (8-connected), with tiny specks of noise left out.
pub fn components_of(ink: &[bool], w: usize, h: usize, min_px: u32) -> Vec<Comp> {
    let mut label = vec![false; w * h];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    let mut pts = Vec::new();
    for start in 0..w * h {
        if !ink[start] || label[start] {
            continue;
        }
        label[start] = true;
        stack.push(start);
        pts.clear();
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, 0, 0);
        while let Some(i) = stack.pop() {
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            pts.push((x, y));
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if ink[j] && !label[j] {
                        label[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if (pts.len() as u32) < min_px {
            continue;
        }
        let bw = (x1 - x0 + 1) as usize;
        let bh = (y1 - y0 + 1) as usize;
        let mut mask = vec![false; bw * bh];
        for &(x, y) in &pts {
            mask[(y - y0) as usize * bw + (x - x0) as usize] = true;
        }
        out.push(Comp { x0, y0, x1, y1, px: pts.len() as u32, mask });
    }
    out
}

/// The page's glyph blobs (lines lifted off) and its lines.
pub fn components(p: &Page) -> Vec<Comp> {
    split(p, 12).0
}

pub fn split(p: &Page, min_len: usize) -> (Vec<Comp>, Vec<Comp>) {
    let ink = binarize(p);
    let (g, l) = lift_lines(&ink, p.w, p.h, min_len);
    (components_of(&g, p.w, p.h, 4), components_of(&l, p.w, p.h, 8))
}

pub const FW: usize = 12;
pub const FH: usize = 16;
/// What the classifier sees: the blob squeezed to 12×16 (ink share per cell) plus its shape.
pub fn features(c: &Comp) -> Vec<f32> {
    let (bw, bh) = (c.w() as usize, c.h() as usize);
    let mut f = vec![0.0f32; FW * FH + 3];
    for gy in 0..FH {
        for gx in 0..FW {
            let (xa, xb) = (gx * bw / FW, ((gx + 1) * bw / FW).max(gx * bw / FW + 1).min(bw));
            let (ya, yb) = (gy * bh / FH, ((gy + 1) * bh / FH).max(gy * bh / FH + 1).min(bh));
            let mut n = 0;
            let mut s = 0;
            for y in ya..yb {
                for x in xa..xb {
                    n += 1;
                    s += c.mask[y * bw + x] as u32;
                }
            }
            f[gy * FW + gx] = s as f32 / n.max(1) as f32;
        }
    }
    let a = c.w() as f32 / c.h() as f32;
    f[FW * FH] = a.min(3.0);
    f[FW * FH + 1] = c.fill();
    // holes: paper regions the ink closes in (0, 4, 6, 8, 9 have them)
    f[FW * FH + 2] = holes(c).min(3) as f32;
    f
}

/// How many separate pockets of paper a blob closes in.
fn holes(c: &Comp) -> u32 {
    let (bw, bh) = (c.w() as usize + 2, c.h() as usize + 2);
    let ink = |x: usize, y: usize| x > 0 && y > 0 && x <= c.w() as usize && y <= c.h() as usize && c.mask[(y - 1) * c.w() as usize + (x - 1)];
    let mut seen = vec![false; bw * bh];
    let mut n = 0;
    let mut stack = Vec::new();
    for s in 0..bw * bh {
        let (sx, sy) = (s % bw, s / bw);
        if seen[s] || ink(sx, sy) {
            continue;
        }
        let mut size = 0;
        seen[s] = true;
        stack.push(s);
        let mut edge = false;
        while let Some(i) = stack.pop() {
            size += 1;
            let (x, y) = (i % bw, i / bw);
            if x == 0 || y == 0 || x == bw - 1 || y == bh - 1 {
                edge = true;
            }
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= bw as i32 || ny >= bh as i32 {
                    continue;
                }
                let j = ny as usize * bw + nx as usize;
                if !seen[j] && !ink(nx as usize, ny as usize) {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        if !edge && size >= 2 {
            n += 1;
        }
    }
    n
}

pub const LABELS: [&str; 20] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "#", "b", "A", "B", "C", "D", "E", "F", "G", "other"];

/// The symbol classifier: a small two-layer network, weights in tools/jianpu/weights.bin.
pub struct Net {
    w1: Vec<f32>,
    b1: Vec<f32>,
    w2: Vec<f32>,
    b2: Vec<f32>,
    mean: Vec<f32>,
    sd: Vec<f32>,
    hid: usize,
}

static WEIGHTS: &[u8] = include_bytes!("../tools/jianpu/weights.bin");

impl Net {
    pub fn load() -> Net {
        let f: Vec<f32> = WEIGHTS.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let nin = FW * FH + 3;
        let hid = f[0] as usize;
        let mut i = 1;
        let mut take = |n: usize| {
            let v = f[i..i + n].to_vec();
            i += n;
            v
        };
        let mean = take(nin);
        let sd = take(nin);
        let w1 = take(nin * hid);
        let b1 = take(hid);
        let w2 = take(hid * LABELS.len());
        let b2 = take(LABELS.len());
        Net { w1, b1, w2, b2, mean, sd, hid }
    }

    /// (label index, confidence)
    pub fn classify(&self, f: &[f32]) -> (usize, f32) {
        let nin = f.len();
        let x: Vec<f32> = (0..nin).map(|i| (f[i] - self.mean[i]) / self.sd[i]).collect();
        let mut h = self.b1.clone();
        for j in 0..self.hid {
            let row = &self.w1[j * nin..(j + 1) * nin];
            h[j] += row.iter().zip(&x).map(|(a, b)| a * b).sum::<f32>();
            h[j] = h[j].max(0.0);
        }
        let k = LABELS.len();
        let mut o = self.b2.clone();
        for c in 0..k {
            let row = &self.w2[c * self.hid..(c + 1) * self.hid];
            o[c] += row.iter().zip(&h).map(|(a, b)| a * b).sum::<f32>();
        }
        let m = o.iter().cloned().fold(f32::MIN, f32::max);
        let e: Vec<f32> = o.iter().map(|v| (v - m).exp()).collect();
        let s: f32 = e.iter().sum();
        let (best, p) = e.iter().enumerate().fold((0, 0.0), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
        (best, p / s)
    }
}

/// What a blob is, once it's been looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Digit(u8),
    Sharp,
    Flat,
    Letter(char),
    Dot,
    HLine,
    VLine,
    Other,
}

/// The tune read off a page: jianpu text (1=… and time first, then one music row per line),
/// and how sure the reader was (0..1) about the notes.
pub struct Reading {
    pub text: String,
    pub rows: usize,
    pub notes: usize,
    pub sure: f32,
}

pub fn read(p: &Page, net: &Net) -> Reading {
    // a first look finds the size of the digits; the second lifts only lines longer than a
    // digit's own strokes (a thin 4's crossbar or a 2's foot otherwise came off as a "dash")
    let (_, dh) = read_with(p, net, 12);
    if dh <= 0.0 {
        return read_with(p, net, 12).0;
    }
    read_with(p, net, ((dh * 0.8) as usize).max(12)).0
}

fn read_with(p: &Page, net: &Net, min_len: usize) -> (Reading, f32) {
    let ink = binarize(p);
    let (g, l) = lift_lines(&ink, p.w, p.h, min_len);
    let (mut comps, lines) = (components_of(&g, p.w, p.h, 4), components_of(&l, p.w, p.h, 8));
    let (paper, dark) = {
        let th = otsu(&p.px);
        let (mut sp, mut np, mut sd, mut nd) = (0f64, 0f64, 0f64, 0f64);
        for &v in &p.px {
            if v > th {
                sp += v as f64;
                np += 1.0;
            } else {
                sd += v as f64;
                nd += 1.0;
            }
        }
        ((sp / np.max(1.0)) as f32, (sd / nd.max(1.0)) as f32)
    };
    let ink = Ink { px: &ink, grey: &p.px, w: p.w, h: p.h, paper, dark };
    let n_glyph = comps.len();
    comps.extend(lines);
    // first pass: classify everything blob-shaped
    let mut kind: Vec<Kind> = Vec::with_capacity(comps.len());
    let mut conf: Vec<f32> = Vec::with_capacity(comps.len());
    for (ci, c) in comps.iter().enumerate() {
        let (k, pr) = if ci >= n_glyph {
            (Kind::HLine, 1.0)
        } else if c.w() >= 3 && c.h() >= 6 && (c.w() as f32 / c.h() as f32) < 1.6 && (c.h() as f32 / c.w() as f32) < 6.0 {
            let (l, pr) = net.classify(&features(c));
            let k = match LABELS[l] {
                "#" => Kind::Sharp,
                "b" => Kind::Flat,
                "other" => Kind::Other,
                s if s.len() == 1 && s.as_bytes()[0].is_ascii_digit() => Kind::Digit(s.as_bytes()[0] - b'0'),
                s => Kind::Letter(s.chars().next().unwrap()),
            };
            (k, pr)
        } else {
            (Kind::Other, 0.0)
        };
        kind.push(k);
        conf.push(pr);
    }
    // the digit height: the typical height of confident digits 0–7
    let mut hs: Vec<i32> = comps.iter().zip(&kind).zip(&conf).filter(|((_, k), p)| matches!(k, Kind::Digit(d) if *d <= 7) && **p > 0.8).map(|((c, _), _)| c.h()).collect();
    if hs.len() < 4 {
        return (Reading { text: String::new(), rows: 0, notes: 0, sure: 0.0 }, 0.0);
    }
    hs.sort();
    let dh = hs[hs.len() / 2] as f32;
    // second pass: the small and thin things, by shape, now that we know the size of things
    for (i, c) in comps.iter().enumerate() {
        let (w, h) = (c.w() as f32, c.h() as f32);
        if i >= n_glyph {
            // a lifted line: an underline or a rule — or, if it's short, a held-note dash
            kind[i] = if w > 0.25 * dh && h < 0.3 * dh { Kind::HLine } else { Kind::Other };
            continue;
        }
        if w < 0.34 * dh && h < 0.34 * dh && w > 0.06 * dh && h > 0.06 * dh && (w / h) < 2.0 && (h / w) < 2.0 && c.fill() > 0.45 {
            kind[i] = Kind::Dot;
        } else if h < 0.2 * dh && w > 0.3 * dh && w / h > 3.0 {
            kind[i] = Kind::HLine;
        } else if w < 0.3 * dh && h > 0.9 * dh && h < 2.2 * dh && h / w > 4.5 {
            kind[i] = Kind::VLine;
        } else if let Kind::Digit(_) = kind[i] {
            // a digit far from the usual size is something else (a big title character, a tiny footnote)
            if h < 0.7 * dh || h > 1.35 * dh {
                kind[i] = Kind::Other;
            }
        }
    }
    // rows: digits chained to their neighbours along the line — each joins the nearest digit
    // a little to its right at about the same height, so a page photographed at a tilt (whose
    // rows drift up or down across the page) still reads row by row
    let digits: Vec<usize> = (0..comps.len()).filter(|&i| matches!(kind[i], Kind::Digit(_))).collect();
    let mut parent: Vec<usize> = (0..digits.len()).collect();
    fn find(p: &mut Vec<usize>, i: usize) -> usize {
        let mut r = i;
        while p[r] != r {
            r = p[r];
        }
        let mut j = i;
        while p[j] != r {
            let n = p[j];
            p[j] = r;
            j = n;
        }
        r
    }
    for a in 0..digits.len() {
        let ca = &comps[digits[a]];
        let mut best: Option<(f32, usize)> = None;
        for b in 0..digits.len() {
            let cb = &comps[digits[b]];
            let dx = cb.cx() - ca.cx();
            let dy = (cb.y1 - ca.y1).abs() as f32;
            if dx > 0.0 && dx < 14.0 * dh && dy < 0.35 * dh + 0.03 * dx {
                let d = dx + 3.0 * dy;
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, b));
                }
            }
        }
        if let Some((_, b)) = best {
            let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
            parent[ra] = rb;
        }
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for a in 0..digits.len() {
        let r = find(&mut parent, a);
        groups.entry(r).or_default().push(digits[a]);
    }
    let mut rows: Vec<Vec<usize>> = groups.into_values().collect();
    for r in rows.iter_mut() {
        r.sort_by_key(|&i| comps[i].x0);
    }
    rows.sort_by_key(|r| comps[r[0]].y1);
    // the header: "1=D" (a 1, two bars, a letter) and the time — on its own line above the music
    let mut key = String::from("C");
    let mut time = String::new();
    let mut header_row = None;
    for (ri, r) in rows.iter().enumerate().take(3) {
        if let Some((k, t)) = header(&comps, &kind, r, dh) {
            key = k;
            time = t;
            header_row = Some(ri);
            break;
        }
    }
    let mut lines: Vec<String> = Vec::new();
    let mut notes = 0;
    let mut sure_sum = 0.0;
    let mut nrows = 0;
    for (ri, r) in rows.iter().enumerate() {
        if Some(ri) == header_row {
            continue;
        }
        // a music row has a run of digits; lyrics rows and stray pieces don't
        let conf_row: f32 = r.iter().map(|&i| conf[i]).sum::<f32>() / r.len() as f32;
        if std::env::var_os("JP_DEBUG").is_some() {
            let ds: String = r.iter().map(|&i| if let Kind::Digit(d) = kind[i] { (b'0' + d) as char } else { '?' }).collect();
            eprintln!("row y={} n={} conf={conf_row:.2} dh={dh} {ds}", comps[r[0]].y1, r.len());
        }
        if r.len() < 3 || conf_row < 0.75 {
            continue;
        }
        let top = r.iter().map(|&i| comps[i].y0).sum::<i32>() as f32 / r.len() as f32;
        let bot = r.iter().map(|&i| comps[i].y1).sum::<i32>() as f32 / r.len() as f32;
        let (x_lo, x_hi) = (comps[r[0]].x0 as f32 - dh * 1.5, comps[*r.last().unwrap()].x1 as f32 + dh * 6.0);
        // everything else in the band around the row
        // (measured from the nearest digit, so a row that drifts across a tilted photo keeps its marks)
        let near = |x: f32| -> &Comp { &comps[*r.iter().min_by(|&&a, &&b| (comps[a].cx() - x).abs().partial_cmp(&(comps[b].cx() - x).abs()).unwrap()).unwrap()] };
        let band: Vec<usize> = (0..comps.len())
            .filter(|&i| {
                let c = &comps[i];
                let n = near(c.cx());
                c.cy() > n.y0 as f32 - 1.6 * dh && c.cy() < n.y1 as f32 + 1.3 * dh && c.cx() > x_lo && c.cx() < x_hi && !r.contains(&i)
            })
            .collect();
        if std::env::var("JP_DUMP").ok().and_then(|v| v.parse::<usize>().ok()) == Some(nrows) {
            for &j in band.iter().chain(r.iter()) {
                let c = &comps[j];
                eprintln!("  {:?} x {}..{} y {}..{} ({}x{}) fill {:.2}", kind[j], c.x0, c.x1, c.y0, c.y1, c.w(), c.h(), c.fill());
            }
        }
        let line = row_tokens(&comps, &kind, r, &band, top, bot, dh, &ink);
        notes += r.len();
        sure_sum += conf_row * r.len() as f32;
        nrows += 1;
        lines.push(line);
    }
    // the time: what most bars add up to settles it (a header's small 2/4 is easy to misread)
    let counted = bar_beats(&lines.join(" "));
    if let Some(b) = counted {
        let guess = format!("{b}/4");
        if time != guess {
            time = guess;
        }
    }
    lines.insert(0, format!("1={key}{}", if time.is_empty() { String::new() } else { format!(" {time}") }));
    (Reading { text: lines.join("\n"), rows: nrows, notes, sure: if notes > 0 { sure_sum / notes as f32 } else { 0.0 } }, dh)
}

/// The beats most bars hold (in quarter notes), from typed jianpu, if it's clear.
pub fn bar_beats(text: &str) -> Option<u32> {
    let mut counts: HashMap<u32, u32> = HashMap::new();
    let mut cur = 0.0f32;
    let mut any = false;
    for tok in text.split_whitespace() {
        if tok.starts_with('|') || tok.ends_with('|') {
            if any {
                *counts.entry((cur * 4.0).round() as u32).or_default() += 1;
            }
            cur = 0.0;
            any = false;
            continue;
        }
        if tok == "-" {
            cur += 1.0;
            continue;
        }
        let mut d = match tok.chars().next() {
            Some('q') => 0.5,
            Some('s') => 0.25,
            Some('d') => 0.125,
            _ => 1.0,
        };
        if tok.ends_with('.') {
            d *= 1.5;
        }
        cur += d;
        any = true;
    }
    let (q, n) = counts.into_iter().max_by_key(|x| x.1)?;
    (n >= 2 && q % 4 == 0 && (4..=24).contains(&q)).then_some(q / 4)
}

/// "1=D 2/4" from a header row, if this row is one.
fn header(comps: &[Comp], kind: &[Kind], r: &[usize], dh: f32) -> Option<(String, String)> {
    // a "1" with two short bars stacked just to its right, then a letter (maybe after a ♭/♯)
    for &i in r {
        if kind[i] != Kind::Digit(1) {
            continue;
        }
        let c = &comps[i];
        let bars = comps
            .iter()
            .enumerate()
            .filter(|(j, b)| {
                (kind[*j] == Kind::HLine || (b.h() as f32) < 0.2 * dh)
                    && b.x0 as f32 > c.x1 as f32 - 0.1 * dh
                    && (b.x0 as f32) < c.x1 as f32 + 0.9 * dh
                    && b.cy() > c.y0 as f32
                    && b.cy() < c.y1 as f32
                    && b.w() as f32 > 0.25 * dh
            })
            .count();
        if bars < 2 {
            continue;
        }
        let after: Vec<usize> = (0..comps.len())
            .filter(|&j| {
                let b = &comps[j];
                b.x0 as f32 > c.x1 as f32 + 0.3 * dh && (b.x0 as f32) < c.x1 as f32 + 4.0 * dh && b.cy() > c.y0 as f32 - 0.6 * dh && b.cy() < c.y1 as f32 + 0.3 * dh
            })
            .collect();
        let mut after = after;
        after.sort_by_key(|&j| comps[j].x0);
        let mut acc = "";
        let mut letter = None;
        for &j in &after {
            match kind[j] {
                Kind::Flat => acc = "b",
                Kind::Sharp => acc = "#",
                Kind::Letter(l) => {
                    letter = Some(l);
                    break;
                }
                // a lowercase-looking b read as a 6 is common in "1=bB"
                Kind::Digit(6) if letter.is_none() && acc.is_empty() && (comps[j].h() as f32) < 1.1 * dh => acc = "b",
                Kind::Digit(_) => break,
                _ => {}
            }
        }
        let l = letter?;
        // time: digits after the key letter on the same line (2/4 or stacked 2 over 4)
        let lx = after.iter().find(|&&j| kind[j] == Kind::Letter(l)).map(|&j| comps[j].x1).unwrap_or(c.x1);
        let mut nums: Vec<(i32, i32, u8)> = (0..comps.len())
            .filter_map(|j| match kind[j] {
                Kind::Digit(d) if comps[j].x0 > lx && (comps[j].x0 as f32) < lx as f32 + 3.5 * dh && comps[j].cy() > c.y0 as f32 - 1.2 * dh && comps[j].cy() < c.y1 as f32 + 1.2 * dh => Some((comps[j].x0, comps[j].y0, d)),
                _ => None,
            })
            .collect();
        nums.sort();
        let time = match nums.as_slice() {
            [a, b, ..] if (a.0 - b.0).abs() < (0.4 * dh) as i32 => {
                let (t, u) = if a.1 < b.1 { (a, b) } else { (b, a) };
                format!("{}/{}", t.2, u.2)
            }
            [a, b, ..] => format!("{}/{}", a.2, b.2),
            _ => String::new(),
        };
        return Some((format!("{acc}{l}"), time));
    }
    None
}

/// The page in black and white, for looking along lines.
struct Ink<'a> {
    px: &'a [bool],
    grey: &'a [u8],
    w: usize,
    h: usize,
    /// paper and ink grey levels
    paper: f32,
    dark: f32,
}

impl Ink<'_> {
    fn at(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h && self.px[y as usize * self.w + x as usize]
    }

    /// How far ink runs sideways through (x, y), allowing a one-pixel gap.
    fn span(&self, x: i32, y: i32) -> i32 {
        let ink = |x: i32| self.at(x, y) || self.at(x, y - 1) || self.at(x, y + 1);
        if !ink(x) {
            return 0;
        }
        let mut l = x;
        while ink(l - 1) || ink(l - 2) {
            l -= 1;
        }
        let mut r = x;
        while ink(r + 1) || ink(r + 2) {
            r += 1;
        }
        r - l + 1
    }

    /// Underlines under a digit: (how many, the lowest one's y). Looks down a strip under the
    /// digit's middle for dark bands (two underlines that blur into one still show as two
    /// dips in the grey), each of which must run sideways like a line, not stop like a dot.
    fn unders(&self, cx: f32, foot: i32, dh: f32) -> (usize, f32) {
        let half = (0.22 * dh).max(2.0) as i32;
        let x = cx.round() as i32;
        let y0 = foot + 1;
        let y1 = (foot + (0.95 * dh) as i32).min(self.h as i32 - 1);
        if y1 <= y0 {
            return (0, foot as f32);
        }
        // paper and ink as they are here (light falls off across a photo)
        let mut vals: Vec<u8> = Vec::new();
        for y in (foot - (0.6 * dh) as i32).max(0)..=y1 {
            for xx in (x - (0.6 * dh) as i32).max(0)..=(x + (0.6 * dh) as i32).min(self.w as i32 - 1) {
                vals.push(self.grey[y as usize * self.w + xx as usize]);
            }
        }
        vals.sort();
        let (paper, dark) = if vals.len() > 20 {
            let p = vals[vals.len() * 85 / 100] as f32;
            let d = vals[vals.len() * 3 / 100] as f32;
            (p, d.min(p - 40.0).max(self.dark.min(p - 40.0)))
        } else {
            (self.paper, self.dark)
        };
        let prof: Vec<f32> = (y0..=y1)
            .map(|y| {
                let mut s = 0.0f32;
                let mut n = 0.0f32;
                for xx in x - half..=x + half {
                    if xx >= 0 && (xx as usize) < self.w {
                        s += self.grey[y as usize * self.w + xx as usize] as f32;
                        n += 1.0;
                    }
                }
                // 0 = paper, 1 = ink
                ((paper - s / n.max(1.0)) / (paper - dark).max(1.0)).clamp(0.0, 1.5)
            })
            .collect();
        let mut n = 0;
        let mut last = foot as f32;
        let mut i = 0;
        let gap = (0.08 * dh).max(1.0) as usize;
        while i < prof.len() {
            // a dip: a local peak of darkness above half
            if prof[i] > 0.5 && (i == 0 || prof[i] >= prof[i - 1]) && (i + 1 == prof.len() || prof[i] >= prof[i + 1]) {
                let y = y0 + i as i32;
                let span = (-2..=2).map(|dx| self.span(x + dx, y)).max().unwrap_or(0);
                if (span as f32) >= 0.45 * dh {
                    n += 1;
                    last = y as f32 + 1.0;
                    // step past this line's own thickness
                    let mut j = i + 1;
                    while j < prof.len() && prof[j] > 0.5 && prof[j] <= prof[j - 1] + 0.02 {
                        j += 1;
                    }
                    i = j.max(i + gap);
                    continue;
                } else if span > 0 {
                    break;
                }
            }
            i += 1;
        }
        (n.min(3), last)
    }
}

/// One music row, as jianpu text.
fn row_tokens(comps: &[Comp], kind: &[Kind], r: &[usize], band: &[usize], top: f32, bot: f32, dh: f32, ink: &Ink) -> String {
    // x-ordered events: notes, dashes, bar lines
    enum Ev {
        Note { i: usize },
        Dash,
        Bar,
    }
    let mut evs: Vec<(f32, Ev)> = r.iter().map(|&i| (comps[i].cx(), Ev::Note { i })).collect();
    let _ = (top, bot);
    // the row's height where a mark is: from the digit nearest to it (rows can drift on a photo)
    let local = |x: f32| -> (f32, f32) {
        let i = *r.iter().min_by(|&&a, &&b| (comps[a].cx() - x).abs().partial_cmp(&(comps[b].cx() - x).abs()).unwrap()).unwrap();
        (comps[i].y0 as f32, comps[i].y1 as f32)
    };
    for &j in band {
        let c = &comps[j];
        let (top, bot) = local(c.cx());
        let (mid_lo, mid_hi) = (top + 0.2 * dh, bot - 0.15 * dh);
        match kind[j] {
            Kind::HLine if c.cy() > mid_lo && c.cy() < mid_hi && (c.w() as f32) < 1.3 * dh && (c.w() as f32) > 0.3 * dh && !r.iter().any(|&i| comps[i].x0 <= c.x1 && comps[i].x1 >= c.x0) => evs.push((c.cx(), Ev::Dash)),
            Kind::VLine if (c.y0 as f32) < top + 0.3 * dh && (c.y1 as f32) > bot - 0.3 * dh => evs.push((c.cx(), Ev::Bar)),
            _ => {}
        }
    }
    evs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut out: Vec<String> = Vec::new();
    for (_, e) in &evs {
        match e {
            Ev::Bar => {
                // a double bar reads as two thin lines side by side: one bar
                if out.last().map(|s| s == "|").unwrap_or(false) {
                    continue;
                }
                out.push("|".into())
            }
            Ev::Dash => out.push("-".into()),
            Ev::Note { i } => {
                let c = &comps[*i];
                let Kind::Digit(d) = kind[*i] else { continue };
                let (cx, x0, x1) = (c.cx(), c.x0 as f32, c.x1 as f32);
                let near_x = |o: &Comp| (o.cx() - cx).abs() < 0.35 * dh.max(c.w() as f32);
                // underlines: walk down from the digit's foot under its middle, counting bands of
                // ink that run sideways at least half a digit (a low-octave dot doesn't)
                let (under, low_edge) = ink.unders(cx, c.y1, dh);
                let ups = band.iter().filter(|&&j| kind[j] == Kind::Dot).map(|&j| &comps[j]).filter(|o| near_x(o) && o.cy() < c.y0 as f32 && o.cy() > c.y0 as f32 - 1.1 * dh).count();
                let downs = band
                    .iter()
                    .filter(|&&j| kind[j] == Kind::Dot)
                    .map(|&j| &comps[j])
                    .filter(|o| near_x(o) && o.cy() > low_edge && o.cy() < low_edge + 0.85 * dh)
                    .count();
                // the dot that adds half: just right of the digit, on the middle line
                let dotted = band
                    .iter()
                    .filter(|&&j| kind[j] == Kind::Dot)
                    .map(|&j| &comps[j])
                    .any(|o| o.cx() > x1 && o.cx() < x1 + 0.6 * dh && o.cy() > c.y0 as f32 + 0.2 * c.h() as f32 && o.cy() < c.y1 as f32 - 0.1 * c.h() as f32);
                // a sharp or flat: small, up and to the left
                let acc = band.iter().find_map(|&j| {
                    let o = &comps[j];
                    let small = (o.h() as f32) < 0.95 * dh;
                    let place = o.x1 as f32 <= x0 + 0.15 * dh && o.x1 as f32 > x0 - 0.8 * dh && o.cy() < c.cy() && o.cy() > c.y0 as f32 - 0.6 * dh;
                    match kind[j] {
                        Kind::Sharp if small && place => Some("#"),
                        Kind::Flat if small && place => Some("b"),
                        _ => None,
                    }
                });
                let mut s = String::new();
                s += ["", "q", "s", "d"][under];
                s += acc.unwrap_or("");
                s += &d.to_string();
                if d != 0 {
                    s += &"'".repeat(ups);
                    s += &",".repeat(downs);
                }
                if dotted {
                    s += ".";
                }
                out.push(s);
            }
        }
    }
    out.join(" ")
}

/// Training rows from a made-up page (tools/jianpu/gen.py): each blob labelled by the glyph
/// drawn there, so the classifier also learns digits with their dots and lines around them.
pub fn dump_page_features(png: &std::path::Path, boxf: &std::path::Path) -> Result<String, String> {
    let page = Page::open(png)?;
    let boxes: Vec<(f32, f32, String, f32)> = std::fs::read_to_string(boxf)
        .map_err(|e| e.to_string())?
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Some((f.first()?.parse().ok()?, f.get(1)?.parse().ok()?, f.get(2)?.to_string(), f.get(3)?.parse().ok()?))
        })
        .collect();
    let mut out = String::new();
    for c in components(&page) {
        if !(c.w() >= 3 && c.h() >= 6 && (c.w() as f32 / c.h() as f32) < 1.6 && (c.h() as f32 / c.w() as f32) < 6.0) {
            continue;
        }
        let best = boxes
            .iter()
            .map(|b| (((b.0 - c.cx()).powi(2) + (b.1 - c.cy()).powi(2)).sqrt(), b))
            .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let Some((d, b)) = best else { continue };
        let lab = if b.2 == "other*" {
            if d > 0.7 * b.3 {
                continue;
            }
            "other"
        } else {
            if d > 0.3 * b.3 {
                continue;
            }
            b.2.as_str()
        };
        let Some(li) = LABELS.iter().position(|l| *l == lab) else { continue };
        out += &li.to_string();
        for v in features(&c) {
            out += &format!("\t{v:.3}");
        }
        out += "\n";
    }
    Ok(out)
}

/// A whole file read: the pages' rows run on, under the first page's key and time.
pub fn read_file(path: &std::path::Path, net: &Net) -> Result<(Reading, Vec<Page>), String> {
    let pages = Page::open_all(path)?;
    let mut text: Vec<String> = Vec::new();
    let (mut rows, mut notes, mut sure) = (0, 0, 0.0);
    for p in &pages {
        let r = read(p, net);
        let mut lines = r.text.lines();
        let head = lines.next().unwrap_or("");
        if text.is_empty() {
            text.push(head.to_string());
        }
        text.extend(lines.map(|s| s.to_string()));
        rows += r.rows;
        sure += r.sure * r.notes as f32;
        notes += r.notes;
    }
    // the tune's name, where there's one to be had
    if let Some(title) = page_title(path, pages.first()) {
        text.insert(0, format!("title={title}"));
    }
    Ok((Reading { text: text.join("\n"), rows, notes, sure: if notes > 0 { sure / notes as f32 } else { 0.0 } }, pages))
}

/// A name for a tune read off a page: the title printed on a PDF, else the title read off the
/// first page's picture, else the file's name, unless that's only a camera's or scanner's number
/// ("page-1734567", "IMG_2041", "scan0003").
pub fn page_title(path: &std::path::Path, first: Option<&Page>) -> Option<String> {
    if let Some(t) = pdf_title(path) {
        return Some(t);
    }
    if let Some(t) = first.and_then(crate::title_ocr::read_title) {
        return Some(t);
    }
    file_title(path)
}

/// A name from a file's name, unless that's only a camera's or scanner's number.
pub fn file_title(path: &std::path::Path) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().replace(['_', '-'], " ");
    let stem = stem.trim();
    let words: Vec<&str> = stem.split_whitespace().collect();
    let numbery = |w: &str| w.chars().filter(|c| c.is_ascii_digit()).count() * 2 >= w.chars().count();
    let camera = ["page", "img", "image", "photo", "scan", "scanned", "dsc", "pxl", "screenshot", "document", "doc", "cam"];
    // (a scanning app's own naming: "Adobe Scan Dec 19, 2026", "CamScanner 12-19-2026 22.19")
    let low = stem.to_lowercase();
    if ["adobe scan", "camscanner", "genius scan", "microsoft lens", "office lens", "scanned document", "scan "].iter().any(|s| low.starts_with(s)) {
        return None;
    }
    let only_numbers = words.iter().all(|w| numbery(w) || camera.iter().any(|c| w.to_lowercase().trim_end_matches(|ch: char| ch.is_ascii_digit()) == *c));
    (!stem.is_empty() && !only_numbers).then(|| stem.to_string())
}

/// Dump classifier training rows from a glyph sheet: label index then features, tab-separated.
pub fn dump_features(png: &std::path::Path, tsv: &std::path::Path) -> Result<String, String> {
    let page = Page::open(png)?;
    let cells: Vec<(f32, f32, String)> = std::fs::read_to_string(tsv)
        .map_err(|e| e.to_string())?
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Some((f.first()?.parse().ok()?, f.get(1)?.parse().ok()?, f.get(2)?.to_string()))
        })
        .collect();
    let cell = 80.0;
    let mut by: HashMap<(i32, i32), &str> = HashMap::new();
    for (x, y, l) in &cells {
        by.insert(((x / cell) as i32, (y / cell) as i32), l.as_str());
    }
    let mut out = String::new();
    for c in components(&page) {
        if !(c.w() >= 3 && c.h() >= 6 && (c.w() as f32 / c.h() as f32) < 1.6 && (c.h() as f32 / c.w() as f32) < 6.0) {
            continue;
        }
        let Some(lab) = by.get(&((c.cx() / cell) as i32, (c.cy() / cell) as i32)) else { continue };
        let Some(li) = LABELS.iter().position(|l| l == lab) else { continue };
        // a digit's piece that isn't the whole digit (the "i"-like dot of nothing) — keep only
        // pieces of a sensible size for their label
        out += &li.to_string();
        for v in features(&c) {
            out += &format!("\t{v:.3}");
        }
        out += "\n";
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up page (tools/jianpu/gen.py, a font the reader never trained on, saved as a
    /// JPEG) reads back note for note, and the text plays.
    #[test]
    fn reads_the_sample_page() {
        let p = Page::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/jianpu/sample.jpg"))).unwrap();
        let r = read(&p, &Net::load());
        let want = "1=bE 2/4
7 - | q5 q3 4 | 5. q4 | q0 q5 s1' s7 s4 s2 |
s7 s3' q6' s6' s4' s4' s4' | 5' s6' s6' q4' | q3' s4' s6' 4' | q5' q4' s5' s3' s3' s5' |
q3. sb5 7 | q3' s7 s1' s5 s2 q3 | q5 s4 s6 q5. s#5 | 3 q6 s7 s5 |";
        let got: Vec<&str> = r.text.lines().take(4).collect();
        let want: Vec<&str> = want.lines().collect();
        let mut wrong = 0;
        let mut total = 0;
        for (g, w) in got.iter().zip(&want) {
            let (g, w): (Vec<&str>, Vec<&str>) = (g.split_whitespace().collect(), w.split_whitespace().collect());
            total += w.len();
            wrong += w.iter().zip(&g).filter(|(a, b)| a != b).count() + w.len().abs_diff(g.len());
        }
        assert!(wrong * 50 <= total, "{wrong} of {total} wrong:\n{}", r.text);
        let abc = crate::jianpu::to_abc(&r.text).expect("the reading plays");
        assert!(abc.contains("K:"), "{abc}");
    }

    #[test]
    fn counts_beats_per_bar() {
        assert_eq!(bar_beats("q5 q3 4 | 5. q4 | 3 - | s1 s2 s3 s4 5 |"), Some(2));
        assert_eq!(bar_beats("1 2 3 | 4 5 6 |"), Some(3));
    }
}
