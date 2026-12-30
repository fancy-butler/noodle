// Noodle — saving the Page view: the tune as printed (staff, chords, tab) captured a screenful at a
// time, stitched into one tall picture, and written as a PNG and as an A4 PDF cut between lines.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use eframe::egui::{self, ColorImage, Rect};

/// A capture in progress: where the page is scrolled to, and what's been taken so far.
pub struct PageShot {
    /// how far down the page (points) the next capture starts
    pub offset: f32,
    /// frames waited since the last scroll (the page draws once at its new place first)
    pub settle: u8,
    /// a screenshot asked for, not arrived yet
    pub pending: bool,
    /// the page's height, and the visible part's rect, as last drawn
    pub content_h: f32,
    pub view: Rect,
    /// the picture so far (pixels), and how many rows of the page it holds
    pub rows: Vec<egui::Color32>,
    pub width: usize,
    pub done_rows: usize,
    /// the staff colours before (the page is saved on paper)
    pub was_dark: bool,
    pub name: String,
}

impl PageShot {
    pub fn new(name: &str, was_dark: bool) -> Self {
        PageShot { offset: 0.0, settle: 0, pending: false, content_h: 0.0, view: Rect::NOTHING, rows: Vec::new(), width: 0, done_rows: 0, was_dark, name: name.to_string() }
    }

    /// A screenshot of the window arrived: keep the page's new rows from it. Returns true when
    /// the whole page is in.
    pub fn take(&mut self, img: &ColorImage, ppp: f32) -> bool {
        let x0 = (self.view.left() * ppp).round().max(0.0) as usize;
        let x1 = ((self.view.right() * ppp).round() as usize).min(img.size[0]);
        let y0 = (self.view.top() * ppp).round().max(0.0) as usize;
        let y1 = ((self.view.bottom() * ppp).round() as usize).min(img.size[1]);
        if x1 <= x0 || y1 <= y0 {
            return true;
        }
        if self.width == 0 {
            self.width = x1 - x0;
        }
        let w = self.width.min(x1 - x0);
        // the rows of the page this capture shows: from `offset`; keep only those not yet taken
        let page_top = (self.offset * ppp).round() as usize;
        let total = (self.content_h * ppp).round() as usize;
        for y in y0..y1 {
            let page_row = page_top + (y - y0);
            if page_row < self.done_rows || page_row >= total {
                continue;
            }
            let row = &img.pixels[y * img.size[0] + x0..y * img.size[0] + x0 + w];
            self.rows.extend_from_slice(row);
            self.rows.extend(std::iter::repeat_n(egui::Color32::WHITE, self.width - w));
            self.done_rows = page_row + 1;
        }
        if self.done_rows >= total {
            return true;
        }
        self.offset = (self.offset + self.view.height()).min((self.content_h - self.view.height()).max(0.0));
        self.settle = 0;
        false
    }

    pub fn image(&self) -> image::RgbImage {
        let h = self.rows.len() / self.width.max(1);
        // the staff's cream paper made white (for printing): each channel scaled by the paper's
        let paper = self.rows.get(self.width.saturating_sub(2)).copied().unwrap_or(egui::Color32::WHITE);
        let k = [paper.r(), paper.g(), paper.b()].map(|v| 255.0 / (v.max(1) as f32));
        image::RgbImage::from_fn(self.width as u32, h as u32, |x, y| {
            let c = self.rows[y as usize * self.width + x as usize];
            let [r, g, b] = [c.r(), c.g(), c.b()];
            image::Rgb([(r as f32 * k[0]).min(255.0) as u8, (g as f32 * k[1]).min(255.0) as u8, (b as f32 * k[2]).min(255.0) as u8])
        })
    }
}

/// Where to cut a tall page into sheets: as near each sheet's bottom as a blank row allows (not
/// through a staff), looking back up to 40% of a sheet.
pub fn cuts(img: &image::RgbImage, sheet_h: u32) -> Vec<(u32, u32)> {
    let (w, h) = img.dimensions();
    let bg = *img.get_pixel(w.saturating_sub(2), 1);
    let blank = |y: u32| -> bool {
        (0..w).step_by(2).all(|x| {
            let p = img.get_pixel(x, y);
            (0..3).all(|i| (p[i] as i32 - bg[i] as i32).abs() < 24)
        })
    };
    let mut out = Vec::new();
    let mut top = 0;
    while top < h {
        let mut bot = (top + sheet_h).min(h);
        if bot < h {
            let lo = bot - sheet_h * 2 / 5;
            // the middle of the lowest blank band
            let mut y = bot;
            while y > lo && !blank(y) {
                y -= 1;
            }
            if y > lo {
                let mut z = y;
                while z > lo && blank(z) {
                    z -= 1;
                }
                bot = (y + z) / 2 + 1;
            }
        }
        out.push((top, bot));
        top = bot;
    }
    out
}

/// A PDF of A4 sheets, each a JPEG of a slice of the page, fitted within the margins.
pub fn pdf(img: &image::RgbImage) -> Vec<u8> {
    const W: f32 = 595.0;
    const H: f32 = 842.0;
    const M: f32 = 36.0;
    let (iw, _) = img.dimensions();
    let scale = (W - 2.0 * M) / iw as f32; // points per pixel
    let sheet_px = ((H - 2.0 * M) / scale) as u32;
    let slices = cuts(img, sheet_px);
    let mut objs: Vec<Vec<u8>> = Vec::new();
    // 1: catalog, 2: pages; then per sheet: page, content, image
    let n = slices.len();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 3 + i * 3)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).into_bytes());
    for (i, (a, b)) in slices.iter().enumerate() {
        let (pg, ct, im) = (3 + i * 3, 4 + i * 3, 5 + i * 3);
        let part = image::imageops::crop_imm(img, 0, *a, iw, b - a).to_image();
        let mut jpg = Vec::new();
        let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 92).encode_image(&part);
        let (dw, dh) = (iw as f32 * scale, (b - a) as f32 * scale);
        let content = format!("q {dw:.2} 0 0 {dh:.2} {M:.2} {:.2} cm /Im0 Do Q", H - M - dh);
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Resources << /XObject << /Im0 {im} 0 R >> >> /Contents {ct} 0 R >>").into_bytes());
        let mut c = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        c.extend_from_slice(content.as_bytes());
        c.extend_from_slice(b"\nendstream");
        objs.push(c);
        let mut o = format!("<< /Type /XObject /Subtype /Image /Width {iw} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", b - a, jpg.len()).into_bytes();
        o.extend_from_slice(&jpg);
        o.extend_from_slice(b"\nendstream");
        objs.push(o);
        let _ = pg;
    }
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page three sheets tall, with lines of "staff" and blank gaps: it's cut in the gaps, and
    /// the PDF has a page per sheet.
    #[test]
    fn a_tall_page_is_cut_between_lines() {
        let img = image::RgbImage::from_fn(400, 3000, |_, y| if y % 200 < 150 && y > 20 { image::Rgb([20, 20, 20]) } else { image::Rgb([243, 239, 230]) });
        let c = cuts(&img, 1000);
        assert!(c.len() >= 3);
        for (_, b) in &c[..c.len() - 1] {
            assert!(b % 200 >= 150, "cut through a line at {b}");
        }
        let p = pdf(&img);
        assert!(p.starts_with(b"%PDF-1.4"));
        let pages = p.windows(10).filter(|w| w == b"/Type /Pag" ).count() - 1;
        assert!(pages >= 3, "{pages}");
    }
}
