// Noodle — the sound picker and browser.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

/// The browser's chips past All / Favourites / Recent / Mine: (label, the families in it).
const CHIPS: [(&str, &[usize]); 9] = [
    ("Keys", &[0, 1, 2]),
    ("Strings", &[5, 6]),
    ("Guitar & bass", &[3, 4]),
    ("Winds", &[7, 8, 9]),
    ("Synths", &[10, 11, 12, 17, 18, 19, 20, 21, 22, 24]),
    ("World", &[13, 23]),
    ("Recorded", &[16]),
    ("Drums & FX", &[14, 15]),
    ("8-bit", &[17]),
];

impl App {
    /// The quick-bank slots showing (A, B or C): 8 sounds each.
    fn quick_row(&mut self, ui: &mut egui::Ui, layer: bool, cur: (i32, i32), pick: &mut Option<(i32, i32)>) {
        if self.s.quick.len() < 24 {
            self.s.quick.resize(24, (-1, -1));
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("YOUR BANK").size(11.0).color(text_dim()));
            for (i, l) in ["A", "B", "C"].iter().enumerate() {
                if ui.add(egui::Button::new(RichText::new(*l).size(14.0)).selected(self.s.quick_bank == i as u8).min_size(Vec2::new(30.0, 26.0))).on_hover_text("Your bank of quick sounds: three sets to switch between").clicked() {
                    self.s.quick_bank = i as u8;
                }
            }
            ui.label(RichText::new("tap an empty slot to put the playing sound there · long-press a slot to clear it").size(10.5).color(text_dim()));
        });
        let b = self.s.quick_bank.min(2) as usize;
        let cols = if ui.available_width() > 600.0 { 4 } else { 2 };
        let w = ui.available_width() / cols as f32 - 6.0;
        egui::Grid::new("quick_bank").spacing(Vec2::new(6.0, 6.0)).show(ui, |ui| {
            for k in 0..8 {
                let slot = self.s.quick[b * 8 + k];
                let empty = slot.0 < 0;
                let name = if empty { "+".to_string() } else { self.preset_name(slot) };
                let on = !empty && slot == cur;
                let r = ui.add(egui::Button::new(RichText::new(&name).size(15.0).color(if on { Color32::BLACK } else if empty { text_dim() } else { fg() })).fill(if on { YOURS } else { card_hi() }).min_size(Vec2::new(w, 40.0)).truncate()).on_hover_text(if empty { "An empty slot: click to keep the sound you have now here" } else { "Play this sound (right-click or long-press to empty the slot)" });
                if r.long_touched() || r.secondary_clicked() {
                    self.s.quick[b * 8 + k] = (-1, -1);
                } else if r.clicked() {
                    if empty {
                        self.s.quick[b * 8 + k] = cur;
                    } else {
                        *pick = Some(slot);
                    }
                }
                if (k + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
        let _ = layer;
    }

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
        // bagpipes with the modelled chanter: that's what your keys play, whatever the sound below
        let modelled = !layer && self.s.drone_mode == 1 && !self.acc_mode && !self.oc_mode && !self.p.pipe_rec.load(Relaxed);
        let name = if modelled { format!("{} (modelled)", crate::pipes::PIPES[self.s.pipe_idx.min(crate::pipes::PIPES.len() - 1)].name) } else { self.preset_name(cur) };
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
        let mut win = egui::Window::new(if layer { "Layer sound" } else { "Sounds" })
            .id(egui::Id::new("sound_browser"))
            .open(&mut open)
            .resizable(true)
            .collapsible(false)
            .default_size(Vec2::new(520.0, 640.0))
            .min_size(Vec2::new(300.0, 240.0));
        if self.pocket_now {
            // on a phone: the whole screen
            win = win.fixed_rect(ctx.content_rect().shrink(6.0)).resizable(false);
        }
        win.show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                // the keys keep playing while the list is open (to hear each sound); click the box to search
                let te = egui::TextEdit::singleline(&mut self.sound_search).id(search_id).hint_text("🔍 Search all sounds (the keys play while it's not)").desired_width(f32::INFINITY).font(FontId::proportional(16.0));
                let resp = ui.add(te);
                if layer && self.p.mode.load(Relaxed) == 1 && ui.button("✕ No layer: just the one sound").on_hover_text("Play just the main sound, no layer").clicked() {
                    self.p.mode.store(0, Relaxed);
                    self.browser = None;
                }
                if !layer {
                    // layering: a second sound under every note
                    let layered = self.p.mode.load(Relaxed) == 1;
                    let lay = if layered { format!("Layered with {}  ›", self.preset_name(self.s.layer)) } else { "+ Layer with another sound  ›".into() };
                    if ui.add(egui::Button::new(RichText::new(lay).size(14.0)).min_size(Vec2::new(ui.available_width(), 32.0))).on_hover_text("A second sound plays with every note").clicked() {
                        self.p.mode.store(1, Relaxed);
                        self.browser = Some(true);
                    }
                }
                self.quick_row(ui, layer, cur, &mut pick);
                ui.add_space(4.0);
                // the chips: what to list
                ui.horizontal_wrapped(|ui| {
                    let chips = ["All", "★ Favourites", "Recent", "My sounds"];
                    for (i, c) in chips.iter().enumerate().map(|(i, c)| (i as u8, *c)).chain(CHIPS.iter().enumerate().map(|(i, c)| (i as u8 + 4, c.0))) {
                        if ui.add(egui::Button::new(RichText::new(c).size(14.0)).selected(self.s.chip == i).min_size(Vec2::new(0.0, 28.0))).on_hover_text("Only show these sounds").clicked() {
                            self.s.chip = i;
                        }
                    }
                });
                let chip = self.s.chip;
                let in_chip = |p: &sounds::PresetInfo, favs: &Vec<(i32, i32)>, recent: &Vec<(i32, i32)>| -> bool {
                    match chip {
                        0 => true,
                        1 => favs.contains(&(p.bank, p.prog)),
                        2 => recent.contains(&(p.bank, p.prog)),
                        3 => p.bank == sounds::MY_BANK,
                        c => CHIPS.get(c as usize - 4).map(|ch| ch.1.contains(&sounds::family(p))).unwrap_or(true),
                    }
                };
                let list: Vec<usize> = if chip == 2 {
                    // recent: newest first
                    self.s.recent.iter().filter_map(|bp| self.presets.iter().position(|p| (p.bank, p.prog) == *bp)).collect()
                } else {
                    list.into_iter().filter(|i| in_chip(&self.presets[*i], &self.s.favorites, &self.s.recent)).collect()
                };
                // on the pads (phone), only the sounds that can play a chord
                let pads = !layer && self.s.pocket_tab == 1 && self.pocket_on(ui.ctx());
                let list: Vec<usize> = if pads { list.into_iter().filter(|i| self.can_chord((self.presets[*i].bank, self.presets[*i].prog))).collect() } else { list };
                if pads {
                    ui.label(RichText::new("The pads' own sound — showing sounds that can play chords").size(12.0).color(text_dim()));
                }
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
                    let bp = (pr.bank, pr.prog);
                    let is_fav = self.s.favorites.contains(&bp);
                    let sel = bp == cur;
                    let name = pr.name.clone();
                    let bank = pr.bank;
                    let prog = pr.prog;
                    let mut clicked = false;
                    ui.horizontal(|ui| {
                        // ☆ / ★: favourite it
                        if ui.add(egui::Button::new(RichText::new(if is_fav { "★" } else { "☆" }).size(16.0).color(if is_fav { YOURS } else { text_dim() })).frame(false)).on_hover_text("Favourite").clicked() {
                            if is_fav {
                                self.s.favorites.retain(|f| *f != bp);
                            } else {
                                self.s.favorites.push(bp);
                            }
                        }
                        clicked = match style {
                            Some(st) => Self::styled_row(ui, &name, sel, st),
                            None => {
                                let label = if bank == sounds::MY_BANK || bank >= sounds::SAMPLE_BANK { name.clone() } else { format!("{:03}  {}{}", prog + 1, name, if bank > 0 { format!("  (bank {bank})") } else { String::new() }) };
                                ui.add(egui::Button::new(RichText::new(label).size(15.0)).selected(sel).frame(sel).min_size(Vec2::new(0.0, 28.0))).on_hover_text("Play with this sound").clicked()
                            }
                        };
                    });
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
