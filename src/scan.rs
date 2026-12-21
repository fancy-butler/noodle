// Noodle — straightening a photo of a page: find the page's four corners, pull it flat (the
// perspective of a phone held at an angle undone), and even out the light, before the music
// on it is read.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use image::{GrayImage, Luma};
use std::path::Path;

/// Open a photo upright (as the camera's orientation tag says), grey, at most `max` pixels on its
/// long side.
pub fn load(path: &Path, max: u32) -> Result<GrayImage, String> {
    use image::ImageDecoder;
    let reader = image::ImageReader::open(path).map_err(|e| e.to_string())?.with_guessed_format().map_err(|e| e.to_string())?;
    let mut dec = reader.into_decoder().map_err(|e| e.to_string())?;
    let orient = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(dec).map_err(|e| e.to_string())?;
    img.apply_orientation(orient);
    let (w, h) = (img.width(), img.height());
    if w.max(h) > max {
        let k = max as f32 / w.max(h) as f32;
        img = img.resize((w as f32 * k) as u32, (h as f32 * k) as u32, image::imageops::FilterType::Triangle);
    } else if w.max(h) * 4 < max * 3 {
        // (a small picture, off the web or a messaging app: enlarged smoothly, up to three times,
        // so a staff's lines stand far enough apart to read)
        let k = (max as f32 / w.max(h) as f32).min(3.0);
        img = img.resize((w as f32 * k) as u32, (h as f32 * k) as u32, image::imageops::FilterType::CatmullRom);
    }
    Ok(img.to_luma8())
}

/// The page's corners (top-left, top-right, bottom-right, bottom-left) in the image: the
/// biggest bright area, by its outermost points. A guess just inside the edges if there's no
/// clear page.
pub fn find_page(g: &GrayImage) -> [(f32, f32); 4] {
    let (w, h) = g.dimensions();
    let inset = |f: f32| -> [(f32, f32); 4] {
        let (dx, dy) = (w as f32 * f, h as f32 * f);
        [(dx, dy), (w as f32 - dx, dy), (w as f32 - dx, h as f32 - dy), (dx, h as f32 - dy)]
    };
    // work small
    let k = (400.0 / w.max(h) as f32).min(1.0);
    let (sw, sh) = (((w as f32 * k) as u32).max(8), ((h as f32 * k) as u32).max(8));
    let s = image::imageops::resize(g, sw, sh, image::imageops::FilterType::Triangle);
    // Otsu: paper vs everything else
    let mut hist = [0u32; 256];
    for p in s.pixels() {
        hist[p.0[0] as usize] += 1;
    }
    let total = (sw * sh) as f64;
    let sum: f64 = hist.iter().enumerate().map(|(i, c)| i as f64 * *c as f64).sum();
    let (mut wb, mut sb, mut best, mut thr) = (0.0, 0.0, 0.0, 128u8);
    for (i, c) in hist.iter().enumerate() {
        wb += *c as f64;
        if wb == 0.0 {
            continue;
        }
        let wf = total - wb;
        if wf == 0.0 {
            break;
        }
        sb += i as f64 * *c as f64;
        let (mb, mf) = (sb / wb, (sum - sb) / wf);
        let between = wb * wf * (mb - mf) * (mb - mf);
        if between > best {
            best = between;
            thr = i as u8;
        }
    }
    // the biggest bright blob (4-connected)
    let n = (sw * sh) as usize;
    let mut label = vec![0u32; n];
    let mut biggest = (0usize, 0u32);
    let mut next = 1u32;
    let mut stack: Vec<usize> = Vec::new();
    for start in 0..n {
        if label[start] != 0 || s.as_raw()[start] <= thr {
            continue;
        }
        let id = next;
        next += 1;
        let mut size = 0usize;
        label[start] = id;
        stack.push(start);
        while let Some(i) = stack.pop() {
            size += 1;
            let (x, y) = ((i as u32 % sw) as i32, (i as u32 / sw) as i32);
            for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if nx < 0 || ny < 0 || nx >= sw as i32 || ny >= sh as i32 {
                    continue;
                }
                let j = (ny as u32 * sw + nx as u32) as usize;
                if label[j] == 0 && s.as_raw()[j] > thr {
                    label[j] = id;
                    stack.push(j);
                }
            }
        }
        if size > biggest.0 {
            biggest = (size, id);
        }
    }
    if (biggest.0 as f64) < total * 0.15 || (biggest.0 as f64) > total * 0.985 {
        return inset(0.04);
    }
    let (mut tl, mut tr, mut br, mut bl) = ((f32::MAX, (0.0, 0.0)), (f32::MIN, (0.0, 0.0)), (f32::MIN, (0.0, 0.0)), (f32::MAX, (0.0, 0.0)));
    for (i, l) in label.iter().enumerate() {
        if *l != biggest.1 {
            continue;
        }
        let (x, y) = ((i as u32 % sw) as f32, (i as u32 / sw) as f32);
        if x + y < tl.0 {
            tl = (x + y, (x, y));
        }
        if x - y > tr.0 {
            tr = (x - y, (x, y));
        }
        if x + y > br.0 {
            br = (x + y, (x, y));
        }
        if x - y < bl.0 {
            bl = (x - y, (x, y));
        }
    }
    // a page's outline: corners near right angles (a photo's angle skews them, not that much),
    // and the bright patch filling it; anything else (a shadow across the page splits the paper,
    // and the lit part is a lopsided shape) and the whole photo is kept, for the reader to
    // straighten itself
    let q = [tl.1, tr.1, br.1, bl.1];
    let area = 0.5 * (0..4).map(|i| q[i].0 * q[(i + 1) % 4].1 - q[(i + 1) % 4].0 * q[i].1).sum::<f32>().abs();
    let square = (0..4).all(|i| {
        let (a, b, c) = (q[(i + 3) % 4], q[i], q[(i + 1) % 4]);
        let (u, v) = ((a.0 - b.0, a.1 - b.1), (c.0 - b.0, c.1 - b.1));
        let cos = (u.0 * v.0 + u.1 * v.1) / ((u.0 * u.0 + u.1 * u.1).sqrt() * (v.0 * v.0 + v.1 * v.1).sqrt()).max(1e-6);
        cos.abs() < 0.26 // within about 15° of square
    });
    // (cutting music off is far worse than leaving some table in: only a clear page is cropped to)
    if !square || (biggest.0 as f32) < area * 0.8 || area < total as f32 * 0.45 {
        return inset(0.01);
    }
    let up = |p: (f32, f32)| ((p.0 + 0.5) / k, (p.1 + 0.5) / k);
    [up(tl.1), up(tr.1), up(br.1), up(bl.1)]
}

/// The square (u, v in 0..1) onto the quad q (Heckbert's square-to-quad): u runs q0→q1, v q0→q3.
fn square_to_quad(q: &[(f32, f32); 4]) -> [f64; 8] {
    let [(x0, y0), (x1, y1), (x2, y2), (x3, y3)] = q.map(|(x, y)| (x as f64, y as f64));
    let (dx3, dy3) = (x0 - x1 + x2 - x3, y0 - y1 + y2 - y3);
    if dx3.abs() < 1e-9 && dy3.abs() < 1e-9 {
        return [x1 - x0, x3 - x0, x0, y1 - y0, y3 - y0, y0, 0.0, 0.0];
    }
    let (dx1, dx2, dy1, dy2) = (x1 - x2, x3 - x2, y1 - y2, y3 - y2);
    let den = dx1 * dy2 - dx2 * dy1;
    let g = (dx3 * dy2 - dx2 * dy3) / den;
    let h = (dx1 * dy3 - dx3 * dy1) / den;
    [x1 - x0 + g * x1, x3 - x0 + h * x3, x0, y1 - y0 + g * y1, y3 - y0 + h * y3, y0, g, h]
}

/// Pull the page inside `corners` flat into a rectangle, and stretch its greys so the paper is
/// white and the ink black (`contrast` 0..1: how hard).
pub fn straighten(g: &GrayImage, corners: &[(f32, f32); 4], contrast: f32) -> GrayImage {
    let d = |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    let [tl, tr, br, bl] = *corners;
    let ow = d(tl, tr).max(d(bl, br)).clamp(64.0, 4000.0) as u32;
    let oh = d(tl, bl).max(d(tr, br)).clamp(64.0, 4000.0) as u32;
    let m = square_to_quad(corners);
    let (w, h) = g.dimensions();
    let src = g.as_raw();
    let at = |x: i64, y: i64| -> f32 { src[(y.clamp(0, h as i64 - 1) as u32 * w + x.clamp(0, w as i64 - 1) as u32) as usize] as f32 };
    let mut out = GrayImage::new(ow, oh);
    for oy in 0..oh {
        let v = (oy as f64 + 0.5) / oh as f64;
        for ox in 0..ow {
            let u = (ox as f64 + 0.5) / ow as f64;
            let z = m[6] * u + m[7] * v + 1.0;
            let sx = ((m[0] * u + m[1] * v + m[2]) / z - 0.5) as f32;
            let sy = ((m[3] * u + m[4] * v + m[5]) / z - 0.5) as f32;
            let (x0, y0) = (sx.floor(), sy.floor());
            let (fx, fy) = (sx - x0, sy - y0);
            let (xi, yi) = (x0 as i64, y0 as i64);
            let val = at(xi, yi) * (1.0 - fx) * (1.0 - fy) + at(xi + 1, yi) * fx * (1.0 - fy) + at(xi, yi + 1) * (1.0 - fx) * fy + at(xi + 1, yi + 1) * fx * fy;
            out.put_pixel(ox, oy, Luma([val.round().clamp(0.0, 255.0) as u8]));
        }
    }
    levels(&mut out, contrast);
    out
}

/// Even out the light: divide by a heavily blurred copy (the shading), then stretch so the
/// darkest few percent are black and the paper white; `contrast` steepens it.
fn levels(img: &mut GrayImage, contrast: f32) {
    let (w, h) = img.dimensions();
    let small = image::imageops::resize(img, (w / 16).max(4), (h / 16).max(4), image::imageops::FilterType::Triangle);
    let bg = image::imageops::blur(&small, 3.0);
    let bg = image::imageops::resize(&bg, w, h, image::imageops::FilterType::Triangle);
    for (p, b) in img.pixels_mut().zip(bg.pixels()) {
        let r = p.0[0] as f32 / (b.0[0] as f32).max(16.0);
        p.0[0] = (r * 235.0).clamp(0.0, 255.0) as u8;
    }
    let mut hist = [0u32; 256];
    for p in img.pixels() {
        hist[p.0[0] as usize] += 1;
    }
    let n = (w * h) as u32;
    let pct = |f: f32| -> f32 {
        let mut c = 0u32;
        for (i, k) in hist.iter().enumerate() {
            c += k;
            if c as f32 >= n as f32 * f {
                return i as f32;
            }
        }
        255.0
    };
    let (lo, hi) = (pct(0.02), pct(0.6).max(pct(0.02) + 20.0));
    let gamma = 1.0 + contrast * 1.5;
    for p in img.pixels_mut() {
        let x = ((p.0[0] as f32 - lo) / (hi - lo)).clamp(0.0, 1.0);
        p.0[0] = (x.powf(gamma) * 255.0) as u8;
    }
}

/// Turn the picture a quarter turn clockwise (and its corners with it).
pub fn rotate(g: &GrayImage, corners: &[(f32, f32); 4]) -> (GrayImage, [(f32, f32); 4]) {
    let h = g.height() as f32;
    let r = image::imageops::rotate90(g);
    let c = corners.map(|(x, y)| (h - y, x));
    // keep the order top-left, top-right, bottom-right, bottom-left
    (r, [c[3], c[0], c[1], c[2]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tilted_page_comes_out_square() {
        // a white quadrilateral on a dark table, a black bar across its middle
        let (w, h) = (400u32, 300u32);
        let quad = [(60.0f32, 40.0), (350.0, 60.0), (330.0, 270.0), (40.0, 250.0)];
        let inside = |x: f32, y: f32| {
            let mut s: i32 = 0;
            for i in 0..4 {
                let (a, b) = (quad[i], quad[(i + 1) % 4]);
                let c = (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0);
                s += if c > 0.0 { 1 } else { -1 };
            }
            s.abs() == 4
        };
        let mut g = GrayImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let v = if inside(x as f32, y as f32) { if (143..170).contains(&y) && (100..300).contains(&x) { 20 } else { 230 } } else { 40 };
                g.put_pixel(x, y, Luma([v]));
            }
        }
        let c = find_page(&g);
        for (got, want) in c.iter().zip(quad.iter()) {
            assert!((got.0 - want.0).abs() < 8.0 && (got.1 - want.1).abs() < 8.0, "corner {got:?} vs {want:?}");
        }
        let flat = straighten(&g, &c, 0.5);
        // the middle row of the flat page is dark (the bar), its top quarter is paper
        let (fw, fh) = flat.dimensions();
        assert!(flat.get_pixel(fw / 2, fh / 2).0[0] < 100);
        assert!(flat.get_pixel(fw / 2, fh / 4).0[0] > 180);
    }
}
