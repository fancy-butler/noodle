// Noodle — "Read music from a page": pick a photo, scan or PDF, Noodle reads the staff notation
// (or the jianpu numbers) off it, and the result lands in the paste box beside a picture of the page, to check and fix
// before you play it.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(super) struct JpReader {
    /// the reading going on in the background: Some(result) once done
    job: Option<Arc<Mutex<Option<Result<(String, usize, f32, Vec<crate::jp_read::Page>), String>>>>>,
    pub pages: Vec<egui::TextureHandle>,
    page: usize,
    pub note: Option<String>,
    /// pages straightened so far, for a tune over several pages (read together)
    pub queue: Vec<image::GrayImage>,
    /// a photo being straightened before it's read
    crop: Option<Crop>,
}

/// Straightening a photo: the picture, its texture, the page's corners (in picture pixels), how
/// hard to push the contrast, and which corner a finger is moving.
pub(super) struct Crop {
    img: image::GrayImage,
    tex: Option<egui::TextureHandle>,
    corners: [(f32, f32); 4],
    contrast: f32,
    drag: Option<usize>,
    /// a name from the photo's own file name, if it had one worth keeping
    name: Option<String>,
}

impl App {
    /// Start reading a file in the background.
    pub(super) fn jp_read_start(&mut self, f: std::path::PathBuf, ctx: &egui::Context) {
        let slot = Arc::new(Mutex::new(None));
        let s2 = slot.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // staff notation first (a page without staves reads nothing there quickly), then jianpu
            let r = match crate::staff_read::read_file(&f) {
                Some((abc, notes, pages)) if notes >= 4 => Ok((abc, notes, 1.0, pages)),
                _ => {
                    let net = crate::jp_read::Net::load();
                    crate::jp_read::read_file(&f, &net).map(|(r, pages)| (r.text, r.notes, r.sure, pages))
                }
            };
            *s2.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
        self.jpr.job = Some(slot);
        self.jpr.note = None;
    }

    /// The button, the progress, and the page beside the text once it's read.
    pub(super) fn jp_reader(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let busy = self.jpr.job.is_some();
            if ui
                .add_enabled(!busy, egui::Button::new(RichText::new("📷 Read sheet music from a photo, scan or PDF…").size(14.0)))
                .on_hover_text("Staff notation (treble or bass clef, one tune line) or jianpu: Noodle reads the notes off the page and types them here for you to check. Clean printed pages read best; photos should be straight-on and evenly lit.")
                .clicked()
            {
                crate::pick::request(crate::pick::Kind::JianpuPage, "A page of music", "Page", &["pdf", "png", "jpg", "jpeg", "gif"], false);
            }
            if crate::platform::HAS_CAMERA && ui.add_enabled(!busy, egui::Button::new(RichText::new("📸 Scan a page").size(14.0))).on_hover_text("Scan the page with the camera: the scanner finds the page's edges and takes it when you hold steady (on phones without Google Play services, take a photo straight on, the whole page in the frame)").clicked() {
                crate::pick::camera();
                self.notice("Opening the camera…".into(), YOURS, 3.0);
            }
            if crate::platform::HAS_CAMERA {
                ui.checkbox(&mut self.s.own_scanner, RichText::new("Noodle's own scanner").size(12.0)).on_hover_text("Scan with the camera and Noodle's corner screen, not Google's document scanner: nothing goes through Google, and you can take a tune's pages one after another");
            }
            crate::platform::OWN_SCANNER.store(self.s.own_scanner, std::sync::atomic::Ordering::Relaxed);
            if let Some(f) = crate::pick::take(crate::pick::Kind::JianpuPage).and_then(|v| v.into_iter().next()) {
                self.jp_page_in(f, ui.ctx());
            }
            if busy {
                ui.spinner();
                ui.label(RichText::new("Reading the page…").color(text_dim()));
            }
            if let Some(n) = &self.jpr.note {
                ui.label(RichText::new(n).size(12.0).color(text_dim()));
            }
        });
        if self.jpr.crop.is_some() {
            self.jp_crop(ui);
        }
        // the tune's name, once a page is read: what was printed on a PDF, or typed in for a
        // photo (Noodle can't read words off a photo yet), kept in the text as its T: / title=
        if !self.jpr.pages.is_empty() && !self.abc_paste.is_empty() {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Name").size(14.0));
                let mut name = title_of(&self.abc_paste);
                let unnamed = name.is_empty() || name == "Scanned tune" || name == "Jianpu tune";
                if unnamed {
                    name.clear();
                }
                let r = ui.add(egui::TextEdit::singleline(&mut name).hint_text("the tune's title, as on the page").desired_width(ui.available_width().min(420.0)).font(egui::TextStyle::Body));
                if r.changed() {
                    self.abc_paste = with_title(&self.abc_paste, &name);
                }
            });
        }
        // finished?
        let done = self.jpr.job.as_ref().and_then(|j| j.lock().unwrap().take());
        if let Some(r) = done {
            self.jpr.job = None;
            match r {
                Ok((text, notes, sure, pages)) => {
                    if notes == 0 {
                        self.jpr.note = Some("No music found on that page — staff notation or jianpu, the right way up?".into());
                    } else {
                        let staff = text.starts_with("X:");
                        self.abc_paste = text;
                        self.jpr.note = Some(format!(
                            "Read {notes} notes{}{}. Check it against the page, fix anything wrong in the box, then ▶ Load.",
                            if staff { " off the staff" } else { "" },
                            if sure < 0.9 { " (some were hard to make out)" } else { "" }
                        ));
                    }
                    self.jpr.pages = pages
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            let img = egui::ColorImage::from_gray([p.w, p.h], &p.px);
                            ui.ctx().load_texture(format!("jp_page_{i}"), img, egui::TextureOptions::LINEAR)
                        })
                        .collect();
                    self.jpr.page = 0;
                }
                Err(e) => self.jpr.note = Some(e),
            }
        }
    }

    /// The page, for checking the text against (shown beside the paste box).
    /// A page arrived (picked, or from the camera): a photo goes to straightening first; a PDF or
    /// anything that won't open as a picture goes straight to reading.
    pub(super) fn jp_page_in(&mut self, f: std::path::PathBuf, ctx: &egui::Context) {
        // (a page from the phone's document scanner is found, flattened and cropped already)
        let scanned = f.parent().and_then(|d| d.file_name()).is_some_and(|n| n == "scanned");
        let photo = !scanned && f.extension().and_then(|e| e.to_str()).map(|e| matches!(e.to_lowercase().as_str(), "jpg" | "jpeg" | "png")).unwrap_or(false);
        match photo.then(|| crate::scan::load(&f, 2000)) {
            Some(Ok(img)) => {
                let corners = crate::scan::find_page(&img);
                self.jpr.crop = Some(Crop { img, tex: None, corners, contrast: 0.4, drag: None, name: crate::jp_read::file_title(&f) });
                self.jpr.note = None;
            }
            Some(Err(e)) => self.jpr.note = Some(format!("Couldn't open the photo: {e}")),
            None => self.jp_read_start(f, ctx),
        }
    }

    /// A photo from the camera, whenever it arrives (even after Android restarted Noodle while the
    /// camera was open): show the reader with it.
    pub(super) fn jp_camera_in(&mut self, ctx: &egui::Context) {
        let Some(got) = crate::pick::take(crate::pick::Kind::Camera) else { return };
        let Some(f) = got.into_iter().next() else { return };
        self.s.tunes_lib = true;
        self.tunes_prac = false;
        self.tune_tab = 1;
        if self.pocket_on(ctx) {
            self.s.pocket_tab = 7;
        } else {
            self.set_page(1);
        }
        self.jp_page_in(f, ctx);
    }

    /// The photo with the page's four corners to drag into place; then flatten, even the light, read.
    fn jp_crop(&mut self, ui: &mut egui::Ui) {
        let mut read: Option<image::GrayImage> = None;
        let mut next: Option<image::GrayImage> = None;
        let mut cancel = false;
        let mut redo = false;
        let mut turn = false;
        let ctx = ui.ctx().clone();
        if self.jpr.crop.is_none() {
            return;
        }
        ui.add_space(4.0);
        ui.label(RichText::new("Drag the four corners onto the page's corners, then Straighten & read.").size(14.0).strong());
        if !self.jpr.queue.is_empty() {
            ui.label(RichText::new(format!("Page {} of the tune ({} straightened already: read together)", self.jpr.queue.len() + 1, self.jpr.queue.len())).size(12.5).color(LIVE));
        }
        let Some(c) = self.jpr.crop.as_mut() else { return };
        ui.horizontal_wrapped(|ui| {
            let b = |s: &str| egui::Button::new(RichText::new(s).size(15.0)).min_size(Vec2::new(0.0, 36.0));
            if ui.add(egui::Button::new(RichText::new("✓ Straighten & read").size(15.0).color(Color32::BLACK)).fill(YOURS).min_size(Vec2::new(0.0, 36.0))).on_hover_text("Straighten the photo to these corners and read the notes").clicked() {
                read = Some(crate::scan::straighten(&c.img, &c.corners, c.contrast));
            }
            if crate::platform::HAS_CAMERA && ui.add(b("+ Next page")).on_hover_text("Straighten this page and take the next one: the pages are read together as one tune").clicked() {
                next = Some(crate::scan::straighten(&c.img, &c.corners, c.contrast));
            }
            if ui.add(b("↻ Turn")).on_hover_text("A quarter turn clockwise").clicked() {
                turn = true;
            }
            if ui.add(b("⌖ Find the page again")).on_hover_text("Find the page's corners in the photo again").clicked() {
                redo = true;
            }
            ui.label(RichText::new("Contrast").color(text_dim()));
            ui.add(egui::Slider::new(&mut c.contrast, 0.0..=1.0).show_value(false));
            if ui.add(b("Cancel")).on_hover_text("Stop reading this photo").clicked() {
                cancel = true;
            }
        });
        if turn {
            let (img, corners) = crate::scan::rotate(&c.img, &c.corners);
            c.img = img;
            c.corners = corners;
            c.tex = None;
        }
        if redo {
            c.corners = crate::scan::find_page(&c.img);
        }
        let (iw, ih) = (c.img.width() as f32, c.img.height() as f32);
        let tex = c
            .tex
            .get_or_insert_with(|| ctx.load_texture("scan_photo", egui::ColorImage::from_gray([iw as usize, ih as usize], c.img.as_raw()), egui::TextureOptions::LINEAR))
            .clone();
        // fit the photo in the room there is
        let avail = ui.available_size();
        let k = (avail.x / iw).min((avail.y.max(260.0)) / ih).min(1.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(iw * k, ih * k), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        let to_screen = |q: (f32, f32)| Pos2::new(rect.left() + q.0 * k, rect.top() + q.1 * k);
        let pts: Vec<Pos2> = c.corners.iter().map(|q| to_screen(*q)).collect();
        // darken what's outside the page, outline it, big handles on the corners
        p.add(egui::Shape::closed_line(pts.clone(), Stroke::new(3.0_f32, YOURS)));
        let grab = 26.0;
        if resp.drag_started() {
            if let Some(at) = resp.interact_pointer_pos() {
                c.drag = pts.iter().enumerate().map(|(i, q)| (i, q.distance(at))).filter(|(_, d)| *d < grab * 2.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i);
            }
        }
        if resp.dragged() {
            if let (Some(i), Some(at)) = (c.drag, resp.interact_pointer_pos()) {
                c.corners[i] = (((at.x - rect.left()) / k).clamp(0.0, iw), ((at.y - rect.top()) / k).clamp(0.0, ih));
            }
        }
        if resp.drag_stopped() {
            c.drag = None;
        }
        for (i, q) in pts.iter().enumerate() {
            let on = c.drag == Some(i);
            p.circle_filled(*q, grab * 0.5, Color32::from_black_alpha(120));
            p.circle_stroke(*q, grab * 0.5, Stroke::new(3.0_f32, if on { GOOD } else { YOURS }));
            p.circle_filled(*q, 3.0, YOURS);
        }
        if let Some(flat) = next {
            self.jpr.queue.push(flat);
            self.jpr.crop = None;
            crate::pick::camera();
            self.notice(format!("Page {} straightened: now the next one", self.jpr.queue.len()), YOURS, 3.0);
            return;
        }
        if cancel {
            self.jpr.crop = None;
            self.jpr.queue.clear();
        } else if let Some(flat) = read {
            // (the earlier pages first, one under the other, all the same width)
            let flat = if self.jpr.queue.is_empty() { flat } else { stack_pages(std::mem::take(&mut self.jpr.queue), flat) };
            let name = self.jpr.crop.take().and_then(|c| c.name);
            let dir = crate::sounds::user_dir().join("scans");
            let _ = std::fs::create_dir_all(&dir);
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            // (named after the photo when it had a real name, so that can be the tune's name if
            // none can be read off the page)
            let safe = name.map(|n| n.chars().filter(|c| !"/\\:*?\"<>|".contains(*c)).collect::<String>()).filter(|n| !n.trim().is_empty());
            let path = match safe {
                Some(n) => dir.join(format!("{n}.png")),
                None => dir.join(format!("page-{stamp}.png")),
            };
            match flat.save(&path) {
                Ok(()) => self.jp_read_start(path, &ctx),
                Err(e) => self.jpr.note = Some(format!("Couldn't save the straightened page: {e}")),
            }
        }
    }

    pub(super) fn jp_page_view(&mut self, ui: &mut egui::Ui, height: f32) {
        if self.jpr.pages.is_empty() {
            return;
        }
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let n = self.jpr.pages.len();
                if n > 1 {
                    if ui.small_button("◀").on_hover_text("The page before").clicked() && self.jpr.page > 0 {
                        self.jpr.page -= 1;
                    }
                    ui.label(format!("page {} of {n}", self.jpr.page + 1));
                    if ui.small_button("▶").on_hover_text("The next page").clicked() && self.jpr.page + 1 < n {
                        self.jpr.page += 1;
                    }
                }
                if ui.small_button("✕ Hide the page").on_hover_text("Hide the photo of the page").clicked() {
                    self.jpr.pages.clear();
                }
            });
            if let Some(t) = self.jpr.pages.get(self.jpr.page) {
                let sz = t.size_vec2();
                let w = ui.available_width().min(900.0);
                egui::ScrollArea::vertical().id_salt("jp_page").max_height(height).show(ui, |ui| {
                    ui.add(egui::Image::new(t).fit_to_exact_size(Vec2::new(w, w * sz.y / sz.x)));
                });
            }
        });
    }
}

/// The title in a tune's text: ABC's T: line, or jianpu's title= line.
fn title_of(text: &str) -> String {
    text.lines().find_map(|l| l.trim().strip_prefix("T:").or_else(|| l.trim().strip_prefix("title="))).unwrap_or("").trim().to_string()
}

/// The tune's text with its title set (an ABC T: line, or a jianpu title= line at the top).
fn with_title(text: &str, name: &str) -> String {
    let abc = text.trim_start().starts_with("X:");
    let mut out: Vec<String> = Vec::new();
    let mut done = false;
    for l in text.lines() {
        let t = l.trim();
        if !done && (t.starts_with("T:") || t.starts_with("title=")) {
            done = true;
            out.push(if abc { format!("T:{name}") } else { format!("title={name}") });
        } else {
            out.push(l.to_string());
        }
    }
    if !done {
        if abc {
            // after the X: line
            let at = out.iter().position(|l| l.trim().starts_with("X:")).map(|i| i + 1).unwrap_or(0);
            out.insert(at, format!("T:{name}"));
        } else {
            out.insert(0, format!("title={name}"));
        }
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_set_and_read() {
        let abc = "X:1\nT:Scanned tune\nM:4/4\nK:D\nABcd|";
        let a = with_title(abc, "The Silver Spear");
        assert_eq!(title_of(&a), "The Silver Spear");
        assert!(a.starts_with("X:1\nT:The Silver Spear\nM:4/4"));
        let jp = "1=F 2/4\n3 5 | 6 - |";
        let j = with_title(jp, "Mo Li Hua");
        assert_eq!(j.lines().next(), Some("title=Mo Li Hua"));
        assert_eq!(title_of(&with_title(&j, "Jasmine")), "Jasmine");
    }
}

/// A tune's pages one under the other (each scaled to the first's width, a gap between), to be
/// read as one.
fn stack_pages(mut pages: Vec<image::GrayImage>, last: image::GrayImage) -> image::GrayImage {
    pages.push(last);
    let w = pages[0].width();
    let scaled: Vec<image::GrayImage> = pages
        .into_iter()
        .map(|p| if p.width() == w { p } else { image::imageops::resize(&p, w, (p.height() as u64 * w as u64 / p.width().max(1) as u64) as u32, image::imageops::FilterType::Triangle) })
        .collect();
    let gap = w / 20;
    let h: u32 = scaled.iter().map(|p| p.height() + gap).sum();
    let mut out = image::GrayImage::from_pixel(w, h, image::Luma([255]));
    let mut y = 0;
    for p in &scaled {
        image::imageops::replace(&mut out, p, 0, y as i64);
        y += p.height() + gap;
    }
    out
}
