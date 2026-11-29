// Noodle — Uilleann mode: the window becomes a full set of uilleann pipes. A drawing of the set
// (bellows, bag, chanter, three drones, three regulators) that lights up as each part sounds,
// next to everything that sets it up: recorded or modelled per part, levels, which drones,
// the set's pitch, regulator keys you can press, ornaments, and the fingering of the note.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`, so it can use App's fields and the ui helpers.

use super::*;
use crate::fingering::{lookup, parse, CHARTS};

/// Sets by the pitch of their chanter's bottom note: (name, pitch class).
const SET_PITCHES: [(&str, u8); 5] = [("D (concert)", 2), ("C♯", 1), ("C", 0), ("B", 11), ("B♭", 10)];

impl App {
    fn uil_chart(&self) -> usize {
        CHARTS.iter().position(|c| c.name.starts_with("Uilleann")).unwrap_or(0)
    }

    pub(super) fn enter_uilleann(&mut self) {
        if self.uil_mode {
            return;
        }
        self.uil_prev = Some((self.s.drone_mode, self.s.pipe_idx, self.s.kb_octave, self.s.fing_idx, self.s.scale_root));
        self.uil_mode = true;
        self.s.pipe_idx = 3;
        self.set_drone_mode(1);
        self.s.fing_idx = self.uil_chart();
        self.s.fing_tr = 0;
        // computer key A on the chanter's bottom D's octave (C4)
        self.s.kb_octave = 4;
    }

    pub(super) fn exit_uilleann(&mut self) {
        if !self.uil_mode {
            return;
        }
        self.uil_mode = false;
        self.uil_reg_mouse = None;
        for r in 0..3 {
            self.p.reg_keys[r].store(0, Relaxed);
        }
        if let Some((mode, pipe, oct, fing, root)) = self.uil_prev.take() {
            self.s.kb_octave = oct;
            self.s.fing_idx = fing;
            self.s.pipe_idx = pipe;
            self.set_drone_mode(mode);
            self.s.scale_root = root;
            self.rebuild_walk();
        }
    }

    pub(super) fn uil_screen(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ink = fg();
        let side_w = (rect.width() * 0.36).clamp(300.0, 430.0);
        let pic_r = Rect::from_min_max(rect.min, Pos2::new(rect.right() - side_w - 10.0, rect.bottom()));
        let side = Rect::from_min_max(Pos2::new(rect.right() - side_w, rect.top()), rect.max);
        let p = ui.painter_at(rect);
        p.rect_filled(pic_r, 16.0, card_bg());

        // ---- what's sounding ----
        let held = (0..128u8).rev().find(|k| self.held[0][*k as usize] > 0);
        let now_key = held.or_else(|| self.song_playing_note());
        let chanter_on = now_key.is_some() || (self.s.pipe_cont && self.drone_running);
        let drones_run = self.drone_running;
        let dr_on: [bool; 3] = std::array::from_fn(|i| drones_run && self.s.pipe_drones.get(i).copied().unwrap_or(false));
        let reg_bits: [u8; 3] = std::array::from_fn(|r| self.p.reg_keys[r].load(Relaxed));

        // ---- the picture ----
        let title_h = 34.0;
        p.text(Pos2::new(pic_r.left() + 18.0, pic_r.top() + 12.0), Align2::LEFT_TOP, "Uilleann pipes", FontId::proportional(22.0), ink);
        let tonic = self.p.pipe_tonic.load(Relaxed);
        let set_name = SET_PITCHES.iter().find(|s| s.1 == tonic % 12).map(|s| s.0).unwrap_or("D");
        p.text(Pos2::new(pic_r.right() - 18.0, pic_r.top() + 16.0), Align2::RIGHT_TOP, format!("full set in {set_name}  ·  click a regulator key to sound it"), FontId::proportional(12.5), text_dim());
        let art = Rect::from_min_max(Pos2::new(pic_r.left() + 14.0, pic_r.top() + title_h + 10.0), Pos2::new(pic_r.right() - 14.0, pic_r.bottom() - 14.0));
        let keys = draw_set(&p, art, chanter_on, now_key.is_some(), dr_on, reg_bits, ink);

        // regulator keys: press and hold with the mouse
        let resp = ui.interact(art, ui.id().with("uil_regs"), Sense::click_and_drag());
        let down = resp.is_pointer_button_down_on();
        let hit = resp.interact_pointer_pos().and_then(|pos| keys.iter().find(|k| k.2.contains(pos)).map(|k| (k.0, k.1)));
        match (down, hit, self.uil_reg_mouse) {
            (true, Some(h), cur) if cur != Some(h) => {
                if let Some((r, b)) = cur {
                    self.p.reg_keys[r].fetch_and(!(1u8 << b), Relaxed);
                }
                self.s.regs_on = true;
                self.p.reg_keys[h.0].fetch_or(1u8 << h.1, Relaxed);
                self.uil_reg_mouse = Some(h);
            }
            (false, _, Some((r, b))) | (true, None, Some((r, b))) => {
                self.p.reg_keys[r].fetch_and(!(1u8 << b), Relaxed);
                self.uil_reg_mouse = None;
            }
            _ => {}
        }
        if keys.iter().any(|k| resp.hover_pos().map(|h| k.2.contains(h)).unwrap_or(false)) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        // ---- the controls ----
        let mut side_ui = ui.new_child(egui::UiBuilder::new().max_rect(side).layout(egui::Layout::top_down(egui::Align::Min)));
        egui::ScrollArea::vertical().id_salt("uil_side").auto_shrink([false, false]).show(&mut side_ui, |ui| {
            self.uil_controls(ui, now_key);
        });
    }

    /// The note a playing tune is on (for the picture), if any.
    fn song_playing_note(&self) -> Option<u8> {
        self.last_live.filter(|_| self.song.is_some() && self.p.song_playing.load(Relaxed))
    }

    fn uil_controls(&mut self, ui: &mut egui::Ui, now_key: Option<u8>) {
        let section = |ui: &mut egui::Ui, t: &str| {
            ui.add_space(6.0);
            ui.label(RichText::new(t).size(12.0).strong().color(text_dim()));
        };
        // set pitch
        section(ui, "SET");
        ui.horizontal_wrapped(|ui| {
            let tonic_pc = self.p.pipe_tonic.load(Relaxed) % 12;
            for (n, pc) in SET_PITCHES {
                if ui.selectable_label(tonic_pc == pc, n).on_hover_text("Pipers' sets are named by the chanter's bottom note: concert D, or a flat set in C♯, C, B or B♭ (mellower, lower)").clicked() {
                    if let Some(i) = ROOTS.iter().position(|r| r.1 == pc) {
                        self.s.scale_root = i;
                        self.rebuild_walk();
                    }
                }
            }
        });

        // chanter
        section(ui, "CHANTER");
        ui.horizontal(|ui| {
            if let Some(pk) = Self::rec_pack(3) {
                let have = crate::packs::installed(&pk);
                let busy = matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)));
                let picked = self.s.pipe_sounds.iter().any(|x| x.0 == 3);
                let rec = self.rec_wanted(3) && have && !picked;
                let lab = if busy { "⬇ Recorded…" } else if have { "Recorded" } else { "⬇ Recorded" };
                if ui.selectable_label(rec, lab).on_hover_text(pk.credit).clicked() {
                    self.set_rec_wanted(3, true);
                    self.s.pipe_sounds.retain(|x| x.0 != 3);
                    if !have && !busy {
                        self.dl.start(pk, ui.ctx().clone());
                    }
                }
                if ui.selectable_label(!rec && !picked, "Modelled").on_hover_text("Synthesised from measurements of real chanters").clicked() {
                    self.set_rec_wanted(3, false);
                    self.s.pipe_sounds.retain(|x| x.0 != 3);
                }
            }
        });
        ui.add(egui::Slider::new(&mut self.s.chanter_level, 0.0..=1.0).show_value(false).text("Level"));
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.s.pipe_just, "Just tuning").on_hover_text("Notes tuned pure against the drones, as a piper reeds and tunes a chanter");
            ui.checkbox(&mut self.s.pipe_cont, "Never stops").on_hover_text("The chanter sounds with no fingers down, like the real thing: it only stops on the knee (STOP / Esc)");
            ui.checkbox(&mut self.s.pipe_orn, "Irish ornaments").on_hover_text("Tunes played on the pipes get cuts, taps, rolls and crans");
        });

        // drones
        section(ui, "DRONES");
        ui.horizontal(|ui| {
            let run = self.drone_running;
            if ui.add(egui::Button::new(RichText::new(if run { "■ Stop drones" } else { "▶ Start drones" }).strong().color(if run { Color32::BLACK } else { fg() })).fill(if run { GOOD } else { card_hi() })).on_hover_text("Turn the drones on and off with the switch on the stock").clicked() {
                self.drone_running = !run;
            }
            if let Some((pk, n)) = Self::drone_pack(3) {
                let have = crate::packs::installed(&pk);
                let busy = matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)));
                let rec = self.drones_rec_wanted(3) && have;
                let lab = if busy { "⬇ Recorded…" } else if have { "Recorded" } else { "⬇ Recorded" };
                if ui.selectable_label(rec, lab).on_hover_text(format!("{} — one recording of all {n} drones", pk.credit)).clicked() {
                    self.set_drones_rec_wanted(3, true);
                    if !have && !busy {
                        self.dl.start(pk, ui.ctx().clone());
                    }
                }
                if ui.selectable_label(!rec, "Modelled").on_hover_text("Synthesised drones: each one on and off by itself").clicked() {
                    self.set_drones_rec_wanted(3, false);
                }
            }
        });
        ui.add(egui::Slider::new(&mut self.s.drone_level, 0.0..=1.0).show_value(false).text("Level"));
        ui.horizontal(|ui| {
            if self.s.pipe_drones.len() < 3 {
                self.s.pipe_drones.resize(3, true);
            }
            for (i, n) in ["Tenor", "Baritone", "Bass"].iter().enumerate() {
                ui.toggle_value(&mut self.s.pipe_drones[i], *n);
            }
        });
        if self.drones_rec_wanted(3) && !self.s.pipe_drones.iter().take(3).all(|x| *x) {
            ui.label(RichText::new("The recording holds all three: with one off, these are modelled").size(11.0).color(text_dim()));
        }

        // regulators
        section(ui, "REGULATORS");
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.s.regs_on, "On");
            let pk = Self::regs_pack();
            let have = crate::packs::installed(&pk);
            let busy = matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)));
            let rec = self.s.uil_regs_rec && have;
            let lab = if busy { "⬇ Recorded…" } else if have { "Recorded" } else { "⬇ Recorded" };
            if ui.selectable_label(rec, lab).on_hover_text(pk.credit).clicked() {
                self.s.uil_regs_rec = true;
                if !have && !busy {
                    self.dl.start(pk, ui.ctx().clone());
                }
            }
            if ui.selectable_label(!rec, "Modelled").clicked() {
                self.s.uil_regs_rec = false;
            }
        });
        ui.add(egui::Slider::new(&mut self.s.reg_level, 0.0..=1.0).show_value(false).text("Level"));
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.s.regs_low_keys, "Low keys play them").on_hover_text("The keys below the chanter strike regulator chords, as a piper's wrist does");
            if ui.button("Keys window…").clicked() {
                self.regs_open = true;
            }
        });

        // fingering of the note
        section(ui, "FINGERING");
        let ci = self.uil_chart();
        let chart = &CHARTS[ci];
        let (h, w) = (230.0, ui.available_width().min(260.0));
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        ui.painter().rect_filled(r, 10.0, card_hi());
        match now_key {
            Some(k) => {
                let found = lookup(chart, k, true, 0);
                let label = match found {
                    Some((_, exact)) => format!("{}{}", theory::note_name_oct(k), if exact { "" } else { " (8va)" }),
                    None => format!("{} — not on the chanter", theory::note_name_oct(k)),
                };
                let st = found.map(|(e, _)| parse(e.states));
                crate::pipe_art::draw_fingering(ui.painter(), r.shrink(8.0), chart, st.as_deref(), &label, false, fg());
            }
            None => crate::pipe_art::draw_fingering(ui.painter(), r.shrink(8.0), chart, None, "play a note", false, fg()),
        }
        ui.label(RichText::new(format!("Fingerings: {}", chart.source)).size(10.5).color(text_dim()));
    }
}

/// Draw the set across `r`. Returns the regulator keys' rectangles: (regulator, key bit, rect).
fn draw_set(p: &egui::Painter, r: Rect, chanter_on: bool, fingered: bool, drones: [bool; 3], regs: [u8; 3], ink: Color32) -> Vec<(usize, u8, Rect)> {
    let u = (r.width() / 100.0).min(r.height() / 70.0);
    let o = Pos2::new(r.center().x - 50.0 * u, r.center().y - 35.0 * u);
    let at = |x: f32, y: f32| o + Vec2::new(x * u, y * u);
    let wood = Color32::from_rgb(0x2a, 0x1a, 0x12);
    let wood_lit = Color32::from_rgb(0x6a, 0x3c, 0x22);
    let brass = Color32::from_rgb(0xc9, 0xa2, 0x4a);
    let brass_dim = Color32::from_rgb(0x8a, 0x70, 0x38);
    let glow = |c: Pos2, rad: f32| {
        for k in 0..4 {
            p.circle_filled(c, rad * (1.0 + k as f32 * 0.5), Color32::from_rgba_unmultiplied(0xff, 0xc8, 0x5a, 18 - k * 4));
        }
    };
    let tube = |a: Pos2, b: Pos2, w: f32, lit: bool| {
        let col = if lit { wood_lit } else { wood };
        if lit {
            p.line_segment([a, b], Stroke::new(w * 2.2, Color32::from_rgba_unmultiplied(0xff, 0xc8, 0x5a, 40)));
        }
        p.line_segment([a, b], Stroke::new(w, col));
        p.line_segment([a + Vec2::new(0.0, -w * 0.25), b + Vec2::new(0.0, -w * 0.25)], Stroke::new(w * 0.18, Color32::from_white_alpha(if lit { 40 } else { 18 })));
    };
    let ferrule = |c: Pos2, w: f32, h: f32| {
        p.rect_filled(Rect::from_center_size(c, Vec2::new(w, h)), 1.5, brass);
    };

    // bellows, under the right arm (bottom left), strapped to the waist
    let bel = [at(6.0, 56.0), at(24.0, 51.0), at(24.0, 61.0), at(8.0, 65.0)];
    p.add(egui::Shape::convex_polygon(bel.to_vec(), Color32::from_rgb(0x5a, 0x3a, 0x24), Stroke::new(1.5, Color32::from_rgb(0x2a, 0x18, 0x0e))));
    for k in 1..4 {
        let t = k as f32 / 4.0;
        p.line_segment([bel[0] + (bel[1] - bel[0]) * t, bel[3] + (bel[2] - bel[3]) * t], Stroke::new(1.0, Color32::from_rgb(0x3a, 0x24, 0x16)));
    }
    p.text(at(15.0, 66.0), Align2::CENTER_TOP, "bellows", FontId::proportional(11.0), text_dim());
    // wind pipe from bellows to bag
    p.line_segment([at(23.0, 54.0), at(28.0, 36.0)], Stroke::new(1.2 * u, Color32::from_rgb(0x3a, 0x2a, 0x22)));

    // bag, under the left arm (a velvet cover)
    let bag_c = at(31.0, 30.0);
    p.add(egui::Shape::ellipse_filled(bag_c, Vec2::new(10.0 * u, 7.0 * u), Color32::from_rgb(0x1f, 0x4a, 0x3a)));
    p.add(egui::Shape::ellipse_stroke(bag_c, Vec2::new(10.0 * u, 7.0 * u), Stroke::new(1.5, Color32::from_rgb(0x12, 0x2a, 0x20))));
    p.text(bag_c + Vec2::new(-11.0 * u, 0.0), Align2::RIGHT_CENTER, "bag", FontId::proportional(11.0), text_dim());

    // the stock: drones and regulators lie across the lap, from the bag to the right
    let stock_y = 22.0;
    let stock_a = at(41.0, stock_y + 2.0);
    ferrule(stock_a, 2.4 * u, 16.0 * u);
    // drones: tenor (shortest, top), baritone, bass (longest)
    let names = ["tenor", "baritone", "bass"];
    for (i, len) in [34.0, 42.0, 52.0].iter().enumerate() {
        let y = stock_y - 5.0 + i as f32 * 2.2;
        let a = at(42.0, y);
        let b = at(42.0 + len, y - 9.0 + i as f32 * 2.5);
        tube(a, b, 1.3 * u, drones[i]);
        ferrule(b, 1.6 * u, 1.9 * u);
        if drones[i] {
            glow(b, 1.4 * u);
        }
        p.text(b + Vec2::new(1.5 * u, 0.0), Align2::LEFT_CENTER, names[i], FontId::proportional(10.5), if drones[i] { YOURS } else { text_dim() });
    }
    // regulators: tenor, baritone, bass, below the drones, with their keys
    let mut keys = Vec::new();
    for (i, (len, nk)) in [(26.0f32, 5usize), (32.0, 4), (38.0, 4)].iter().enumerate() {
        let y = stock_y + 3.5 + i as f32 * 4.5;
        let a = at(42.0, y);
        let b = at(47.0 + len, y + 2.0);
        let lit = regs[i] != 0;
        tube(a, b, 1.6 * u, lit);
        ferrule(b, 1.4 * u, 2.2 * u);
        // keys along the top of each regulator, the first nearest the stock end (lowest bit)
        for k in 0..*nk {
            let t = 0.25 + 0.7 * (k as f32 + 0.5) / *nk as f32;
            let c = a + (b - a) * t + Vec2::new(0.0, -1.6 * u);
            let kr = Rect::from_center_size(c, Vec2::new(2.6 * u, 1.3 * u));
            let on = regs[i] & (1 << k) != 0;
            p.rect_filled(kr, 1.5, if on { YOURS } else { brass_dim });
            p.rect_stroke(kr, 1.5, Stroke::new(1.0_f32, brass), egui::StrokeKind::Inside);
            if on {
                glow(c, 1.0 * u);
            }
            keys.push((i, k as u8, kr.expand(2.0)));
        }
        p.text(b + Vec2::new(1.5 * u, 0.0), Align2::LEFT_CENTER, ["tenor reg.", "baritone reg.", "bass reg."][i], FontId::proportional(10.5), if lit { YOURS } else { text_dim() });
    }

    // chanter: down from the bag onto the knee (the piper's knee pad at the foot)
    let ca = at(34.0, 36.0);
    let cb = at(40.0, 64.0);
    tube(ca, cb, 2.2 * u, chanter_on);
    ferrule(ca, 2.6 * u, 1.4 * u);
    ferrule(cb, 3.0 * u, 1.6 * u);
    for k in 0..7 {
        let t = 0.18 + 0.1 * k as f32;
        let c = ca + (cb - ca) * t + Vec2::new(-0.2 * u, 0.0);
        p.circle_filled(c, 0.55 * u, Color32::from_rgb(0x0a, 0x06, 0x04));
    }
    if chanter_on {
        glow(cb + Vec2::new(0.0, 1.0 * u), 1.6 * u);
    }
    p.text(cb + Vec2::new(3.0 * u, 0.0), Align2::LEFT_CENTER, if fingered { "chanter" } else { "chanter (on the knee)" }, FontId::proportional(11.0), if chanter_on { YOURS } else { text_dim() });
    let _ = ink;
    keys
}
