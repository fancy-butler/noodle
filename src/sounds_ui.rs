// Noodle — the sound picker and browser.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

impl App {
    // ---------- header ----------
    /// Specialty categories get their own look: (gradient from, gradient to, text).
    pub(super) fn family_style(f: usize) -> Option<(Color32, Color32, Color32)> {
        match f {
            16 => Some((Color32::from_rgb(0x4a, 0x2c, 0x17), Color32::from_rgb(0x9a, 0x62, 0x2c), Color32::from_rgb(0xff, 0xf1, 0xd6))), // Samples: walnut and brass
            17 => Some((Color32::from_rgb(0x0f, 0x38, 0x0f), Color32::from_rgb(0x30, 0x62, 0x30), Color32::from_rgb(0x9b, 0xbc, 0x0f))), // Chiptune: Game Boy screen
            18 => Some((Color32::from_rgb(0xff, 0x3e, 0xa5), Color32::from_rgb(0x9b, 0x5d, 0xe5), Color32::WHITE)), // Synthwave: neon pink → pastel purple
            19 => Some((Color32::from_rgb(0x00, 0x3c, 0xff), Color32::from_rgb(0x00, 0xe5, 0xff), Color32::from_rgb(0xff, 0xf2, 0x00))), // Eurodance: laser blue, yellow
            20 => Some((Color32::from_rgb(0xff, 0x00, 0x6e), Color32::from_rgb(0xff, 0xbe, 0x0b), Color32::WHITE)), // Italo disco: magenta → gold
            21 => Some((Color32::from_rgb(0x2a, 0xb3, 0xa3), Color32::from_rgb(0x6a, 0x2c, 0x22), Color32::WHITE)), // FM: DX7 teal → brown
            22 => Some((Color32::from_rgb(0xff, 0xd8, 0x00), Color32::from_rgb(0xe0, 0x1a, 0x8c), Color32::BLACK)), // 90s house: acid-smiley yellow → magenta
            24 => Some((Color32::from_rgb(0xe8, 0xc9, 0x9b), Color32::from_rgb(0x7a, 0x9e, 0x9f), Color32::from_rgb(0x2a, 0x1e, 0x14))), // Lo-fi: warm paper → faded teal
            23 => Some((Color32::from_rgb(0xc8, 0x1e, 0x2a), Color32::from_rgb(0x6a, 0x10, 0x18), Color32::from_rgb(0xff, 0xe0, 0x9a))), // Balkan: embroidery red, gold thread
            _ => None,
        }
    }

    pub(super) fn gradient(p: &egui::Painter, r: Rect, a: Color32, b: Color32) {
        let mut m = egui::Mesh::default();
        m.colored_vertex(r.left_top(), a);
        m.colored_vertex(r.right_top(), b);
        m.colored_vertex(r.right_bottom(), b);
        m.colored_vertex(r.left_bottom(), a);
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(m));
    }

    /// A sound row with its category's colours. Returns true when clicked.
    pub(super) fn styled_row(ui: &mut egui::Ui, label: &str, selected: bool, (a, b, txt): (Color32, Color32, Color32)) -> bool {
        let h = 22.0;
        let w = ui.available_width().max(200.0);
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
        let p = ui.painter_at(r);
        let dim = if resp.hovered() || selected { 1.0 } else { 0.78 };
        Self::gradient(&p, r.shrink2(Vec2::new(0.0, 1.0)), a.gamma_multiply(dim), b.gamma_multiply(dim));
        if selected {
            p.rect_stroke(r.shrink(1.0), 2.0, Stroke::new(2.0_f32, Color32::WHITE), StrokeKind::Inside);
        }
        p.text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(14.0), txt);
        resp.clicked()
    }

    /// The sound box: shows the sound; click opens the sound browser (a resizable window).
    pub(super) fn preset_combo(&mut self, ui: &mut egui::Ui, layer: bool, width: f32) {
        let cur = if layer { self.s.layer } else { self.s.main };
        let name = self.preset_name(cur);
        let size = if layer { 14.0 } else { 19.0 };
        // the chosen sound wears its category's colour
        let cur_style = self.presets.iter().find(|p| (p.bank, p.prog) == cur).and_then(|p| Self::family_style(sounds::family(p)));
        let name_col = match cur_style {
            Some((a, _, _)) if !layer => a.lerp_to_gamma(Color32::WHITE, 0.15),
            _ => if layer { ARP } else { fg() },
        };
        let open = self.browser == Some(layer);
        let btn = egui::Button::new(RichText::new(format!("{name}  ▾")).size(size).strong().color(name_col)).selected(open).min_size(Vec2::new(width, 0.0)).truncate();
        if ui.add_sized(Vec2::new(width, size + 12.0), btn).on_hover_text("All sounds: search, browse, pick (the window resizes)").clicked() {
            self.browser = if open { None } else { Some(layer) };
            self.search_focused = false;
            self.sound_search.clear();
        }
    }

    /// The sound browser: search and every sound by family, in a window you can size.
    pub(super) fn sound_browser(&mut self, ctx: &egui::Context) {
        let Some(layer) = self.browser else { return };
        let cur = if layer { self.s.layer } else { self.s.main };
        let list = self.filtered();
        let mut pick = None;
        let search_id = egui::Id::new(if layer { "layer_search" } else { "main_search" });
        let mut open = true;
        egui::Window::new(if layer { "Layer sound" } else { "Sounds" })
            .id(egui::Id::new("sound_browser"))
            .open(&mut open)
            .resizable(true)
            .collapsible(false)
            .default_size(Vec2::new(520.0, 640.0))
            .min_size(Vec2::new(300.0, 240.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                // the keys keep playing while the list is open (to hear each sound); click the box to search
                let te = egui::TextEdit::singleline(&mut self.sound_search).id(search_id).hint_text("🔍 Click here to search all sounds (the keys play while it's not)").desired_width(f32::INFINITY);
                let resp = ui.add(te);
                let q: Vec<String> = self.sound_search.to_lowercase().split_whitespace().map(|w| w.to_string()).collect();
                let list: Vec<usize> = if q.is_empty() {
                    list
                } else {
                    self.presets
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.bank < 128 || p.bank >= sounds::SAMPLE_BANK)
                        .filter(|(_, p)| {
                            let n = format!("{} {}", p.name.to_lowercase(), GM_FAMILIES.get(sounds::family(p)).copied().unwrap_or("").to_lowercase());
                            q.iter().all(|w| n.contains(w.as_str()))
                        })
                        .map(|(i, _)| i)
                        .collect()
                };
                if !q.is_empty() {
                    if list.is_empty() {
                        ui.label(RichText::new("Nothing called that. Get sounds has more recorded instruments.").size(11.5).color(text_dim()));
                    }
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if let Some(&i) = list.first() {
                            pick = Some((self.presets[i].bank, self.presets[i].prog));
                            self.browser = None;
                        }
                    }
                }
                let searching = !q.is_empty();
                let mut fam = usize::MAX;
                for i in list {
                    let pr = &self.presets[i];
                    let f = sounds::family(pr);
                    let style = Self::family_style(f);
                    if self.category.is_none() && !searching && f != fam && (pr.bank == 0 || style.is_some()) {
                        fam = f;
                        match style {
                            Some((a, b, txt)) => {
                                ui.add_space(4.0);
                                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(200.0), 18.0), Sense::hover());
                                let p = ui.painter_at(r);
                                Self::gradient(&p, r, a, b);
                                p.text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, GM_FAMILIES[f].to_uppercase(), FontId::proportional(11.5), txt);
                            }
                            None => {
                                ui.label(RichText::new(GM_FAMILIES[f]).size(11.0).color(text_dim()));
                            }
                        }
                    }
                    let fav = if self.s.favorites.contains(&(pr.bank, pr.prog)) { "★ " } else { "" };
                    let sel = (pr.bank, pr.prog) == cur;
                    let clicked = match style {
                        Some(st) => Self::styled_row(ui, &format!("{fav}{}", pr.name), sel, st),
                        None => {
                            let label = format!("{fav}{:03}  {}{}", pr.prog + 1, pr.name, if pr.bank > 0 { format!("  (bank {})", pr.bank) } else { String::new() });
                            ui.selectable_label(sel, label).clicked()
                        }
                    };
                    if clicked {
                        pick = Some((pr.bank, pr.prog));
                        self.browser = None;
                    }
                }

                });
            });
        if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.browser = None;
        }
        if self.browser.is_none() {
            self.search_focused = false;
            self.sound_search.clear();
        }
        if let Some(bp) = pick {
            self.browser = None;
            self.sound_search.clear();
            self.set_preset(layer, bp);
        }
    }

    /// 0 keyboard, 1 accordion, 2 game, 3 ocarina
    pub(super) fn set_mode(&mut self, m: usize) {
        // nothing you were holding carries over into the next mode's waterfall
        let now = now_s(&self.t0);
        for b in self.bars.iter_mut().filter(|b| b.src == src::LIVE && b.end.is_none()) {
            b.end = Some(now);
        }
        self.held[0] = [0; 128];
        if self.acc_mode && m != 1 {
            self.exit_accordion();
        }
        if self.oc_mode && m != 3 {
            self.exit_ocarina();
        }
        if self.uil_mode && m != 4 {
            self.exit_uilleann();
        }
        if self.game_mode && m != 2 {
            self.exit_game();
        }
        match m {
            1 => self.enter_accordion(),
            3 => self.enter_ocarina(),
            4 => self.enter_uilleann(),
            2 if !self.game_mode => {
                self.game_mode = true;
                self.scale_on = true;
                self.rebuild_walk();
                if self.s.view == 1 {
                    self.s.view = 2;
                }
            }
            _ => {}
        }
    }
}
