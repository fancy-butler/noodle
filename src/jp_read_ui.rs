// Noodle — "Read jianpu from a page": pick a photo, scan or PDF, Noodle reads the numbers off
// it, and the result lands in the paste box beside a picture of the page, to check and fix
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
}

impl App {
    /// Start reading a file in the background.
    pub(super) fn jp_read_start(&mut self, f: std::path::PathBuf, ctx: &egui::Context) {
        let slot = Arc::new(Mutex::new(None));
        let s2 = slot.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let net = crate::jp_read::Net::load();
            let r = crate::jp_read::read_file(&f, &net).map(|(r, pages)| (r.text, r.notes, r.sure, pages));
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
                .add_enabled(!busy, egui::Button::new(RichText::new("📷 Read jianpu from a photo, scan or PDF…").size(14.0)))
                .on_hover_text("Noodle reads the numbers, dots, underlines and dashes off the page and types them here for you to check. Clean printed pages read best; photos should be straight-on and evenly lit.")
                .clicked()
            {
                crate::pick::request(crate::pick::Kind::JianpuPage, "A page of jianpu", "Page", &["pdf", "png", "jpg", "jpeg", "gif"], false);
            }
            if crate::platform::HAS_CAMERA && ui.add_enabled(!busy, egui::Button::new(RichText::new("📸 Take a photo").size(14.0))).on_hover_text("Photograph the page: straight on, the whole page in the frame, evenly lit").clicked() {
                crate::pick::camera();
            }
            if let Some(f) = crate::pick::take(crate::pick::Kind::JianpuPage).or_else(|| crate::pick::take(crate::pick::Kind::Camera)).and_then(|v| v.into_iter().next()) {
                self.jp_read_start(f, ui.ctx());
            }
            if busy {
                ui.spinner();
                ui.label(RichText::new("Reading the page…").color(text_dim()));
            }
            if let Some(n) = &self.jpr.note {
                ui.label(RichText::new(n).size(12.0).color(text_dim()));
            }
        });
        // finished?
        let done = self.jpr.job.as_ref().and_then(|j| j.lock().unwrap().take());
        if let Some(r) = done {
            self.jpr.job = None;
            match r {
                Ok((text, notes, sure, pages)) => {
                    if notes == 0 {
                        self.jpr.note = Some("No jianpu found on that page — is it numbered notation, and the right way up?".into());
                    } else {
                        self.abc_paste = text;
                        self.jpr.note = Some(format!(
                            "Read {notes} notes{}. Check it against the page, fix anything wrong in the box, then ▶ Load.",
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
    pub(super) fn jp_page_view(&mut self, ui: &mut egui::Ui, height: f32) {
        if self.jpr.pages.is_empty() {
            return;
        }
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let n = self.jpr.pages.len();
                if n > 1 {
                    if ui.small_button("◀").clicked() && self.jpr.page > 0 {
                        self.jpr.page -= 1;
                    }
                    ui.label(format!("page {} of {n}", self.jpr.page + 1));
                    if ui.small_button("▶").clicked() && self.jpr.page + 1 < n {
                        self.jpr.page += 1;
                    }
                }
                if ui.small_button("✕ Hide the page").clicked() {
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
