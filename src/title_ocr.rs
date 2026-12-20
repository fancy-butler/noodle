// Noodle — reading a tune's title off a photo or scan: the words above the music, through the
// ocrs text reader (its detection and recognition models are built into the app, so this works
// offline). Latin letters only: a Chinese or Cyrillic title won't read, and then the Name box
// is there to type it.

use crate::jp_read::{binarize, Page};
use std::sync::OnceLock;

static DETECT: &[u8] = include_bytes!("../assets/ocr/text-detection.rten");
static RECOGNISE: &[u8] = include_bytes!("../assets/ocr/text-recognition.rten");

/// How wide a picture the word finder takes (bigger ones get shrunk to it).
const DETECT_W: usize = 600;

fn engine() -> Option<&'static ocrs::OcrEngine> {
    static E: OnceLock<Option<ocrs::OcrEngine>> = OnceLock::new();
    E.get_or_init(|| {
        let det = rten::Model::load_static_slice(DETECT).map_err(|e| eprintln!("ocr: detection model: {e}")).ok()?;
        let rec = rten::Model::load_static_slice(RECOGNISE).map_err(|e| eprintln!("ocr: recognition model: {e}")).ok()?;
        ocrs::OcrEngine::new(ocrs::OcrEngineParams { detection_model: Some(det), recognition_model: Some(rec), ..Default::default() })
            .map_err(|e| eprintln!("ocr: {e}"))
            .ok()
    })
    .as_ref()
}

/// The page levelled, if it's a little tilted (as photos are): the staff reader's tilt finder,
/// with room above and below so nothing slides off.
fn straighten(p: &Page) -> Page {
    let ink = binarize(p);
    let a = crate::staff_read::skew(&ink, p.w, p.h);
    if a.abs() < 0.002 {
        return Page { w: p.w, h: p.h, px: p.px.clone() };
    }
    let t = a.tan();
    let pad = (p.w as f32 * t.abs()).ceil() as usize + 1;
    let h = p.h + 2 * pad;
    let mut px = vec![255u8; p.w * h];
    for x in 0..p.w {
        let dy = (x as f32 * t).round() as i32;
        for y in 0..h {
            let sy = y as i32 - pad as i32 + dy;
            if sy >= 0 && (sy as usize) < p.h {
                px[y * p.w + x] = p.px[sy as usize * p.w + x];
            }
        }
    }
    Page { w: p.w, h, px }
}

/// Where the music starts: above the first staff line (the first row with a long straight
/// run of ink), and above any notes standing up over it, so up to the first clear band of
/// paper above that line. Jianpu has no lines to go by: a third of the way down.
fn music_top(p: &Page) -> usize {
    let ink = binarize(p);
    let need = p.w * 3 / 10;
    let row_ink = |y: usize| ink[y * p.w..(y + 1) * p.w].iter().filter(|&&i| i).count();
    // (a line, not the edge of a dark patch: a hand or a shadow in a photo is solid black for
    // rows on end; a staff line has paper a few rows above and below it)
    let gap = (p.h / 300).max(3);
    let line = (gap..p.h.saturating_sub(gap)).find(|&y| {
        let (mut run, mut best, mut end) = (0, 0, 0);
        for (x, &i) in ink[y * p.w..(y + 1) * p.w].iter().enumerate() {
            run = if i { run + 1 } else { 0 };
            if run > best {
                best = run;
                end = x + 1;
            }
        }
        if best < need {
            return false;
        }
        let span = end - best..end;
        let inked = |yy: usize| span.clone().filter(|&x| ink[yy * p.w + x]).count();
        inked(y - gap) * 3 < best && inked(y + gap) * 3 < best
    });
    let Some(line) = line else { return p.h / 3 };
    // (a clear band: a few rows with next to no ink, as between a title and the music)
    let band = (p.h / 150).max(3);
    let mut clear = 0;
    let mut y = line;
    while y > 0 {
        y -= 1;
        if row_ink(y) <= p.w / 400 {
            clear += 1;
            if clear >= band {
                return y + band;
            }
        } else {
            clear = 0;
        }
    }
    0
}

/// The title on a page: the tallest line of words above the music.
pub fn read_title(page: &Page) -> Option<String> {
    if page.w < 50 || page.h < 50 {
        return None;
    }
    let straight = straighten(page);
    let p = &straight;
    // where the music starts: above the first staff, as the staff reader finds it (it copes with
    // tilted and bowed pages), with room for a tilt; else the first straight line across
    let top = {
        let (_, _, ph, staves) = crate::staff_read::prepare(p);
        let pad = (ph.saturating_sub(p.h) / 2) as f32;
        match staves.iter().map(|s| s.lines[0] - 2.0 * s.d).min_by(f32::total_cmp) {
            Some(y) if y - pad > 12.0 => (y - pad - p.w as f32 * 0.03) as usize,
            _ => music_top(p),
        }
    };
    // (a little above the first line, so a tall clef doesn't count as text)
    let bottom = top.saturating_sub((p.h / 200).max(2));
    if bottom < 12 {
        return None;
    }
    let eng = engine()?;
    let crop = &p.px[..bottom * p.w];
    // find the words on a copy no wider than the detector looks at (it squeezes anything bigger
    // to its own size, out of shape), then read them off the full-size picture
    let k = (DETECT_W as f32 / p.w as f32).min(1.0);
    let (sw, sh) = (((p.w as f32 * k).round() as usize).max(1), ((bottom as f32 * k).round() as usize).max(1));
    let small: Vec<u8> = if k < 1.0 {
        (0..sh)
            .flat_map(|y| {
                (0..sw).map(move |x| {
                    let (x0, x1) = ((x as f32 / k) as usize, (((x + 1) as f32 / k) as usize).min(p.w).max((x as f32 / k) as usize + 1));
                    let (y0, y1) = ((y as f32 / k) as usize, (((y + 1) as f32 / k) as usize).min(bottom).max((y as f32 / k) as usize + 1));
                    let mut s = 0u32;
                    for yy in y0..y1 {
                        for xx in x0..x1 {
                            s += crop[yy * p.w + xx] as u32;
                        }
                    }
                    (s / ((y1 - y0) * (x1 - x0)) as u32) as u8
                })
            })
            .collect()
    } else {
        crop.to_vec()
    };
    let small_in = eng.prepare_input(ocrs::ImageSource::from_bytes(&small, (sw as u32, sh as u32)).ok()?).ok()?;
    let words = eng.detect_words(&small_in).ok()?;
    let lines = eng.find_text_lines(&small_in, &words);
    let up = |r: &rten_imageproc::RotatedRect| {
        let c = r.center();
        rten_imageproc::RotatedRect::new(rten_imageproc::PointF::from_yx(c.y / k, c.x / k), r.up_axis(), r.width() / k, r.height() / k)
    };
    let lines: Vec<Vec<_>> = lines.iter().map(|l| l.iter().map(up).collect()).collect();
    let input = eng.prepare_input(ocrs::ImageSource::from_bytes(crop, (p.w as u32, bottom as u32)).ok()?).ok()?;
    let read = eng.recognize_text(&input, &lines).ok()?;
    use ocrs::TextItem;
    // pieces of text: each line split where its words sit far apart (a title in the middle and
    // "Trad." over at the right margin can come out as one line)
    let mut pieces: Vec<(f32, f32, String)> = Vec::new(); // (height, centre x, text)
    for l in read.iter().flatten() {
        let mut cur: Vec<ocrs::TextWord> = Vec::new();
        let mut flush = |cur: &mut Vec<ocrs::TextWord>| {
            if cur.is_empty() {
                return;
            }
            let (x0, x1) = (cur[0].bounding_rect().left() as f32, cur[cur.len() - 1].bounding_rect().right() as f32);
            let h = cur.iter().map(|w| w.bounding_rect().height() as f32).fold(0.0, f32::max);
            let text = cur.iter().map(|w| w.to_string()).collect::<Vec<_>>().join(" ");
            pieces.push((h, (x0 + x1) / 2.0, text));
            cur.clear();
        };
        for w in l.words() {
            if let Some(last) = cur.last() {
                let gap = w.bounding_rect().left() as f32 - last.bounding_rect().right() as f32;
                if gap > 2.5 * last.bounding_rect().height() as f32 {
                    flush(&mut cur);
                }
            }
            cur.push(w);
        }
        flush(&mut cur);
    }
    if std::env::var_os("TITLE_DEBUG").is_some() {
        eprintln!("title: music starts at row {top} of {}; pieces {:?}", p.h, pieces);
    }
    pieces.retain(|(_, _, text)| {
        let letters = text.chars().filter(|c| c.is_alphabetic()).count();
        // (a tempo mark or a stray "1." isn't a name)
        letters >= 3 && letters * 2 >= text.chars().count()
    });
    // the title: of the biggest pieces, the one nearest the middle (titles are centred; a
    // composer's or arranger's line sits at a margin)
    let tallest = pieces.iter().map(|p| p.0).fold(0.0, f32::max);
    let mid = p.w as f32 / 2.0;
    pieces
        .into_iter()
        .filter(|q| q.0 >= tallest * 0.8)
        .min_by(|a, b| (a.1 - mid).abs().total_cmp(&(b.1 - mid).abs()))
        .map(|q| q.2.trim().to_string())
}

/// What a few shapes say, read as one word: a time signature's number, from the staff reader's
/// ink (each shape its box and its pixels, in page coordinates). Black on white, padded, so
/// the reader sees it as it would printed text.
pub fn read_shapes(shapes: &[(i32, i32, i32, i32, &[bool])]) -> Option<String> {
    let (x0, y0) = (shapes.iter().map(|s| s.0).min()?, shapes.iter().map(|s| s.1).min()?);
    let (x1, y1) = (shapes.iter().map(|s| s.2).max()?, shapes.iter().map(|s| s.3).max()?);
    let ih = (y1 - y0 + 1) as usize;
    let pad = ih / 2 + 2;
    let (w, h) = ((x1 - x0 + 1) as usize + 2 * pad, ih + 2 * pad);
    let mut px = vec![255u8; w * h];
    for &(sx0, sy0, sx1, _, mask) in shapes {
        let sw = (sx1 - sx0 + 1) as usize;
        for (i, &on) in mask.iter().enumerate() {
            if on {
                let (x, y) = ((sx0 - x0) as usize + i % sw + pad, (sy0 - y0) as usize + i / sw + pad);
                px[y * w + x] = 0;
            }
        }
    }
    let eng = engine()?;
    let input = eng.prepare_input(ocrs::ImageSource::from_bytes(&px, (w as u32, h as u32)).ok()?).ok()?;
    let r = rten_imageproc::RotatedRect::from_rect(rten_imageproc::RectF::from_tlbr((pad / 2) as f32, (pad / 2) as f32, (h - pad / 2) as f32, (w - pad / 2) as f32));
    let read = eng.recognize_text(&input, &[vec![r]]).ok()?;
    let s: String = read.iter().flatten().map(|l| l.to_string()).collect::<Vec<_>>().join(" ");
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_titles_off_pictures() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/staff/testdata/titled");
        let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).collect();
        files.sort();
        let mut bad = Vec::new();
        for f in &files {
            let want = f.file_stem().unwrap().to_string_lossy().split("--").next().unwrap().replace('_', " ");
            let got = read_title(&Page::open(f).unwrap()).unwrap_or_default();
            eprintln!("{}: {got:?}", f.display());
            if got.to_lowercase() != want.to_lowercase() {
                bad.push(format!("{}: wanted {want:?}, read {got:?}", f.display()));
            }
        }
        assert!(bad.len() * 5 <= files.len(), "{}", bad.join("\n"));
    }
}


#[cfg(test)]
mod probe {
    #[test]
    #[ignore]
    fn title_of() {
        let f = std::env::var("TITLE_PNG").unwrap();
        let p = crate::jp_read::Page::open(std::path::Path::new(&f)).unwrap();
        eprintln!("→ {:?}", super::read_title(&p));
    }
}
